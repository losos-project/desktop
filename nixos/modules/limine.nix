# Limine, the boot loader on every PC (docs/boot-loaders.md):
#
#   UEFI  firmware -> ESP: Limine -> chainloads the newest UKI -> systemd-stub
#   BIOS  firmware -> MBR -> Limine's stage in the BIOS boot partition
#         (bios.nix) -> the newest UKI's kernel, initrd and command line
#
# The menu is limine.conf on the ESP, rewritten from the UKI file names by
# losos-limine-menu. The salmon and the palette are the same pictures
# branding builds for the rest of boot. losos-limine-bless settles a UKI's
# tries in its file name once a boot succeeds. losos-limine-trial spends one
# try as soon as userspace can see the ESP, because Limine cannot rename a
# file.
#
# The file Limine is started from is still named grub*.efi. Fedora's
# Microsoft-signed shim loads \grub<arch>.efi from beside itself
# (shim.nix, secondStage). The bytes are Limine.
#
# With LosOS's Secure Boot key (secure-boot.nix), Microsoft-signed shim is
# what firmware starts, and it starts this Limine signed (shim.nix):
#
#   UEFI  firmware -> ESP: shim -> Limine -> chainloads the UKI, through
#         shim's LoadImage, which checks it against the MOK list
#
# NixOS's own GRUB module stays off (boot.nix): it would install GRUB into a
# running system and regenerate a menu on every rebuild, and this OS is an
# image that is never rebuilt in place. The image and the installer put
# Limine on the ESP, and losos-limine-update (limine-update.nix) replaces it
# with the one in /usr once an update has booted well, as systemd-boot-update does for
# systemd-boot. A disk that still starts the previous loader (GRUB, or
# systemd-boot) is moved over to Limine by that same unit.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  inherit (cfg) arch;
  inherit (config.image.repart.verityStore) partitionIds;
  id = config.system.image.id;
  sb = config.system.build.secureBoot;
  withSbat = import ./limine-efi.nix {
    inherit pkgs;
    efiArch = arch.efi;
  };

  # The salmon Limine centres on the dark ground (losos-project/common).
  wallpaper = config.losos.common.branding.art.framed "640x420";

  # One script in two files: limine-menu.sh reads the UKIs and makes the menu
  # in $work, and limine-menu-write.sh, which uses its variables, puts that
  # on the ESP. tests/limine-menu.nix joins them the same way.
  limineMenu = pkgs.writeShellApplication {
    name = "losos-limine-menu";
    runtimeInputs = with pkgs; [
      coreutils
      findutils
      gawk
      gnugrep
      gnused
      jq
      mtools
      util-linux
      config.systemd.package
      limine
    ];
    text = ''
      export LOSOS_ID=${lib.escapeShellArg id}
      export LOSOS_NAME=${lib.escapeShellArg config.system.nixos.distroName}
      export LOSOS_BIOS=1
      export LOSOS_LIMINE=${pkgs.limine}
      export LOSOS_WALLPAPER=${wallpaper}
      export LOSOS_LOADER=${lib.optionalString sb.enable sb.secondStage}
      ${builtins.readFile ./limine-menu.sh}
      ${builtins.readFile ./limine-menu-write.sh}
    '';
  };

  # Limine's EFI program, with the SBAT section above, signed with
  # LosOS's key when there is one so shim will start it. A release's build has
  # no key: its signed copy is a file of its own (limine-release.nix).
  efi = pkgs.runCommand "losos-limine-${arch.efi}" { } ''
    mkdir $out
    cp ${if sb.signInBuild then sb.sign "limine${arch.efi}.efi" withSbat else withSbat} $out/limine.efi
  '';

  # A menu the image can boot before losos-limine-menu has rewritten it
  # from the UKIs. The writer replaces it once those are on the disk.
  # No serial: on UEFI that flag skips the graphical terminal. BIOS reads
  # /limine.conf, which the writer gives a serial console.
  stubConf = pkgs.writeText "limine.conf" ''
    timeout: 3
    wallpaper: boot():/limine/salmon.png
    wallpaper_style: centered
    backdrop: 0a0e12
    term_background: 800a0e12
    term_foreground: e2e8ee
    term_background_bright: 48b3c0
    term_foreground_bright: 0a0e12
    interface_branding: ${config.system.nixos.distroName}
    interface_branding_colour: 48b3c0
    interface_help_colour: 94a2b0
  '';

  # Everything on the ESP that starts Limine: shim and MokManager beside
  # it with Secure Boot's key, at the removable-media path and at a path
  # of its own; and the certificate MokManager enrolls (shim.nix).
  starters =
    sb.removable "${efi}/limine.efi"
    // {
      "/EFI/losos/${sb.secondStage}" = "${efi}/limine.efi";
      "/limine/salmon.png" = "${wallpaper}";
      "/limine.conf" = stubConf;
      "/EFI/BOOT/limine.conf" = stubConf;
      "/EFI/losos/limine.conf" = stubConf;
      "/limine-bios.sys" = "${pkgs.limine}/share/limine/limine-bios.sys";
    }
    // lib.optionalAttrs sb.enable {
      "/EFI/losos/shim${arch.efi}.efi" = sb.shimFile;
      "/EFI/losos/mm${arch.efi}.efi" = sb.mokManagerFile;
    };

  # This system's UKI, counted or not. The menu names entries "LosOS
  # Desktop <version>", and Limine turns that into LoaderEntrySelected, so
  # the file name is not in the EFI variable. The booted /usr is this
  # version, and sysupdate keeps one UKI of it.
  #
  # A disk still started by systemd-boot reports that in LoaderInfo.
  # systemd-bless-boot owns the count then, and this does nothing.
  ownUki = ''
    info=/sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f
    if [ -r "$info" ] && tail -c +5 "$info" | tr -d '\0' | grep -q '^systemd-boot'; then
      exit 0
    fi
    esp=$(${config.systemd.package}/bin/bootctl --print-esp-path)
    boot=$(${config.systemd.package}/bin/bootctl --print-boot-path)
    file=
    for dir in "$boot" "$esp"; do
      found=$(find "$dir/EFI/Linux" -maxdepth 1 -name '${id}_${cfg.version}+*.efi' -print -quit 2>/dev/null || true)
      if [ -n "$found" ]; then
        file=$found
        break
      fi
      if [ -f "$dir/EFI/Linux/${id}_${cfg.version}.efi" ]; then
        file=$dir/EFI/Linux/${id}_${cfg.version}.efi
        break
      fi
    done
  '';

  # Spends one try as soon as userspace can see the ESP, then rewrites the
  # menu so the next boot names the file the rename left. A kernel that
  # dies before this runs is started again with the same count: Limine
  # cannot rename a file or write the count itself. A crash after the
  # rename but before the rewrite would leave the menu pointing at a file
  # that is gone, so both happen here.
  trial = pkgs.writeShellApplication {
    name = "losos-limine-trial";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.findutils
      pkgs.gnugrep
      limineMenu
    ];
    text = ''
      ${ownUki}
      [ -n "$file" ] || exit 0
      entry=$(basename "$file")
      case $entry in
        *+*) ;;
        *)
          losos-limine-menu --esp "$esp"
          exit 0
          ;;
      esac
      base=''${entry%%+*}
      counter=''${entry#*+}
      counter=''${counter%.efi}
      tries=''${counter%%-*}
      made=0
      if [ "$counter" != "$tries" ]; then
        made=''${counter#*-}
      fi
      [ "$tries" -gt 0 ] || exit 0
      dir=$(dirname "$file")
      mv "$file" "$dir/$base+$((tries - 1))-$((made + 1)).efi"
      sync --file-system "$dir"
      losos-limine-menu --esp "$esp"
    '';
  };

  # systemd-bless-boot's job: a UKI that reached boot-complete.target loses
  # its counter. The trial service may already have lowered the count, so
  # this looks up the version rather than the name from boot.
  bless = pkgs.writeShellApplication {
    name = "losos-limine-bless";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.findutils
      pkgs.gnugrep
      config.systemd.package
      limineMenu
    ];
    text = ''
      ${ownUki}
      [ -n "$file" ] || exit 0
      entry=$(basename "$file")
      case $entry in
        *+*) ;;
        *)
          losos-limine-menu --esp "$esp"
          exit 0
          ;;
      esac
      dir=$(dirname "$file")
      mv "$file" "$dir/${id}_${cfg.version}.efi"
      sync --file-system "$dir"
      echo "Marked ${id}_${cfg.version}.efi as good."
      losos-limine-menu --esp "$esp"
    '';
  };

  # Replaces the Limine on the ESP with this version's.
  update = import ./limine-update.nix {
    inherit
      config
      lib
      pkgs
      efi
      limineMenu
      ;
  };

  # The firmware entry the Windows installer adds for Limine goes first in
  # the boot order, and Windows' own updates and some firmware put Windows
  # Boot Manager back in front of it (docs/windows-installer.md). Limine's
  # menu offers Windows anyway, so each LosOS boot that gets as far as
  # boot-complete.target puts LosOS's entry first again, whether it names
  # Limine (under shim's second-stage file name) or the shim beside it
  # (shim.nix). A disk the image or the installer laid out starts from the
  # removable-media path and has no entry, and this does nothing there.
  bootOrder = pkgs.writeShellApplication {
    name = "losos-boot-order";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.efibootmgr
      pkgs.gnugrep
      pkgs.gnused
    ];
    text = ''
      [ -d /sys/firmware/efi ] || exit 0
      entries=$(efibootmgr --verbose)
      ours=$(printf '%s\n' "$entries" \
        | grep -iF -e '\EFI\losos\grub' -e '\EFI\losos\shim' \
        | sed -n 's/^Boot\([0-9A-Fa-f]\{4\}\).*/\1/p' \
        | head -n 1 || true)
      [ -n "$ours" ] || exit 0
      order=$(printf '%s\n' "$entries" | sed -n 's/^BootOrder: //p')
      [ "''${order%%,*}" = "$ours" ] && exit 0
      rest=$(printf '%s\n' "$order" | tr , '\n' | grep -vixF "$ours" | paste -sd, || true)
      efibootmgr --quiet --bootorder "$ours''${rest:+,$rest}"
      echo "Put Boot$ours, LosOS, first in the boot order again."
    '';
  };
  # The menu service runs this rather than naming a mount point. systemd's
  # gpt-auto-generator mounts the ESP at /boot, or /efi where bios.nix did,
  # and bootctl reports whichever it is.
  menuAtEsp = pkgs.writeShellApplication {
    name = "losos-limine-menu-esp";
    runtimeInputs = [
      config.systemd.package
      limineMenu
    ];
    text = ''
      losos-limine-menu --esp "$(bootctl --print-esp-path)"
    '';
  };

