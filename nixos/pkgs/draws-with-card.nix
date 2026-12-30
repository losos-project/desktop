# `losos-draws-with-card ID`: whether the app ID is to draw with the graphics
# card. It is where the PC has one with a 3D engine, until the person switches
# it off for that app (derisk's Settings > Graphics card, `graphics.off` in its
# file). derisk starts most apps itself and sees to it; this is for Android
# and macOS, whose IDs stand for the whole system and which units start.
{
  writeShellApplication,
  coreutils,
  gnused,
  gnugrep,
  dri ? "/dev/dri",
}:

writeShellApplication {
  name = "losos-draws-with-card";
  runtimeInputs = [
    coreutils
    gnugrep
    gnused
  ];
  text = ''
    shopt -s nullglob
    nodes=(${dri}/renderD*)
    [ ''${#nodes[@]} -gt 0 ] || exit 1

    settings=''${XDG_CONFIG_HOME:-$HOME/.config}/derisk/settings.conf
    [ -r "$settings" ] || exit 0
    # `graphics.off = org.derisk.android,steam`
    ! sed -n 's/^[[:space:]]*graphics\.off[[:space:]]*=//p' "$settings" |
      tr -d '[:blank:]' | tr ',' '\n' | grep -Fx -- "$1" > /dev/null
  '';
}
