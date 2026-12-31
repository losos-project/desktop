# serve-files: the files of the system it is started in, as SFTP on its
# standard input and output (docs/router.md#files). It is put into Android,
# which has none of the libraries that programs here use, so it brings its own.
#
# Built from src/app-windows/files, which the other systems' app servers have
# inside them.
{
  lib,
  losos-workspace,
  glibc,
  file,
}:

losos-workspace.member {
  pname = "app-windows-files";

  # It has no crates to share with the other programs, which are not static.
  cargoArtifacts = null;
  CARGO_BUILD_TARGET = "x86_64-unknown-linux-gnu";
  CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C target-feature=+crt-static";
  buildInputs = [ glibc.static ];
  nativeBuildInputs = [ file ];

  # A real client's questions, on a folder of its own.
  doCheck = true;

  postInstall = ''
    file $out/bin/serve-files | grep -E "static-pie linked|statically linked"
  '';

  meta = {
    description = "The files of the system it runs in, as SFTP";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
    mainProgram = "serve-files";
  };
}
