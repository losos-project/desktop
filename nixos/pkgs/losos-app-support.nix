# losos-app-support: what Windows and macOS app support are doing, as a line
# of JSON for derisk's Windows and macOS apps, and their Start and Stop
# (docs/windows-apps.md, "Its progress").
#
# Built from src/losos-app-support. windows-app-support and
# macos-app-support pass their verbs on to it; podman and systemctl are the
# person's own, from the PATH. remote-viewer, which shows a guest's screen, is
# there by its store path: it runs inside Podman's network, where /run, and
# with it the system's own PATH, is another one.
{
  lib,
  losos-workspace,
  makeWrapper,
  virt-viewer,
}:

losos-workspace.member {
  pname = "losos-app-support";
  version = "0.1.0";

  # Statuses from dockur's messages and made-up containers; no Podman.
  doCheck = true;

  nativeBuildInputs = [ makeWrapper ];
  postInstall = ''
    wrapProgram $out/bin/losos-app-support --prefix PATH : ${lib.makeBinPath [ virt-viewer ]}
  '';

  meta = {
    description = "Status, start and stop for Windows and macOS app support";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-app-support";
  };
}
