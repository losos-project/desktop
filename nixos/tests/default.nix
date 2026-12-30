# Everything `nix flake check` builds, for flake.nix's checks. A new test goes
# in the file of its subject.
{
  self,
  pkgs,
  common,
}:

import ./program-tests.nix { inherit self pkgs common; }
# The image itself, started under QEMU. This and every VM test below
# needs KVM, which the test driver asks for, so a builder without it
# refuses rather than running for hours.
// import ./boot-tests.nix { inherit self pkgs; }
// import ./hypervisor-tests.nix { inherit pkgs common; }
// import ./system-tests.nix { inherit pkgs common; }
// import ./admin-tests.nix { inherit pkgs common; }
// import ./machine-tests.nix {
  inherit pkgs common;
  templates = self.nixosConfigurations.losos-desktop-x86_64.config.system.build.machineTemplates;
}
// import ./box-tests.nix { inherit pkgs; }
// import ./app-support-tests.nix { inherit pkgs common; }
# The installer ISO under UEFI, legacy BIOS and Secure Boot.
// import ./installer-tests.nix { inherit self pkgs; }
