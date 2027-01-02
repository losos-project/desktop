# LosOS Desktop as NixOS.
#
# A derisk desktop that uses systemd for everything it can, installs as an
# image, updates with systemd-sysupdate and makes every user a systemd-homed
# LUKS volume, written as a NixOS configuration. nixos/ holds the modules
# and docs/ says how each piece is built.
#
#   nix build                      the disk image (.#image)
#   nix build .#installer          the installer ISO: Wi-Fi, a disk, sysupdate
#   nix build .#windows-installer  the .exe that installs beside Windows
#   nix build .#release            the files CI publishes through the proxy
#   nix run .#vm                   boot the image in QEMU with UEFI firmware
#   nix flake check                test this repository's programs and (with KVM) boot
#                                  the image
{
  description = "LosOS Desktop: a systemd-native, image-based derisk desktop on NixOS";

  # The packages CI built, in desktop's Nix cache (docs/binary-cache.md).
  # Nix checks each one against these keys, and asks before it uses this
  # unless --accept-flake-config is given. With fallback it builds a
  # package itself when the cache does not answer.
  nixConfig = {
    extra-substituters = [ "https://losos-desktop-ghcr-cache.onrender.com" ];
    extra-trusted-public-keys = [
      "losos-desktop-1:dyW7JUBM96cVu8Ai3qEe0iubFqvI00IcOqyocI2Row0="
      "losos-derisk-1:4TJVvrpDe+4R4ge+3xBp4sclapqt2p6WO2vPpwkONjs="
    ];
    fallback = true;
  };

  inputs = {
    # The channel tarball rather than github:NixOS/nixpkgs. It is the same
    # tree at the revision the channel's Hydra jobset tested, and resolves to
    # an immutable releases.nixos.org URL that flake.lock pins by narHash
    # exactly as it would a git revision. It is also the form that
    # fetches without api.github.com, which rate-limits anonymous clients and
    # which some build hosts cannot reach at all. `nix flake update nixpkgs`
    # moves it.
    #
    # nixos-unstable, the channel rather than nixpkgs master: Hydra has built
    # and tested every revision it points at, so the stock closures still
    # substitute from cache.nixos.org. An update to this OS is a whole new
    # image that CI builds and the VM test boots before it is published, so
    # a breaking change upstream stops at CI rather than on a machine, and
    # tracking unstable buys the newer kernel, Mesa and systemd that the
    # desktop wants.
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

    # derisk and mcsapi, the repositories the OS builds its own
    # programs from. git+https rather than github:, for the api.github.com
    # reason nixpkgs gives above. flake = false, because their sources are
    # what is wanted and some have no flake.nix: as sources they all behave
    # the same. The commit each is pinned at lives in flake.lock, so the image
    # builds exactly what the lock names, and `nix flake update <name>` moves
    # one; tools/update-lockfiles moves them to their repositories' weekly
    # releases (docs/trust.md, "The component inputs").
    #
    # shallow=1, because the image builds the pinned commit and nothing
    # reads their history: Nix then fetches that one commit rather than every
    # branch and tag of each repository.
    #
    # They are read from the lock rather than passed through the overlay's
    # arguments (nixos/pkgs/sources.nix says why), so nothing here forces
    # their fetch; sources.nix's fetchGit and this fetcher resolve the same
    # store path when both run.
    derisk.url = "git+https://github.com/losos-project/derisk?shallow=1";
    mcsapi.url = "git+https://github.com/losos-project/mcsapi?shallow=1";
    derisk.flake = false;
    mcsapi.flake = false;
    # LosOS Connect, the phone app that also brings a person's files over from
    # their old computer (docs/moving.md).
    connect.url = "git+https://github.com/losos-project/connect?shallow=1";
    connect.flake = false;

    # crane builds the Rust programs under src/ (nixos/pkgs/workspace.nix):
    # their dependencies once, then each program on top. A source like the
    # components above, read from the lock by sources.nix.
    crane.url = "git+https://github.com/ipetkov/crane?shallow=1";
    crane.flake = false;

    # Code the box (dasmatus/losos) and this OS share: here, the brand, the
    # kernel hardening and system administration without root
    # (nixos/common-modules.nix). Its own
    # inputs are the ones this flake already has, as git+https for the
    # api.github.com reason above; disko and impermanence only matter to
    # the modules this OS does not import.
    common = {
      url = "git+https://github.com/losos-project/common?shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.disko.url = "git+https://github.com/nix-community/disko?shallow=1";
      inputs.impermanence.url = "git+https://github.com/nix-community/impermanence?shallow=1";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      common,
      # The component sources: the evaluator passes every locked input here.
      # The overlay reads them from the lock instead (nixos/pkgs/sources.nix),
      # so its standalone imports resolve the same pin; unused here, the flake
      # never fetches them a second way.
      derisk,
      mcsapi,
      connect,
      crane,
    }:
    let
      inherit (nixpkgs) lib;

      # LosOS Desktop runs on x86_64 PCs and nothing else.
      system = "x86_64-linux";
      forSystem = f: { ${system} = f nixpkgs.legacyPackages.${system}; };

      desktop = import ./nixos/desktop.nix { inherit self lib system; };

      inherit (self.nixosConfigurations.losos-desktop-x86_64) config;
    in
    {
      # The OS, with its modules from losos-project/common.
      nixosModules = import ./nixos/common-modules.nix { inherit common; };

      overlays.default = import ./nixos/pkgs;

      nixosConfigurations.losos-desktop-x86_64 = desktop;

      packages = forSystem (
        _:
        let
          inherit (config.system) build;
        in
        {
          image = build.disk;
          installer = build.installerIso;
          installer-live-bundle = build.installerLiveBundle;
          qcow2 = build.qcow2;
          release = build.releaseArtifacts;
          # The channel URL is compiled in, as in the UKI.
          windows-installer = build.windowsInstaller;
          losos-desktop-sign = self.legacyPackages.${system}.losos-desktop-sign;
          # logo.png, which docs/images/logo.png is a copy of.
          logo = import ./nixos/branding/logo.nix {
            inherit (desktop) pkgs;
            inherit (common.lib.branding) salmon;
          };
          uki = build.uki;
          toplevel = build.toplevel;
          # Packages of their own (derisk, ...) are reached
          # through legacyPackages below, which `nix build .#<name>` falls
          # back to.
          default = build.disk;
        }
      );

      # The whole of nixpkgs at the pinned revision, as this OS builds it:
      # glibc, with this repository's overlay. `nix build .#<package>`
      # reaches any of it. It is the system's own package set, so a package
      # here and the same package in the image are one store path.
      legacyPackages = forSystem (_: desktop.pkgs);

      # In ./nixos/tests, a file for each subject.
      checks = forSystem (pkgs: import ./nixos/tests { inherit self pkgs common; });

      # VM tests that need the internet, which the sandbox `checks` build
      # in has none of. CI's android-desktop job builds each one's driver
      # and runs it outside the sandbox.
      networkTests = forSystem (pkgs: {
        # Android app support in the booted image: the Pixel set up and
        # booted inside it, and an app as a window of the desktop's
        # (android-apps.nix).
        android-apps = pkgs.testers.runNixOSTest (import ./nixos/tests/android-apps.nix { inherit self; });
      });

      apps = forSystem (
        pkgs:
        let
          vm = import ./nixos/run-vm.nix {
            inherit pkgs;
            inherit (config.system.build) qcow2;
          };
        in
        {
          vm = {
            type = "app";
            program = lib.getExe vm;
            meta.description = "Boot the LosOS Desktop image in QEMU with UEFI firmware";
          };
        }
      );

      devShells = forSystem (import ./nix/dev-shells.nix);
    };
}
