# losos, the terminal client for LosOS boxes: the same panes as a box's admin
# pages, over a signed and encrypted envelope, with no SSH
# (docs/losos-boxes.md). It is written in the LosOS repository
# (github.com/dasmatus/losos, admin-ui/tui), which builds the same crate as
# its `.#losos`; this is that build, from a pinned commit.
#
# fetchgit with a sparse checkout rather than a flake input: the LosOS tree
# is about 140 MB, handbook pictures and the admin UI included, which a
# flake input would fetch whole (docs/trust.md), and the client needs only
# these directories. LosOS is one Cargo workspace with one Cargo.lock at its
# root, and cargo reads every member before it builds one, so all of them are
# here. The client's build script reads the rest: the admin UI's catalogue,
# palette, pane keywords and page blocks, the options and the salmon
# (nix/rust-workspace.nix there lists both).
#
# The pin is losos-pin.nix, which the LosOS repository rewrites in a pull
# request here when it tags a release (.github/workflows/desktop-pin.yml
# there).
{
  lib,
  rustPlatform,
  fetchgit,
  makeWrapper,
  libsecret,
  gnupg,
}:

let
  pin = import ./losos-pin.nix;
in
rustPlatform.buildRustPackage (finalAttrs: {
  pname = "losos";
  # The release, or the release this commit follows plus its date.
  inherit (pin) version;

  src = fetchgit {
    url = "https://github.com/dasmatus/losos";
    inherit (pin) rev hash;
    sparseCheckout = [
      # The workspace's members.
      "admin-ui/app/pin-gate"
      "admin-ui/app/src-tauri"
      "admin-ui/lab/core"
      "admin-ui/tui"
      "backend"
      "edge"
      "tools/speedrun"
      # What the client's build script reads.
      "admin-ui/app/src/i18n"
      "admin-ui/app/src/pages"
      "admin-ui/app/src/screens/settings"
      "admin-ui/app/src/styles"
      "admin-ui/app/tests/fixtures"
      "admin-ui/themes/brand"
    ];
  };

  buildAndTestSubdir = "admin-ui/tui";
  inherit (pin) cargoHash;
  # The C libraries come from the crates Cargo.lock names, as in LosOS's own
  # build, not from this nixpkgs' AWS-LC and SQLite.
  dontCargoUseSystemLibs = true;

  # `losos --version` and its About pane show it.
  env.LOSOS_VERSION = pin.release;

  nativeBuildInputs = [ makeWrapper ];

  # Its suites start a mock box and edge over TLS and drive a pseudo
  # terminal; the LosOS repository's CI runs them on every change.
  doCheck = false;

  # It keeps keys and tokens in the Secret Service through libsecret's
  # secret-tool (gnome-keyring answers it, desktop-services.nix), and `losos key
  # import --gpg` exports the key from gpg. Suffixed, so a gpg the user
  # installed with pm comes first.
  postInstall = ''
    wrapProgram $out/bin/losos \
      --suffix PATH : ${
        lib.makeBinPath [
          libsecret
          gnupg
        ]
      }
  '';

  # The box at the same commit, for the test that boots one beside the
  # desktop (nixos/tests/losos-box.nix): its modules, the workspace its
  # programs are built from, and the admin UI's sources, which modules and
  # LosOS Login's pages take pictures and colours from. Not the handbook or
  # the screenshots, which are most of the tree.
  passthru.box = fetchgit {
    url = "https://github.com/dasmatus/losos";
    inherit (pin) rev;
    sparseCheckout = [
      "admin-ui"
      "backend"
      "edge"
      "modules"
      "nix"
      "tools/speedrun"
    ];
    hash = pin.boxHash;
  };

  meta = {
    description = "Manage LosOS boxes and edges from a terminal, without SSH";
    homepage = "https://losos.dasmat.us/manual/terminal/";
    license = lib.licenses.agpl3Plus;
    mainProgram = "losos";
  };
})
