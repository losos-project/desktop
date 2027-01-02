# derisk, the desktop: an adaptive, agent-first Wayland shell on mcsapi's
# Smithay compositor. `derisk-gpui` goes beside it and derisk needs it there:
# it draws the core apps (Files, Settings, Text Editor, System Monitor,
# Calculator), the login and lock screens, the installer, the first-boot
# setup and the dialogs of `derisk.portal`, derisk's portal backend
# (docs/portal-backends.md).
# `derisk.terminal` is the desktop's terminal, a package of its own,
# `derisk.index` the user service indexing home for the palette,
# `derisk.connect` the one that connects to phones (docs/phones.md), and
# `derisk.agent` the Agent, the window that runs Claude Code on the desktop
# (docs/agent.md).
#
# Pinned by the derisk input in flake.lock and moved by hand,
# because both derisk and the mcsapi it builds against are moving fast.
# mcsapi comes in through Cargo.lock's git entries, which the cargo vendor
# step fetches and cargoHash covers.
#
# The pins and what the builds share are here; each package is a file of its
# own in derisk/, with derisk itself in derisk/shell.nix.
{
  lib,
  rustPlatform,
  fetchurl,
  linkFarm,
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
  libpwquality,
  # derisk-agent's and derisk-connect's rustls crypto provider (aws-lc-sys).
  aws-lc,
  # derisk's source, at the commit flake.lock pins (sources.nix).
  source,
  # derisk-gpui's GPUI (Zed's) links these, and finds the rest below at
  # run time.
  fontconfig,
  libx11,
  libxcb,
  libxcursor,
  libxi,
  libxrandr,
  vulkan-loader,
  graphene-hardened-malloc,
  # mcsapi-hardened-malloc as the global allocator (nixos/modules/allocator.nix
  # turns it on where the system preloads hardened_malloc).
  withHardenedMalloc ? false,
}@args:

let
  version = "0.1.0-unstable-2027-01-01";

  # cleanSourceWith gives the source its name, for the build tree's layout.
  # The fetched source is already clean — a fetchGit tree has no .git and no
  # editor droppings — so this only names it.
  src = lib.cleanSourceWith {
    name = "derisk-source";
    src = source;
  };

  # ocrs' two models, with which derisk reads every screenshot's text to
  # black out its secrets (docs/screenshots.md): one finds the words, the
  # other reads each line. ocrs publishes them at unversioned URLs, so the
  # hashes are the pin (docs/trust.md). derisk looks for them in
  # share/derisk/ocr beside its bin.
  ocrModels = linkFarm "ocrs-models" [
    {
      name = "text-detection.onnx";
      path = fetchurl {
        url = "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
        hash = "sha256-qReyPb2VJLRl336SJkGz/ymBYj303tWgI0AE7y/ufP4=";
      };
    }
    {
      name = "text-recognition.onnx";
      path = fetchurl {
        url = "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";
        hash = "sha256-hsFFwu25bIyu1bHruPRNcGQIkiIRRRwwnGJRV91gYcU=";
      };
    }
  ];

  cargoHash = "sha256-OhuzVBm1w415P+vF7XbXeJgiy234hunDucI4j++HqhU=";

  # Fat LTO (Cargo.toml: lto = true) compiles every dependency as bitcode
  # (-C linker-plugin-lto) and links it in one rustc. That link is killed on
  # a 4GB machine, and stripping -C lto only from the final rustc then leaves
  # mold with undefined symbols, because the rlibs contain no object code.
  # These override the release profile, and the wasm-plugin profile that
  # inherits it, so the crates ship ordinary object code. More codegen
  # units keep peak RSS down. The number of jobs is the overlay's
  # (default.nix).
  cargoEnv = {
    CARGO_PROFILE_RELEASE_LTO = "off";
    CARGO_PROFILE_WASM_PLUGIN_LTO = "off";
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16";
  };

  # Hands a file in derisk/ the arguments above and what the builds share.
  callPackage = lib.callPackageWith (args // { inherit build gpuiRuntimeLibs; });

  # What every build here has in common.
  build = {
    inherit version src cargoHash;
    env = cargoEnv;
    postPatch = import ./derisk/rten-gemm.nix;
  };
  # A package beside derisk's own vendors the same Cargo.lock under the same
  # name, so the vendor derivation is one store path.
  ownPackage = {
    build = build // {
      cargoDepsName = "derisk-${version}";
    };
  };

  # What GPUI dlopens at run time, for derisk-gpui and the Agent: Wayland and
  # X11, the font list, and Vulkan's loader (its ICDs come from
  # hardware.graphics).
  gpuiRuntimeLibs = [
    wayland
    libxkbcommon
    libGL
    fontconfig
    vulkan-loader
    libxcb
    libx11
    libxcursor
    libxi
    libxrandr
  ];

  gpui = callPackage ./derisk/gpui.nix ownPackage;
in
callPackage ./derisk/shell.nix {
  inherit withHardenedMalloc ocrModels gpui;
  portal = callPackage ./derisk/portal.nix (ownPackage // { inherit gpui; });
  terminal = callPackage ./derisk/terminal.nix ownPackage;
  index = callPackage ./derisk/index.nix ownPackage;
  connect = callPackage ./derisk/connect.nix ownPackage;
  agent = callPackage ./derisk/agent.nix ownPackage;
}
