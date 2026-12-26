# The installer's step that puts Flathub's catalogue in the new root
# (docs/installer.md, "The Store's catalogue"). Pieces of installer-boot.nix's
# script: under BIOS the new system's own Flatpak finds no network, and under
# UEFI a stand-in for it fetches one.
{ desktop }:

let
  inherit (desktop.pkgs) lib;
  flatpak = lib.getExe' desktop.config.services.flatpak.package "flatpak";

  # Its interpreter is on the new /usr, where the program it stands in for is.
  standIn = ''
    #!${desktop.pkgs.runtimeShell}
    case $1 in
      --default-arch) echo x86_64 ;;
      update)
        mkdir -p /var/lib/flatpak/appstream/flathub/x86_64/active
        echo apps > /var/lib/flatpak/appstream/flathub/x86_64/active/appstream.xml.gz
        ;;
    esac
  '';
  dropIn = ''
    [Service]
    BindReadOnlyPaths=/run/flatpak:${flatpak}
  '';
  write =
    path: text: "machine.succeed(${builtins.toJSON "printf %s ${lib.escapeShellArg text} > ${path}"})";
in
{
  offline = ''
    with subtest("without a network, the Store's catalogue is left for later"):
        machine.succeed("grep -q \"Fetching the Store's catalogue\" /tmp/install.log")
        # What the new system's own Flatpak says then.
        machine.succeed("grep -q \"No such ref 'appstream2/x86_64' in remote flathub\" /tmp/install.log")
        machine.succeed("grep -q 'The new system fetches Flathub.s catalogue itself' /tmp/install.log")
        machine.fail("findmnt /run/losos-installer/flathub")
  '';

  prepare = ''
    machine.succeed("mkdir -p /run/systemd/system/losos-flathub-seed.service.d")
    ${write "/run/flatpak" standIn}
    ${write "/run/systemd/system/losos-flathub-seed.service.d/stand-in.conf" dropIn}
    machine.succeed("chmod 755 /run/flatpak && systemctl daemon-reload")
  '';

  fetched = ''
    with subtest("the installer makes root, with Flathub's catalogue in it"):
        machine.succeed("udevadm settle")
        parts = machine.succeed("lsblk --raw --noheadings --output PARTN,PARTLABEL,FSTYPE /dev/vdb")
        print(parts)
        made = {fields[1]: fields for fields in map(str.split, parts.splitlines()) if len(fields) == 3}
        assert made["root-x86-64"][2] == "ext4" and made["losos-swap"][2] == "swap", parts
        machine.succeed(f"mkdir -p /mnt/root && mount -o ro /dev/vdb{made['root-x86-64'][0]} /mnt/root")
        machine.succeed("grep -qx apps /mnt/root/var/lib/flatpak/appstream/flathub/x86_64/active/appstream.xml.gz")
        machine.succeed("umount /mnt/root")
        machine.fail("findmnt /run/losos-installer/flathub")
        # For the PIN's part, which makes the three once more.
        numbers = " ".join(made[name][0] for name in ["losos-swap", "root-x86-64", "home"])
        machine.succeed(f"sfdisk --delete /dev/vdb {numbers} && udevadm settle")
  '';
}
