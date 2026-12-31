# The folder macOS shares with this PC (macos-app-support-share.nix) is
# macOS' to write to while the setup fills it. Symlinks it makes there, before
# or in the middle of that, lead the setup nowhere: what they point to stays as
# it was. The setup is the image's own, with stand-ins for Podman and macOS.
{ pkgs }:

let
  stub = name: text: pkgs.writeShellScriptBin name text;
  macos-app-support = pkgs.callPackage ../pkgs/macos-app-support.nix {
    losos-app-support = stub "losos-app-support" "true";
    app-windows = stub "app-windows" "true" // {
      src = pkgs.runCommand "source" { } "mkdir -p $out/src; echo server > $out/src/main.rs";
    };
    losos-guest-sleep = stub "losos-guest-sleep" "true";
    puredarwin = stub "puredarwin" "exit 1";
    libnotify = stub "notify-send" ''echo "$@" >> "$HOME/notified"'';
    podman-compose = stub "podman-compose" "exit 1";
    losos-container-close = stub "losos-container-close" "true";
    macos-app-support-card = stub "macos-app-support-card" "true";
    losos-container-pull = stub "losos-container-pull" "exit 1";
    losos-container-download = pkgs.emptyFile;
  };
in
pkgs.runCommand "losos-macos-shared-folder"
  {
    nativeBuildInputs = [
      macos-app-support
      macos-app-support.share
      (stub "podman" "echo macOS")
    ];
  }
  ''
    export HOME=$PWD
    state=$HOME/.local/state/macos-app-support
    shared=$state/shared
    mkdir -p "$shared" theirs/folder
    touch "$state/not-a-mac-accepted"

    # The person's own files, and macOS pointing every name there at them.
    echo mine | tee theirs/file > theirs/folder/file
    plant() {
      ln -sfn "$HOME/theirs/folder" "$shared/app-windows" || true
      for name in install token from; do
        ln -sfn "$HOME/theirs/file" "$shared/$name" || true
      done
    }
    unharmed() {
      [ "$(cat theirs/file theirs/folder/file | xargs)" = "mine mine" ]
      [ "$(ls theirs/folder)" = file ]
    }

    # Links that are there already are replaced by the real files.
    plant
    macos-app-support-setup
    unharmed
    grep -q "Update macOS's app server" notified
    [ "$(cat "$shared/app-windows/src/main.rs")" = server ]
    for name in app-windows install token; do [ ! -L "$shared/$name" ]; done
    cmp "$shared/token" .config/app-windows/macos/token

    # With the same server it is left alone, whatever macOS puts there.
    rm notified
    plant
    macos-app-support-setup
    [ ! -e notified ]

    # Links that come back all the time may keep the folder from being
    # filled, and no more than that.
    while [ ! -e over ]; do plant; done 2> /dev/null &
    for _ in $(seq 100); do
      macos-app-support-share ${./.} ${pkgs.emptyFile} theirs/file "$shared" 2> /dev/null || true
      unharmed
    done
    touch over
    wait
    [ -z "$(find "$state" -maxdepth 1 -name 'shared.*')" ]
    touch $out
  ''
