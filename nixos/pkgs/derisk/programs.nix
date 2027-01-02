# What Cargo is asked for by each build of derisk, in one place because two
# builds read it: the program's own, and the one that compiles the crates all
# of them use (dependencies.nix). Cargo picks a crate's features from the
# packages it is given, so the crates are only found compiled when both ask for
# exactly the same.
#
# A program's tests are its own package's. Without `-p`, Cargo tests the
# workspace's default members, which is derisk itself and its shell crates:
# right for derisk, and for any other program the same tests once more.
let
  only = package: {
    cargoBuildFlags = [
      "-p"
      package
    ];
    cargoTestFlags = [
      "-p"
      package
    ];
  };
in
{
  # `host` is the compositor; without it the binary has only the headless
  # commands. It is named through its package because cargo refuses a bare
  # feature name when more than one package is built. derisk-faces is the
  # privacy display's face counter, which the session runs from beside its own
  # executable while one of the display's conditions holds (docs/sign-in.md).
  derisk = withHardenedMalloc: {
    cargoBuildFlags = [
      "-p"
      "derisk"
      "-p"
      "derisk-faces"
      "-p"
      "derisk-plugin"
    ];
    buildFeatures = [
      "derisk/host"
    ]
    ++ (if withHardenedMalloc then [ "derisk/hardened-malloc" ] else [ ]);
  };

  # `gpui` is what makes it a binary at all: the crate is otherwise only its
  # list of ported apps, which derisk reads.
  gpui = only "derisk-gpui" // {
    buildFeatures = [ "derisk-gpui/gpui" ];
  };

  agent = only "derisk-agent";
  connect = only "derisk-connect";
  index = only "derisk-index";
  portal = only "derisk-portal";

  # Its tests open ptys and read the system's fonts, which the build sandbox
  # has neither of; derisk's own CI runs them.
  terminal = only "derisk-terminal" // {
    doCheck = false;
  };
}
