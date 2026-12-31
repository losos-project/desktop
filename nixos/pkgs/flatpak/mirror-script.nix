# losos-flatpak-mirror REPO ID BRANCH: a runtime from Flathub, such as
# org.freedesktop.Platform 26.08, with LosOS's part added, exported into the
# ostree repository REPO (docs/flatpak-remote.md). It keeps Flathub's ID, so
# apps from Flathub run on it unchanged. The freedesktop one comes with its
# machines extension. What is not a Platform, such as the graphics drivers, is
# exported as it is: Flatpak looks for a runtime's extensions in its remote.
{
  pkgs,
  runtime,
}:

pkgs.writeShellApplication {
  name = "losos-flatpak-mirror";
  runtimeInputs = with pkgs; [
    flatpak
    ostree
    rsync
    diffutils
    gnugrep
    gnused
    coreutils
  ];
  text = ''
    repo=''${1:?repository} id=''${2:?runtime} branch=''${3:?branch}
    [ -d "$repo/objects" ] || ostree init --mode=archive --repo="$repo"
    # Flatpak works there, and a small container may not have it.
    [ -d /var/tmp ] || mkdir -m 1777 /var/tmp
    work=$(mktemp -d)
    trap 'chmod -R u+w "$work"; rm -rf "$work"' EXIT
    export HOME="$work" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache"

    # Downloaded and checked by flatpak, with the key the image has for
    # Flathub, but not installed: that takes a sandbox, which CI's
    # containers do not allow.
    export FLATPAK_USER_DIR="$work/flathub"
    flatpak remote-add --user flathub ${../../modules/flathub.flatpakrepo} >&2
    download() {
      flatpak install --user --noninteractive --no-related --no-deploy flathub "$1//$2" >&2
    }
    download "$id" "$branch"
    ref="runtime/$id/x86_64/$branch"
    commit=$(ostree rev-parse --repo="$FLATPAK_USER_DIR/repo" "flathub:$ref")
    # As old as Flathub's, so the same input gives the same image, and nobody
    # downloads one that did not change.
    time=$(ostree log --repo="$FLATPAK_USER_DIR/repo" "$commit" | sed -n '0,/^Date: */s/^Date: *//p')
    time=$(date --iso-8601=seconds --utc --date="$time")
    export_built() {
      flatpak build-export --runtime --disable-sandbox --timestamp="$time" \
        "$repo" "$work/$1" "$branch" >&2
    }
    if [[ $id != *.Platform ]]; then
      ostree pull-local --repo="$repo" "$FLATPAK_USER_DIR/repo" "$commit" >&2
      ostree refs --repo="$repo" --force --create="$ref" "$commit"
      exit
    fi

    source="$work/source"
    ostree checkout --repo="$FLATPAK_USER_DIR/repo" --user-mode \
      "flathub:runtime/$id/x86_64/$branch" "$source"

    parts=(${runtime.overlay}/usr/)
    [ "$id" != org.freedesktop.Platform ] || parts+=(${runtime.links}/usr/)
    # rsync, as cp does not replace a link with a directory.
    mkdir "$work/runtime" "$work/runtime/files"
    cp -a "$source/files" "$work/runtime/usr"
    chmod -R u+w "$work/runtime/usr"
    for part in "''${parts[@]}"; do
      rsync -a --keep-dirlinks "$part" "$work/runtime/usr/"
      chmod -R u+w "$work/runtime/usr"
    done
    if [ "$id" = org.kde.Platform ]; then
      style=org.kde.KStyle.Kvantum
      case $branch in
        5.*) from=$branch ;;
        *) from=${runtime.kvantum} ;;
      esac
      download "$style" "$from"
      ostree checkout --repo="$FLATPAK_USER_DIR/repo" --user-mode --subpath=/files/styles \
        "flathub:runtime/$style/x86_64/$from" "$work/styles"
      install -Dm755 -t "$work/runtime/usr/lib/plugins/styles" "$work/styles/libkvantum.so"
    fi
    if diff -rq --no-dereference "$source/files" "$work/runtime/usr" |
      grep -v "^Only in $work/runtime/usr"; then
      echo "LosOS's part replaces files of Flathub's" >&2
      exit 1
    fi
    sed '/^\[Environment\]/a LD_PRELOAD=${runtime.preload}' \
      "$source/metadata" > "$work/runtime/metadata"
    grep -q '^LD_PRELOAD=' "$work/runtime/metadata"
    if [ "$id" != org.freedesktop.Platform ]; then
      export_built runtime
      exit
    fi

    cat >> "$work/runtime/metadata" <<EOF

    [Extension ${runtime.extension}]
    directory=store
    version=$branch
    no-autodownload=true
    EOF
    export_built runtime

    mkdir "$work/machines"
    cp -a ${runtime.machines}/store "$work/machines/files"
    chmod -R u+w "$work/machines/files"
    cat > "$work/machines/metadata" <<EOF
    [Runtime]
    name=${runtime.extension}

    [ExtensionOf]
    ref=runtime/$id/x86_64/$branch
    EOF
    export_built machines
  '';
}
