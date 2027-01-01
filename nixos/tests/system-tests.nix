# The VM tests of the desktop's own parts (administration, sound, power, the terminal,
# Enhanced Assistance and the network's privacy), for ./default.nix.
{ pkgs, common }:

let
  run = import ./run.nix { inherit pkgs common; };
in
{
  # No service makes machine code while it runs, but for those that start a
  # person's programs (no-jit.nix).
  no-jit = run ./no-jit.nix;
  # losos-system asks for a password, and losos-vpn works, without root.
  admin-call = run (import ./admin-call.nix { inherit common; });
  # Driver choice from facter's report (hardware.nix, nvidia.nix).
  hardware = run (import ./hardware.nix { inherit common; });
  # hibernate is gone with hibernate.nix: the locked-down kernel
  # refuses to hibernate (kernel-hardening.nix).
  # The start-up sound plays, and backwards at shutdown (boot-sound.nix).
  boot-sound = run ./boot-sound.nix;
  # Encrypted DNS: names over HTTPS and no plain query leaving while
  # it is on, failing closed when the server is gone (adblock.nix).
  encrypted-dns = run ./encrypted-dns.nix;
  # Schizo mode: the kill switch before the network, the host's,
  # its names' and a machine's connections through the Tor gateway
  # to a Tor network of the test's own, and nothing out with the
  # gateway down (schizo.nix).
  schizo = run ./schizo.nix;
  # The same with the network machine between the host and the gateway, as
  # the image has it, and the card left to the host, as in most virtual
  # machines (network-machine.nix).
  schizo-network-machine = run ./schizo-network-machine.nix;
  # derisk-terminal draws in software with no GPU and through GL when
  # asked, and both show its text and Nerd Font icons (terminal.nix).
  terminal = run ./terminal.nix;
  # Its shells are in a container, and the listed commands come out of it.
  terminal-container = run ./terminal-container.nix;
  # Focus mode as a game turns it on: gamemoderun in a session freezes
  # the background slices and stops what focus stops, and the game
  # exiting or its player logging out undoes it (focus.nix).
  focus = run ./focus.nix;
  # Power saving on battery: the unit a boot on battery would run
  # takes a machine through battery and back through AC, and every
  # setting powertop changed is back as it was (power.nix).
  power = run ./power.nix;
  # A laptop's notch is found with one picture search and read by derisk,
  # and a desktop computer's model is not searched for (notch.nix).
  notch = run ./notch.nix;
  # A phone is found, paired and answered, and locks the session (phones.nix).
  phones = run ./phones.nix;
  # A USB printer's queue keeps its name from one time it is plugged in to the
  # next, and a printer on the network is found and added (printers.nix).
  printers = run ./printers.nix;
  # An idle PC locks, but suspends only after a guest's setup.
  stay-awake = run ./stay-awake.nix;
  # derisk starts from its Flatpak, and from the image's copy when that is
  # missing, older or broken (derisk-from-flatpak.nix).
  derisk-from-flatpak = run ./derisk-from-flatpak.nix;
  # derisk's picker of an area opens without a graphics card.
  portal-picker = run ./portal-picker.nix;
  # Enhanced Assistance in a derisk session: typed and spoken requests, Stop in
  # the middle of one, and guide mode refusing input (enhanced-assistance.nix).
  enhanced-assistance = run ./enhanced-assistance.nix;
}
