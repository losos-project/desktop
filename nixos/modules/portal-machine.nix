# The portal machine, sys-portal (docs/portal-machine.md): the dialogs of
# the desktop's portals, which every app asks for to open a file, to be
# let do something or to take a screenshot, run in a machine of their own
# (nixos/guest/portal.nix), for the host's apps and every machine's alike,
# as Qubes keeps its file dialogs out of dom0.
#
#  - losos-portal-relay.service, the host's relay, is the one way to it: it
#    takes requests from the host's apps on a socket and from machines over
#    vsock, knows which machine asks from its vsock address, hands the
#    portal machine the folders of the person in front, and passes on the
#    files picked for a machine, only those.
#  - `losos-portal forward`, on the session bus here and in every machine
#    (guest/common.nix), is xdg-desktop-portal's backend for those portals,
#    `losos`, and hands each request to the relay.
#
# It starts with the PC and stays up, so that a dialog never waits for it to
# boot: an app gives up sooner, or looks broken. Nobody's home is open then, so
# it starts with nobody's folders, and is handed those of whoever signs in.
# The portals with no dialog (the theme, which apps run, screen sharing's
# chooser) stay on the host. So do plain questions: the session asks those in
# its own prompt, a machine's as well.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  name = "sys-portal";
  cid = 4104;
  cfg = config.losos.machines.portal;

  # What virtiofsd serves it of the person %i, by tag, and where. Each folder
  # has a socket of its own that only this machine's user may open.
  shares = {
    home = "/home/%i";
    media = "/run/media/%i";
  };
  socket = tag: "/run/losos-service-machines/${name}/${tag}.sock";
  machineUnit = "losos-service-machine-${name}.service";
in
{
  options.losos.machines.portal = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Whether the portals' dialogs run in the portal machine.";
    };
    boot = lib.mkOption {
      type = lib.types.ints.positive;
      default = 120;
      description = "Seconds a request waits for the portal machine to boot.";
    };
  };

  config = lib.mkIf cfg.enable {
    losos.serviceMachines.${name} = {
      module = ../guest/portal.nix;
      title = "The portal machine";
      # derisk's dialogs, drawn in software; the balloon gives back what
      # they do not use.
      memory = 768;
      cpus = 2;
      inherit cid;
      # Nothing it does needs a network, so it has none, and it keeps nothing.
      folders = {
        # Who the person is, which the relay writes before it hands it their
        # folders.
        person = "/run/losos-portal/person";
        # derisk's Flatpak, and whether it is in use
        # (derisk-from-flatpak.nix).
        derisk-files = "/app";
        derisk-used = "/run/losos-derisk";
      };
      # The person's, from the units below.
      takesFolders = true;
      # Or signing out, and shutting down the PC, waits up to a minute for it.
      asksToStop = false;
    };

    # All are there when they are empty too, without a Flatpak or a person: a
    # machine does not start without the folders it is given.
    systemd.tmpfiles.settings.losos-portal = {
      "/app".d = { };
      "/run/losos-derisk".d = { };
      "/run/losos-portal".d = { };
      "/run/losos-portal/person".d = { };
    };

    # virtiofsd runs as the person, for as long as the machine is theirs: what
    # the machine asks for, the kernel lets it have as them. The relay starts
    # the sockets, and QEMU's connection starts the rest.
    systemd.sockets = lib.mapAttrs' (
      tag: folder:
      lib.nameValuePair "losos-portal-${tag}@" {
        description = "${folder}, for the portal machine";
        partOf = [ machineUnit ];
        socketConfig = {
          ListenStream = socket tag;
          SocketUser = "losos-vm-${name}";
          SocketMode = "0600";
          RemoveOnStop = true;
        };
      }
    ) shares;

    systemd.services =
      lib.mapAttrs' (
        tag: folder:
        lib.nameValuePair "losos-portal-${tag}@" {
          description = "Serve ${folder} to the portal machine";
          partOf = [ machineUnit ];
          # So it stops after the machine, and answers it until then.
          before = [ machineUnit ];
          serviceConfig = {
            # The unit is its sandbox: it has the folder and what every
            # account may read of the system, and none of root's rights.
            ExecStart = "${lib.getExe pkgs.virtiofsd} --fd=3 --shared-dir=${folder} --sandbox=none";
            User = "%i";
            BindPaths = folder;
            ProtectHome = "tmpfs";
            ProtectSystem = "strict";
            CapabilityBoundingSet = "";
            NoNewPrivileges = true;
            PrivateDevices = true;
            PrivateNetwork = true;
            PrivateTmp = true;
            ProtectProc = "invisible";
            ProtectKernelTunables = true;
            ProtectControlGroups = true;
            RestrictAddressFamilies = [ "AF_UNIX" ];
            RestrictNamespaces = true;
            RestrictSUIDSGID = true;
            LimitNOFILE = 1048576;
          };
        }
      ) shares
      // {
        # The relay starts this one once it runs. The machine holds up nothing:
        # it comes after the login screen, with derisk's Flatpak in place.
        # Without KVM it would take the processor for many minutes, so there
        # the first request starts it.
        losos-portal-early = {
          description = "Start the portal machine before anyone asks for it";
          after = [ "display-manager.service" ];
          unitConfig.ConditionPathExists = "/sys/class/misc/kvm";
          serviceConfig = {
            Type = "oneshot";
            ExecStart = "${config.systemd.package}/bin/systemctl start ${machineUnit}";
          };
        };
        losos-portal-relay = {
          description = "Pass portal requests to the portal machine";
          wantedBy = [ "multi-user.target" ];
          path = [
            config.systemd.package
            pkgs.gnutar
          ];
          serviceConfig = {
            ExecStart = "${lib.getExe pkgs.losos-portal} relay --machine ${name} --boot ${toString cfg.boot}";
            Restart = "on-failure";
            RuntimeDirectory = "losos-portal";
            RuntimeDirectoryMode = "0755";
            # The grants outlive a restart of the relay, not of the host.
            RuntimeDirectoryPreserve = true;
            # Every machine can reach it. It keeps nothing large: files pass
            # through in pieces.
            MemoryMax = "512M";
          };
        };
      };

    # The host's apps reach it through the backend here.
    losos.portalBackend.enable = true;
    xdg.portal.config.derisk = {
      # derisk's own derisk-portals.conf, but for the portals whose
      # dialogs are the machine's. GTK's has the ones without a dialog.
      default = [ "gtk" ];
      "org.freedesktop.impl.portal.Settings" = [
        "derisk"
        "gtk"
      ];
      "org.freedesktop.impl.portal.Background" = [ "derisk" ];
      "org.freedesktop.impl.portal.Inhibit" = [ "derisk" ];
      "org.freedesktop.impl.portal.AppChooser" = [ "derisk" ];
      "org.freedesktop.impl.portal.DynamicLauncher" = [ "derisk" ];
      # Here, and not in the machine: the printers are the host's.
      "org.freedesktop.impl.portal.Print" = [ "derisk" ];
      "org.freedesktop.impl.portal.ScreenCast" = [ "wlr" ];
      "org.freedesktop.impl.portal.FileChooser" = [ "losos" ];
      "org.freedesktop.impl.portal.Access" = [ "derisk" ];
      "org.freedesktop.impl.portal.Account" = [ "derisk" ];
      "org.freedesktop.impl.portal.Screenshot" = [ "losos" ];
      "org.freedesktop.impl.portal.Wallpaper" = [ "losos" ];
    };
  };
}
