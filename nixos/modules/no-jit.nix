# No service makes machine code while it runs, unless it is named here
# (docs/jit.md). Apps are Flatpak's part (flatpak-hardened.nix), and may if
# they are browsers or have Java or Electron.
#
# It is a drop-in for every service, so one that a package or the image gets
# later has it too. What a service starts inherits it and can't undo it. The
# exceptions are therefore above all those that start programs for a person.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.jit;

  names =
    what:
    lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      example = [ "app-" ];
      description = ''
        ${what}, without `.service`. One that ends in a dash stands for all
        whose names begin so.
      '';
    };

  rule =
    answer:
    pkgs.writeText "losos-jit.conf" ''
      [Service]
      MemoryDenyWriteExecute=${answer}
    '';
  # systemd reads the one file of this name that is most about the service.
  file = service: "${service}.service.d/losos-jit.conf";
  files =
    kind: exceptions:
    {
      "etc/systemd/${kind}/service.d/losos-jit.conf" = rule "yes";
    }
    // lib.listToAttrs (
      map (name: lib.nameValuePair "etc/systemd/${kind}/${file name}" (rule "no")) exceptions
    );

  # Without KVM, QEMU translates a machine's code and runs the result. The
  # kernel lists neither flag where the firmware has switched it off.
  emulators = pkgs.writeShellScript "losos-emulators-generator" ''
    PATH=${
      lib.makeBinPath [
        pkgs.coreutils
        pkgs.gnugrep
      ]
    }
    ! grep -qwE 'vmx|svm' /proc/cpuinfo || exit 0
    ${lib.concatMapStrings (name: ''
      mkdir -p "$1/${dirOf (file name)}"
      ln -s ${rule "no"} "$1/${file name}"
    '') cfg.emulators}
  '';
in
{
  options.losos.jit = {
    services = names "The system's services that may make machine code while they run";
    userServices = names "A person's services that may";
    emulators = names "The system's services that may on a computer without KVM, as they run QEMU";
  };

  config = {
    losos.jit = {
      services = [
        # Where a person's programs come from: their own systemd, a login on
        # the text console or in the desktop, and a root shell.
        "user@"
        "getty@"
        "serial-getty@"
        "container-getty@"
        "console-getty"
        "emergency"
        "rescue"
        "debug-shell"
        "run-"
        "podman"
        # These draw, and without a graphics card, or where the desktop is
        # set to leave it alone, Mesa does that with machine code.
        "derisk-display-manager"
        "derisk-setup"
      ];
      emulators = [
        "losos-machine@"
        "losos-service-machine-"
        "losos-disposable-"
      ];
      userServices = [
        # These start apps, or commands on the computer for one.
        "app-"
        "dbus-"
        "run-"
        "flatpak-portal"
        "flatpak-session-helper"
        "losos-packages"
        "losos-router-files@"
        "losos-terminal"
        "podman"
        "xdg-desktop-portal"
        # These draw, as above.
        "gcr-prompter"
        "gpg-agent"
        "xdg-desktop-portal-derisk"
        "xdg-desktop-portal-gtk"
        "xdg-desktop-portal-wlr"
        "xwayland-satellite"
        # Other systems, some of which are always emulated.
        "android-app-support"
        "android-app-support-"
        "apple-system-setup@"
        "apple-system@"
        "linux-system-setup@"
        "linux-system@"
        "losos-guest-sleep"
        "losos-windows-card"
        "macos-app-support-"
        "puredarwin"
        "windows-app-support-"
        # A person's systemd can only forbid it together with setuid
        # programs, and these start fusermount3 or pkexec.
        "gamemoded"
        "losos-folders"
        "xdg-document-portal"
      ];
    };

    systemd.packages = [
      (pkgs.linkFarm "losos-no-jit" (
        files "system" cfg.services // files "user" cfg.userServices
      ))
    ];
    systemd.generators.losos-emulators = emulators;
  };
}
