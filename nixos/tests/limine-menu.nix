# A cheap sandbox check that losos-limine-menu never writes a limine.conf
# with zero boot entries onto an installed disk, which Limine would refuse
# with "config file contains no valid entries"; it runs the real script
# against synthetic 64M GPT disks built with sfdisk, mkfs.vfat and mtools.
{ pkgs }:

pkgs.runCommand "limine-menu-check"
  {
    nativeBuildInputs = with pkgs; [
      bash
      coreutils
      diffutils
      dosfstools
      gawk
      gnugrep
      gnused
      jq
      mtools
      util-linux
    ];
  }
  ''
    set -eu

    # Stand in for the environment limine.nix's writeShellApplication
    # wrapper would export, pointing Limine and the wallpaper at a
    # placeholder that is never read.
    export LOSOS_ID=losos-desktop
    export LOSOS_NAME="LosOS Desktop"
    export LOSOS_BIOS=0
    export LOSOS_LIMINE=/nonexistent
    export LOSOS_WALLPAPER=$PWD/salmon.png
    export LOSOS_LOADER=grubx64.efi
    export MTOOLS_SKIP_CHECK=1

    # The script's three parts in one, as limine-menu.nix joins them.
    menu=$PWD/limine-menu.sh
    cat ${../modules/limine-menu.sh} ${../modules/limine-menu-entries.sh} ${../modules/limine-menu-write.sh} > "$menu"
    scratch=$(mktemp -d)

    # A small dummy file for LOSOS_WALLPAPER; its contents do not matter.
    printf 'dummy salmon\n' > salmon.png

    # make_disk NAME UKI truncates NAME to 64M, makes a GPT with one 48MiB
    # ESP, fills a scratch ESP image with a stub limine.conf holding no
    # entries, adds a dummy UKI named UKI when UKI is non-empty, dd's the
    # ESP image into NAME at its byte offset, and prints that offset.
    make_disk() {
      local name=$1 uki=$2
      local tmp offset
      tmp=$(mktemp -d)
      truncate -s 64M "$name"
      printf '%s\n' \
        'label: gpt' \
        'size=48MiB, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="esp"' \
        | sfdisk "$name" > /dev/null
      offset=$(sfdisk --json "$name" | jq -r '.partitiontable.partitions[0].start * .partitiontable.sectorsize')
      truncate -s 48M "$tmp/esp.img"
      mkfs.vfat "$tmp/esp.img" > /dev/null
      mmd -i "$tmp/esp.img" ::/EFI ::/EFI/BOOT ::/EFI/Linux ::/limine
      printf '%s\n' 'timeout: 3' 'interface_branding: LosOS Desktop' > "$tmp/stub.conf"
      mcopy -i "$tmp/esp.img" "$tmp/stub.conf" ::/limine.conf
      mcopy -i "$tmp/esp.img" "$tmp/stub.conf" ::/EFI/BOOT/limine.conf
      if [ -n "$uki" ]; then
        # Only the file name matters to the menu; the contents are never read.
        printf 'dummy UKI\n' > "$tmp/dummy.efi"
        mcopy -i "$tmp/esp.img" "$tmp/dummy.efi" "::/EFI/Linux/$uki"
      fi
      dd if="$tmp/esp.img" of="$name" bs=512 seek=$((offset / 512)) conv=notrunc
      printf '%s\n' "$offset"
      rm -rf "$tmp"
    }

    # Case a: a UKI with a boot count yields a UEFI entry naming it, both in
    # EFI/BOOT/limine.conf and in /limine.conf. It runs on a terminal nobody
    # types on, as under derisk on tty1, where mtools would wait for ever for
    # an answer about a directory that is already there.
    disk_a=$scratch/disk-a.img
    off_a=$(make_disk "$disk_a" losos-desktop_20261126.123456+3-0.efi)
    mkfifo "$scratch/quiet"
    exec 9<> "$scratch/quiet"
    timeout 60 script -qec "bash $menu --disk $disk_a" /dev/null <&9
    mtype -i "$disk_a@@$off_a" ::/EFI/BOOT/limine.conf > "$scratch/a-boot.conf"
    mtype -i "$disk_a@@$off_a" ::/limine.conf > "$scratch/a-root.conf"
    grep -q '^/' "$scratch/a-boot.conf"
    grep -qxF '    protocol: efi' "$scratch/a-boot.conf"
    grep -qF 'path: boot():/EFI/Linux/losos-desktop_20261126.123456+3-0.efi' "$scratch/a-boot.conf"
    grep -qF 'path: boot():/EFI/Linux/losos-desktop_20261126.123456+3-0.efi' "$scratch/a-root.conf"

    # The UEFI menu gives the picture's hash, which Limine asks for under
    # Secure Boot. The BIOS menu does without.
    hash=$(b2sum < salmon.png | cut -d ' ' -f 1)
    grep -qxF "wallpaper: boot():/limine/salmon.png#$hash" "$scratch/a-boot.conf"
    grep -qxF 'wallpaper: boot():/limine/salmon.png' "$scratch/a-root.conf"

    # Case b: an uncounted UKI, with no +left-done suffix, yields an entry
    # naming that file.
    disk_b=$scratch/disk-b.img
    off_b=$(make_disk "$disk_b" losos-desktop_20261126.000000.efi)
    bash "$menu" --disk "$disk_b"
    mtype -i "$disk_b@@$off_b" ::/EFI/BOOT/limine.conf > "$scratch/b-boot.conf"
    grep -qF 'path: boot():/EFI/Linux/losos-desktop_20261126.000000.efi' "$scratch/b-boot.conf"

    # Case c: with no UKI at all the script must fail rather than write a
    # menu with no entries, leaving the stub limine.conf untouched.
    disk_c=$scratch/disk-c.img
    off_c=$(make_disk "$disk_c" "")
    if bash "$menu" --disk "$disk_c"; then
      echo "losos-limine-menu succeeded on a disk with no UKI; it must exit non-zero" >&2
      exit 1
    fi
    mtype -i "$disk_c@@$off_c" ::/EFI/BOOT/limine.conf > "$scratch/c-boot.conf"
    # Not `! grep`: set -e ignores a negated command's status.
    if grep -q '^/' "$scratch/c-boot.conf"; then
      echo "the menu-less disk was given menu entries" >&2
      exit 1
    fi
    grep -qF 'interface_branding: LosOS Desktop' "$scratch/c-boot.conf"

    # Case d: the newest release's Limine in EFI/losos, the one CI signed,
    # replaces what the disk was laid out with everywhere shim starts it from.
    disk_d=$scratch/disk-d.img
    off_d=$(make_disk "$disk_d" losos-desktop_20261126.000000.efi)
    mmd -i "$disk_d@@$off_d" ::/EFI/losos
    printf 'unsigned\n' > "$scratch/unsigned.efi"
    printf 'older\n' > "$scratch/older.efi"
    printf 'signed\n' > "$scratch/signed.efi"
    for dir in BOOT losos; do
      mcopy -i "$disk_d@@$off_d" "$scratch/unsigned.efi" "::/EFI/$dir/grubx64.efi"
    done
    mcopy -i "$disk_d@@$off_d" "$scratch/older.efi" ::/EFI/losos/losos-desktop_20261125.000000_limine.efi
    mcopy -i "$disk_d@@$off_d" "$scratch/signed.efi" ::/EFI/losos/losos-desktop_20261126.000000_limine.efi
    bash "$menu" --disk "$disk_d"
    for dir in BOOT losos; do
      mtype -i "$disk_d@@$off_d" "::/EFI/$dir/grubx64.efi" | cmp - "$scratch/signed.efi"
    done

    # Case e: schizo mode, on the running system's ESP. Of two versions only
    # the newer carries the mode's kernel settings, and only while the mode is
    # on does the menu start with them, the same version without them next.
    # findmnt is a stand-in: nothing is mounted in the sandbox.
    mkdir -p "$scratch/bin" "$scratch/esp/EFI/Linux"
    printf '#!${pkgs.runtimeShell}\necho 0000-esp\n' > "$scratch/bin/findmnt"
    chmod +x "$scratch/bin/findmnt"
    linux=$scratch/esp/EFI/Linux/losos-desktop
    for version in 20261126.000000 20261125.000000; do
      touch "''${linux}_$version.efi" "''${linux}_$version.linux"
      echo "init=/$version quiet" > "''${linux}_$version.cmdline"
    done
    echo '@1 one=1 two=2' >> "''${linux}_20261126.000000.cmdline"
    menu_at_esp() {
      PATH=$scratch/bin:$PATH LOSOS_BIOS=1 LOSOS_SCHIZO=$scratch/schizo \
        bash "$menu" --esp "$scratch/esp"
    }
    uefi=$scratch/esp/EFI/BOOT/limine.conf
    menu_at_esp
    if grep -q -e '@1' -e 'one=1' -e standard "$uefi" "$scratch/esp/limine.conf"; then
      echo "the menu starts schizo mode's kernel settings with the mode off" >&2
      exit 1
    fi
    touch "$scratch/schizo"
    menu_at_esp
    grep '^/' "$uefi" | uniq > "$scratch/titles"
    printf '/LosOS Desktop %s\n' 20261126.000000 \
      '20261126.000000 (standard kernel settings)' 20261125.000000 \
      | diff "$scratch/titles" -
    test "$(grep -c 'cmdline: @1$' "$uefi")" = 1
    grep -A 5 -m 1 '^/' "$uefi" | grep -qxF '    cmdline: @1'
    kernels=$(grep 'cmdline: init=' "$scratch/esp/limine.conf")
    test "$(wc -l <<< "$kernels")" = 3
    head -n 1 <<< "$kernels" | grep -q 'init=/20261126.000000 quiet one=1 two=2 losos.esp=0000-esp '
    test "$(grep -c 'one=1' <<< "$kernels")" = 1

    mkdir -p "$out"
    printf 'ok' > "$out/ok"
  ''
