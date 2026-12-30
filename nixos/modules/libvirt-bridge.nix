# libvirt's definition of a network that is a bridge LosOS keeps itself, so a
# machine's card can be put on it by network name.
{ pkgs }:
name: bridge:
pkgs.writeText "${name}.xml" ''
  <network>
    <name>${name}</name>
    <forward mode='bridge'/>
    <bridge name='${bridge}'/>
  </network>
''
