# Schizo mode reboots the computer every four hours, to wipe its RAM.
#
# Schizo mode (schizo.nix) is for a threat where the machine itself may be
# seized. Keys, decrypted data and onion-service material sit in RAM for as
# long as the machine is up, and DRAM holds its contents for a while after
# power is cut (a cold-boot attack). So while schizo mode is on, a timer
# reboots the machine every four hours, and the kernel zeroes every page as
# it is freed (`init_on_free=1`), so a reboot leaves little behind and an
# idle machine is never more than four hours from a clean one. The reboot also
# brings in the command line schizo mode's kernel has (schizo-kernel.nix).
#
# The reboot rides the same `losos-schizo.target` and flag as the rest of
# schizo mode (schizo.nix): it runs only while schizo mode is on, and stops
# the moment it is turned off. `init_on_free` is set at every start, schizo
# mode or not; it costs a little memory bandwidth and nothing else, and is
# the kind of zeroing a locked-down machine wants in any case.
{
  lib,
  pkgs,
  ...
}:

let
  # schizo-host.nix's flag and schizo.nix's target. Kept in step with them by
  # hand; both are stable parts of that module's contract.
  flag = "/var/lib/losos/schizo";
  # How often to reboot while schizo mode is on.
  every = "4h";

  # Not `systemctl reboot`: logind refuses that, root's too, while any program
  # of the person's holds a shutdown lock, and the next try is four hours
  # away. A lock root holds is waited for: fwupd takes one while it writes
  # firmware, and a reboot in the middle can leave a PC that never starts.
  reboot = pkgs.writeShellApplication {
    name = "losos-schizo-reboot";
    runtimeInputs = [
      pkgs.jq
      pkgs.systemd
    ];
    text = ''
      # What, who, why, mode, uid and pid of each lock.
      root_holds() {
        busctl --json=short call org.freedesktop.login1 /org/freedesktop/login1 \
          org.freedesktop.login1.Manager ListInhibitors |
          jq --exit-status '[.data[0][] | select(.[3] == "block" and .[4] == 0
            and (.[0] | split(":") | index("shutdown")))] | length > 0' > /dev/null
      }
      if root_holds; then
        echo "root holds a shutdown lock; the reboot waits until it is released"
        while root_holds; do sleep 5; done
      fi
      systemctl start --no-block --job-mode=replace-irreversibly reboot.target
    '';
  };
in
{
  config = {
    # Zero freed pages, so a reboot (or a crash) leaves no stale secrets in
    # memory for a cold-boot attack to read. Always on: it is cheap and
    # wanted regardless, from the start at which schizo mode is turned on.
    boot.kernelParams = [ "init_on_free=1" ];

    # The reboot itself: the target `systemctl reboot` reaches, so units are
    # shut down cleanly rather than cut off. Part of schizo mode's target, so
    # one that waits is dropped when the mode is turned off.
    systemd.services.losos-schizo-reboot = {
      description = "Schizo mode: reboot to wipe RAM";
      partOf = [ "losos-schizo.target" ];
      unitConfig.ConditionPathExists = flag;
      serviceConfig = {
        Type = "oneshot";
        ExecStart = lib.getExe reboot;
      };
    };

    # Every four hours while schizo mode is on. OnActiveSec gives the first
    # window after the timer starts (boot, or turning schizo mode on), and
    # OnUnitActiveSec the ones after. It is part of the target, so turning
    # schizo mode off stops it and the clock starts over next time.
    systemd.timers.losos-schizo-reboot = {
      description = "Schizo mode: reboot every ${every} to wipe RAM";
      partOf = [ "losos-schizo.target" ];
      wantedBy = [ "losos-schizo.target" ];
      unitConfig.ConditionPathExists = flag;
      timerConfig = {
        OnActiveSec = every;
        OnUnitActiveSec = every;
      };
    };
  };
}