in
{
  system.build.limine = {
    inherit
      wallpaper
      efi
      starters
      update
      bootOrder
      limineMenu
      ;
    inherit (pkgs) efibootmgr;
  };

  # image.nix and the installer run this on the disk after its UKIs are
  # copied. It writes limine.conf and installs Limine's BIOS
  # boot code. The ESP need not be mounted: the program reads the disk.
  system.build.limineInstall = limineMenu;

  environment.systemPackages = [ limineMenu ];

  # The removable-media path, which firmware boots with no boot entry
  # registered, so this image needs no efibootmgr and no install step; and
  # a copy at the path of its own that the Windows installer registers with
  # the firmware, where Windows' fallback owns the first one.
  image.repart.partitions.${partitionIds.esp}.contents = lib.mapAttrs (_: source: {
    inherit source;
  }) starters;

  # As systemd-bless-boot.service is wired: after boot-complete.target,
  # which systemd-boot-check-no-failures gates (boot.nix), pulled in early
  # so a boot that never gets there leaves the trial running.
  systemd.services.losos-limine-trial = {
    description = "Spend one try of the UKI Limine started";
    wantedBy = [ "basic.target" ];
    after = [ "local-fs.target" ];
    before = [
      "losos-limine-bless.service"
      "boot-complete.target"
    ];
    unitConfig.DefaultDependencies = false;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe trial;
    };
  };

  systemd.services.losos-limine-menu = {
    description = "Rewrite Limine's menu from the UKIs on the ESP";
    wantedBy = [ "multi-user.target" ];
    after = [
      "local-fs.target"
      "losos-limine-bless.service"
    ];
    before = [ "shutdown.target" ];
    conflicts = [ "shutdown.target" ];
    unitConfig.DefaultDependencies = false;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe menuAtEsp;
      ExecStop = lib.getExe menuAtEsp;
    };
  };

  systemd.services.losos-limine-bless = {
    description = "Mark the UKI Limine started as good";
    wantedBy = [ "basic.target" ];
    requires = [ "boot-complete.target" ];
    after = [
      "local-fs.target"
      "boot-complete.target"
    ];
    conflicts = [ "shutdown.target" ];
    before = [ "shutdown.target" ];
    unitConfig.DefaultDependencies = false;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe bless;
    };
  };

  systemd.services.losos-limine-update = {
    description = "Install the Limine this version carries";
    wantedBy = [ "basic.target" ];
    requires = [ "boot-complete.target" ];
    after = [
      "local-fs.target"
      "boot-complete.target"
      "losos-limine-bless.service"
    ];
    conflicts = [ "shutdown.target" ];
    before = [ "shutdown.target" ];
    unitConfig.DefaultDependencies = false;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe update;
    };
  };

  systemd.services.losos-boot-order = {
    description = "Put LosOS first in the firmware's boot order";
    wantedBy = [ "basic.target" ];
    requires = [ "boot-complete.target" ];
    after = [ "boot-complete.target" ];
    conflicts = [ "shutdown.target" ];
    before = [ "shutdown.target" ];
    unitConfig = {
      DefaultDependencies = false;
      ConditionPathExists = "/sys/firmware/efi";
    };
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = lib.getExe bootOrder;
    };
  };
}
