# losos-flatpak-publish REPO REF TAG: one app or runtime of the ostree
# repository REPO as an OCI image, pushed to $GHCR_REF:TAG with its signature
# beside it (docs/flatpak-remote.md).
#
# Flatpak looks for a signature by the image's digest at the address the
# remote names, not in the registry: website/flatpak-index.js puts it there.
# The key is in FLATPAK_GPG_PRIVATE_KEY, which only CI's
# `flatpak` environment has, and never enters a Nix build.
#
# DRY_RUN=1 makes the image and pushes nothing.
{ pkgs }:

pkgs.writeShellApplication {
  name = "losos-flatpak-publish";
  runtimeInputs = with pkgs; [
    flatpak
    skopeo
    oras
    gnupg
    coreutils
    jq
  ];
  text = ''
    repo=''${1:?repository} ref=''${2:?ref, such as app/ID/x86_64/BRANCH} tag=''${3:?tag}
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    # Flatpak works there, and a small container may not have it.
    [ -d /var/tmp ] || mkdir -m 1777 /var/tmp
    # CI's image sets these, so HOME alone is not enough.
    export HOME="$work" XDG_CONFIG_HOME="$work/config"
    export XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache"

    # GitHub's registry refuses an upload now and then ("denied") that it takes
    # a moment later. skopeo's own retries take that answer for the last one.
    again() {
      local wait
      for wait in 15 60 180; do
        ! "$@" || return 0
        echo "::warning::$ref was not uploaded, trying again in $wait seconds"
        sleep "$wait"
      done
      "$@"
    }

    IFS=/ read -r kind id _ branch <<< "$ref"
    options=(--oci)
    [ "$kind" = app ] || options+=(--runtime)
    flatpak build-bundle "''${options[@]}" "$repo" "$work/image" "$id" "$branch"
    if [ "''${DRY_RUN:-}" = 1 ]; then
      echo "$ref: $(du -sh "$work/image" | cut -f1), not pushed (DRY_RUN)"
      exit 0
    fi

    image=''${GHCR_REF:?the image to push to, without its tag}
    export GNUPGHOME="$work/gnupg" REGISTRY_AUTH_FILE="$work/auth.json"
    mkdir -m 700 "$GNUPGHOME"
    printf '%s' "''${FLATPAK_GPG_PRIVATE_KEY:?}" | gpg --batch --import
    if [ -n "''${GHCR_TOKEN:-}" ]; then
      printf '%s' "$GHCR_TOKEN" |
        skopeo login --username "''${GITHUB_ACTOR:?}" --password-stdin "''${image%%/*}"
    fi

    # What is copied is what was just made, so there is nothing to check.
    mkdir -p "$XDG_CONFIG_HOME/containers"
    echo '{"default":[{"type":"insecureAcceptAnything"}]}' > "$XDG_CONFIG_HOME/containers/policy.json"

    skopeo inspect --raw "oci:$work/image" > "$work/manifest.json"
    # Without its history, which has the time the image was made: nobody
    # downloads again what did not change.
    content() { skopeo inspect --config --raw "$1" | jq --sort-keys 'del(.history)'; }
    made=$(content "oci:$work/image")
    if [ "$made" = "$(content "docker://$image:$tag" 2>/dev/null)" ]; then
      echo "$ref has not changed"
      exit 0
    fi
    # For the image without its tag: Flatpak knows it by its digest, and
    # refuses a signature for a tag with a dot in it.
    skopeo standalone-sign "$work/manifest.json" "$image" \
      "''${FLATPAK_GPG_FINGERPRINT:?}" --output "$work/signature-1"
    # The signature first, under the digest it signs: an image without one
    # is not listed.
    digest=$(sha256sum "$work/manifest.json" | cut -d" " -f1)
    (cd "$work" && again oras push --registry-config "$REGISTRY_AUTH_FILE" \
      --artifact-type application/vnd.losos.flatpak.signature "$image:sha256-$digest.sig" \
      signature-1:application/octet-stream)
    again skopeo copy --preserve-digests "oci:$work/image" "docker://$image:$tag"
    echo "$ref is at $image:$tag"
  '';
}
