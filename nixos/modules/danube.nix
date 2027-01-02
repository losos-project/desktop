# MIME defaults for Danube, in the image and in the guests that open their links
# on the desktop. The browser itself is a Flatpak (danube-flatpak.nix).
#
# Uranium, Chromium under the OS's name with a Flatpak build, was here
# before; Danube replaced it, and its options went with it
# (docs/danube.md, "What it replaced").
{
  lib,
  ...
}:
{
  # losos.danube.home and losos.danube.jit wrote /etc/danube/settings.conf
  # under the user's own; nothing set them, so they went, and Danube's
  # built-in defaults (an empty page, the JIT off) are what a user who
  # writes no ~/.config/danube/settings.conf gets (docs/danube.md,
  # "Settings").
  options.losos.captivePortal = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        Kept so a configuration can still set it. Nothing watches for
        captive portals: Danube opens their page when its menu is asked to.
      '';
    };
  };

  config = {
    # The default for web pages and links, which xdg-open, the portal's
    # OpenURI and derisk's own launcher all read from mimeapps.list.
    xdg.mime.defaultApplications = lib.genAttrs [
      "text/html"
      "application/xhtml+xml"
      "x-scheme-handler/http"
      "x-scheme-handler/https"
    ] (_: "org.losos.Danube.desktop");
  };
}
