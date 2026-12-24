# Boot the installer from its actual ISO under UEFI, or with `bios` under a
# legacy BIOS through Limine's El Torito image (iso.nix), including the initrd
# mounts and the service that owns tty1.
{
  self,
  bios ? false,
}:

let
  desktop = self.nixosConfigurations."losos-desktop-x86_64";
  inherit (desktop.pkgs) lib;
  releaseDisk = import ./release-disk.nix {
    inherit (desktop) pkgs;
    inherit (desktop.config.system.build) updateImages;
  };
  # It trusts the keys the release disk is signed with, in place of LosOS's.
  installerSystem = import ./installer-medium.nix {
    inherit self;
    losos = { inherit (releaseDisk) pubring releaseSigned; };
  };
  installerIso = installerSystem.config.system.build.isoImage;

  # The installer's own command line, `losos-installer-session serve ...`,
  # shell-quoted by escapeShellArgs, with the backend in the session's place
  # so it runs without derisk and takes one request on stdin.
  backend = installerSystem.config.losos.installer.livepatch.backend;
  # Onto three disks under BIOS and one under UEFI, so both are covered.
  several = import ./installer-several-disks.nix;
  request = builtins.toJSON (
    {
      method = "install";
      disk = "/dev/vdb";
    }
    // lib.optionalAttrs bios { inherit (several) more; }
  );
  install = ''
    printf '%s\n' '${request}' \
      | (set -- ${installerSystem.config.systemd.services.derisk-installer.serviceConfig.ExecStart}; shift; ${backend} "$@") \
      > /tmp/install.log 2>&1
  '';

  # The install's last step on its own, `losos-installer encrypt`, with the
  # root definitions and losos-swap the backend was given and the PIN on
  # stdin: the install above asks for no PIN, so it never gets that far. The
  # recovery key is what it prints.
  encrypt = disk: pin: ''
    set -- ${installerSystem.config.systemd.services.derisk-installer.serviceConfig.ExecStart}
    while [ $# -gt 0 ]; do
      case $1 in
        --root-definitions) definitions=$2 ;;
        --swap) swap=$2 ;;
      esac
      shift
    done
    printf '%s\n' '${pin}' \
      | ${backend} encrypt --root-definitions "$definitions" --swap "$swap" --work /run/losos-encrypt ${disk} \
      2> /tmp/encrypt.log
  '';
