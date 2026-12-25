# The machine the Agent runs in: the NixOS system it boots, and its libvirt
# domain. Called by agent-unit.nix, which fills the domain in for a person.
{
  config,
  lib,
  pkgs,
  modulesPath,
}:

let
  # The machine as a NixOS system, booted the way service-machines.nix
  # boots the OS's own machines: from this image's store, with its kernel,
  # so it is part of the image and an update brings a new one. One system
  # for everyone; what is a person's is on their disk.
  guest =
    (import "${modulesPath}/../lib/eval-config.nix" {
      system = null;
      modules = [
        ../guest/service.nix
        ../guest/agent.nix
        {
          losos.service.name = "agent";
          nixpkgs.pkgs = pkgs;
          boot.kernelPackages = lib.mkForce config.boot.kernelPackages;
        }
      ];
    }).config;
in
{
  inherit guest;

  # One person's machine, filled in by its unit: @NAME@ agent-<user> and
  # @PERSON@ <user>, whom the portal's relay serves it for alone, @CID@
  # its address, @DISK@ and @SECRET@ its disk and that disk's key, @UUID@
  # the one it has once defined, and @TYPE@ and @CPU@ KVM's or emulation's.
  # Hidden from Machines by its pm metadata, its windows framed in black.
  # Its one disk is its home, encrypted with a key in the person's home,
  # which homed encrypts in turn: what the Agent keeps, Claude Code's
  # sign-in among it, is locked whenever they are signed out. The balloon
  # hands freed memory back to the host. Without ACPI it finds its PCI
  # devices, the store's share among them, switched off, and never starts.
  domain = pkgs.writeText "agent.xml" ''
    <domain type='@TYPE@'>
      <name>@NAME@</name>@UUID@
      <title>The Agent's machine</title>
      <metadata>
        <pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>
          <pm:label>black</pm:label>
          <pm:service>true</pm:service>
          <pm:person>@PERSON@</pm:person>
        </pm:machine>
      </metadata>
      <memory unit='MiB'>2048</memory>
      <vcpu>2</vcpu>
      <os>
        <type arch='x86_64' machine='q35'>hvm</type>
        <kernel>${
          # The image's kernel image, which carries every module's
          # certificate (kernel-hardening.nix), as service-machines.nix boots.
          config.system.build.kernelImage
            or "${guest.system.build.kernel}/${guest.system.boot.loader.kernelFile}"
        }</kernel>
        <initrd>${guest.system.build.initialRamdisk}/${guest.system.boot.loader.initrdFile}</initrd>
        <cmdline>init=${guest.system.build.toplevel}/init ${toString guest.boot.kernelParams}</cmdline>
      </os>
      <features><acpi/><apic/></features>
      @CPU@
      <on_poweroff>destroy</on_poweroff>
      <on_reboot>restart</on_reboot>
      <on_crash>destroy</on_crash>
      <devices>
        <filesystem type='mount' accessmode='squash'>
          <source dir='/nix/store'/>
          <target dir='nix-store'/>
          <readonly/>
        </filesystem>
        <disk type='file' device='disk'>
          <driver name='qemu' type='qcow2' discard='unmap'/>
          <source file='@DISK@'/>
          <target dev='vda' bus='virtio'/>
          <encryption format='luks'>
            <secret type='passphrase' uuid='@SECRET@'/>
          </encryption>
        </disk>
        <interface type='network'>
          <source network='default'/>
          <model type='virtio'/>
        </interface>
        <vsock model='virtio'>
          <cid auto='no' address='@CID@'/>
        </vsock>
        <memballoon model='virtio' freePageReporting='on'/>
        <serial type='pty'>
          <target port='0'/>
        </serial>
        <console type='pty'/>
        <rng model='virtio'>
          <backend model='random'>/dev/urandom</backend>
        </rng>
      </devices>
    </domain>
  '';
}
