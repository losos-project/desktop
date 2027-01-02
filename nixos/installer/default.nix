# The installer's live system: a kernel, systemd, NetworkManager and
# `derisk installer` as the session on tty1. installer.nix in the OS evaluates
# this and passes in, as `losos`, what to install and from where; iso.nix
# turns it into the ISO.
#
# derisk draws the pages and joins networks; `losos-installer serve`, its
# child, offers the disks and runs repart and sysupdate. Nothing else of the
# desktop is here: no display manager, no apps, no user. NetworkManager runs
# DHCP on every wired port that has a cable, and derisk joins Wi-Fi through
# it with nmcli, as first-boot setup does on the installed system
# (modules/network.nix).
{
  config,
  pkgs,
  modulesPath,
  losos,
  ...
}:

{
  imports = [
    "${modulesPath}/profiles/minimal.nix"
    ./iso.nix
    # `derisk installer` on tty1, the backend it starts, and a disk that
    # holds a release to install from.
    ./session.nix
    ./backend.nix
    ./release-disk.nix
    # The installed system's boot screen, which reads "LosOS Desktop
    # installer is starting" here.
    ../modules/splash.nix
    # Its generation, so that an old stick can be refused later.
    ../modules/uki-sbat.nix
    ../modules/branding.nix
    # NVIDIA open and the rest of losos-hardware's rules, as on the
    # installed system (docs/drivers.md).
    ./drivers.nix
    # Mesa and the fonts, for derisk.
    ./drawing.nix
    ./livepatch.nix
    # LosOS's layout, when the OS has the switch on.
    ./stateless.nix
    ./release-key.nix
    # Not update-source.nix: its socket streams over one connection, and the
    # backend reads the channel's index (`--index`, session.nix) and uses aria2.
  ];

  system.stateVersion = "26.05";

  # It looks like the OS it installs.
  losos.branding = losos.brand;

  system.image = {
    id = "losos-installer";
    inherit (losos) version;
  };
  system.nixos = {
    distroId = "losos-installer";
    distroName = "${config.losos.branding.name} installer";
  };

  boot = {
    # Limine on the medium starts the UKI (iso.nix), from limine.conf on
    # the medium; NixOS's GRUB module, which installs GRUB on a disk and
    # writes a GRUB menu there, has no disk here to do that on.
    loader.grub.enable = false;
    # How quiet the boot is, so nothing writes over the splash before the
    # installer takes the screen, is splash.nix's, as on the installed
    # system.
  };

  # Every storage controller and USB host in the initrd, so the medium is found
  # wherever it is plugged in, and every network driver.
  hardware.enableAllHardware = true;

  # hardware.firmware and redistributable firmware are set in drivers.nix
  # after nvidia.nix, so the ISO keeps linux-firmware plus NVIDIA GSP without
  # pulling in nixpkgs' full redistributable-firmware tree.

  # The same choices as the OS (boot.nix): no Nix on the system, /etc as an
  # overlay, users from systemd-sysusers. Here they also keep perl out of a
  # system that never changes after it boots.
  nix.enable = false;
  system.switch.enable = false;
  system.etc.overlay = {
    enable = true;
    mutable = true;
  };
  systemd.sysusers.enable = true;
  users.mutableUsers = false;

  # tty2 and onwards log root in without a password, for nmcli and anything
  # else the installer does not cover. The machine is in front of whoever booted it,
  # and the installer that already runs on tty1 can erase any disk.
  services.getty.autologinUser = "root";
  users.allowNoPasswordLogin = true;
  systemd.services."getty@tty1".enable = false;
  systemd.services."autovt@tty1".enable = false;

  networking = {
    hostName = "losos-installer";
    # NixOS's defaults: a cable that is plugged in, at boot or later, gets an
    # address with nothing asked, and the installer goes straight on to the
    # disks. With a cable and Wi-Fi both up, the cable's lower route metric
    # wins, so the image comes down the cable.
    networkmanager.enable = true;

    # Nothing listens: no SSH, and resolved is told below not to answer on
    # the local network. A packet filter would guard no port.
    firewall.enable = false;
  };

  # Nothing here waits for the network: the installer watches for it, and a
  # machine with neither a cable nor Wi-Fi in range must still reach it.
  systemd.services.NetworkManager-wait-online.enable = false;

  # NixOS's default, made explicit: NetworkManager hands each link's DNS to
  # resolved, as on the installed system.
  services.resolved.enable = true;
  services.resolved.settings.Resolve = {
    LLMNR = false;
    MulticastDNS = false;
  };

  # What the backend reaches GitHub's API and the channel's index with
  # (src/losos-installer/src/github.rs); aria2 fetches the files themselves.
  # In the system profile rather than the service's `path`: the service
  # opens a PAM session, and pam_env sets PATH back to the profile's, so
  # `path` never reaches the backend. NixOS
  # lists curl by default; naming it keeps the installer working if that
  # default goes.
  environment.systemPackages = [
    pkgs.curl
  ];

  # The release signing key: sysupdate verifies SHA256SUMS.gpg here exactly
  # as it does on the installed system, under the name systemd 261's
  # systemd-pull reads (modules/update.nix).
  environment.etc."systemd/import-pubring.pgp".source = losos.pubring;

  # A power-key event used to go straight through logind's default
  # HandlePowerKey=poweroff, with no confirmation and no shutdown inhibitor
  # held by the installer. In a VM that is its host's
  # Shut Down, and on hardware it is the power button: either could land in
  # the middle of sysupdate's flashing phase and cut the machine off. The
  # installer's only power action is the explicit one in the UI after it has
  # finished, so hardware keys have nothing to do here.
  services.logind.settings.Login = {
    HandlePowerKey = "ignore";
    HandlePowerKeyLongPress = "ignore";
    HandleRebootKey = "ignore";
    HandleRebootKeyLongPress = "ignore";
  };
}
