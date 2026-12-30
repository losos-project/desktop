# The flake's NixOS module, with what it takes from losos-project/common:
# the brand, the kernel hardening, mDNS and system administration without
# root. The installer's own evaluation (modules/installer.nix) imports the
# same list, which it reads from the commonModules argument.
{ common }:
let
  commonModules = [
    common.nixosModules.branding
    common.nixosModules.hardening
  ];
in
{
  default = {
    imports = [
      ./modules
      common.nixosModules.system-control
      # LosOS's disk layout (storage.nix), its boot (grub.nix) and its updates
      # (rebuild.nix).
      common.nixosModules.disko
      common.nixosModules.impermanence
      common.nixosModules.boot-assessment
      common.nixosModules.updates
      # mDNS and LLMNR (network.nix).
      common.nixosModules.mdns
    ]
    ++ commonModules;
    _module.args = { inherit commonModules; };
  };
}
