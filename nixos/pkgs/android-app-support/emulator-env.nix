# The libraries the emulator's binaries link that it does not carry
# itself, as nixpkgs' own androidenv patches them in, for a person's
# download to run as it does on any other distribution: a sandbox with
# them under /usr/lib, the rest of the system as it is. /dev/kvm and the
# GPU's render nodes come with /dev.
{ buildFHSEnv, writeShellScript }:

buildFHSEnv {
  name = "android-app-support-emulator";
  targetPkgs =
    pkgs: with pkgs; [
      alsa-lib
      dbus
      e2fsprogs
      expat
      fontconfig
      freetype
      krb5
      libbsd
      libcxx
      libdrm
      libgbm
      libGL
      libglvnd
      libpulseaudio
      libtiff
      libuuid
      libxkbcommon
      ncurses5
      nspr
      nss
      stdenv.cc.cc
      systemd
      vulkan-loader
      wayland
      waylandpp.lib
      zlib
      libice
      libsm
      libx11
      libxcb
      libxcomposite
      libxcursor
      libxdamage
      libxext
      libxfixes
      libxi
      libxkbfile
      libxrender
      libxshmfence
      libxtst
    ];
  # The emulator's own path and arguments, with the host's GL and
  # Vulkan drivers, which NixOS keeps outside /usr.
  runScript = writeShellScript "android-app-support-emulator-run" ''
    export LD_LIBRARY_PATH=/run/opengl-driver/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
    export VK_ADD_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d
    exec "$@"
  '';
}
