# losos-limine-update does for Limine what systemd-boot-update.service does
# for systemd-boot: the Limine on the ESP is the one the image or the
# installer put there, and /usr carries the one its version was built with,
# so after an update this copies the new one over the old. It runs only once
# losos-limine-bless has run, so a version's Limine reaches the ESP only
# after that version has started cleanly, and never goes backwards: a
# rollback to an older version leaves the newer Limine, which reads the same
# names, in place.
#
# It replaces only files that are already LosOS's: Limine, recognised by
# its base-revision string; the GRUB an older install still starts,
# recognised by the variable its early config set; or the systemd-boot
# older installs started with. EFI/BOOT/BOOT<ARCH>.EFI on a disk the
# Windows installer set up is Windows', and stays so. On a disk
# with a BIOS boot partition it reinstalls Limine's BIOS stage too.
# EFI/losos/installed records what it installed last, so a boot with
# nothing new writes nothing.
#
# With Secure Boot's certificate, it installs the release's signed Limine
# (limine-release.nix) rather than the one in /usr, and never puts a
# Limine without LosOS's signature over one that has it: shim would refuse
# the next start.
#
# Called by limine.nix; losos-limine-update.service (limine-units.nix) runs it.
{
  config,
  lib,
  pkgs,
  # This version's Limine in /usr, and losos-limine-menu.
  efi,
  limineMenu,
}:

let
  cfg = config.losos;
  inherit (cfg) arch;
  sb = config.system.build.secureBoot;
  releaseName = config.system.build.limineRelease.name;
in
pkgs.writeShellApplication {
  name = "losos-limine-update";
  runtimeInputs = [
    pkgs.coreutils
    pkgs.diffutils
    pkgs.gnugrep
    pkgs.gnused
    pkgs.jq
    pkgs.util-linux
    config.systemd.package
    pkgs.limine
  ]
  ++ lib.optional sb.enable pkgs.sbsigntool;
  text = ''
    version=${lib.escapeShellArg cfg.version}
    loader=${efi}/limine.efi
    ${lib.optionalString sb.enable ''
      signed() { sbverify --cert ${cfg.secureBoot.certificate} "$1" > /dev/null 2>&1; }
      released="$(bootctl --print-boot-path)/EFI/losos/${releaseName}"
      if ! signed "$loader" && signed "$released"; then
        loader=$released
      fi
    ''}
    stamp="version=$version efi=${efi} loader=$loader bios=${lib.getExe limineMenu}${lib.optionalString sb.enable " shim=${sb.shimFile}"}"

    esp=$(bootctl --print-esp-path)
    # /efi can be an automount; looking inside mounts it.
    ls "$esp/EFI" > /dev/null
    dir="$esp/EFI/losos"
    record="$dir/installed"
    if [ -f "$record" ]; then
      [ "$(cat "$record")" = "$stamp" ] && exit 0
      installed=$(sed -n 's/^version=\([^ ]*\).*/\1/p' "$record")
      newest=$(printf '%s\n%s\n' "$installed" "$version" | sort -V | tail -n 1)
      if [ "$newest" != "$version" ]; then
        echo "The ESP has Limine from $installed, newer than $version; leaving it."
        exit 0
      fi
    fi
    mkdir -p "$dir"

    # The Windows installer lists what it added to the ESP, so that
    # --uninstall removes exactly that (src/losos-windows-installer); a
    # file this adds goes on its list too. Installs from before Limine
    # kept the list under loader/.
    created() {
      local list
      for list in "$dir/losos-windows-installer.txt" "$esp/loader/losos-windows-installer.txt"; do
        if [ -f "$list" ] && ! grep -qxF "$1" "$list"; then
          printf '%s\n' "$1" >> "$list"
        fi
      done
    }

    # put SRC DEST: replace DEST with SRC, by a rename, unless it already is.
    put() {
      cmp -s "$1" "$2" && return 0
      [ -e "$2" ] || created "''${2#"$esp"/}"
      install -m 0644 "$1" "$2.new"
      sync --data "$2.new"
      mv -f "$2.new" "$2"
      echo "Wrote ''${2#"$esp"/}."
    }
    put_limine() {
      ${lib.optionalString sb.enable ''
        if signed "$1" && ! signed "$loader"; then
          echo "Kept ''${1#"$esp"/}: it is signed for Secure Boot, and version $version's Limine is not."
          return 0
        fi
      ''}
      put "$loader" "$1"
    }
    # Limine, the GRUB an older install still starts (its early config
    # set losos_disk), or the systemd-boot older installs started with;
    # or shim, with Limine or that GRUB beside it.
    ours() {
      [ -f "$1" ] || return 1
      grep -aq -e 'limine: Base revision' -e losos_disk -e '#### LoaderInfo: systemd-boot' "$1" && return 0
      grep -aq 'github.com/rhboot/shim' "$1" \
        && grep -aq -e 'limine: Base revision' -e losos_disk "$(dirname "$1")/${sb.secondStage}" 2> /dev/null
    }

    # What firmware starts under DIR/NAME: shim, and Limine and MokManager
    # beside it, with Secure Boot's key; Limine itself without.
    start_from() {
      ${
        if sb.enable then
          ''
            put ${sb.shimFile} "$1/$2"
            put_limine "$1/${sb.secondStage}"
            put ${sb.mokManagerFile} "$1/mm${arch.efi}.efi"
          ''
        else
          ''
            put_limine "$1/$2"
          ''
      }
    }

    for file in "BOOT/BOOT${lib.toUpper arch.efi}.EFI" "systemd/systemd-boot${arch.efi}.efi"; do
      if ours "$esp/EFI/$file"; then
        start_from "$(dirname "$esp/EFI/$file")" "$(basename "$file")"
      fi
    done
    put_limine "$dir/${sb.secondStage}"
    ${lib.optionalString sb.enable ''
      put ${sb.shimFile} "$dir/shim${arch.efi}.efi"
      put ${sb.mokManagerFile} "$dir/mm${arch.efi}.efi"
      put ${sb.certificateDer} "$esp${sb.enrolPath}"
    ''}
    # GRUB's boot counter. Limine keeps the count in the UKI's file name.
    if [ -f "$dir/grubenv" ]; then
      rm -f "$dir/grubenv"
      echo "Removed EFI/losos/grubenv."
    fi
    ${lib.getExe limineMenu} --esp "$esp"
    source=$(findmnt --noheadings --raw --output SOURCE --types vfat --mountpoint "$esp")
    disk=/dev/$(lsblk --noheadings --nodeps --output PKNAME "$source")
    idx=$(sfdisk --json "$disk" | jq -r '
      .partitiontable.partitions
      | to_entries[]
      | select(.value.type | ascii_downcase == "21686148-6449-6e6f-744e-656564454649")
      | .key + 1' | head -n 1)
    if [ -n "$idx" ]; then
      put ${pkgs.limine}/share/limine/limine-bios.sys "$esp/limine-bios.sys"
      ${pkgs.limine}/bin/limine bios-install "$disk" "$idx"
      echo "Installed Limine's BIOS boot code on $disk."
    fi

    [ -e "$record" ] || created EFI/losos/installed
    printf '%s\n' "$stamp" > "$record.new"
    sync --data "$record.new" "$disk" # with the boot code it speaks of
    mv -f "$record.new" "$record"
  '';
}
