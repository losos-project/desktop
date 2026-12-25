# What a service machine boots, and its libvirt domain (service-machines.nix).
{
  config,
  lib,
  pkgs,
  modulesPath,
  stateDir,
  uuid,
}:

let
  system =
    name: machine:
    (import "${modulesPath}/../lib/eval-config.nix" {
      system = null;
      modules = [
        ../guest/service.nix
        machine.module
        {
          losos.service.name = name;
          nixpkgs.pkgs = pkgs;
          # The image's own kernel, so host and machines share one in /usr.
          boot.kernelPackages = lib.mkForce config.boot.kernelPackages;
        }
      ];
    }).config;

  # libvirt's view of one: the image's own kernel image, which carries the
  # certificate of every module the kernel builds (kernel-hardening.nix;
  # the plain build would load none, and a machine loads no module the
  # host's tree lacks), and its initrd and command line from
  # its system, the host's store shared read-only over 9p, its state disk and
  # its cards. @TYPE@ and @CPU@ are KVM's when the host has it and
  # emulation's otherwise, filled in when it is defined.
  # What it boots: a NixOS system's kernel, initrd and command line, or a
  # BusyBox machine's.
  boot =
    name: machine:
    if machine.busybox != null then
      config.losos.busyboxGuests.${machine.busybox}.build
    else
      let
        guest = system name machine;
      in
      {
        # The image's kernel image, which carries the certificate of every
        # module (kernel-hardening.nix); the plain build would load none.
        # The guest's kernel package is the host's, so its modules are ones
        # that image trusts.
        kernel =
          config.system.build.kernelImage
            or "${guest.system.build.kernel}/${guest.system.boot.loader.kernelFile}";
        initrd = "${guest.system.build.initialRamdisk}/${guest.system.boot.loader.initrdFile}";
        cmdline = "init=${guest.system.build.toplevel}/init ${toString guest.boot.kernelParams}";
      };

  # A BusyBox machine's shares, which it mounts by tag.
  shares =
    machine:
    lib.optionals (machine.busybox != null) config.losos.busyboxGuests.${machine.busybox}.shares;
in
{
  inherit system boot;

  # libvirt's view of one: its kernel, initrd and command line, the host's
  # store shared read-only over 9p, its state disk and its cards. @TYPE@
  # and @CPU@ are KVM's when the host has it and emulation's otherwise,
  # filled in when it is defined.
  domain =
    name: machine:
    let
      os = boot name machine;
    in
    pkgs.writeText "${name}.xml" ''
      <domain type='@TYPE@'>
        <name>${name}</name>
        <uuid>${uuid name}</uuid>
        <title>${machine.title}</title>
        <metadata>
          <pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>
            <pm:label>black</pm:label>
            <pm:service>true</pm:service>
          </pm:machine>
        </metadata>
        <memory unit='MiB'>${toString machine.memory}</memory>
        <vcpu>${toString machine.cpus}</vcpu>${lib.optionalString machine.sharedMemory ''

          <!-- virtiofs' daemon reads and writes the machine's memory. -->
          <memoryBacking>
            <source type='memfd'/>
            <access mode='shared'/>
          </memoryBacking>''}
        <os>
          <type arch='x86_64' machine='q35'>hvm</type>
          <kernel>${os.kernel}</kernel>
          <initrd>${os.initrd}</initrd>
          <cmdline>${os.cmdline}</cmdline>
        </os>
        @CPU@
        <!-- The kernel finds its devices' interrupts through ACPI, which a
             domain booted by its kernel has only when asked for. -->
        <features>
          <acpi/>
          <apic/>
        </features>
        <on_poweroff>destroy</on_poweroff>
        <on_reboot>restart</on_reboot>
        <on_crash>restart</on_crash>
        <devices>
          <filesystem type='mount' accessmode='squash'>
            <source dir='/nix/store'/>
            <target dir='nix-store'/>
            <readonly/>
          </filesystem>${
            lib.concatMapStrings (share: ''

              <filesystem type='mount' accessmode='${if share.writable or false then "mapped" else "squash"}'>
                <source dir='${share.source}'/>
                <target dir='${share.tag}'/>${lib.optionalString (!(share.writable or false)) "\n    <readonly/>"}
              </filesystem>'') (shares machine)
          }${lib.optionalString machine.xhci ''

            <controller type='usb' model='qemu-xhci'/>''}${
            lib.optionalString (machine.stateSize != null) ''

              <disk type='file' device='disk'>
                <driver name='qemu' type='qcow2' discard='unmap'/>
                <source file='${stateDir name}/state.qcow2'/>
                <target dev='vda' bus='virtio'/>
              </disk>''
          }${
            lib.concatMapStrings (card: ''

              <interface type='network'>
                <source network='${card.network}'/>
                <mac address='${card.mac}'/>
                <model type='virtio'/>
              </interface>'') machine.interfaces
          }${
            lib.optionalString (machine.cid != null) ''

              <vsock model='virtio'>
                <cid auto='no' address='${toString machine.cid}'/>
              </vsock>''
          }
          <serial type='pty'>
            <!-- Kept after the machine is gone, to read why it went. -->
            <log file='/var/log/libvirt/qemu/${name}-console.log' append='off'/>
            <target port='0'/>
          </serial>
          <console type='pty'/>
          <rng model='virtio'>
            <backend model='random'>/dev/urandom</backend>
          </rng>
          <!-- Pages the machine frees go back to the host as it frees
               them, so an idle machine holds little more than it uses. -->
          <memballoon model='virtio' freePageReporting='on'/>
          ${machine.extraDevices}
          @DEVICES@
        </devices>
      </domain>
    '';
}
