# losos-flatpak-runtime: mirror Flathub's Platform under its own ID,
# patched for LosOS, as a Nix shell application (docs/flatpak-remote.md).
#
# Run it with `nix run .#flatpakRuntimeScript`. The common container is
# Nix-based, so its tools are this derivation's runtimeInputs rather
# than profile additions at run time; the overlay it merges is baked
# in (${overlay}), not rebuilt here.
#
#   losos-flatpak-runtime --repo-only   mirror, export, print repo, exit
#   losos-flatpak-runtime --bundle REPO bundle REPO signed (key permitting)
#                                       and push it to $GHCR_REF
#   losos-flatpak-runtime               mirror, export, bundle, push
#
# Signing happens only when FLATPAK_GPG_PRIVATE_KEY is set (CI's
# `flatpak` GitHub Environment): the key never enters a Nix build.
# DRY_RUN=1 bundles but pushes nothing. The hardened runtime keeps
# Flathub's ID (org.freedesktop.Platform//25.08) so the LosOS remote,
# added at higher priority than Flathub, resolves it first for every
# app; KVM by default is a global flatpak override, not the runtime's
# (modules/flatpak-losos.nix).
{
  pkgs,
  overlay,
}:

pkgs.writeShellApplication {
  name = "losos-flatpak-runtime";
  runtimeInputs = with pkgs; [
    flatpak
    ostree
    skopeo
    jq
    gnupg
    rsync
    coreutils
    gnused
    gnugrep
    gawk
    findutils
  ];
  text = ''
    set -euo pipefail
    mode=''${1:---push}
    upstream=''${FLATPAK_UPSTREAM_RUNTIME:-25.08}
    work=''${WORK:-$(mktemp -d "''${RUNNER_TEMP:-/tmp}/losos-flatpak-runtime.XXXXXX")}
    # ostree makes tmpfiles under $TMPDIR, falling back to /var/tmp,
    # which the common image does not have.
    export TMPDIR="$work/tmp"
    mkdir -p "$TMPDIR" "$work/home" "$work/run"
    export HOME="$work/home"
    export XDG_DATA_HOME="$work/home/.local/share"
    export XDG_CACHE_HOME="$work/home/.cache"
    export XDG_RUNTIME_DIR="$work/run"
    export FLATPAK_USER_DIR="$work/install"

    if [ "$mode" = --bundle ]; then
      repo=''${2:?'--bundle needs a repository path'}
    else
      flatpak remote-add --user --if-not-exists \\
        flathub https://dl.flathub.org/repo/flathub.flatpakrepo
      flatpak install --user --noninteractive \\
        flathub "org.freedesktop.Platform//$upstream"
      src=$(readlink -f "$FLATPAK_USER_DIR/runtime/org.freedesktop.Platform/x86_64/$upstream/active")
      staging="$work/staging"
      mkdir -p "$staging/usr" "$staging/files"
      # Not -L: the installed runtime's links are absolute (for inside
      # the sandbox) and some name extension directories it omits.
      cp -a "$src"/files/. "$staging/usr/"
      # rsync, not cp: the mirror has symlinks where the overlay has
      # directories (share/locale/*), and cp will not replace one.
      rsync -a ${overlay}/usr/ "$staging/usr/"
      chmod -R u+w "$staging"
      # The patch: the mirrored [Environment] gains the preload. KVM
      # cannot ride in the runtime (flatpak does not inherit runtime
      # permissions); it is a global override where installed from.
      meta="$staging/metadata"
      cp "$src/metadata" "$meta"
      sed -i "/^\[Environment\]/a LD_PRELOAD = /usr/lib/libhardened_malloc.so" "$meta"
      repo="$work/runtime-repo"
      mkdir -p "$repo"
      flatpak build-export --runtime "$repo" "$staging" "$upstream"
      echo "$repo"
      [ "$mode" = --repo-only ] && exit 0
    fi

    sign_args=()
    if [ -n "''${FLATPAK_GPG_PRIVATE_KEY:-}" ]; then
      export GNUPGHOME="$work/gnupg"
      mkdir -m 700 "$GNUPGHOME"
      printf '%s' "$FLATPAK_GPG_PRIVATE_KEY" | gpg --batch --import
      sign_args=(--gpg-sign="''${FLATPAK_GPG_FINGERPRINT:?set FLATPAK_GPG_FINGERPRINT with the key}" --gpg-homedir="$GNUPGHOME")
    fi
    oci="$work/oci-runtime"
    flatpak build-bundle --oci --runtime "''${sign_args[@]}" "$repo" "$oci" \\
      org.freedesktop.Platform "$upstream"
    if [ "''${DRY_RUN:-}" = 1 ]; then
      echo "built $oci (DRY_RUN: not pushed)"
      exit 0
    fi
    ref=''${GHCR_REF:-ghcr.io/losos-project/losos-desktop/flatpak}
    skopeo copy --dest-creds "''${GITHUB_ACTOR:?}:$GHCR_TOKEN" \\
      "oci:$oci" "docker://$ref:platform-x86_64"
    echo "pushed $ref:platform-x86_64"
  '';
  meta.mainProgram = "losos-flatpak-runtime";
}
