# The flake's two NixOS modules, with what each takes from
# losos-project/common: the brand and the kernel hardening. The installer's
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
    imports = [ ./modules ] ++ commonModules;
    _module.args = { inherit commonModules; };
  };
  gsi.imports = [
    ./halium
    common.nixosModules.hardening
  ];
}
