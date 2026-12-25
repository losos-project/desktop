# The units that keep Limine's menu, its programs on the ESP and its place
# in the firmware's boot order current (limine.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (config.system.build.limine) bootOrder limineMenu update;

  # The menu service runs this rather than naming a mount point. systemd's
  # gpt-auto-generator mounts the ESP at /boot, or /efi where bios.nix did,
  # and bootctl reports whichever it is.
  menuAtEsp = pkgs.writeShellApplication {
    name = "losos-limine-menu-esp";
    runtimeInputs = [
      config.systemd.package
      limineMenu
    ];
    text = ''
      losos-limine-menu --esp "$(bootctl --print-esp-path)"
    '';
  };
in
{
  systemd.services.losos-limine-menu = {
    description = "Rewrite Limine's menu from the UKIs on the ESP";
    wantedBy = [ "multi-user.target" ];
    after = [
      "local-fs.target"
      "losos-limine-bless.service"
    ];
    before = [ "shutdown.target" ];
    conflicts = [ "shutdown.target" ];
    unitConfig.DefaultDependencies = false;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe menuAtEsp;
      ExecStop = lib.getExe menuAtEsp;
    };
  };

  systemd.services.losos-limine-update = {
    description = "Install the Limine this version carries";
    wantedBy = [ "basic.target" ];
    requires = [ "boot-complete.target" ];
    after = [
      "local-fs.target"
      "boot-complete.target"
      "losos-limine-bless.service"
    ];
    conflicts = [ "shutdown.target" ];
    before = [ "shutdown.target" ];
    unitConfig.DefaultDependencies = false;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe update;
    };
  };

  systemd.services.losos-boot-order = {
    description = "Put LosOS first in the firmware's boot order";
    wantedBy = [ "basic.target" ];
    requires = [ "boot-complete.target" ];
    after = [ "boot-complete.target" ];
    conflicts = [ "shutdown.target" ];
    before = [ "shutdown.target" ];
    unitConfig = {
      DefaultDependencies = false;
      ConditionPathExists = "/sys/firmware/efi";
    };
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe bootOrder;
    };
  };
}
