# The disposable machines' libvirt definitions, one for each kind of device
# (peripherals.nix), which the router fills in: the BusyBox one, and the
# NixOS ones for sound cards, printers and cameras.
{
  config,
  lib,
  pkgs,
  modulesPath,
}:

let
  # The disposable machines' definitions, which the router fills in with
  # each one's name, vsock address and the host's acceleration: no disk,
  # a controller for a device on the host's own ports, the host's store
  # (service-machines.nix shares it the same way), and memory it gives
  # back as it frees it.
  domain =
    {
      file,
      title,
      memory,
      os,
    }:
    pkgs.writeText file ''
      <domain type='@TYPE@'>
        <name>@NAME@</name>
        <title>${title}</title>
        <metadata>
          <pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>
            <pm:label>black</pm:label>
            <pm:service>true</pm:service>
          </pm:machine>
        </metadata>
        <memory unit='MiB'>${toString memory}</memory>
        <vcpu>1</vcpu>
        <os>
          <type arch='x86_64' machine='q35'>hvm</type>
          <kernel>${os.kernel}</kernel>
          <initrd>${os.initrd}</initrd>
          <cmdline>${os.cmdline}</cmdline>
        </os>
        @CPU@
        <!-- As service-machines.nix's: a kernel booted by libvirt has ACPI
             only when asked for, and stalls without it. -->
        <features>
          <acpi/>
          <apic/>
        </features>
        <on_poweroff>destroy</on_poweroff>
        <on_reboot>destroy</on_reboot>
        <on_crash>destroy</on_crash>
        <devices>
          <controller type='usb' model='qemu-xhci'/>
          <filesystem type='mount' accessmode='squash'>
            <source dir='/nix/store'/>
            <target dir='nix-store'/>
            <readonly/>
          </filesystem>
          <vsock model='virtio'>
            <cid auto='no' address='@CID@'/>
          </vsock>
          <serial type='pty'>
            <!-- Kept after the machine is gone, to read what it did. -->
            <log file='/var/log/libvirt/qemu/@NAME@-console.log' append='off'/>
            <target port='0'/>
          </serial>
          <console type='pty'/>
          <rng model='virtio'><backend model='random'>/dev/urandom</backend></rng>
          <memballoon model='virtio' freePageReporting='on'/>
        </devices>
      </domain>
    '';

  # A NixOS service machine, evaluated as service-machines.nix evaluates
  # those, on the image's own kernel, and what libvirt boots of it.
  nixosOs =
    name: module:
    let
      guest =
        (import "${modulesPath}/../lib/eval-config.nix" {
          system = null;
          modules = [
            ../guest/service.nix
            module
            {
              losos.service.name = name;
              nixpkgs.pkgs = pkgs;
              boot.kernelPackages = lib.mkForce config.boot.kernelPackages;
            }
          ];
        }).config;
    in
    {
      # The image's kernel image, which carries the certificate of every
      # module (kernel-hardening.nix), as service-machines.nix boots.
      kernel =
        config.system.build.kernelImage
          or "${guest.system.build.kernel}/${guest.system.boot.loader.kernelFile}";
      initrd = "${guest.system.build.initialRamdisk}/${guest.system.boot.loader.initrdFile}";
      cmdline = "init=${guest.system.build.toplevel}/init ${toString guest.boot.kernelParams}";
    };

in
{
  disposable = domain {
    file = "disposable.xml";
    title = "A device's disposable machine";
    memory = 256;
    os = config.losos.busyboxGuests.disposable.build;
  };

  sound = domain {
    file = "disposable-sound.xml";
    title = "A sound card's disposable machine";
    # systemd, PipeWire and WirePlumber, on a root in memory.
    memory = 512;
    os = nixosOs "sound" ../guest/sound.nix;
  };

  printer = domain {
    file = "disposable-printer.xml";
    title = "A printer's disposable machine";
    # systemd and CUPS, and Ghostscript at work on a page.
    memory = 768;
    os = nixosOs "printer" ../guest/printer.nix;
  };

  camera = domain {
    file = "disposable-camera.xml";
    title = "A camera's disposable machine";
    # systemd, and ffmpeg decoding and scaling 720p.
    memory = 512;
    os = nixosOs "camera" ../guest/camera.nix;
  };
}
