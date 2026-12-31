# The tries of a UKI that Limine started (limine.nix): losos-limine-trial
# spends one at every boot, and losos-limine-bless settles the count in the
# UKI's file name once a boot succeeds.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  id = config.system.image.id;
  inherit (config.system.build.limine) limineMenu;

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
  # that is gone, so both happen here, and reach the disk together: the
  # rename is not synced before the menu is written.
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
      losos-limine-menu --esp "$esp"
      sync --file-system "$dir"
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
      losos-limine-menu --esp "$esp"
      sync --file-system "$dir"
      echo "Marked ${id}_${cfg.version}.efi as good."
    '';
  };
in
{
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
}
