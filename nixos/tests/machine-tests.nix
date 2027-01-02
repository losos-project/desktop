# The VM tests of the service, app and games machines and of what crosses into
# them, for ./default.nix. ./hypervisor-tests.nix has the ones of the machines people make.
{
  pkgs,
  common,
  templates,
}:

let
  run = import ./run.nix { inherit pkgs common; };
in
{
  # A security key and a smart card reader on the host, used from a
  # machine's half of the relay over vsock's loopback (tokens.nix).
  tokens = run ./tokens.nix;
  # Signing in with an eID card: homed enrols the certificate that
  # may decrypt and logs a person in with the PIN, through the
  # relay and the eID machine's half, with SoftHSM for the card
  # (eid-signin.nix).
  eid-signin = run ./eid-signin.nix;
  # USB devices plugged into sys-usb's controller wake it and reach
  # their machines, and it sleeps again after (peripherals.nix).
  peripherals = run ./peripherals.nix;
  # A controller that has a device when the PC starts is a second USB
  # machine's, which stays on whatever becomes of the first
  # (peripherals-online.nix).
  peripherals-online = run ./peripherals-online.nix;
  # The network and files machines under load: downloads, DNS and
  # nmcli through the network machine, schizo mode cutting the host
  # off, the machine destroyed and started again; drives copied to
  # and ejected from the files machine (service-machines.nix).
  service-machines = run ./service-machines.nix;
  # A network card the IOMMU gives to the network machine, and one plugged in
  # later that the host keeps, both in what Settings asks (network-cards.nix).
  network-cards = run ./network-cards.nix;
  # Whether the PC is online, without a card too (online.nix).
  online = import ./online.nix { inherit pkgs; };
  # A printer on the network, found and printed to through the network machine
  # (network-printers.nix).
  network-printers = run ./network-printers.nix;
  # The PC's second disk and an SD card in Files, opened in the files machine
  # and never mounted by the host (files-drives.nix).
  files-drives = run (import ./files-drives.nix { inherit common; });
  # No QEMU is root, and the OS's machines still read the host's folders they
  # are handed, and the disks an older LosOS left them (qemu-user.nix).
  qemu-user = run ./qemu-user.nix;
  # A machine that its unit runs: a user of its own, nothing it
  # does not need, and an address nobody else gets (unit-machine.nix).
  unit-machine = run ./unit-machine.nix;
  # The machines people make: what an administrator's programs may do to them,
  # what takes the password, and how each one's QEMU is confined
  # (machine-keeper.nix).
  machine-keeper = run ./machine-keeper.nix;
  # The portal machine: a host app's request starts it, an app in
  # another machine gets a copy of the file picked for it and saves
  # it back to the host, and it stops when idle (portal-machine.nix).
  portal-machine = run ./portal-machine.nix;
  # A Flatpak app opened by its launcher runs in a libkrun machine of
  # its own, and what the Flatpak machine had comes to the host once, after
  # an offline sign-in too (flatpak-apps.nix).
  flatpak-apps = run ./flatpak-apps.nix;
  # The same app with no machine around it: what Flatpak's sandbox refuses
  # (flatpak-sandbox.nix).
  flatpak-sandbox = run ./flatpak-sandbox.nix;
  # The handbook opens in Danube, in Danube's machine, from the pages on that
  # machine's disc (handbook.nix).
  handbook = run ./handbook.nix;
  # The question before it opens one of the person's folders
  # (flatpak-folders.nix).
  flatpak-folders = run ./flatpak-folders.nix;
  # Packages, each opened in its own system (packages.nix).
  packages = run ./packages.nix;
  # A file opens in the right app of the right system, and what is saved
  # there comes back (router.nix).
  router = run ./router.nix;
  # Flathub and FlatPark remotes at boot, Flathub first, catalogues apart
  # (flatpak.nix).
  flatpak-remotes = run ./flatpak-remotes.nix;
  # The LosOS remote at higher priority than Flathub, derisk system-wide.
  flatpak-losos = run ./flatpak-losos.nix;
  # A person's install of an image that is not where its list is
  # (patches/flatpak-oci-registry.patch).
  flatpak-registry = run ./flatpak-registry.nix;
  # What a lososd plugin finds out about derisk's Flatpak before anything of it
  # runs as root (derisk-files.nix).
  derisk-files = run ./derisk-files.nix;
  # The LosOS app installs itself, stays, and syncs into the person's home.
  losos-app = run ./losos-app.nix;
  # What an exception for one app can say (flatpak/exceptions.nix).
  flatpak-exceptions = import ./flatpak-exceptions.nix { inherit pkgs; };
  # What the preloaded allocator changes in lookups (flatpak/hardened-malloc.c).
  flatpak-allocator = import ./flatpak-allocator.nix { inherit pkgs; };
  # Engines that do without machine code (flatpak/no-jit.c).
  flatpak-no-jit = import ./flatpak-no-jit.nix { inherit pkgs; };
  # What the Store is told of each app (flatpak/app-results-script.nix).
  flatpak-app-results = import ./flatpak-app-results.nix { inherit pkgs; };
  flatpak-leave-offline = import ./flatpak-leave-offline.nix { inherit pkgs; };
  flatpak-leave-machine = run ./flatpak-leave-machine.nix;
  # The games machine's template lists both launchers, so the palette
  # offers them before the machine has ever run (games-machine.nix).
  games-machine = pkgs.runCommand "losos-games-machine-apps" { } ''
    apps=${templates}/share/losos/machines/losos-games.apps
    grep -qxP 'losos-epic\tEpic Games Launcher' "$apps"
    grep -qP '^com\.heroicgameslauncher\.hgl\tHeroic Games Launcher$' "$apps"
    touch $out
  '';
  # The gaming machine without a card to give it: the card refused
  # for want of an IOMMU, a boot that carries on, and a definition
  # the machines' keeper takes with nothing on it that says virtual
  # machine (gaming.nix).
  gaming = run ./gaming.nix;
}
