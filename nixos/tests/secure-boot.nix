# Boot the real image with Secure Boot on, as a PC that trusts Microsoft's
# keys does: the firmware starts shim, which starts the signed Limine, which
# chainloads the signed UKI through shim (docs/secure-boot.md). LosOS's key,
# image.nix's test key here, is in the MOK list as MokManager leaves it once
# a person has enrolled it, and Settings' Security page counts Secure Boot
# as passed.
#
# The disk is signed after it is built, by the program CI signs a release with
# (ci.yml, push), so what is unsigned in a release is unsigned here: the
# Limine in /usr, which losos-limine-update must not leave on the ESP.
{ self }:

{ lib, pkgs, ... }:

let
  image = import ./image.nix { inherit self; };
  key = import ./secure-boot-key.nix { inherit pkgs; };
  sign = self.nixosConfigurations."losos-desktop-x86_64".pkgs.losos-desktop-sign;

  # OVMF's variables with Microsoft's KEK and db, Secure Boot on, and the
  # test key in MokList under shim's GUID: what a person's "Enroll key from
  # disk" in MokManager writes. The SATA disk entry the template carries is
  # a disk this VM does not have.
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
  name = "losos-desktop-secure-boot";

  # The module adds its own overlay, which the test framework's shared,
  # read-only package set would refuse.
  node.pkgsReadOnly = false;

  # Merged beside the shared node, as boot-bios.nix is, so this boots
  # boot.nix's disk image: only the firmware differs.
  nodes.machine = lib.mkMerge [
    image.node
    {
      virtualisation.efi = {
        firmware = "${pkgs.OVMFFull.fd}/FV/OVMF_CODE.ms.fd";
        inherit variables;
      };
    }
  ];

  testScript =
    { nodes, ... }:
    let
      disk = nodes.machine.system.build.disk;
      inherit (nodes.machine.system.build) limine limineRelease;
      secondStage = nodes.machine.system.build.secureBoot.secondStage;
    in
    image.disk nodes.machine
    + ''
      import json

      # Sign the start of the disk, up to the end of the ESP, and lay it over
      # the image in this VM's own copy: the rest is /usr, which is large and
      # which CI does not change either.
      with open("${disk}/repart-output.json") as table:
          esp_partition = next(p for p in json.load(table) if p["type"] == "esp")
      end = esp_partition["offset"] + esp_partition["raw_size"]
      with tempfile.NamedTemporaryFile(suffix=".raw") as head:
          subprocess.run(
              ["head", f"--bytes={end}", "${disk}/${nodes.machine.image.filePath}"],
              stdout=head, check=True,
          )
          subprocess.run([
              "${lib.getExe sign}", "sign-image",
              "--key", "${key}/key.pem", "--cert", "${key}/cert.pem", head.name,
          ], check=True)
          subprocess.run([
              "${nodes.machine.virtualisation.qemu.package}/bin/qemu-io", "-f", "qcow2",
              "-c", f"write -s {head.name} 0 {end}", tmp.name,
          ], check=True)

      machine.wait_for_unit("multi-user.target")

      with subtest("the firmware enforced Secure Boot and shim trusted LosOS's key"):
          machine.succeed(
              # Through tail: uutils' od cannot skip in an efivarfs file.
              "test \"$(tail -c +5 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c | od -An -tu1 | tr -d ' ')\" = 1"
          )
          # shim hands the MOK list to the kernel, which loads it into its
          # platform keyring.
          machine.succeed("journalctl -k -b | grep -q \"Loaded X.509 cert 'LosOS Desktop Secure Boot (test)\"")
          machine.succeed("journalctl -k -b | grep -q 'Secure boot enabled'")

      with subtest("Limine started the UKI under Secure Boot"):
          loader = machine.succeed(
              "tail -c +5 /sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f | tr -d '\\0'"
          )
          assert loader.startswith("Limine"), loader
          machine.succeed("grep -q 'usrhash=' /proc/cmdline")
          assert "ACTIVE" in machine.succeed("dmsetup info --target verity usr")

      with subtest("Settings' Security page counts Secure Boot as passed"):
          security = "${lib.head (lib.splitString " " nodes.machine.systemd.services.losos-security.serviceConfig.ExecStart)}"
          report = json.loads(machine.succeed(f"{security} --json"))
          check = next(a for a in report if a["appstream_id"] == "io.losos.SecurityAttr.SecureBoot")
          assert check["success"], check
          # What the page's Secure Boot section reads: nothing left to do.
          status = json.loads(machine.succeed("losos-secure-boot"))
          assert status == {"secure_boot": True, "key": "enrolled", "code": None}, status

      esp = machine.succeed("bootctl --print-esp-path").strip()
      released = f"{esp}/EFI/losos/${limineRelease.name}"
      unsigned = "${limine.efi}/limine.efi"
      started = [f"{esp}/EFI/BOOT/${secondStage}", f"{esp}/EFI/losos/${secondStage}"]

      with subtest("losos-limine-update installs the release's signed Limine, not /usr's"):
          machine.wait_for_unit("losos-limine-update.service")
          machine.succeed(f"test -f {esp}/EFI/losos/installed")
          machine.fail(f"cmp {unsigned} {released}")
          for file in started:
              machine.succeed(f"cmp {released} {file}")

      with subtest("a version whose Limine is not signed leaves the signed one"):
          machine.succeed(f"cp {released} /root/signed.efi")
          machine.succeed(f"cp {unsigned} {released}")
          machine.succeed(f"rm {esp}/EFI/losos/installed")
          machine.succeed("systemctl restart losos-limine-update.service")
          machine.succeed(f"test -f {esp}/EFI/losos/installed")
          for file in started:
              machine.succeed(f"cmp /root/signed.efi {file}")

      with subtest("the next start passes shim too"):
          machine.shutdown()
          machine.start()
          machine.wait_for_unit("multi-user.target")
          machine.succeed("journalctl -k -b | grep -q 'Secure boot enabled'")
    '';
}
