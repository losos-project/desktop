# The shells `nix develop` opens (docs/building.md).
pkgs: {
  default = pkgs.mkShell {
    packages = with pkgs; [
      bun
      qemu
      jq
      xz
      # repart, ukify and sysupdate, to inspect what an image contains
      # with the same tools that built it.
      systemd
      systemdUkify
    ];
  };
  # What app-windows is built and linted with, in CI too. rustup for the Macs'
  # standard libraries, whose linker leaves out where libraries are.
  app-windows = pkgs.mkShell {
    packages = with pkgs; [
      rustup
      pkg-config
      rustPlatform.bindgenHook
      ffmpeg-headless
      libxkbcommon
      jq
    ];
    LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
      pkgs.ffmpeg-headless
      pkgs.libxkbcommon
      pkgs.stdenv.cc.cc
    ];
  };
}
