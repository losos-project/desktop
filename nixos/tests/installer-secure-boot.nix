# Boot the installer ISO the way virt-manager's default firmware does on
# Fedora and Arch: edk2 with Microsoft's keys enrolled and Secure Boot on.
# The ISO is signed as a release is, with LosOS's key (the test key here), and
# that key is in the MOK list, as MokManager leaves it once a person has
# enrolled it (docs/secure-boot.md). Firmware starts shim, shim starts the
# signed Limine, and Limine chainloads the signed installer UKI.
#
# An ISO that is not signed is refused by this firmware with "Access Denied"
# before any LosOS code runs, so there is nothing a test could check there
# except the firmware's message; docs/installer.md says what to do instead.
#
# The medium is slimmed: the release and the Try disk that make the real ISO
# tens of gigabytes are empty squashfs files, since this test reads nothing of
# them. installer-boot.nix boots the real one without Secure Boot.
{ self }:

{ pkgs, ... }:

let
  key = import ./secure-boot-key.nix { inherit pkgs; };

  empty =
    pkgs.runCommand "empty.squashfs" { nativeBuildInputs = [ pkgs.buildPackages.squashfsTools ]; }
      ''
        mkdir nothing
        mksquashfs nothing $out -noappend -no-progress
      '';

  base = self.nixosConfigurations."losos-desktop-x86_64".config.system.build.installerSystem;

  # The installer's own configuration with a medium small enough to build for
  # a test, signed with the test key, and the backdoor shell the driver talks
  # to (installer-boot.nix says why it is added here).
  installerSystem = base.extendModules {
    specialArgs.losos = base._module.specialArgs.losos // {
      embeddedRelease = empty;
      tryImage = empty;
      secureBoot = {
        privateKey = "${key}/key.pem";
        certificate = "${key}/cert.pem";
      };
    };
    modules = [
      (
        { modulesPath, ... }:
        {
          imports = [ "${modulesPath}/testing/test-instrumentation.nix" ];
        }
      )
    ];
  };

  # Microsoft's KEK and db, Secure Boot on, and the test key in MokList under
  # shim's GUID. The SATA disk entry the template carries is a disk this VM
  # does not have.
  variables =
    pkgs.runCommand "OVMF_VARS.ms.losos.fd"
      { nativeBuildInputs = [ pkgs.python3Packages.virt-firmware ]; }
      ''
        virt-fw-vars --input ${pkgs.OVMFFull.fd}/FV/OVMF_VARS.ms.fd --output $out \
          --delete Boot0002 \
          --add-mok 605dab50-e046-4300-abb6-3dd810dd8b23 ${key}/cert.pem
      '';
in
{
  name = "losos-desktop-installer-secure-boot";

  nodes.machine =
    { ... }:
    {
      virtualisation = {
        directBoot.enable = false;
        mountHostNixStore = false;
        useEFIBoot = true;
        efi = {
          firmware = "${pkgs.OVMFFull.fd}/FV/OVMF_CODE.ms.fd";
          inherit variables;
        };
        qemu.options = [
          "-cdrom ${installerSystem.config.system.build.isoImage}"
          "-boot order=d"
        ];
        memorySize = 3072;
      };
    };

  testScript = ''
    machine.wait_for_unit("derisk-installer.service")

    with subtest("the firmware enforced Secure Boot"):
        machine.succeed(
            "test \"$(od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c | tr -d ' ')\" = 1"
        )
        machine.succeed("journalctl -k -b | grep -q 'Secure boot enabled'")

    with subtest("Limine started the installer's UKI from the medium"):
        loader = machine.succeed(
            "tail -c +5 /sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f | tr -d '\\0'"
        )
        assert loader.startswith("Limine"), loader
        machine.succeed("findmnt --kernel /iso")
        machine.succeed("findmnt --kernel /nix/store")
  '';
}
