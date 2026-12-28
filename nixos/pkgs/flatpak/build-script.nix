# losos-flatpak-build: build every app in apps.nix as a Flatpak on the
# patched Platform runtime, bundle each as a signed OCI image in GHCR,
# beside the runtime (docs/flatpak-remote.md).
#
# A Nix shell application, run with `nix run .#flatpakBuildScript` from
# a checkout of this repository: `nix` is a runtimeInput and builds
# each app from this flake (.#flatpakApps.<slug>), so a Flatpak here
# and the same program in the image are one build. The runtime script
# is baked in (${runtimeScript}); signing uses CI's `flatpak`
# environment key when set, and the key never enters a Nix build.
#
# Arguments name the apps to build instead of all of them. DRY_RUN=1
# builds and bundles everything and pushes nothing (pull requests);
# FLATPAK_SKIP_RUNTIME_PUSH=1 leaves the runtime's push to whoever
# calls the runtime script's --bundle themselves.
{
  pkgs,
  runtimeScript,
}:

pkgs.writeShellApplication {
  name = "losos-flatpak-build";
  runtimeInputs = with pkgs; [
    nix
    flatpak
    ostree
    skopeo
    jq
    gnupg
    coreutils
    gnused
    gnugrep
    gawk
    findutils
  ];
  text = ''
    set -euo pipefail
    upstream=''${FLATPAK_UPSTREAM_RUNTIME:-25.08}
    work=''${WORK:-$(mktemp -d "''${RUNNER_TEMP:-/tmp}/losos-flatpak-build.XXXXXX")}
    export TMPDIR="$work/tmp"
    mkdir -p "$TMPDIR" "$work/home" "$work/run"
    export WORK="$work"
    export HOME="$work/home"
    export XDG_DATA_HOME="$work/home/.local/share"
    export XDG_CACHE_HOME="$work/home/.cache"
    export XDG_RUNTIME_DIR="$work/run"

    sign_args=()
    if [ -n "''${FLATPAK_GPG_PRIVATE_KEY:-}" ]; then
      export GNUPGHOME="$work/gnupg"
      mkdir -m 700 "$GNUPGHOME"
      printf '%s' "$FLATPAK_GPG_PRIVATE_KEY" | gpg --batch --import
      sign_args=(--gpg-sign="''${FLATPAK_GPG_FINGERPRINT:?set FLATPAK_GPG_FINGERPRINT with the key}" --gpg-homedir="$GNUPGHOME")
    fi

    runtime_script=${runtimeScript}/bin/losos-flatpak-runtime
    runtime_repo=$("$runtime_script" --repo-only | tail -1)
    if [ "''${FLATPAK_SKIP_RUNTIME_PUSH:-}" != 1 ] && [ "''${DRY_RUN:-}" != 1 ]; then
      WORK="$work" "$runtime_script" --bundle "$runtime_repo"
    fi

    if [ $# -gt 0 ]; then
      slugs=("$@")
    else
      mapfile -t slugs < <(
        nix eval --impure --raw --apply 'a: builtins.concatStringsSep "\n" (builtins.attrNames a)' \\
          ".#flatpakApps"
      )
    fi

    ref_base=''${GHCR_REF:-ghcr.io/losos-project/losos-desktop/flatpak}
    for slug in "''${slugs[@]}"; do
      echo "=== $slug"
      drv=$(nix build --no-link --print-out-paths ".#flatpakApps.$slug" | head -1)
      app_id=$(jq -r .appId "$drv/flatpak.json")
      branch=$(jq -r .branch "$drv/flatpak.json")
      tag=$(jq -r .tag "$drv/flatpak.json")
      repo="$work/repo-$slug"
      mkdir -p "$repo"
      ostree --repo="$repo" init --mode=bare-user
      ostree --repo="$repo" pull-local "$runtime_repo" \\
        "runtime/org.freedesktop.Platform/x86_64/$upstream"
      ostree --repo="$repo" pull-local "$drv/repo" "app/$app_id/x86_64/$branch"
      flatpak build-update-repo --generate-appstream --title="LosOS" "$repo" || \
        echo "::warning::appstream generation failed for $slug; shipping without it"
      oci="$work/oci-$slug"
      flatpak build-bundle --oci "''${sign_args[@]}" "$repo" "$oci" "$app_id" "$branch"
      rm -rf "$repo"
      if [ "''${DRY_RUN:-}" = 1 ]; then
        echo "built $oci for $tag, not pushed (DRY_RUN)"
        rm -rf "$oci"
        continue
      fi
      skopeo copy --dest-creds "''${GITHUB_ACTOR:?}:$GHCR_TOKEN" \\
        "oci:$oci" "docker://$ref_base:$tag"
      rm -rf "$oci"
      echo "pushed $ref_base:$tag"
    done
    echo "work dir: $work"
  '';
  meta.mainProgram = "losos-flatpak-build";
}
