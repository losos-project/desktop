# kc-builder, PureDarwin's own tool that joins Darwin's kernel and its kernel
# extensions into the one file its boot loader starts. puredarwin-predeploy.nix
# joins them again with LosOS's extension among them. PureDarwin builds the
# file of its releases with this same version, so what it writes from the same
# parts is the same, byte for byte.
{
  lib,
  stdenv,
  fetchFromGitHub,
  cmake,
}:

stdenv.mkDerivation {
  pname = "kc-tools";
  version = "0-unstable-2026-10-13";

  src = fetchFromGitHub {
    owner = "PureDarwin";
    repo = "kc-tools";
    rev = "05e5ed6a42533cfc4330559484e74b6dedeae51e";
    hash = "sha256-0liDlxLN8AE592SZNqpYcGEKTjjV9k2+/LfRCrQC/MI=";
  };

  nativeBuildInputs = [ cmake ];

  meta = {
    description = "Build Darwin kernel collections on Linux";
    homepage = "https://github.com/PureDarwin/kc-tools";
    license = lib.licenses.bsd3;
    platforms = lib.platforms.linux;
    mainProgram = "kc-builder";
  };
}
