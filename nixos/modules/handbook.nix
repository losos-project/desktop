# The handbook in the search and the app grid: this documentation as the
# image holds it (docs.nix), so it is of the same version and opens without a
# network. The manual of NixOS is not here (base.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  name = config.system.nixos.distroName;
  site = "${pkgs.losos-docs}/share/doc/losos";

  # Danube is in a machine of its own, which has no files of this computer,
  # so the page goes to the first browser that is here. Router knows which
  # one the person prefers.
  open = pkgs.writeShellApplication {
    name = "losos-handbook";
    runtimeInputs = [
      pkgs.gawk
      pkgs.gnugrep
      pkgs.libnotify
      pkgs.losos-router
    ];
    text = ''
      # Its first page, past the one for people who do not have the OS yet.
      page=${site}/sections/index.html

      # Word processors say that they open pages too. Only a browser says so of
      # an address. The first folder that has an app says what it is.
      is_browser() {
        local folder entry
        while read -r -d : folder; do
          entry=$folder/applications/$1
          [ -e "$entry" ] || continue
          grep -q '^MimeType=.*x-scheme-handler/https;' "$entry"
          return
        done <<< "''${XDG_DATA_HOME:-$HOME/.local/share}:$XDG_DATA_DIRS:"
        return 1
      }

      # The apps of other systems have the system in the fourth column.
      apps=$(losos-router apps "$page" | awk -F '\t' 'NR > 1 && $4 == "" { print $1 }')
      for app in $apps; do
        if is_browser "$app"; then
          exec losos-router open --with "$app" -- "$page"
        fi
      done
      notify-send --app-name=${lib.escapeShellArg name} --icon=web-browser -- \
        "The handbook needs another browser" \
        "Danube cannot read files of this computer. Install one in the Store." || true
      exec derisk launch org.derisk.store
    '';
  };

  entry = pkgs.makeDesktopItem {
    name = "losos-handbook";
    desktopName = "${name} handbook";
    comment = "Guides and help, also without internet";
    keywords = [
      "manual"
      "documentation"
      "docs"
      "wiki"
      "guide"
      "help"
    ];
    exec = lib.getExe open;
    # The logo of the OS, which the boot screens have too (splash.nix).
    icon = config.losos.common.branding.mark;
    categories = [
      "System"
      "Documentation"
    ];
  };
in
{
  environment.systemPackages = [ entry ];

  # A browser from the Store is handed the one page, and would find neither the
  # text nor the pictures that are beside it.
  losos.flatpakReads = [ site ];
}
