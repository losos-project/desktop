# The unit that turns schizo mode (schizo.nix) on and off, whoever asks for it:
# the losos-schizo command (schizo-command.nix) or Settings.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (import ./schizo-host.nix { inherit config; }) flag standalone;

  # Limine's menu starts the kernel as the mode asks (schizo-kernel.nix). The
  # tests that take schizo.nix alone have no Limine.
  limine = config.system.build.limine or null;
in
{
  config = {
    # What `losos-schizo on|off` and Settings have losos-system start. Each
    # link goes down and up again, for the MAC address the mode gives it.
    systemd.services."losos-schizo@" = {
      description = "Turn schizo mode %i";
      path = [
        pkgs.coreutils
        pkgs.systemd
        config.networking.networkmanager.package
      ]
      ++ lib.optional (limine != null) limine.limineMenu;
      serviceConfig.Type = "oneshot";
      scriptArgs = "%i";
      script = ''
        case $1 in
          on)
            mkdir -p "$(dirname ${flag})"
            touch ${flag}
            systemctl start losos-schizo.target
            ;;
          off)
            # And the network machine's file, which nothing else takes away
            # (schizo-hold.nix).
            rm -f ${flag} /run/losos-net/schizo
            # Stopping the target does not wait for its parts, and
            # NetworkManager must not read the random addresses again below.
            systemctl stop losos-schizo.target losos-schizo-identity.service
            ;;
          *)
            echo "losos-schizo: '$1' is neither on nor off" >&2
            exit 2
            ;;
        esac
        nmcli general reload conf
      ''
      + (
        if standalone then
          ''
            nmcli networking off
            nmcli networking on
          ''
        else
          # Only the cards the host had to keep: the network machine is on the
          # host's bridges, which would be made again without it.
          ''
            nmcli -t -f DEVICE,TYPE,STATE device | while IFS=: read -r card type state; do
              case $type:$state in
                ethernet:connected | wifi:connected)
                  nmcli device disconnect "$card" || true
                  nmcli --wait 0 device connect "$card" || true
                  ;;
              esac
            done
          ''
      )
      # The mode is on or off by now, whatever becomes of the menu.
      + lib.optionalString (limine != null) ''
        losos-limine-menu --esp "$(bootctl --print-esp-path)" \
          || echo "The boot menu could not be written: the next start keeps the kernel settings it had." >&2
      '';
    };
  };
}