in
{
  name = "losos-desktop-installer-boot${if bios then "-bios" else ""}";

  nodes.machine =
    { ... }:
    {
      virtualisation = {
        directBoot.enable = false;
        mountHostNixStore = false;
        useEFIBoot = !bios;
        qemu.options = [
          "-cdrom ${installerIso}"
          "-drive file=${releaseDisk},media=cdrom,format=raw,readonly=on"
          "-boot order=d"
        ];
        memorySize = 3072;
        # A disk to install onto, as large as repart's layout needs with
        # root, /home and swap: both 16G /usr slots, 8G of root, 4G of
        # /home and swap as large as RAM, about 48G plus RAM in all.
        emptyDiskImages = [ 65536 ] ++ lib.optionals bios several.sizes;
        # A TPM 2.0, which encrypting root with a PIN needs; legacy BIOS
        # PCs are not offered it.
        tpm.enable = !bios;
      };
    };

  testScript = ''
    machine.${if bios then "fail" else "succeed"}("test -d /sys/firmware/efi")
    machine.succeed("findmnt --kernel /iso")
    machine.succeed("findmnt --kernel /nix/store")
    # The medium carries no release, so what is installed comes from the
    # release disk, which udev mounts when it finds one.
    machine.fail("test -e /iso/release.squashfs")
    machine.wait_until_succeeds("test -f /run/losos/release/SHA256SUMS")
    # An ACPI power button (virsh shutdown, virt-manager's Shut Down, or the
    # physical button) must not cut an install short. The installer finishes
    # with an explicit request of its own after flashing is done.
    machine.succeed(
        "grep -qx 'HandlePowerKey=ignore' /etc/systemd/logind.conf "
        "&& grep -qx 'HandleRebootKey=ignore' /etc/systemd/logind.conf"
    )
    machine.wait_for_unit("derisk-installer.service")
    machine.succeed(
        "systemctl show derisk-installer.service --property=TTYPath --value "
        "| grep -qx /dev/tty1"
    )

    # A disk that already has a partition table, as any used disk does and
    # as a failed install leaves one. repart's ESP format used to fail here
    # with "Failed to create new partition '/dev/vdb2': Device or resource
    # busy", since the kernel still had the old partition 2. The install is
    # run for real, from the release disk, and read back below.
    machine.succeed("printf 'label: gpt\\n,1M\\n,512M\\n,128M\\n' | sfdisk /dev/vdb")
    machine.succeed("test -b /dev/vdb2")
    machine.execute(${builtins.toJSON install}, timeout=900)
    print(machine.succeed("cat /tmp/install.log"))
    machine.succeed("grep -q '\"label\":\"Downloading and writing the system\"' /tmp/install.log")
    machine.fail("grep -q 'resource busy' /tmp/install.log")

    # The release disk needs no network, so the install above runs to the end
    # and what it wrote can be read back. An install that "finished" with a
    # menu naming no UKI, which Limine refuses to show ("config file contains
    # no valid entries"), is the failure this guards: the installer and
    # losos-limine-menu are only checked apart from each other otherwise.
    with subtest("the install finishes and writes a disk a firmware can start"):
        machine.succeed("grep -q '\"event\":\"installed\"' /tmp/install.log")
        machine.succeed("udevadm settle")
        esp = machine.succeed(
            "lsblk -nrpo PATH,PARTTYPE /dev/vdb"
            " | awk '$2 == \"c12a7328-f81f-11d2-ba4b-00a0c93ec93b\" { print $1 }'"
        ).strip()
        assert esp, "the install wrote no ESP"
        # losos-limine-menu wrote through the whole disk, behind the
        # partition's own cache, so drop that before reading it back.
        machine.succeed(f"blockdev --flushbufs {esp}")
        machine.succeed(f"mkdir -p /mnt/esp && mount -o ro {esp} /mnt/esp")
        # The UKIs sysupdate wrote, and a menu for each firmware that names
        # only files that are there.
        machine.succeed("ls /mnt/esp/EFI/Linux/*.efi")
        machine.succeed("test -f /mnt/esp/EFI/BOOT/BOOTX64.EFI")
        for conf in ["/mnt/esp/limine.conf", "/mnt/esp/EFI/BOOT/limine.conf"]:
            machine.succeed(f"grep -q '^    protocol: ' {conf}")
        machine.succeed("grep -q '^    protocol: efi' /mnt/esp/EFI/BOOT/limine.conf")
        machine.succeed(
            "grep '^    path: boot():' /mnt/esp/EFI/BOOT/limine.conf"
            " | sed 's/^    path: boot()://'"
            " | while read -r path; do test -f \"/mnt/esp$path\" || exit 1; done"
        )
        # A legacy BIOS PC starts the same disk: Limine's boot code in the
        # MBR and limine-bios.sys on the ESP, with a menu entry that starts
        # the kernel and initrd beside the UKI.
        machine.succeed("test -f /mnt/esp/limine-bios.sys")
        machine.succeed("test \"$(head -c 440 /dev/vdb | tr -d '\\0' | wc -c)\" -gt 0")
        machine.succeed("grep -q '^    protocol: linux' /mnt/esp/limine.conf")
        machine.succeed(
            "grep '^    path: boot():.*[.]linux$' /mnt/esp/limine.conf"
            " | sed 's/^    path: boot()://'"
            " | while read -r path; do test -f \"/mnt/esp$path\" || exit 1; done"
        )
        machine.succeed("umount /mnt/esp")
  ''
  + (
    if bios then
      several.testScript
    else
      ''
        import re

        with subtest("a PC with a TPM is offered a PIN at startup"):
            machine.succeed("test -e /dev/tpmrm0")
            machine.succeed("grep -q '\"encryption\":true' /tmp/install.log")

        with subtest("root, /home and swap are made, root encrypted with the PIN"):
            key = machine.succeed(${builtins.toJSON (encrypt "/dev/vdb" "246813")}).strip()
            print(machine.succeed("cat /tmp/encrypt.log"))
            assert re.fullmatch(r"([cbdefghijklnrtuv]{8}-){7}[cbdefghijklnrtuv]{8}", key), key
            # Neither the PIN nor the key in what the installer logs.
            machine.fail(f"grep -q -e 246813 -e {key} /tmp/encrypt.log")
            root = machine.succeed("blkid -t TYPE=crypto_LUKS -o device /dev/vdb*").strip()
            machine.succeed("blkid -t TYPE=swap -o device /dev/vdb* | grep -q .")
            machine.succeed("lsblk -no PARTTYPENAME /dev/vdb | grep -qi 'linux home'")
            dump = machine.succeed(f"cryptsetup luksDump {root}")
            print(dump)
            assert dump.count("systemd-tpm2") == 1, "repart's slot without a PIN is still there"
            assert re.search(r"tpm2-pin:\s+true", dump), dump
            assert "systemd-recovery" in dump, dump

        cryptsetup = "/run/current-system/systemd/lib/systemd/systemd-cryptsetup"

        with subtest("the TPM unlocks root with the PIN and not without it"):
            machine.fail(f"PIN=000000 {cryptsetup} attach probe {root} - tpm2-device=auto,headless=true")
            machine.fail(f"{cryptsetup} attach probe {root} - tpm2-device=auto,headless=true")
            machine.succeed(f"PIN=246813 {cryptsetup} attach probe {root} - tpm2-device=auto,headless=true")
            machine.succeed("blkid -o value -s TYPE /dev/mapper/probe | grep -qx ext4")
            machine.succeed(f"{cryptsetup} detach probe")

        with subtest("the recovery key opens root too"):
            machine.succeed(f"printf %s {key} | cryptsetup open --test-passphrase {root} --key-file=-")
      ''
  );
}
