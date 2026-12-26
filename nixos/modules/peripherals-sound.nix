# Sound cards in machines of their own (peripherals.nix), in the PipeWire of
# the person in front: the router makes a socket for each card's machine,
# and here is what plays to it and records from it.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # The host's side of a sound card's machine: for each socket the router
  # has made, a sink tunnelled to the machine's sound server, and a source
  # when the card records, in the PipeWire of whoever is in front, whom
  # alone it answers; for each socket gone, its tunnels unloaded. PipeWire
  # unloads one by itself when the router ends its connection. The card's
  # name comes from the machine, which is the device's, so only plain
  # characters of it show.
  soundTunnels = pkgs.writeShellScript "losos-peripherals-sound" ''
    dir=/run/losos-peripherals/sound
    seen=$(ls -i "$dir")
    pactl=${pkgs.pulseaudio}/bin/pactl
    loaded=$($pactl list modules short)
    for sock in "$dir"/*; do
      [ -S "$sock" ] || continue
      grep -qF "server=unix:$sock " <<<"$loaded" && continue
      name=''${sock##*/}
      # A machine that never answers must not keep the others' cards away.
      remote() { timeout 30 $pactl --server="unix:$sock" "$@"; }
      sinks=$(remote list sinks) || continue
      desc=$(sed -n 's/^\tDescription: //p' <<<"$sinks" | head -n 1 | tr -cd '[:alnum:] ._()-' | cut -c 1-60)
      desc=''${desc:-USB sound card}
      $pactl load-module module-tunnel-sink "server=unix:$sock" "sink_name=losos-$name" \
        "sink_properties=\"device.description='$desc'\""
      if remote list sources short | grep -q alsa_input; then
        $pactl load-module module-tunnel-source "server=unix:$sock" "source_name=losos-$name-in" \
          "source_properties=\"device.description='$desc'\""
      fi
    done
    $pactl list modules short | while read -r id module args; do
      case $module in module-tunnel-sink | module-tunnel-source) ;; *) continue ;; esac
      sock=''${args#server=unix:}
      sock=''${sock%% *}
      case $sock in "$dir"/*) [ -S "$sock" ] || $pactl unload-module "$id" ;; esac
    done
    # The path unit does not watch while this runs.
    [ "$(ls -i "$dir")" = "$seen" ] || exec "$0"
  '';
in
{
  # As the router makes and removes the sockets, in the session of everybody
  # signed in: it makes them again whenever somebody else comes to the front.
  systemd.user.paths.losos-peripherals-sound = lib.mkIf config.services.pipewire.pulse.enable {
    wantedBy = [ "default.target" ];
    pathConfig.PathChanged = "/run/losos-peripherals/sound";
  };
  systemd.user.services.losos-peripherals-sound = lib.mkIf config.services.pipewire.pulse.enable {
    description = "Play to sound cards in machines of their own";
    # Once at sign-in too, for cards plugged in before.
    wantedBy = [ "default.target" ];
    after = [ "pipewire-pulse.service" ];
    wants = [ "pipewire-pulse.service" ];
    serviceConfig = {
      Type = "oneshot";
      ExecStart = soundTunnels;
    };
  };
}
