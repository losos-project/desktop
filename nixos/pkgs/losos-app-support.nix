# losos-app-support: what Windows and macOS app support are doing, as a line
# of JSON for derisk's Windows and macOS apps, and their Start and Stop
# (docs/windows-apps.md, "Its progress").
#
# Built from src/losos-app-support. windows-app-support and
# macos-app-support pass their verbs on to it; podman, systemctl and
# xdg-open are the person's own, from the PATH.
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-app-support";
  version = "0.1.0";

  # Statuses from dockur's messages and made-up containers; no Podman.
  doCheck = true;

  meta = {
    description = "Status, start and stop for Windows and macOS app support";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-app-support";
  };
}
