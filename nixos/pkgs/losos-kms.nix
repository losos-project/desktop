# Picks the DRM/KMS card with a connected display for derisk's compositor
# (nixos/modules/kms.nix). The tests use a fake sysfs, so they need no GPU or
# root and run as a normal check.
{
  bash,
  coreutils,
  runCommand,
  writeShellApplication,
}:
let
  source = ../../src/losos-kms;
  program = writeShellApplication {
    name = "losos-kms";
    runtimeInputs = [
      bash
      coreutils
    ];
    text = builtins.readFile "${source}/losos-kms.sh";
    passthru.tests = {
      select =
        runCommand "losos-kms-select-test"
          {
            nativeBuildInputs = [
              bash
              coreutils
            ];
          }
          ''
            cp -r ${source}/tests ./tests
            LOSOS_KMS_BIN=${program}/bin/losos-kms bash ./tests/test.sh
            mkdir -p $out
          '';
    };
  };
in
program
