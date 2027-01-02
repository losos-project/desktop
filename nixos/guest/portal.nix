# The portal machine, sys-portal (docs/portal-machine.md): where the
# dialogs of the desktop's portals run, picking a file, saying yes to an
# app, framing a screenshot, for the host's apps and every machine's.
# derisk's portal and Files, its file picker, parse what is in a person's
# files, names, folders and pictures, and here that happens in a machine
# with no network card and nothing that lasts past its next start.
#
# A service machine (service.nix), booted from the host's store with the PC.
# It runs for the person whose session is in front. Once they sign in, the
# host's relay (losos-portal relay) says who they are on a 9p share, `person`,
# and hands it their home and their drives' mount point over virtiofs. They are
# at the same paths as on the host, so a file picked here is the file the host
# has. The machine makes the account to match, with the same uid, and keeps a
# session for it, whose user manager runs:
#
#  - waypipe, which carries the dialogs' windows to the desktop over vsock,
#    as every machine's;
#  - `losos-portal serve`, which takes the relay's requests and puts them
#    to derisk's portal backend on the session bus;
#  - `losos-portal agent`, the two things of the derisk session's agent
#    socket derisk's portal asks for, a screenshot and a question to the
#    person, through the relay.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  person = "/run/losos-portal-person";

  # The account, made from the host's line `name:uid:gid:gecos:home` once the
  # last of the person's folders is here. Logind then starts their user
  # manager, as for anyone who lingers.
  makePerson = pkgs.writeShellScript "losos-portal-person" ''
    set -eu
    PATH=${
      lib.makeBinPath [
        pkgs.coreutils
        pkgs.util-linux
        pkgs.gnugrep
        config.systemd.package
      ]
    }
    # Nothing tells of a folder's coming but the kernel's list. Nobody has
    # signed in to the PC until then.
    until grep -qsx media /sys/fs/virtiofs/*/tag; do sleep 0.5; done
    mkdir -p ${person}
    mount -t 9p -o ro,trans=virtio,version=9p2000.L person ${person}
    IFS=: read -r name uid gid gecos home < ${person}/person
    # The host wrote it, but nothing here takes a name or path on trust.
    echo "$name" | grep -Eq '^[a-z_][a-z0-9_-]{0,31}$'
    echo "$uid$gid" | grep -Eq '^[0-9]+$'
    [ "$uid" -ge 1000 ] && [ "$uid" -lt 4294967294 ]
    case "$home" in /home/*) ;; *) exit 1 ;; esac
    grep -q "^[^:]*:[^:]*:$gid:" /etc/group || echo "$name:x:$gid:" >> /etc/group
    echo "$name:x:$uid:$gid:$gecos:$home:/run/current-system/sw/bin/nologin" >> /etc/passwd
    echo "$name:!*:1::::::" >> /etc/shadow
    mkdir -p "$home" "/run/media/$name"
    mount -t virtiofs home "$home"
    mount -t virtiofs media "/run/media/$name"
    loginctl enable-linger "$name"
  '';
in
{
  # The host's fonts: the dialogs list files named in every script.
  imports = [ ../modules/fonts.nix ];

  boot.kernelModules = [
    "virtiofs"
    "vmw_vsock_virtio_transport"
  ];

  systemd.services.losos-portal-person = {
    description = "Make the account of the person the portals are for";
    wantedBy = [ "multi-user.target" ];
    after = [ "systemd-logind.service" ];
    serviceConfig = {
      # The machine has booted without them.
      Type = "exec";
      ExecStart = makePerson;
      RemainAfterExit = true;
    };
  };

  # derisk's dialogs come from its Flatpak when the computer's session does
  # (modules/derisk-from-flatpak.nix).
  fileSystems =
    lib.mapAttrs
      (_: tag: {
        device = tag;
        fsType = "9p";
        options = [
          "ro"
          "nofail"
          "trans=virtio"
          "version=9p2000.L"
          "msize=1048576"
          "cache=loose"
        ];
      })
      {
        "/app" = "derisk-files";
        "/run/losos-derisk" = "derisk-used";
      };
  systemd.user.services.xdg-desktop-portal-derisk.serviceConfig.ExecStart = [
    ""
    "${import ../modules/derisk-run.nix { inherit lib pkgs; }} --watch xdg-desktop-portal-derisk"
  ];

  services.dbus.enable = true;
  # The backend the requests go to, which D-Bus starts on the first one.
  services.dbus.packages = [ pkgs.derisk ];
  systemd.packages = [ pkgs.derisk ];
  environment.systemPackages = [
    pkgs.derisk
    pkgs.losos-portal
    pkgs.papirus-icon-theme
    pkgs.adwaita-icon-theme
  ];
  # A dialog that lists files draws the icon of each one's type. The minimal
  # profile (service.nix) leaves out the icons and the MIME types that say
  # which.
  xdg.icons.enable = true;
  xdg.mime.enable = true;
  # Mesa's software renderers: derisk's dialogs draw with Vulkan, and the
  # machine has no GPU.
  hardware.graphics.enable = true;

  systemd.user.settings.Manager.DefaultEnvironment =
    "WAYLAND_DISPLAY=wayland-0 XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=derisk";

  # The dialogs' windows, to the desktop, as in every machine
  # (common.nix).
  systemd.user.services.waypipe = {
    description = "Show the portals' dialogs on the host's desktop";
    wantedBy = [ "default.target" ];
    serviceConfig = {
      ExecStart = lib.escapeShellArgs [
        (lib.getExe pkgs.waypipe)
        "--vsock"
        "--socket"
        "2:7350"
        "--no-gpu"
        "--display"
        "wayland-0"
        "server"
        "--"
        "${pkgs.coreutils}/bin/sleep"
        "infinity"
      ];
      Restart = "always";
    };
  };

  systemd.user.services.losos-portal-serve = {
    description = "Take the portal requests the host's relay passes on";
    wantedBy = [ "default.target" ];
    after = [ "waypipe.service" ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-portal} serve";
      Restart = "always";
    };
  };

  systemd.user.services.losos-portal-agent = {
    description = "Screenshots from the host's session for derisk's portal";
    wantedBy = [ "default.target" ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-portal} agent";
      Restart = "always";
    };
  };
}
