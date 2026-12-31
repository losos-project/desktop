# What runs inside macOS, from the shared folder, once its Setup
# Assistant is done (macos-app-support.nix): the Xcode command line tools and
# Rust if they are missing, then macos-app-server built from the source beside
# it and started at every login, with the token beside it. macOS asks for
# Screen Recording and Accessibility as the server first starts. Before all
# that, a new macOS is slimmed down (src/app-windows/server/slim.sh).
{ writeText }:

writeText "install" ''
  #!/bin/sh
  # Installs LosOS's app server in this macOS (docs/macos-apps.md).
  set -eu
  here=$(cd "$(dirname "$0")" && pwd)
  dir="$HOME/Library/Application Support/LosOS App Server"
  mkdir -p "$dir"
  if ! [ -e "$dir/token" ]; then
    sh "$here/app-windows/src/app-windows/server/slim.sh" || true
  fi
  until xcode-select -p > /dev/null 2>&1; do
    echo "Installing the command line developer tools; finish macOS's dialog."
    xcode-select --install 2> /dev/null || true
    sleep 30
  done
  if ! [ -x "$HOME/.cargo/bin/cargo" ]; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
      sh -s -- -y --profile minimal --no-modify-path
  fi
  rm -rf "$dir/src"
  cp -R "$here/app-windows" "$dir/src"
  chmod -R u+w "$dir/src"
  (cd "$dir/src" && "$HOME/.cargo/bin/cargo" build --release -p macos-app-server)
  install -m 0755 "$dir/src/target/release/macos-app-server" "$dir/macos-app-server"
  install -m 0600 "$here/token" "$dir/token"
  agent="$HOME/Library/LaunchAgents/os.losos.app-server.plist"
  mkdir -p "$(dirname "$agent")"
  cat > "$agent" <<EOF
  <?xml version="1.0" encoding="UTF-8"?>
  <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
  <plist version="1.0">
  <dict>
    <key>Label</key><string>os.losos.app-server</string>
    <key>ProgramArguments</key><array><string>$dir/macos-app-server</string></array>
    <key>RunAtLoad</key><true/>
    <key>KeepAlive</key><true/>
    <key>StandardErrorPath</key><string>$dir/server.log</string>
  </dict>
  </plist>
  EOF
  launchctl bootout "gui/$(id -u)/os.losos.app-server" 2> /dev/null || true
  launchctl bootstrap "gui/$(id -u)" "$agent"
  "$dir/macos-app-server" permissions || true
  # What it was built from comes with every new server.
  rm -rf "$dir/src"
  echo "Done. Allow Screen Recording and Accessibility for macos-app-server if macOS asks."
''
