# How far schizo mode (schizo.nix) is with connecting, asked in one place for
# everyone who shows it: `losos-schizo status` reads the file this writes, and
# so does Settings through it; the top bar follows the unit's own status text.
# It runs for as long as the mode is on.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./schizo-addresses.nix;
  inherit (import ./schizo-host.nix { inherit config; }) name partOf progress;
  machine = "losos-service-machine-${name}.service";
in
{
  config = {
    # What the gateway's Tor says of itself (tor-gateway/status.nix): a
    # percentage and a step, which name no relay. For the host's root alone.
    losos.vmCalls.tor-status = {
      inherit (addresses.gateway) cid;
      port = addresses.ports.status;
    };

    systemd.services.losos-schizo-progress = lib.recursiveUpdate partOf {
      description = "Schizo mode's connection to Tor";
      after = [ "losos-vm-call-relay.service" ];
      path = [
        pkgs.coreutils
        pkgs.losos-vm-call
        pkgs.systemd
      ];
      serviceConfig = {
        Type = "notify";
        NotifyAccess = "all";
        Restart = "always";
        RuntimeDirectory = baseNameOf (dirOf progress);
        CapabilityBoundingSet = "";
        NoNewPrivileges = true;
        PrivateTmp = true;
        PrivateDevices = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        ProtectKernelTunables = true;
        ProtectKernelModules = true;
        ProtectControlGroups = true;
        RestrictAddressFamilies = [ "AF_UNIX" ];
      };
      # The status texts' first words are what the top bar goes by: "Connecting
      # to Tor", "Connected to Tor." and "Not connected: ".
      script = ''
        told=
        before=none
        pause=2
        named=0
        while :; do
          lines=
          percent=0
          problem=
          state=$(systemctl show -P ActiveState ${machine})
          if [ "$state" = active ]; then
            lines=$(timeout 10 losos-vm-call call tor-status 2>/dev/null) || lines=
            while IFS== read -r key value; do
              case $key in
                tor-progress) percent=$value ;;
                tor-problem) problem=$value ;;
              esac
            done <<< "$lines"
          elif [ "$state" != activating ] && [ -z "$(systemctl show -P Job ${machine})" ]; then
            problem=stopped
          fi

          # Tor's DNSPort answers once Tor has built a circuit, so a name it
          # resolves means names go through Tor. Asked again now and then.
          if [ "$percent" != 100 ]; then
            named=0
          elif [ $((SECONDS - named)) -ge 300 ] || [ "$named" = 0 ]; then
            named=0
            timeout 10 resolvectl query --cache=no --legend=no torproject.org >/dev/null 2>&1 &&
              named=$((SECONDS + 1))
          fi
          [ "$named" = 0 ] || lines="$lines"$'\n'"tor=connected"

          case $problem in
            "") status="Connecting to Tor ($percent% complete)." ;;
            stopped) status="Not connected: the Tor gateway is not running." ;;
            NOROUTE) status="Not connected: there is no way to the internet." ;;
            TIMEOUT | CONNECTREFUSED | CONNECTRESET | IOERROR | DONE) status="Not connected: no relay answers." ;;
            CLOCK_SKEW) status="Not connected: this computer's clock is wrong." ;;
            *) status="Not connected: Tor reports $problem." ;;
          esac
          [ "$named" = 0 ] || status="Connected to Tor."

          printf '%s\n' "$lines" > ${progress}.new
          mv ${progress}.new ${progress}
          if [ "$status" != "$told" ]; then
            systemd-notify --ready --status="$status"
            told=$status
          fi

          # Often while it moves, seldom when it stands.
          if [ "$lines" != "$before" ]; then
            pause=2
          elif [ "$pause" -lt 10 ]; then
            pause=$((pause + 1))
          fi
          before=$lines
          sleep "$pause"
        done
      '';
    };
  };
}
