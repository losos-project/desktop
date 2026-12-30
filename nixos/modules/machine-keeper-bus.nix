# What the system bus and polkit are told of org.losos.Machines
# (machine-keeper.nix).
{ lib, pkgs, ... }:

let
  name = "org.losos.Machines";
  bus = pkgs.writeTextDir "share/dbus-1/system.d/${name}.conf" ''
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
     "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
    <!-- Everyone may ask: the service asks polkit about each of them. -->
    <busconfig>
      <policy user="root">
        <allow own="${name}"/>
      </policy>
      <policy context="default">
        <allow send_destination="${name}"/>
      </policy>
    </busconfig>
  '';
  start = pkgs.writeTextDir "share/dbus-1/system-services/${name}.service" ''
    [D-BUS Service]
    Name=${name}
    Exec=${lib.getExe pkgs.losos-machine-keeper} serve
    User=root
    SystemdService=losos-machine-keeper.service
  '';
  actions = pkgs.writeTextDir "share/polkit-1/actions/org.losos.machines.policy" ''
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE policyconfig PUBLIC "-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN"
     "http://www.freedesktop.org/software/polkit/policyconfig-1.dtd">
    <policyconfig>
      <vendor>LosOS</vendor>
      <action id="org.losos.machines.manage">
        <description>Manage the machines on this computer</description>
        <message>Authentication is required to manage the machines on this computer</message>
        <defaults>
          <allow_any>auth_admin</allow_any>
          <allow_inactive>auth_admin</allow_inactive>
          <allow_active>auth_admin_keep</allow_active>
        </defaults>
      </action>
      <action id="org.losos.machines.give-host">
        <description>Give a machine a part of this computer</description>
        <message>Authentication is required to give a machine a part of this computer</message>
        <defaults>
          <allow_any>auth_admin</allow_any>
          <allow_inactive>auth_admin</allow_inactive>
          <allow_active>auth_admin</allow_active>
        </defaults>
      </action>
    </policyconfig>
  '';
in
{
  services.dbus.packages = [
    bus
    start
  ];
  environment.systemPackages = [ actions ];
  environment.pathsToLink = [ "/share/polkit-1/actions" ];

  # An administrator's programs manage machines without asking: the desktop
  # does it many times a session. Accounts are systemd-homed's (accounts.nix),
  # so nobody could be put in a group of their own. The other action has no
  # such rule, and no answer to it is kept for the next time.
  security.polkit.extraConfig = ''
    polkit.addRule(function (action, subject) {
      if (action.id === "org.losos.machines.manage" && subject.isInGroup("wheel")) {
        return polkit.Result.YES;
      }
      return polkit.Result.NOT_HANDLED;
    });
  '';
}
