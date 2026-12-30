# The LosOS Desktop system of flake.nix: the modules, with the version and the
# release settings CI's environment gives. Reading those is why the image
# builds with `--impure`.
{
  self,
  lib,
  system,
}:

let
  # strverscmp(3) orders this the way time does, which is what
  # systemd-sysupdate needs from a version: a later commit compares greater.
  # A dirty tree reuses the last commit's date, so a local build never
  # claims to be newer than the release it was built from.
  version =
    let
      d = self.lastModifiedDate or "19700101000000";
    in
    "${lib.substring 0 8 d}.${lib.substring 8 6 d}";

  # A hosted proxy (proxy/) to update from and ping, when there is one.
  # Without it the images update from GitHub Releases through the
  # documentation site's index (nixos/modules/update-source.nix) and
  # send no ping.
  proxyUrl = builtins.getEnv "LOSOS_PROXY_URL";

  # The cadence CI builds for: `nightly` (ci.yml), or `weekly`, `monthly` or
  # `yearly` (cadence.yml). Empty outside Actions: release-options.nix's nightly.
  channel = builtins.getEnv "LOSOS_CHANNEL";

  # The repository CI runs in and releases to; outside Actions, release-options.nix's.
  releaseRepo = builtins.getEnv "GITHUB_REPOSITORY";

  # The GitHub App the installer reports a failed install with
  # (docs/installer.md), a CI variable; empty elsewhere, so no report.
  reportClientId = builtins.getEnv "LOSOS_REPORT_CLIENT_ID";

  # What the images built for release take from the proxy's URL, which
  # is a repository variable in CI rather than anything written here.
  proxySettings =
    lib.optionalAttrs (proxyUrl != "") {
      losos.ping.url = lib.mkDefault "${lib.removeSuffix "/" proxyUrl}/ping";
      # The LosOS Flatpak remote the same proxy serves, derisk installed
      # from it system-wide (modules/flatpak-losos.nix).
      losos.flatpak.enable = lib.mkDefault true;
      losos.flatpak.remoteUrl = lib.mkDefault "${lib.removeSuffix "/" proxyUrl}/flatpak/";
    }
    // lib.optionalAttrs (releaseRepo != "") {
      losos.release.repository = lib.mkDefault releaseRepo;
    }
    // lib.optionalAttrs (channel != "") {
      losos.channel = lib.mkDefault channel;
    }
    // lib.optionalAttrs (reportClientId != "") {
      losos.report.clientId = lib.mkDefault reportClientId;
    };
in
lib.nixosSystem {
  modules = [
    self.nixosModules.default
    proxySettings
    {
      # Use nixpkgs' standard glibc platform so its stock package
      # closures can substitute from cache.nixos.org.
      nixpkgs.hostPlatform = system;
      losos.version = lib.mkDefault version;
    }
    (
      { config, ... }:
      lib.optionalAttrs (proxyUrl != "") {
        # The image's update source and the artifact published to the
        # proxy must agree.
        losos.update.baseUrl = lib.mkDefault "${lib.removeSuffix "/" proxyUrl}/updates/${config.losos.channel}/${config.losos.arch.name}/";
      }
    )
  ];
}
