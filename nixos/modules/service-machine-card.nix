# A network card of a machine of the OS's own (service-machine-unit.nix): the
# host's end is a tap on a bridge, which root makes and only the machine's user
# can open. Named `vnet`, as libvirt's are, for the rules that know a machine's
# port by its name (schizo-kill-switch.nix, network-machine-links.nix).
{ lib, pkgs }:

let
  ip = "${pkgs.iproute2}/bin/ip";
  losos-vm = lib.getExe pkgs.losos-vm;
  portOf = mac: "vnet-${builtins.substring 0 8 (builtins.hashString "sha256" mac)}";

  # Its address starts with fe, so that the bridge never takes it for its own.
  make =
    {
      user,
      bridge,
      mac,
    }:
    ''
      ${ip} link del ${portOf mac} 2>/dev/null || true
      ${ip} tuntap add dev ${portOf mac} mode tap user ${user} vnet_hdr
      ${ip} link set ${portOf mac} address fe${lib.removePrefix "52" mac}
      ${ip} link set ${portOf mac} master ${bridge} up
    '';
  unmake = mac: ''
    ${ip} link del ${portOf mac} 2>/dev/null || true
  '';
in
{
  inherit portOf make unmake;

  # The same for a machine that runs already.
  plug =
    machine: bridge: mac:
    make {
      user = "losos-vm-${machine}";
      inherit bridge mac;
    }
    + ''
      ${losos-vm} plug-card ${machine} ${portOf mac} ${mac}
    '';
  unplug =
    machine: mac:
    ''
      ${losos-vm} unplug-card ${machine} ${portOf mac} || true
    ''
    + unmake mac;
}
