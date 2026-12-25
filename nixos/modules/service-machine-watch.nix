# The unit losos-service-machine-<name>-watch (service-machines.nix).
# Follows the machine while its unit is started, and does what it says
# when the machine stops without the unit being stopped.
{ pkgs, libvirt }:
name: machine: {
  description = "Follow ${machine.title}";
  bindsTo = [ "losos-service-machine-${name}.service" ];
  after = [ "losos-service-machine-${name}.service" ];
  wantedBy = [ "losos-service-machine-${name}.service" ];
  path = [
    libvirt
    pkgs.systemd
    pkgs.coreutils
  ];
  environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
  serviceConfig.Restart = "on-failure";
  script = ''
    while :; do
      # No answer means that libvirtd is starting again, not that the machine
      # has stopped.
      while [ "$(virsh -q domstate ${name} 2>/dev/null || echo running)" = running ]; do
        sleep 2
      done
      ${
        if machine.whenStopped == "restart" then
          ''
            echo "${name} stopped; starting it again"
            sleep 1
            virsh -q start ${name} || sleep 5
          ''
        else
          ''
            echo "${name} stopped"
            exec systemctl stop --no-block losos-service-machine-${name}.service
          ''
      }
    done
  '';
}
