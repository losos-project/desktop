# puredarwin-predeploy (puredarwin-predeploy.sh): what LosOS adds to a person's
# PureDarwin so that its apps open in windows of their own. The parts it adds
# are all built from source here; PureDarwin's own stay as they were.
{
  writeShellApplication,
  callPackage,
  coreutils,
  e2fsprogs,
  gnugrep,
  gnused,
  mtools,
  util-linux,
  kc-tools ? callPackage ./kc-tools.nix { },
}:

let
  vsock = callPackage ./darwin-vsock.nix { };
  waypipe = callPackage ./darwin-waypipe.nix { };
  server = callPackage ./darwin-app-server.nix { };
in
writeShellApplication {
  name = "puredarwin-predeploy";
  runtimeInputs = [
    coreutils
    e2fsprogs
    gnugrep
    gnused
    mtools
    util-linux
    kc-tools
  ];
  text = ''
    kext=${vsock}/LososVsock.kext
    plugins=${vsock}/plugins
    waypipe=${waypipe}/bin/waypipe
    server=${server}/bin/darwin-app-server
    service=${../../src/puredarwin-apps/org.losos.apps.plist}
  ''
  + builtins.readFile ./puredarwin-predeploy.sh;
  passthru = { inherit vsock waypipe server; };
}
