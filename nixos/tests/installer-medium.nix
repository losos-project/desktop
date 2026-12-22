# The installer's live system for its VM tests: the one that ships, with
# `losos` over what installer.nix passes it, and the backdoor shell the test
# driver talks to.
#
# That shell is nixpkgs' test-instrumentation.nix, on hvc0. A test node gets the
# module for free, but the ISO is a system of its own, evaluated in
# installer.nix, so without it every machine.succeed waits for a shell that
# never answers until the driver's global timeout kills the run. It is added
# here, not to the medium that ships.
{ self, losos }:

let
  base = self.nixosConfigurations."losos-desktop-x86_64".config.system.build.installerSystem;
in
base.extendModules {
  specialArgs.losos = base._module.specialArgs.losos // losos;
  modules = [
    (
      { modulesPath, ... }:
      {
        imports = [ "${modulesPath}/testing/test-instrumentation.nix" ];
      }
    )
  ];
}
