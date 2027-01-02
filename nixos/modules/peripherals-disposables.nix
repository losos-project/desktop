# The units of the disposable machines, one template for each kind of device
# (peripherals.nix), whose instance is the machine's vsock address: the
# BusyBox one, and the NixOS ones for sound cards, printers and cameras. The
# router starts losos-disposable-<kind>@<address> for a device and stops it
# when the device goes. A machine has no disk to keep anything on, and its user
# is one systemd makes for as long as it runs.
{
  config,
  lib,
  pkgs,
  utils,
  modulesPath,
  ...
}:

let
  inherit
    (import ./service-machine-boot.nix {
      inherit
        config
        lib
        pkgs
        modulesPath
        ;
    })
    nixos
    ;

  unit =
    {
      title,
      memory,
      boot,
    }:
    import ./service-machine-unit.nix
      {
        inherit
          config
          lib
          pkgs
          utils
          ;
      }
      {
        inherit title memory boot;
        # Any UUID will do, as long as no two machines share one.
        name = "disposable-@CID@";
        uuid = "10505d15-0000-4000-8000-00000000@CID@";
        cid = "@CID@";
        user = null;
        cpus = 1;
        whenStopped = "stop";
        # Its device is gone, and it holds nothing.
        asksToStop = false;
        interfaces = [ ];
        disk = null;
        takesFolders = false;
        passthrough = false;
        # For a device on the host's own ports.
        xhci = true;
        folders.nix-store = {
          path = "/nix/store";
          writable = false;
        };
      };
in
{
  systemd.services = lib.mapAttrs' (kind: m: lib.nameValuePair "losos-disposable-${kind}@" (unit m)) {
    device = {
      title = "A device's disposable machine";
      memory = 256;
      boot = config.losos.busyboxGuests.disposable.build;
    };
    sound = {
      title = "A sound card's disposable machine";
      # systemd, PipeWire and WirePlumber, on a root in memory.
      memory = 512;
      boot = nixos "sound" ../guest/sound.nix;
    };
    printer = {
      title = "A printer's disposable machine";
      # systemd and CUPS, and Ghostscript at work on a page.
      memory = 768;
      boot = nixos "printer" ../guest/printer.nix;
    };
    camera = {
      title = "A camera's disposable machine";
      # systemd, and ffmpeg decoding and scaling 720p.
      memory = 512;
      boot = nixos "camera" ../guest/camera.nix;
    };
  };
}
