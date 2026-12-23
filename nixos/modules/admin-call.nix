# Commands an administrator runs as root after authenticating
# (docs/privileges.md): a socket, a service per connection and a polkit
# action for each. `losos-system` (system-control.nix) is the first choice
# and covers whatever starting a unit can do. This is for a command that
# also needs something from the person, such as the WireGuard file
# `losos-vpn set` reads.
#
# The image names each command here, and the verbs it may be run with; a
# caller picks one, and adds arguments and input but no program of their
# own. So this is no way to run anything else as root, which is why
# systemd-run and run0 are refused.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  calls = config.losos.adminCalls;
  action = name: "org.losos.admin-call.${name}";
  title = purpose: lib.toUpper (lib.substring 0 1 purpose) + lib.substring 1 (-1) purpose;

  # A polkit action a call, which asks as losos-system's do.
  actions = pkgs.writeTextDir "share/polkit-1/actions/org.losos.admin-call.policy" ''
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE policyconfig PUBLIC "-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN"
     "http://www.freedesktop.org/standards/PolicyKit/1/policyconfig.dtd">
    <policyconfig>
      <vendor>LosOS</vendor>
    ${
      lib.concatStrings (
        lib.mapAttrsToList (name: call: ''
          <action id="${action name}">
            <description>${lib.escapeXML (title call.purpose)}</description>
            <message>Authentication is required to ${lib.escapeXML call.purpose}</message>
            <defaults>
              <allow_any>auth_admin</allow_any>
              <allow_inactive>auth_admin</allow_inactive>
              <allow_active>auth_admin_keep</allow_active>
            </defaults>
          </action>
        '') calls
      )
    }</policyconfig>
  '';
in
{
  options.losos.adminCalls = lib.mkOption {
    default = { };
    description = ''
      Commands an administrator may run as root, by name, with
      `losos-admin-call call <name>`. Each gets the caller's arguments and
      standard input, and has to check both.
    '';
    type = lib.types.attrsOf (
      lib.types.submodule {
        options = {
          command = lib.mkOption {
            type = lib.types.str;
            description = "The program to run, by its full path.";
          };
          verbs = lib.mkOption {
            type = lib.types.nonEmptyListOf lib.types.str;
            default = [
              "set"
              "off"
            ];
            description = "The first arguments it may be run with.";
          };
          purpose = lib.mkOption {
            type = lib.types.str;
            example = "change the VPN";
            description = "What polkit's dialog says authentication is required to do.";
          };
          path = lib.mkOption {
            type = lib.types.listOf lib.types.package;
            default = [ ];
            description = "Packages whose programs it runs.";
          };
        };
      }
    );
  };

  config = lib.mkIf (calls != { }) {
    environment.systemPackages = [
      pkgs.losos-admin-call
      actions
    ];
    environment.pathsToLink = [ "/share/polkit-1/actions" ];
    security.polkit.enable = true;

    # Open to everyone, because polkit is the gate.
    systemd.sockets = lib.mapAttrs' (
      name: call:
      lib.nameValuePair "losos-admin-call-${name}" {
        description = title call.purpose;
        wantedBy = [ "sockets.target" ];
        socketConfig = {
          ListenStream = "/run/losos-admin-call/${name}.sock";
          SocketMode = "0666";
          Accept = true;
        };
      }
    ) calls;

    systemd.services = lib.mapAttrs' (
      name: call:
      lib.nameValuePair "losos-admin-call-${name}@" {
        description = title call.purpose;
        # pkcheck, which asks polkit about the caller.
        path = [ (lib.getBin config.security.polkit.package) ] ++ call.path;
        serviceConfig = {
          ExecStart = "${lib.getExe pkgs.losos-admin-call} serve ${action name} ${call.command} ${lib.escapeShellArgs call.verbs}";
          StandardInput = "socket";
          StandardOutput = "journal";
          StandardError = "journal";
          ProtectSystem = "full";
          ProtectHome = true;
          PrivateTmp = true;
          PrivateDevices = true;
          # The callers so far keep what they are given and start units.
          PrivateNetwork = true;
          NoNewPrivileges = true;
          ProtectKernelTunables = true;
          ProtectKernelModules = true;
          ProtectControlGroups = true;
          RestrictAddressFamilies = [ "AF_UNIX" ];
          SystemCallArchitectures = "native";
          LockPersonality = true;
          MemoryDenyWriteExecute = true;
          # Someone walking away from the dialog, or a machine that does not
          # start.
          RuntimeMaxSec = "10min";
        };
      }
    ) calls;
  };
}
