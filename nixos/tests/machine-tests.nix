# The VM tests of the service, app and games machines and of what crosses into
# them, for ./default.nix. ./libvirt-tests.nix has the ones on libvirt itself.
{ pkgs, templates }:

let
  run = pkgs.testers.runNixOSTest;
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
  # The network and files machines under load: downloads, DNS and
  # nmcli through the network machine, schizo mode cutting the host
  # off, the machine destroyed and started again; drives copied to
  # and ejected from the files machine (service-machines.nix).
  service-machines = run ./service-machines.nix;
  # No QEMU is root, and the OS's machines still read the host's folders they
  # are handed, and the disks an older LosOS left them (qemu-user.nix).
  qemu-user = run ./qemu-user.nix;
  # A machine that its unit runs without libvirt: a user of its own, nothing it
  # does not need, and an address nobody else gets (unit-machine.nix).
  unit-machine = run ./unit-machine.nix;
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
  # The question before it opens one of the person's folders
  # (flatpak-folders.nix).
  flatpak-folders = run ./flatpak-folders.nix;
  # Flathub and FlatPark remotes at boot, Flathub first, catalogues apart
  # (flatpak.nix).
  flatpak-remotes = run ./flatpak-remotes.nix;
  # The LosOS remote at higher priority than Flathub, derisk system-wide.
  flatpak-losos = run ./flatpak-losos.nix;
  # What an exception for one app can say (flatpak/exceptions.nix).
  flatpak-exceptions = import ./flatpak-exceptions.nix { inherit pkgs; };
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
  # libvirt's schema accepts with nothing on it that says virtual
  # machine (gaming.nix).
  gaming = run ./gaming.nix;
}
