# Refresh the installer's own derisk and losos-installer from the channel's
# newest GHCR bundle while the live medium is running, Subiquity-style
# (docs/installer.md, "Updating the installer itself").
#
# The archive is imported and run as root, and Nix asks for no signature from
# root. So the bundle's manifest has to be signed with the keys releases are
# signed with, and the archive has to be the one the manifest names.
{
  lib,
  pkgs,
  writeShellApplication,
  configJson,
}:

writeShellApplication {
  name = "losos-installer-livepatch";
  runtimeInputs = [
    pkgs.oras
    pkgs.nix
    pkgs.zstd
    pkgs.jq
    pkgs.coreutils
    pkgs.gnupg
  ];
  text = ''
    set -euo pipefail

    offer=/run/losos-installer/livepatch-offer.json
    session=/run/losos-installer/session.env
    work=/run/losos-installer/livepatch-work
    config=${configJson}
    keyring=/etc/systemd/import-pubring.pgp
    release_signed=/etc/losos/release-signed

    if grep -qw 'losos.installer.livepatch=0' /proc/cmdline 2>/dev/null; then
      exit 0
    fi

    read_config() {
      channel=$(jq -er .channel "$config")
      arch=$(jq -er .arch "$config")
      repository=$(jq -er .repository "$config")
      version=$(jq -er .version "$config")
    }

    newer() {
      remote=$1
      local=$2
      [ "$(printf '%s\n' "$local" "$remote" | sort -V | tail -1)" = "$remote" ] \
        && [ "$remote" != "$local" ]
    }

    # Downloads one file of the bundle whose OCI manifest is in $work.
    fetch() {
      digest=$(jq -er --arg name "$1" '
        first(.layers[] | select(.annotations["org.opencontainers.image.title"] == $name)).digest
      ' "$work/oci.json") || return 1
      oras blob fetch --output "$work/$1" "$repository@$digest" > /dev/null
    }

    # With systemd-pull's options, as losos-installer checks a release
    # (install/verify.rs): only a key in the keyring counts, and any in it does. The
    # release key has to have signed it as well, on a medium that carries it
    # (installer/release-key.nix).
    signed() {
      mkdir -m 700 "$work/gnupg" || return 1
      gpg --homedir "$work/gnupg" --no-options --no-default-keyring \
        --no-auto-key-locate --no-auto-check-trustdb --batch \
        --trust-model=always --keyring="$keyring" \
        --verify "$work/manifest.json.gpg" "$work/manifest.json" || return 1
      [ ! -e "$release_signed" ] ||
        { fetch manifest.json.sig && "$release_signed" "$work/manifest.json" "$work/manifest.json.sig"; }
    }

    # Whether the channel has a bundle for this medium. Its manifest is in
    # $work then, and nothing in it is read before its signature is checked.
    # The tag says neither channel nor architecture for certain: a signed
    # bundle can be put under another one's.
    published() {
      rm -rf "$work"
      mkdir -p "$work"
      oras manifest fetch "$repository:$channel-$arch" > "$work/oci.json" 2> /dev/null || return 1
      if ! { fetch manifest.json && fetch manifest.json.gpg && signed; }; then
        echo "The channel's installer bundle has no manifest signed as releases are." >&2
        return 1
      fi
      if ! jq -e --arg channel "$channel" --arg arch "$arch" \
        '.channel == $channel and .arch == $arch' "$work/manifest.json" > /dev/null; then
        echo "The channel's installer bundle is for another channel or architecture." >&2
        return 1
      fi
    }

    write_offer() {
      remote=$1
      mkdir -p /run/losos-installer
      jq -n \
        --arg current "$version" \
        --arg new "$remote" \
        --arg channel "$channel" \
        '{current: $current, version: $new, channel: $channel}' > "$offer"
    }

    check() {
      read_config
      rm -f "$offer"
      if published; then
        remote=$(jq -er .version "$work/manifest.json")
        if newer "$remote" "$version"; then
          write_offer "$remote"
        fi
      fi
    }

    apply() {
      read_config
      bundle=$work
      # CI for losos-project/desktop may be failing, so the bundle is not
      # published. Fall back to building the installer-live bundle locally
      # from the flake when nix and a checkout are available, and otherwise
      # keep the installer's own bundled closure (build it itself). A local
      # build has no signature: it is not downloaded.
      if ! published; then
        if command -v nix >/dev/null 2>&1 && [ -f flake.nix ]; then
          echo "No signed bundle; building installer-live-bundle locally."
          bundle=$work/bundle
          nix build .#installer-live-bundle --out-link "$bundle" || {
            rm -f "$offer"
            echo "Build failed; keeping the bundled installer at $version."
            exit 0
          }
        else
          rm -f "$offer"
          echo "No signed bundle and no local build; keeping the bundled installer at $version."
          exit 0
        fi
      fi
      remote=$(jq -er .version "$bundle/manifest.json")
      if ! newer "$remote" "$version"; then
        rm -f "$offer"
        echo "The installer is already at $version."
        exit 0
      fi
      echo "Updating the installer from $version to $remote"
      if [ "$bundle" = "$work" ]; then
        fetch export.nar.zst
      fi
      hash=$(jq -er .sha256 "$bundle/manifest.json")
      echo "$hash  $bundle/export.nar.zst" | sha256sum --check
      ${lib.getExe pkgs.zstd} -d -c "$bundle/export.nar.zst" | ${pkgs.nix}/bin/nix-store --import
      jq -r '"DERISK=" + .derisk, "BACKEND=" + .backend' "$bundle/manifest.json" > "$session"
      rm -f "$offer"
      echo "The installer now runs $remote."
    }

    trap 'rm -rf "$work"' EXIT
    case ''${1-} in
      check) check ;;
      apply) apply ;;
      *)
        echo "usage: losos-installer-livepatch check|apply" >&2
        exit 2
        ;;
    esac
  '';
}
