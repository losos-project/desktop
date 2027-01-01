# Files cut from each UKI, which sysupdate installs beside it in
# $BOOT/EFI/Linux (docs/boot-loaders.md), for the boots where Limine does
# not simply chainload the UKI:
#
#   .cmdline its command line, on every PC, and a second line for schizo mode
#   .linux   its kernel
#   .initrd  its initrd
#
# A BIOS cannot run a UKI, which is an EFI program, so there Limine
# starts the kernel and initrd with that command line (bios.nix,
# limine-menu.sh). On UEFI, Limine chainloads the UKI and systemd-stub
# starts the kernel with the command line built into it.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  inherit (cfg) arch version;
  id = config.system.image.id;
  inherit (config.system.boot.loader) ukiFile;

  suffixes = [
    "cmdline"
    "linux"
    "initrd"
  ];

  # The root partition on the disk whose ESP Limine started the kernel
  # from, which the initrd's udev rule below links here.
  loaderRoot = "/dev/disk/by-loader/root";

  partx = "${pkgs.util-linux}/bin/partx";

  # Succeeds when the disk $1 has a partition whose UUID is $2: the udev
  # rule's test that a root partition sits on the same disk as the ESP
  # Limine named. It reads the disk's partition table itself rather than asking
  # udev, which may not have seen the ESP yet.
  onLoaderDisk = pkgs.writeScript "losos-on-loader-disk" ''
    #!/bin/sh
    tr=${pkgs.coreutils}/bin/tr
    want=$(printf '%s' "$2" | $tr A-F a-f)
    for uuid in $(${partx} --show --noheadings --output UUID "$1" | $tr A-F a-f); do
      [ "$uuid" = "$want" ] && exit 0
    done
    exit 1
  '';

  # Two lines, because udev sorts a line's keys by kind before it runs them:
  # an ENV match and PROGRAM come before IMPORT{cmdline}, so on one line they
  # saw losos.esp still unset, the link was never made, and every BIOS boot
  # since the rule waited out root and stopped in emergency mode. $parent is
  # the disk's name without /dev/, which partx cannot open from udev's /.
  loaderRootRule = ''
    SUBSYSTEM=="block", ENV{DEVTYPE}=="partition", ENV{ID_PART_ENTRY_NAME}=="${arch.root}", IMPORT{cmdline}="losos.esp"
    SUBSYSTEM=="block", ENV{DEVTYPE}=="partition", ENV{ID_PART_ENTRY_NAME}=="${arch.root}", ENV{losos.esp}=="?*", PROGRAM="${onLoaderDisk} /dev/$parent $env{losos.esp}", SYMLINK+="${lib.removePrefix "/dev/" loaderRoot}"
  '';

  # Every install of one version has the same partition UUIDs for its /usr,
  # because usrhash= names it by them, so with two in a PC by-partuuid is
  # either disk's. repart then lays out, and a factory reset empties, the
  # disk /usr came from, and sysupdate writes there. The initrd leaves those
  # links to the disk that started it: under UEFI the one udev found the
  # loader's ESP on, under BIOS the one with losos.esp='s. Two disks the disk
  # image was written to share the ESP's UUID as well: nothing tells them
  # apart. The installer gives every disk one of its own.
  loaderUsrRule = ''
    ACTION=="remove", GOTO="losos_usr_end"
    SUBSYSTEM!="block", GOTO="losos_usr_end"
    ENV{ID_PART_ENTRY_NAME}!="${id}_*", GOTO="losos_usr_end"
    TEST=="/sys/firmware/efi/efivars/LoaderDevicePartUUID-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f", ENV{ID_PART_GPT_AUTO_ROOT_DISK}!="1", SYMLINK-="disk/by-partuuid/$env{ID_PART_ENTRY_UUID}"
    IMPORT{cmdline}="losos.esp"
    ENV{losos.esp}=="?*", PROGRAM!="${onLoaderDisk} /dev/$parent $env{losos.esp}", SYMLINK-="disk/by-partuuid/$env{ID_PART_ENTRY_UUID}"
    LABEL="losos_usr_end"
  '';

  # Cut from the finished UKI rather than taken from the configuration,
  # because only the finished UKI's command line carries the usrhash= of the
  # /usr it belongs to.
  #
  # root=gpt-auto is replaced: systemd finds the root partition by type on
  # the disk the boot loader names in LoaderDevicePartUUID, an EFI variable,
  # and a BIOS has none to set. In its place the command line names root by
  # the link the initrd's rule below makes, and losos-limine-menu appends
  # losos.esp= for the ESP Limine started the kernel from. The rule finds
  # root on that ESP's disk, so another LosOS disk in the same machine is
  # never mounted in its place.
  files =
    pkgs.runCommand "${id}_${version}-uki-files"
      {
        nativeBuildInputs = with pkgs.buildPackages; [
          jq
          systemdUkify
        ];
      }
      ''
        cmdline=$(ukify --json=short inspect ${config.system.build.uki}/${ukiFile} \
          | jq -er '.".cmdline".text' | tr -d '\0\n')
        case " $cmdline " in
          *" usrhash="*" root=gpt-auto "* | *" root=gpt-auto "*" usrhash="*) ;;
          *) echo "unexpected UKI command line: $cmdline" >&2; exit 1 ;;
        esac
        # tr above made it one line, which is what limine.conf's cmdline: takes.
        cmdline=''${cmdline/root=gpt-auto/root=${loaderRoot}}

        mkdir $out
        # The second line is for schizo mode (schizo-kernel.nix): the number of
        # its command line in the UKI, which Limine starts the UKI with on
        # UEFI, and what a BIOS start adds to the line above. A version
        # without this line has no such start.
        profile=$(ukify --json=short inspect ${config.system.build.uki}/${ukiFile} | jq -er \
          --arg params ${lib.escapeShellArg (toString cfg.schizo.kernelParams)} '._profiles
            | map(.".profile".text | startswith("ID=schizo\n")) as $is | ($is | index(true)) as $n
            | if .[$n].".cmdline".text | rtrimstr("\u0000") | endswith($params) then $n else empty end')

        printf '%s\n' "$cmdline" "@$profile "${lib.escapeShellArg (toString cfg.schizo.kernelParams)} \
          > $out/${id}_${version}.cmdline
        cp ${config.boot.uki.settings.UKI.Linux} $out/${id}_${version}.linux
        cp ${config.boot.uki.settings.UKI.Initrd} $out/${id}_${version}.initrd
      '';

  # The release's name for each of them.
  releaseName = suffix: "${id}_@v.${suffix}";

  releaseFiles = pkgs.runCommand "${id}_${version}-uki-files-release" { } ''
    mkdir $out
    for suffix in ${toString suffixes}; do
      name=${lib.escapeShellArg (releaseName "@suffix@")}
      name=''${name//@v/${version}}
      cp ${files}/${id}_${version}.$suffix "$out/''${name//@suffix@/$suffix}"
    done
  '';

  # Each of them as a sysupdate transfer, installed beside the UKI in
  # $BOOT/EFI/Linux, beside the UKI. losos-limine-menu finds them by the
  # UKI's name.
  # They belong to the same version set as the UKI and the /usr slot
  # (update.nix), so a version is installed with all of them or not at all.
  transfer = suffix: {
    Transfer.ProtectVersion = "%A";
    Source = {
      Type = "url-file";
      Path = cfg.update.baseUrl;
      MatchPattern = releaseName suffix;
    };
    Target = {
      Type = "regular-file";
      Path = "/EFI/Linux";
      PathRelativeTo = "boot";
      MatchPattern = "${id}_@v.${suffix}";
      Mode = "0444";
      InstancesMax = 2;
    };
  };
in
{
  system.build = {
    ukiFiles = files;
    ukiReleaseFiles = releaseFiles;
  };

  systemd.sysupdate.transfers = {
    "42-uki-cmdline" = transfer "cmdline";
    "40-uki-linux" = transfer "linux";
    "41-uki-initrd" = transfer "initrd";
  };

  # What LoaderDevicePartUUID gives gpt-auto under a UKI Limine chainloads
  # with nothing added: root on the disk the boot came from, so another
  # LosOS disk in the same machine is never mounted in its place. losos.esp=
  # is on the command line only when Limine put the .cmdline file's line
  # there, which a BIOS boot does. The rule is in the running system too,
  # so the link the command line names is still there after the switch to it.
  boot.initrd.services.udev.rules = loaderRootRule + loaderUsrRule;
  services.udev.extraRules = loaderRootRule;
  boot.initrd.systemd = {
    # The script, and the store paths it names: coreutils is in every
    # initrd, partx is not.
    storePaths = [ onLoaderDisk ];
    extraBin.partx = partx;
  };
}
