# Tells the network machine that schizo mode is on (docs/schizo-mode.md): the
# file `schizo` in its share from the host (network-machine.nix). While the
# file is there, losos-netd lets the host reach the Tor gateway, or nothing.
#
# A unit of its own, which needs none of the mode's others: the file is there
# before the network machine starts, and stays when anything else stops,
# starts again or fails, libvirt included. Stopping this unit does not take it
# away either. Only `losos-schizo off` does (schizo-command.nix), after the
# flag. So there is nothing to remain started for, and every `on` writes it
# again.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  config = lib.mkIf config.losos.machines.network.enable {
    systemd.services.losos-schizo-hold = {
      description = "Hold the network machine to schizo mode";
      unitConfig.ConditionPathExists = "/var/lib/losos/schizo";
      wantedBy = [ "losos-schizo.target" ];
      before = [ "losos-service-machine-sys-net.service" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${pkgs.coreutils}/bin/touch /run/losos-net/schizo";
      };
    };
  };
}
