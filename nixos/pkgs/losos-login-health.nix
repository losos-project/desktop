# Decides whether a start showed a login screen, before the version is marked
# good (nixos/modules/login-health.nix). The tests use a fake sysfs and a fake
# display manager, so they need no GPU or root and run as a normal check.
{
  coreutils,
  runCommand,
  writeShellApplication,
}:
let
  source = ../../src/losos-login-health;
  program = writeShellApplication {
    name = "losos-login-health";
    runtimeInputs = [ coreutils ];
    text = builtins.readFile "${source}/losos-login-health.sh";
    passthru.tests.verdicts = runCommand "losos-login-health-test" { } ''
      LOSOS_LOGIN_HEALTH_BIN=${program}/bin/losos-login-health bash ${source}/tests/test.sh
      touch $out
    '';
  };
in
program
