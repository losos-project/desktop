# Keeps the PC from suspending while a unit of the person's works on
# something they are waiting for, such as Windows installing itself
# (docs/windows-apps.md). A unit asks for it by wanting
# losos-stay-awake@<its own name>.service, which starts after it, ends with
# it, and holds logind's lock against sleeping in between.
#
# Only an idle PC is kept awake. The lock is a weak one, which logind does
# not hold against the person themselves, so their own Suspend works, as
# does closing the lid, which passes over every such lock. derisk is what
# reads it before it suspends an idle PC, and it dims and locks the screen
# as ever (docs/derisk-lock-and-login.md). A lock against `idle` would have
# stopped the screen from locking too.
{ pkgs, ... }:

{
  systemd.user.services."losos-stay-awake@" = {
    description = "Keep the PC awake for %i";
    bindsTo = [ "%i.service" ];
    after = [ "%i.service" ];
    path = [
      pkgs.coreutils
      pkgs.systemd
    ];
    # Six hours is several times what the longest of them takes: one that is
    # stuck does not keep the PC on for good.
    script = ''
      exec systemd-inhibit --what=sleep --mode=block-weak --who="LosOS Desktop" \
        --why="$1 is at work" sleep 6h
    '';
    scriptArgs = "%i";
    serviceConfig.Type = "exec";
  };
}
