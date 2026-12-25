# Danube, the web browser (docs/danube.md): WPE WebKit drawn inside an
# mcsapi window, and danube-sandbox, the Hakoniwa launcher that sandboxes
# the browser and each of WebKit's web processes. The overlay does not
# call this file. The image's browser is the Danube machine, against
# Arch's wpewebkit, so a Nix build here would compile WebKit.
#
# Built from src/danube against mcsapi's components and theme crates, at the
# commit flake.lock pins, so the window draws with the same components and
# theme files as derisk.
{
  lib,
  rustPlatform,
  pkg-config,
  wpewebkit,
  libseccomp,
  udev,
  libxkbcommon,
  wayland,
  libGL,
  libx11,
  libxcursor,
  libxi,
  libxrandr,
  xdg-dbus-proxy,
  aria2,
  glib-networking,
  makeWrapper,
  runCommand,
}:

let
  danube = import ./danube-source.nix { inherit lib runCommand; };
in
rustPlatform.buildRustPackage {
  pname = "danube";
  version = "0.1.0";

  inherit (danube) src cargoLock;
  buildType = "danube";

  nativeBuildInputs = [
    pkg-config
    makeWrapper
    # build.rs writes the C API's declarations from WPE's headers with
    # bindgen, which needs libclang.
    rustPlatform.bindgenHook
  ];
  buildInputs = [
    wpewebkit
    # Hakoniwa's seccomp filters.
    libseccomp
    # The authenticator crate finds security keys through libudev
    # (src/danube's webauthn.rs).
    udev
    libxkbcommon
    wayland
  ];

  # Unit tests only: nothing here starts WebKit or opens a window.
  doCheck = true;

  # gpui dlopens the windowing and GL libraries rather than
  # linking them, as derisk/shell.nix explains; X11's for a session without
  # Wayland. xdg-dbus-proxy filters the session bus the sandbox sees, and
  # aria2c fetches downloads (src/danube's downloads.rs); the sandbox
  # keeps PATH, so both are found from inside it too.
  # GIO finds its TLS backend only through GIO_EXTRA_MODULES, which nothing
  # in the image sets, and WebKit's network process inherits it from here:
  # without it every https page says "TLS support is not available".
  postFixup = ''
    patchelf --add-rpath ${
      lib.makeLibraryPath [
        wayland
        libxkbcommon
        libGL
        libx11
        libxcursor
        libxi
        libxrandr
      ]
    } $out/bin/danube
    wrapProgram $out/bin/danube \
      --suffix PATH : ${
        lib.makeBinPath [
          xdg-dbus-proxy
          aria2
        ]
      } \
      --prefix GIO_EXTRA_MODULES : ${glib-networking}/lib/gio/modules
  '';

  # danube-gpc, the web process extension that sends Global Privacy Control,
  # goes where the browser looks for it: lib/danube beside its bin, alone,
  # because WebKit loads every library in the directory it is given.
  postInstall = ''
    install -Dm755 $out/lib/libdanube_gpc.so $out/lib/danube/libdanube_gpc.so
    rm $out/lib/libdanube_gpc.so
    install -Dm644 ${./danube/danube.svg} $out/share/icons/hicolor/scalable/apps/org.losos.Danube.svg
    install -Dm644 ${./danube/org.losos.Danube.desktop} $out/share/applications/org.losos.Danube.desktop
    substituteInPlace $out/share/applications/org.losos.Danube.desktop \
      --replace-fail "Exec=danube" "Exec=$out/bin/danube"
  '';

  meta = {
    description = "The LosOS web browser, on WPE WebKit";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "danube";
  };
}
