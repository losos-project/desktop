# Packages this repository builds itself. They are the programs under
# github.com/losos-project (this tree, plus the derisk and mcsapi
# inputs). GTK, Qt, Limine and WebKit stay nixpkgs' builds, so they
# substitute from cache.nixos.org. A patch of one of those used to
# rebuild it and everything callPackage'd against it.
final: prev:
let
  # The component sources, at the commits flake.lock pins (sources.nix).
  sources = import ./sources.nix;
  # Our own packages link with mold (call-with-mold.nix).
  inherit (import ./call-with-mold.nix final) callWithJobs callWithMold;
in
{
  # The Rust programs under src/, one workspace and one build of their
  # dependencies (workspace.nix).
  losos-workspace = import ./workspace.nix {
    pkgs = final;
    inherit (sources) crane;
  };
  # The plugins in plugins/, and the program that runs them once at a start
  # (docs/lososd-plugins.md).
  lososd-plugins = final.callPackage ./lososd-plugins.nix { };
  losos-plugin-run = final.callPackage "${sources.common}/nix/plugin-run.nix" { };
  # Four jobs: the hungriest of its builds, derisk-gpui, peaked at 4 GB
  # with four (measured 2026-12-25). CI builds one at a time in 16 GB.
  derisk = callWithJobs 4 ./derisk.nix {
    source = sources.derisk;
    inherit (final.losos-workspace) craneLib;
  };
  losos-installer = callWithMold ./losos-installer.nix { };
  # Reports a problem on the desktop as a GitHub issue (docs/reporting.md).
  losos-report = callWithMold ./losos-report.nix { };
  losos-security = callWithMold ./losos-security.nix { };
  losos-hardware = callWithMold ./losos-hardware.nix { };
  # Chooses the DRM/KMS card the compositor scans out on, at each session start.
  losos-kms = final.callPackage ./losos-kms.nix { };
  # Phinger cursors with the middle-finger hand on hover (docs/cursor-theme.md).
  losos-phinger-cursors = final.callPackage ./losos-phinger-cursors.nix { };
  # Peripherals in machines of their own: the host's router and the
  # machines' halves (docs/peripherals.md).
  losos-peripherals = callWithMold ./losos-peripherals.nix { };
  # Lists the network's printers in print dialogs, which ask Avahi
  # (docs/peripherals.md).
  losos-avahi = callWithMold ./losos-avahi.nix { };
  # The gaming machine: a Windows machine with a graphics card of its own
  # (docs/gaming-machine.md).
  losos-gaming = callWithMold ./losos-gaming.nix { };
  # Focus mode: background work waits while a game or an editor runs
  # (docs/focus-mode.md).
  losos-focus = callWithMold ./losos-focus.nix { };
  # A person's folders as Flatpak apps see them (docs/flatpak-folders.md).
  losos-folders = callWithMold ./losos-folders.nix { };
  # Any package, opened in the system it is for (docs/packages.md).
  losos-attestation-check = callWithMold ./losos-attestation-check.nix { };
  losos-packages = callWithMold ./losos-packages { };
  # Copies a person's files from their old computer (docs/moving.md).
  losos-connect = final.callPackage ./losos-connect.nix { source = sources.connect; };
  # Opens a file in the right app, in whichever system has it
  # (docs/router.md).
  losos-router = callWithMold ./losos-router.nix { };
  # Counts a computer whose person asked for it (docs/pings.md).
  losos-ping = callWithMold ./losos-ping.nix { };
  # Starts derisk from its Flatpak (docs/derisk-from-flatpak.md).
  losos-derisk = callWithMold ./losos-derisk.nix { };
  # Powertop, ASPM and undervolting while on battery, undone on AC
  # (docs/battery.md).
  losos-power = callWithMold ./losos-power.nix { };
  # Whether a laptop's display has a notch (docs/notch.md).
  losos-notch = callWithMold ./losos-notch.nix { };
  # The Windows installer's Linux build, for its tests and for installing
  # into a disk image; the .exe is windows-installer.nix's.
  losos-windows-installer = callWithMold ./losos-windows-installer.nix { };
  losos-swap = callWithMold ./losos-swap.nix { };
  # /home over several disks (docs/layout.md).
  losos-home-disks = callWithMold ./losos-home-disks.nix { };
  # losos, the terminal client for LosOS boxes (docs/losos-boxes.md),
  # written in the LosOS repository.
  losos = callWithMold ./losos.nix { };
  # Admin/panes web export, pinned to losos channel/daily; not in the image yet.
  losos-admin-panes = final.callPackage ./losos-admin-panes.nix { };
  # Finds those boxes over mDNS and offers each one as an application.
  losos-boxes = callWithMold ./losos-boxes.nix { };
  # Company accounts: LosOS Login on a box, as homed records here
  # (docs/company.md).
  losos-login-bridge = callWithMold ./losos-login-bridge.nix { };
  # Fetches the Slovak eID klient, which no image may carry.
  losos-eid-fetch = final.callPackage ./losos-eid-fetch.nix { };
  # Fetches the Epic Games Launcher, which no image may carry (docs/games-machine.md).
  losos-epic-fetch = final.callPackage ./losos-epic-fetch.nix { };
  # Flatpak with a stricter sandbox around its apps (docs/flatpak-sandbox.md).
  flatpak = final.callPackage ./flatpak-hardened.nix { inherit (prev) flatpak; };
  # It only builds with Flatpak's library and runs nothing of it, so it stays
  # the build nixpkgs tested, and the cache has.
  xdg-desktop-portal = prev.xdg-desktop-portal.override { inherit (prev) flatpak; };
  # X11 apps' windows, whatever size they ask for (docs/flatpak-sandbox.md).
  xwayland-satellite = final.callPackage ./xwayland-satellite.nix {
    inherit (prev) xwayland xwayland-satellite;
  };
  # Each Flatpak app in a libkrun machine of its own (docs/app-machines.md).
  losos-app-machine = callWithMold ./losos-app-machine.nix { };
  # The terminal's container (docs/terminal-container.md).
  losos-terminal = callWithMold ./losos-terminal.nix { };
  # The Agent's machine's channels to the desktop, both ends (docs/agent.md).
  losos-agent-machine = callWithMold ./losos-agent-machine.nix { };
  # The host's way into its service machines: `nmcli` on the host runs in
  # the network machine (docs/network-machine.md).
  losos-vm = callWithMold ./losos-vm.nix { };
  losos-vm-call = callWithMold ./losos-vm-call.nix { };
  # Runs the OS's own commands as root for an administrator
  # (docs/privileges.md).
  losos-admin-call = callWithMold ./losos-admin-call.nix { };
  # The network machine's init and daemon, in place of NetworkManager there.
  losos-netd = callWithMold ./losos-netd.nix { };
  # `losos-files`: the files machine's drives for Files and a terminal, and what
  # hands it the PC's own (docs/files-machine.md).
  losos-files = callWithMold ./losos-files.nix { };
  # The files machine's init and daemon: the storage it is given, mounted
  # there and served to the host (docs/files-machine.md).
  losos-filesd = callWithMold ./losos-filesd.nix { };
  # sys-vpn's program (docs/vpn.md): the providers, the check of their
  # WireGuard files on the host, and the tunnel in the machine.
  losos-vpn = callWithMold ./losos-vpn.nix { };
  # The portals' dialogs in a machine of their own, sys-portal, for the
  # host's apps and every machine's (docs/portal-machine.md).
  losos-portal = callWithMold ./losos-portal.nix { };
  # The host's security keys and smart card readers, lent to its machines
  # (docs/tokens.md).
  losos-tokens = callWithMold ./losos-tokens.nix { };
  # Keeps machines apart on their network by their label
  # (machine-labels.nix).
  losos-machine-labels = callWithMold ./losos-machine-labels.nix { };
  # Keeps the machines and starts QEMU for each (machine-keeper.nix).
  losos-machine-keeper = callWithMold ./losos-machine-keeper.nix { };
  # Makes, lists, starts, stops and removes the machines (docs/hypervisor.md).
  losos-machine = callWithMold ./losos-machine.nix { };
  # Schizo mode's way out through the person's LosOS edge: in the Tor
  # gateway, each connection over Tor to the edge's onion exit.
  losos-edge-chain = callWithMold ./losos-edge-chain.nix { };
  # How far the Tor gateway's Tor has got, for Settings (docs/schizo-mode.md).
  losos-tor-status = callWithMold ./losos-tor-status.nix { };
  # This repository's documentation, offline; built by Node, nothing to link.
  losos-docs = final.callPackage ./losos-docs.nix { };
  # Fedora's Microsoft-signed shim, which starts LosOS's signed Limine with
  # Secure Boot on (secure-boot.nix). Unpacked, not built.
  shim-signed = final.callPackage ./shim-signed.nix { };
  # Post-build Secure Boot signing CLI for UKIs, installer ISOs, and disk images.
  losos-desktop-sign = final.callPackage ./losos-desktop-sign.nix { };
  inherit
    (import ./flatpak {
      pkgs = final // {
        inherit (prev) flatpak;
      };
    })
    flatpakHardenedMalloc
    flatpakRuntime
    losos-flatpak-app-results
    losos-flatpak-mirror
    losos-flatpak-publish
    ;
  # Danube replaced Uranium, which was Chromium under the OS's name
  # (docs/danube.md, "What it replaced"); Chromium could not be drawn inside
  # an mcsapi window, so it is not coming back.
  # Only the machines' QEMU is patched. The VM tests run nixpkgs' own.
  qemu = prev.qemu;
  qemu_kvm = prev.qemu_kvm.overrideAttrs (old: {
    patches = (old.patches or [ ]) ++ [ ../patches/qemu-egl-cleanup.patch ];
    # Its build writes to HOME. In CI's containers, which build without Nix's
    # sandbox, that would leave /homeless-shelter behind, and Nix then refuses
    # the next build.
    preConfigure = "export HOME=$TMPDIR\n" + (old.preConfigure or "");
  });
  # Without libvirt, which only its `virt-viewer` needs: `remote-viewer` is
  # what is used, on a machine's own socket.
  virt-viewer = prev.virt-viewer.overrideAttrs (old: {
    buildInputs = prev.lib.subtractLists [
      prev.libvirt
      prev.libvirt-glib
    ] old.buildInputs;
    mesonFlags = old.mesonFlags ++ [ "-Dlibvirt=disabled" ];
  });
  ollama-vulkan = final.callPackage ./ollama-vulkan.nix { inherit (prev) ollama-vulkan; };
  # The system-wide ad blocker (docs/adblock.md).
  losos-adblock = callWithMold ./losos-adblock.nix { };
  # Android, Windows and macOS apps for the Store (docs/store.md).
  losos-catalogues = callWithMold ./losos-catalogues.nix { };
  # Backups to a LosOS box (docs/backup.md).
  losos-backup = callWithMold ./losos-backup.nix { };
  # What draws Qt apps in derisk's theme (docs/themes.md).
  losos-kvantum = final.callPackage ./losos-kvantum.nix { };
  x2mcsapi = callWithMold ./x2mcsapi.nix { source = sources.mcsapi; };
  # The interface font (nixos/modules/fonts.nix, docs/index.md).
  slop-sans = import "${sources.derisk}/nix/slop-sans" { pkgs = final; };
  # sonne.nix is gone: Sonne, the project's fork of Zed, took about half a
  # gigabyte of /usr for an editor, and its agent, the part the OS wanted,
  # is derisk's Agent now (derisk.nix, docs/agent.md).
}
// import ./app-support-packages.nix { inherit final prev callWithMold; }
