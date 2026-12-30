# What a service machine boots (service-machines.nix): a NixOS system's kernel,
# initrd and command line, or a BusyBox machine's.
{
  config,
  lib,
  pkgs,
  modulesPath,
}:

rec {
  # A NixOS system for a machine, on the image's own package set and kernel, so
  # host and machines share one of each in /usr.
  system =
    name: module:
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

  # What to boot of one.
  nixos =
    name: module:
    let
      guest = system name module;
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

  # The same for a machine as losos.serviceMachines declares one.
  boot =
    name: machine:
    if machine.busybox != null then
      config.losos.busyboxGuests.${machine.busybox}.build
    else
      nixos name machine.module;
}
