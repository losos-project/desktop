# Downloads and unpacks the Epic Games Launcher, which nobody may pass on
# and so no image carries (losos-epic-fetch.sh, docs/games-machine.md). The
# games machine's `losos-epic` starts from it.
{
  writeShellApplication,
  curl,
  squashfsTools,
  gawk,
  coreutils,
}:

writeShellApplication {
  name = "losos-epic-fetch";
  runtimeInputs = [
    curl
    squashfsTools
    gawk
    coreutils
  ];
  text = builtins.readFile ./losos-epic-fetch.sh;
}
