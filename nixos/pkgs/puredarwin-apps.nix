# puredarwin-apps, which lists PureDarwin's apps in this PC's app grid and
# shows their windows (docs/macos-apps.md#puredarwin). Its other half,
# darwin-app-server, runs inside PureDarwin (darwin-app-server.nix); both are
# in src/puredarwin-apps.
{
  lib,
  losos-workspace,
  makeWrapper,
  waypipe,
}:

losos-workspace.member {
  pname = "puredarwin-apps";

  # Both halves' tests, on a made-up disk; no PureDarwin.
  doCheck = true;

  nativeBuildInputs = [ makeWrapper ];
  # The other half is of no use here.
  postInstall = ''
    rm $out/bin/darwin-app-server
    wrapProgram $out/bin/puredarwin-apps --prefix PATH : ${lib.makeBinPath [ waypipe ]}
  '';

  meta = {
    description = "PureDarwin's apps as windows of their own";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "puredarwin-apps";
  };
}
