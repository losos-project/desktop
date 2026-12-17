# The flake's two NixOS modules, with what each takes from
# losos-project/common: the brand, the kernel hardening and (for the OS)
# system administration without root. The installer's
# own evaluation (modules/installer.nix) imports the same list, which it
# reads from the commonModules argument.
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
    ]
    ++ commonModules;
    _module.args = { inherit commonModules; };
  };
  gsi.imports = [
    ./halium
    common.nixosModules.hardening
  ];
}
