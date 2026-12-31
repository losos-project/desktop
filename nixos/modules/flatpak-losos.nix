# The LosOS Flatpak remote, the hardened runtimes from it, and derisk's apps
# (docs/flatpak-remote.md).
#
# The remote has Flathub's runtimes under Flathub's own IDs, with the
# hardened allocator preloaded. It outranks Flathub, and Flatpak takes a
# runtime an app needs from the first remote that has it, so an app from any
# remote gets the hardened one. While the remote cannot be reached, that is
# Flathub's, and losos-flatpak-runtimes replaces it afterwards.
#
# derisk and its apps are installed from it for the whole system. The session
# opens the apps from there, and the image's own where that is newer or the
# Flatpak fails. flatpak-losos-remote.nix picks the update channel's list.
#
# The images are on GHCR. The lists of them and their signatures are part of
# the documentation site (website/flatpak-index.js).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.flatpak;
  inherit (import ./flatpak-losos-service.nix { inherit config lib pkgs; }) script service;

  runtimes = script "losos-flatpak-runtimes" ''
    from() {
      flatpak list --system --runtime --all --columns=ref,origin | grep -P "\t$1\$" | cut -f1 || true
    }

    offered=$(flatpak remote-ls --system --all --runtime --columns=ref losos | sed 's|^runtime/||')
    for origin in flathub flatpark; do
      for ref in $(from "$origin"); do
        ! grep -qxF "$ref" <<< "$offered" || install --reinstall losos "$ref" || true
      done
    done

    # What the remote does not carry: the translations, of which Flatpak
    # takes the languages of this system, and NVIDIA's driver for the card.
    extras=()
    for ref in $(from losos | grep '\.Platform/'); do
      IFS=/ read -r id arch branch <<< "$ref"
      extras+=("$id.Locale/$arch/$branch")
    done
    for driver in $(flatpak --gl-drivers | grep '^nvidia-' || true); do
      extras+=("org.freedesktop.Platform.GL.$driver/x86_64/1.4")
    done
    installed=$(flatpak list --system --runtime --all --columns=ref)
    for ref in "''${extras[@]}"; do
      grep -qxF "$ref" <<< "$installed" || install flathub "$ref" || true
    done
  '';

  # Only root can remove the hardened runtimes (flatpak-losos-rules.nix), so
  # nobody else clears away the ones no app uses. Not while something is being
  # installed: its runtime is there before the app that uses it.
  clean = script "losos-flatpak-clean" ''
    [ -z "$(find /var/lib/flatpak/.changed -mmin -60)" ] || exit 0
    flatpak uninstall --system --unused --noninteractive
  '';
in
{
  imports = [
    ./flatpak-losos-apps.nix
    ./flatpak-losos-permissions.nix
    ./flatpak-losos-remote.nix
    ./flatpak-losos-rules.nix
    ./losos-app.nix
    ./system-first.nix
  ];

  options.losos.flatpak.url = lib.mkOption {
    type = lib.types.nullOr lib.types.str;
    default = if config.losos.docs.url == null then null else "${config.losos.docs.url}/flatpak";
    defaultText = lib.literalExpression ''"''${config.losos.docs.url}/flatpak"'';
    example = "https://example.org/flatpak";
    description = ''
      Where the LosOS Flatpak remote's lists of images, one for each update
      channel, and their signatures are. When this is null, the system has no
      such remote, and none of the apps in `losos.flatpak.apps`.
    '';
  };

  config = lib.mkIf (cfg.url != null) {
    # At every start, and whenever something was installed or updated.
    systemd.paths.flatpak-losos-runtimes = {
      wantedBy = [ "multi-user.target" ];
      pathConfig.PathChanged = "/var/lib/flatpak/.changed";
    };
    systemd.services.flatpak-losos-runtimes = service "Give installed Flatpak apps the hardened runtimes" runtimes;
    systemd.services.flatpak-losos-clean = service "Remove Flatpak runtimes no app uses" clean // {
      wantedBy = [ ];
    };
    # And once a day, for a computer that stays on.
    systemd.timers.flatpak-losos-clean = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnCalendar = "daily";
        RandomizedDelaySec = "6h";
        Persistent = true;
      };
    };
  };
}
