# The Danube machine's provisioning CD (danube-machine.nix), labelled cidata
# for cloud-init: what it runs, the guest-run it installs, the desktop files,
# the sources and vendored crates the browser builds from, and the handbook.
{
  pkgs,
  # The machine's name.
  machine,
}:

let
  # Danube's sources as the machine builds them, and the crates they need
  # vendored, so the build needs no network and is the release's own pins.
  danube = import ../pkgs/danube-source.nix { inherit (pkgs) lib runCommand; };
  vendor = pkgs.rustPlatform.importCargoLock danube.cargoLock;
  handbook = pkgs.callPackage ../pkgs/danube-handbook.nix { };

  # losos-guest-run for this machine: the one script the LosOS guest and the
  # tools CD install, with the user and the waypipe socket named. The socket
  # is wayland-0, as in the LosOS guest, because no desktop of the machine's
  # own runs here (docs/hypervisor.md, "The guest template").
  guestRun = pkgs.writeText "losos-guest-run" (
    builtins.replaceStrings [ "@user@" "@display@" ] [ "user" "wayland-0" ] (
      builtins.readFile ../guest/losos-guest-run.sh
    )
  );

  # What cloud-init runs, once, at the first boot, or at the next one if the
  # machine was turned off before it was through. A shell script, so it is
  # one thing to read: the packages, the account, the browser, the guest
  # machinery (docs/hypervisor.md, "The Danube machine"). The guest agent
  # starts last, once that machinery is in place.
  userData = pkgs.writeText "user-data" ''
    #!/bin/bash
    set -euo pipefail

    # cloud-init takes this for done once it has started it. Without its mark
    # it runs at the next boot again, until the end, which puts the mark back.
    done=/var/lib/cloud/instance/sem/config_scripts_user
    rm -f "$done"

    cdpath=/run/losos-danube
    mkdir -p "$cdpath"
    mountpoint -q "$cdpath" || mount -L cidata "$cdpath"

    # Pacman's qemu-guest-agent package ships a udev rule that starts the
    # unit as soon as the virtio serial port is there, which it already is.
    # The host then treats the machine as ready and runs losos-guest-run,
    # which this script has not installed yet. Mask it until the rest is
    # in place; Arch's preset does not enable the unit on install.
    systemctl mask qemu-guest-agent.service
    # One set up before, with an older instance-id, has it running.
    systemctl stop qemu-guest-agent.service || true

    # WebKit is the distribution's prebuilt one, with the WPEPlatform API
    # and the headless platform Danube draws through. Its window is gpui,
    # which wants Vulkan (lavapipe, with no GPU here), fontconfig and
    # FreeType, and the windowing libraries it loads at run time. The rest
    # is the guest machinery and the toolchain the browser builds with.
    #
    # Arch's keys come first: the image has those of its day, and a package
    # signed with one made since fails the whole installation.
    #
    # A computer without a network gets there once it has one. A start that
    # was cut short left pacman's lock, and maybe files no package owns.
    # Arch makes pacman its keys at the very first boot alone.
    rm -f /var/lib/pacman/db.lck
    pacman-key --init
    pacman-key --populate
    until pacman -Sy --noconfirm --needed --overwrite '*' archlinux-keyring; do
      sleep 20
    done
    pacman -Syu --noconfirm --needed --overwrite '*' \
      wpewebkit waypipe qemu-guest-agent \
      mesa vulkan-icd-loader vulkan-swrast fontconfig freetype2 \
      wayland libxkbcommon libxkbcommon-x11 libxcb libx11 \
      libseccomp aria2 xdg-dbus-proxy glib-networking \
      rust clang gcc pkg-config

    # The account whose apps the desktop shows, whose manager runs from
    # boot, as the LosOS guest's user does.
    user=user
    id -u "$user" >/dev/null 2>&1 || useradd -m -U "$user"

    # The browser, built once against the distribution's WebKit from the
    # CD's vendored sources: minutes, on the machine's own CPU, and never
    # again.
    build=/var/lib/losos-danube
    rm -rf "$build"
    mkdir -p "$build"
    cp -a "$cdpath/workspace" "$cdpath/vendor" "$build/"
    mkdir -p "$build/workspace/.cargo"
    # The vendored sources name the crates.io mirror and each git revision
    # (Zed's gpui) as replaced by one directory: the one config nix wrote
    # for them, with its placeholder directory pointed at the CD's copy.
    sed "s|cargo-vendor-dir|$build/vendor|g" "$build/vendor/.cargo/config.toml" \
      > "$build/workspace/.cargo/config.toml"
    # From inside it: Cargo looks for its config from where it is run.
    cd "$build/workspace"
    CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$build/target" cargo build --offline --profile danube
    cd /
    install -m 0755 "$build/target/danube/danube" /usr/local/bin/danube
    # The Global Privacy Control extension, alone in WebKit's extension directory.
    install -Dm 0755 "$build/target/danube/libdanube_gpc.so" /usr/local/lib/danube/libdanube_gpc.so
    install -Dm 0644 "$cdpath/org.losos.Danube.desktop" /usr/local/share/applications/org.losos.Danube.desktop
    install -Dm 0644 "$cdpath/org.losos.Danube.svg" /usr/local/share/icons/hicolor/scalable/apps/org.losos.Danube.svg

    # The guest machinery, as the tools CD's setup.sh installs it.
    install -m 0755 "$cdpath/losos-guest-run" /usr/local/bin/losos-guest-run
    echo "$user" >/etc/losos-guest-user
    cat >/etc/systemd/user/losos-waypipe.service <<'EOF'
    [Unit]
    Description=Show this machine's apps on the host's desktop

    [Service]
    ExecStart=/usr/bin/waypipe --vsock --socket 2:7350 --no-gpu --display wayland-0 server -- sleep infinity
    Restart=always

    [Install]
    WantedBy=default.target
    EOF
    systemctl --global enable losos-waypipe.service
    loginctl enable-linger "$user"
    systemctl unmask qemu-guest-agent.service
    systemctl enable --now qemu-guest-agent.service

    # What the browser was built from and with, which nothing here needs
    # again: gigabytes, and the machine's disk hands them back to the host.
    # One by one, as one that something else needs has to stay.
    rm -rf "$build"
    for tool in rust clang gcc pkgconf; do
      pacman -Rns --noconfirm "$tool" || true
    done
    find /var/cache/pacman/pkg -mindepth 1 -delete
    fstrim / || true
    touch "$done"
  '';

  # Another instance-id sets up again a machine that has been set up.
  # 2: Danube did not start in there, as its sandbox had no /usr.
  metaData = pkgs.writeText "meta-data" ''
    instance-id: losos-danube-2
    local-hostname: ${machine}
  '';

  # The machine's provisioning CD, labelled cidata for cloud-init: what it
  # runs, the guest-run it installs, the desktop files, the sources and
  # vendored crates the browser builds from, and the handbook, which the host
  # has the machine read (handbook.nix). Attached once; cloud-init runs this
  # CD's user-data once per instance-id.
  cdTree = pkgs.runCommand "losos-danube-cd-tree" { } ''
    mkdir $out
    install -m 0644 ${userData} $out/user-data
    install -m 0644 ${metaData} $out/meta-data
    install -m 0755 ${guestRun} $out/losos-guest-run
    install -m 0644 ${../pkgs/danube/org.losos.Danube.desktop} $out/org.losos.Danube.desktop
    install -m 0644 ${../pkgs/danube/danube.svg} $out/org.losos.Danube.svg
    cp -r ${danube.src} $out/workspace
    # The crates themselves: this folder has links to them, which lead nowhere
    # in the machine.
    cp -rL ${vendor} $out/vendor
    cp -r ${handbook} $out/handbook
    if find $out -lname '/*' | grep .; then
      echo "the machine has nothing at the other end of these links" >&2
      exit 1
    fi
  '';
in
pkgs.runCommand "losos-danube-cd.iso"
  {
    nativeBuildInputs = [ pkgs.buildPackages.xorriso ];
  }
  ''
    xorriso -as mkisofs -quiet -J -R -V cidata -o $out ${cdTree}
  ''
