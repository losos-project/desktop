# Windows app support (docs/windows-apps.md): Windows apps as windows of
# their own on the desktop. Each person who opens it gets a Windows of
# their own, which sets itself up the first time
# (nixos/pkgs/windows-app-support.nix) and runs in a rootless Podman
# container of theirs: dockur/windows, a QEMU with KVM. Inside it
# windows-app-server sends each app's window to app-windows here
# (docs/app-windows.md).
#
# WinApps did this before, against a Windows machine a person installed
# themselves from the Windows tools CD and then described to it by hand.
# Here Windows installs itself, so nothing is described.
#
# Windows is x86-64 only here.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  podman = config.virtualisation.podman.package;

  # `podman` for everyone, which runs the real one for anyone but root. A
  # container of root's would run with the whole system's privilege, so
  # here there are none: Podman is rootless only.
  # Root inside a person's own rootless namespace, which Podman becomes as
  # it works, has a uid_map of its own and is let through; Podman re-runs
  # itself by its real path in any case.
  rootlessPodman = pkgs.writeShellScriptBin "podman" ''
    if [ "$EUID" = 0 ] && [ "$(${pkgs.coreutils}/bin/tr -s ' ' < /proc/self/uid_map)" = " 0 0 4294967295" ]; then
      echo "podman: containers here are rootless only; run podman as the person whose containers they are" >&2
      exit 125
    fi
    exec ${podman}/bin/podman "$@"
  '';

  # systemd-homed's range, from which every person here gets their UID
  # (accounts.nix).
  homedUids = lib.range 60001 60513;

  # A rootless container maps its root and every other user inside onto
  # the person's subordinate IDs, which /etc/subuid and /etc/subgid list.
  # NixOS writes them for the users it makes, but nobody here is one of
  # those: people are homed's, made after the image was built. shadow's
  # newuidmap and Podman both find a person's range by UID as well as by
  # name, so each of homed's UIDs gets 65536 IDs of its own, from 100000
  # up, as NixOS gives its own users, whether or not anyone has that UID.
  subordinateIds = lib.concatMapStrings (
    uid: "${toString uid}:${toString (100000 + (uid - 60001) * 65536)}:65536\n"
  ) homedUids;

in
{
  environment.systemPackages = [
    pkgs.windows-app-support
    # Ahead of Podman's own `podman` (above).
    (lib.hiPrio rootlessPodman)
  ];

  # Podman, rootless: each person's Windows is their own container, with
  # their own image store in their home. Docker's group would make everyone
  # in it root, so there is only Podman, which the app and its setup run
  # with podman-compose (nixos/pkgs/windows-app-support.nix).
  virtualisation.podman.enable = true;
  # Nor root's Podman API, whose socket NixOS opens to the podman group: a
  # rootful daemon by another name. Each person's own socket stays.
  systemd.sockets.podman.wantedBy = lib.mkForce [ ];
  # Files of their own rather than NixOS's symlinks into /etc/static:
  # newuidmap and newgidmap open them without following a link, and refuse.
  environment.etc.subuid = {
    text = subordinateIds;
    mode = "0644";
  };
  environment.etc.subgid = {
    text = subordinateIds;
    mode = "0644";
  };

  # The setup, as each person's own unit, which the app starts when its
  # person has no Windows yet and which carries on while the app is closed:
  # Windows downloads and installs itself for most of an hour. Podman and
  # newuidmap come from the user manager's PATH, which NixOS's default one
  # for a unit would hide.
  systemd.user.services.windows-app-support-setup = {
    description = "Set up Windows for Windows app support";
    wants = [ "losos-stay-awake@windows-app-support-setup.service" ];
    enableDefaultPath = false;
    serviceConfig = {
      Type = "exec";
      ExecStart = lib.getExe pkgs.windows-app-support.setup;
    };
    # A setup that ends by itself is through or gave up, and said so. One
    # that is killed was cut off by a restart or by signing out, and its
    # note stays for the resume unit (losos-app-support, places.rs).
    postStop = ''
      [ "$EXIT_CODE" = killed ] ||
        ${pkgs.coreutils}/bin/rm -f "''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support/unfinished"
    '';
  };

  # Goes on with a first setup that was cut off, at the next sign-in. Podman
  # restarts a container that failed, but starts none again after the PC, and
  # nobody lingers here: homed takes the home away as they sign out.
  systemd.user.services.windows-app-support-resume = {
    description = "Go on setting up Windows";
    wantedBy = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
    unitConfig.ConditionPathExists = "%S/windows-app-support/unfinished";
    enableDefaultPath = false;
    serviceConfig = {
      Type = "oneshot";
      # It starts the container itself, so its screen loses its port here.
      ExecStartPre = "-${lib.getExe pkgs.losos-container-close} windows-app-support Windows";
      ExecStart = "${lib.getExe pkgs.losos-app-support} windows resume";
    };
  };
}
