# Stops the Agent's machine (../agent.nix) once nothing needs it.
{ pkgs, ... }:

let
  # The machine's one account.
  user = "user";
in
{
  # Lazy: the machine powers off once nothing has needed it for ten
  # minutes. It is needed while the Agent's window or a routine's run is
  # open, which are both derisk-agent, and while a routine is scheduled,
  # since its timer is this machine's: a person with routines keeps it.
  # modules/agent.nix starts it again on the next open.
  systemd.services.losos-agent-idle = {
    description = "Power off the Agent's machine when nothing needs it";
    path = [
      pkgs.procps
      pkgs.coreutils
      pkgs.systemd
    ];
    script = ''
      mark=/run/losos-agent-idle
      if pgrep -u ${user} -x derisk-agent >/dev/null ||
        [ -n "$(find /home/${user}/.config/systemd/user/timers.target.wants -name 'derisk-agent-routine-*.timer' 2>/dev/null)" ]; then
        rm -f "$mark"
      elif [ ! -e "$mark" ]; then
        touch "$mark"
      elif [ -n "$(find "$mark" -mmin +10)" ]; then
        systemctl poweroff
      fi
    '';
    serviceConfig.Type = "oneshot";
  };
  systemd.timers.losos-agent-idle = {
    wantedBy = [ "timers.target" ];
    timerConfig = {
      OnBootSec = "1min";
      OnUnitActiveSec = "1min";
    };
  };
}
