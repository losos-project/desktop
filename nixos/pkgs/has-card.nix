# `losos-has-card`: whether this PC has a graphics card with a 3D engine, for
# what draws with one and starts as a unit or a script.
{
  writeShellApplication,
  dri ? "/dev/dri",
}:

writeShellApplication {
  name = "losos-has-card";
  text = ''
    shopt -s nullglob
    nodes=(${dri}/renderD*)
    [ ''${#nodes[@]} -gt 0 ]
  '';
}
