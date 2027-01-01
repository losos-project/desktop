# Who may change derisk, the LosOS app and the hardened runtimes
# (docs/flatpak-remote.md).
#
# Flatpak's own polkit rule lets an administrator at the screen, and so every
# program they run, install and remove apps without a password. What the
# system comes with, its apps (flatpak-losos-apps.nix) and the hardened
# runtimes, nobody may remove, administrators included. flatpak-losos.nix, which is root and asks
# no polkit, removes the runtimes no app uses any more.
#
# Nobody may change the remotes those apps come from either: with another key or
# address, or with no key at all, a remote would hand out anyone's apps under
# the same names. What needs another address, such as a new update channel, is
# root's (flatpak-losos-remote.nix).
#
# The apps cannot be replaced with another remote's either. A runtime
# can, with a password, as the LosOS remote may not answer when an app needs
# one. Installing from the LosOS remote and updating are as before: Flatpak's
# helper takes only what the remote's list names now, signed by its key, so
# not an older version either.
#
# polkit reads this rule before Flatpak's, as 10-nixos.rules sorts first.
{
  config,
  lib,
  ...
}:

let
  cfg = config.losos.flatpak;
  # The remote that each of the system's apps comes from.
  apps = lib.concatMapAttrs (remote: ids: lib.genAttrs ids (_: remote)) cfg.apps;
  remotes = lib.attrNames cfg.apps;
  runtimes = lib.concatMap (
    { id, branches, ... }: map (branch: "runtime/${id}/x86_64/${branch}") branches
  ) (lib.importJSON ../pkgs/flatpak/runtimes.json);
in
{
  config = lib.mkIf (cfg.url != null) {
    security.polkit.extraConfig = ''
      polkit.addRule(function (action, subject) {
        var flatpak = "org.freedesktop.Flatpak.";
        if (action.id === flatpak + "configure-remote") {
          var ours = ${builtins.toJSON remotes}.indexOf(action.lookup("remote")) >= 0;
          return ours ? polkit.Result.NO : polkit.Result.NOT_HANDLED;
        }
        var removes = [flatpak + "app-uninstall", flatpak + "runtime-uninstall"];
        // [kind, ID, architecture, branch]. When an app is removed, Flatpak
        // gives the name that the app says it has as `ref`, and only the
        // patched one (flatpak-sandbox.patch) has the real one beside it.
        var ref = String(action.lookup("losos-ref") || action.lookup("ref"));
        var from = ${builtins.toJSON apps}[ref.split("/")[1]];
        var app = from !== undefined;
        if (!app && ${builtins.toJSON runtimes}.indexOf(ref) < 0) {
          return polkit.Result.NOT_HANDLED;
        }
        if (removes.indexOf(action.id) >= 0) {
          return polkit.Result.NO;
        }
        // Flatpak's policy lets whoever may update an app, which is everyone
        // at the screen, install a runtime, so polkit asks about both.
        var installs = [flatpak + "app-install", flatpak + "runtime-install"];
        if (!app) {
          installs.push(flatpak + "app-update");
        }
        if (installs.indexOf(action.id) >= 0 && action.lookup("origin") !== (from || "losos")) {
          return app ? polkit.Result.NO : polkit.Result.AUTH_ADMIN;
        }
        return polkit.Result.NOT_HANDLED;
      });
    '';
  };
}
