# What the builds of derisk compile and link with. Every build gets all of it,
# though most need a part: the crates compiled for all of them
# (dependencies.nix) are only used where the libraries around them are the
# same. A program still links, and depends on, only what its own code asks for.
{
  rustPlatform,
  pkg-config,
  lld,
  libxkbcommon,
  wayland,
  libGL,
  libinput,
  udev,
  libgbm,
  seatd,
  libdrm,
  linux-pam,
  aws-lc,
  fontconfig,
  libx11,
  libxcb,
  ...
}:
{
  nativeBuildInputs = [
    pkg-config
    # derisk-plugin's build.rs compiles the palette's and the overview's plugins
    # (plugins/ in the same workspace and Cargo.lock, so the vendored crates
    # cover them) for wasm32-unknown-unknown, in derisk, derisk-gpui and the
    # Agent. nixpkgs' rustc carries that target's std but links it with `lld`
    # from PATH rather than a bundled rust-lld.
    lld
    # libfacedetection-sys compiles libfacedetection's vendored C++ and
    # generates its bindings with bindgen, which needs libclang and the C++
    # headers' include paths.
    rustPlatform.bindgenHook
  ];
  buildInputs = [
    libxkbcommon
    wayland
    libGL
    # GPUI's X11 backend (x11rb, and zed-scap's xcb for screen capture) links
    # libxcb and libX11; libxkbcommon-x11 is in libxkbcommon. Its font list
    # comes from fontconfig, which yeslogic-fontconfig-sys asks pkg-config for
    # at build time and then loads by name. FreeType is compiled in
    # (freetype-sys builds its own). It draws derisk's top bar too, inside the
    # session (smithay-gpui).
    libxcb
    libx11
    fontconfig
    libinput
    udev
    libgbm
    seatd
    libdrm
    # The lock screen checks passwords through PAM.
    linux-pam
    # rustls brings aws-lc-sys: into derisk with tinycode's ureq 2, into
    # derisk-gpui with derisk-store, and into the Agent and derisk-connect.
    # nixpkgs' cargo setup hook forces AWS_LC_SYS_USE_SYSTEM=1 on every
    # aws-lc-sys build, which then refuses to compile its vendored copy and
    # panics unless a system install is there: aws-lc is that install.
    aws-lc
  ];
}
