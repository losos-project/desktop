# losos-guest-sleep (docs/guest-sleep.md): puts a system that app support runs
# to sleep once nobody has used it for five minutes, and wakes it.
#
# Built from src/losos-guest-sleep. podman, systemctl and the app supports that
# it asks are the person's own, from the PATH.
{ lib, losos-workspace }:

losos-workspace.member {
  pname = "losos-guest-sleep";
  version = "0.1.0";

  # What systemd, the kernel and swap say, made up.
  doCheck = true;

  meta = {
    description = "Sleep for systems that app support runs and nobody uses";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-guest-sleep";
  };
}
