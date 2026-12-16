# LosOS Desktop as NixOS.
#
# A derisk desktop that uses systemd for everything it can, installs as an
# image, updates with systemd-sysupdate and makes every user a systemd-homed
# LUKS volume, written as a NixOS configuration. nixos/ holds the modules
# and docs/ says how each piece is built.
#
#   nix build                      the disk image (.#image)
#   nix build .#installer          the installer ISO: Wi-Fi, a disk, sysupdate
#   nix build .#windows-installer  x86_64: the .exe that installs beside Windows
#   nix build .#release            the files CI publishes through the proxy
#   nix run .#vm                   boot the image in QEMU with UEFI firmware
#   nix build .#pm-payloads.<pkg>  any nixpkgs package, static, for a pm build file
#   nix flake check                evaluate both architectures, test this repository's
#                                  programs, and (with KVM) boot the image
{
  description = "LosOS Desktop: a systemd-native, image-based derisk desktop on NixOS";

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
    # desktop and the Halium target (nixos/halium/) want.
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

    # derisk, mcsapi and pm, the three repositories the OS builds its own
    # programs from. git+https rather than github:, for the api.github.com
    # reason nixpkgs gives above. flake = false, because their sources are
    # what is wanted and pm has no flake.nix: as sources they all behave the
    # same. The commit each is pinned at lives in flake.lock, so the image
    # builds exactly what the lock names, and `nix flake update <name>` moves
    # one; tools/update-lockfiles moves them to their repositories' weekly
    # releases (docs/trust.md, "The component inputs").
    #
    # They are read from the lock rather than passed through the overlay's
    # arguments (nixos/pkgs/sources.nix says why), so nothing here forces
    # their fetch; sources.nix's fetchGit and this fetcher resolve the same
    # store path when both run.
    derisk.url = "git+https://github.com/losos-project/derisk";
    mcsapi.url = "git+https://github.com/losos-project/mcsapi";
    pm.url = "git+https://github.com/losos-project/pm";
    derisk.flake = false;
    mcsapi.flake = false;
    pm.flake = false;

    # crane builds the Rust programs under src/ (nixos/pkgs/workspace.nix):
    # their dependencies once, then each program on top. A source like the
    # components above, read from the lock by sources.nix.
    crane.url = "git+https://github.com/ipetkov/crane";
    crane.flake = false;

    # Code the box (dasmatus/losos) and this OS share: here, system
    # administration without root (nixos/modules/system-control.nix). Its own
    # inputs are the ones this flake already has, as git+https for the
    # api.github.com reason above; disko and impermanence only matter to
    # the modules this OS does not import.
    common = {
      url = "git+https://github.com/losos-project/common?ref=claude/project-thread-m9uk15&shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.disko.url = "git+https://github.com/nix-community/disko?shallow=1";
      inputs.impermanence.url = "git+https://github.com/nix-community/impermanence?shallow=1";
    };

    # Only for the check that builds the Home Manager module (nixos/home/pm.nix)
    # into a real Home Manager generation. A user's own Home Manager is what
    # imports the module, so nothing the image or a release builds reads this.
    # git+https rather than github:, for the same api.github.com reason as
    # nixpkgs above; shallow, because the history is not needed.
    home-manager = {
      url = "git+https://github.com/nix-community/home-manager?ref=master&shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      common,
      home-manager,
      # The component sources (flake.nix, `derisk`, `mcsapi` and `pm`): the
      # evaluator passes every locked input here. The overlay reads them from
      # the lock instead of these arguments, so its standalone imports
      # resolve the same pin (nixos/pkgs/sources.nix); unused here, the flake
      # never fetches them a second way.
      derisk,
      mcsapi,
      pm,
      crane,
    }:
    let
      inherit (nixpkgs) lib;

      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      forAllSystems = f: lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});

      # strverscmp(3) orders this the way time does, which is what
      # systemd-sysupdate needs from a version: a later commit compares greater.
      # A dirty tree reuses the last commit's date, so a local build never
      # claims to be newer than the release it was built from.
      version =
        let
          d = self.lastModifiedDate or "19700101000000";
        in
        "${lib.substring 0 8 d}.${lib.substring 8 6 d}";

      # A hosted proxy (proxy/) to update from and ping, when there is one.
      # Without it the images update from GitHub Releases through the
      # documentation site's index (nixos/modules/update-source.nix) and
      # send no ping.
      proxyUrl = builtins.getEnv "LOSOS_PROXY_URL";

      # The cadence CI builds for (ci.yml): `nightly`, or `weekly`,
      # `monthly` or `yearly` for a run cadence.yml started. Empty outside
      # Actions, where options.nix's default, nightly, stands.
      channel = builtins.getEnv "LOSOS_CHANNEL";

      # The repository CI runs in, which is the one its releases go to.
      # Empty outside Actions, where options.nix's default stands.
      releaseRepo = builtins.getEnv "GITHUB_REPOSITORY";

      # The GitHub App the installer signs in with to report a failed
      # install (docs/installer.md), a repository variable in CI. Empty
      # outside Actions, where the ISO offers no report.
      reportClientId = builtins.getEnv "LOSOS_REPORT_CLIENT_ID";

      # Where the private half of nixos/keys/secure-boot.crt is on this
      # builder, which signs Limine and the UKIs for Secure Boot
      # (docs/secure-boot.md). CI writes the repository secret
      # SECURE_BOOT_KEY there, readable by the build users, and only the
      # signing steps read it. Unset, the images are unsigned and start with
      # Secure Boot off, as they always have.
      secureBootKey = builtins.getEnv "LOSOS_SECURE_BOOT_KEY";

      # requireProxy refused to build an image without LOSOS_PROXY_URL, back
      # when the proxy was the only place an image could update from. It
      # went when GitHub Releases became the default source, and is not
      # coming back.

      # What the images built for release take from the proxy's URL, which
      # is a repository variable in CI rather than anything written here.
      proxySettings =
        lib.optionalAttrs (proxyUrl != "") {
          losos.ping.url = lib.mkDefault "${lib.removeSuffix "/" proxyUrl}/ping";
        }
        // lib.optionalAttrs (releaseRepo != "") {
          losos.release.repository = lib.mkDefault releaseRepo;
        }
        // lib.optionalAttrs (channel != "") {
          losos.channel = lib.mkDefault channel;
        }
        // lib.optionalAttrs (reportClientId != "") {
          losos.report.clientId = lib.mkDefault reportClientId;
        }
        // lib.optionalAttrs (secureBootKey != "") {
          losos.secureBoot.privateKey = lib.mkDefault secureBootKey;
        };

      mkSystem =
        system:
        lib.nixosSystem {
          modules = [
            self.nixosModules.default
            proxySettings
            {
              # Use nixpkgs' standard glibc platform so its stock package
              # closures can substitute from cache.nixos.org.
              nixpkgs.hostPlatform = system;
              losos.version = lib.mkDefault version;
            }
            (
              { config, ... }:
              lib.optionalAttrs (proxyUrl != "") {
                # The image's update source and the artifact published to the
                # proxy must agree.
                losos.update.baseUrl = lib.mkDefault "${lib.removeSuffix "/" proxyUrl}/updates/${config.losos.channel}/${archOf system}/";
              }
            )
          ];
        };

      # The GSI: the same OS as one image for every Treble phone and tablet
      # that takes generic system images and runs Linux 5.10 or newer, over
      # Halium (nixos/halium/).
      # arm64 only, since that is what those devices are.
      gsiSystem = lib.nixosSystem {
        modules = [
          self.nixosModules.gsi
          proxySettings
          {
            nixpkgs.hostPlatform = "aarch64-linux";
            losos.version = lib.mkDefault version;
          }
        ];
      };

      archOf = system: lib.head (lib.splitString "-" system);
      configOf = system: self.nixosConfigurations."losos-desktop-${archOf system}".config;
    in
    {
      nixosModules.default = {
        imports = [
          ./nixos/modules
          common.nixosModules.system-control
        ];
      };
      nixosModules.gsi = ./nixos/halium;

      overlays.default = import ./nixos/pkgs;

      # pm with its plugins installed by the user's Home Manager
      # (docs/pm.md, "pm's plugins"): `programs.pm.enable = true`.
      # homeManagerModules is the older name Home Manager's docs still use.
      homeModules.pm = import ./nixos/home/pm.nix { inherit self; };
      homeManagerModules.pm = self.homeModules.pm;

      nixosConfigurations =
        lib.listToAttrs (
          map (system: lib.nameValuePair "losos-desktop-${archOf system}" (mkSystem system)) systems
        )
        // {
          losos-desktop-gsi-aarch64 = gsiSystem;
        };

      packages = forAllSystems (
        system: pkgs:
        let
          build = (configOf system).system.build;
        in
        {
          image = build.disk;
          installer = build.installerIso;
          installer-live-bundle = build.installerLiveBundle;
          qcow2 = build.qcow2;
          # On arm64 the release also carries the GSI's files, under the
          # same SHA256SUMS and signature, which is where the web flasher
          # (website/static/flasher/) downloads them from.
          release =
            if system == "aarch64-linux" then
              pkgs.runCommand "${build.releaseArtifacts.name}-with-gsi" { } ''
                mkdir -p $out
                # Both directories carry a SHA256SUMS, and one cp refuses to
                # overwrite a file it just created, so each copy drops its own
                # before the combined list is written.
                # -P keeps the installer ISO a link to its store path instead
                # of a third copy of it (see releaseArtifacts).
                cp -P ${build.releaseArtifacts}/* $out/
                rm $out/SHA256SUMS
                cp ${gsiSystem.config.system.build.gsiImages}/* $out/
                cd $out
                rm SHA256SUMS
                sha256sum -- * > SHA256SUMS
              ''
            else
              build.releaseArtifacts;
          uki = build.uki;
          toplevel = build.toplevel;
          # Packages of their own (derisk, pm, ...) are reached
          # through legacyPackages below, which `nix build .#<name>` falls
          # back to.
          default = build.disk;
        }
        // lib.optionalAttrs (system == "aarch64-linux") {
          # init_boot.img, vbmeta.img and userdata.simg.gz, with SHA256SUMS:
          # what the flasher writes. No update URL is baked into them.
          gsi = gsiSystem.config.system.build.gsiImages;
        }
        // lib.optionalAttrs (build ? windowsInstaller) {
          # The channel URL is compiled in, as in the UKI.
          windows-installer = build.windowsInstaller;
        }
      );

      # The whole of nixpkgs at the pinned revision, as this OS builds it:
      # glibc, with this repository's overlay. `nix build .#<package>`
      # reaches any of it, and `.#pm-payloads.<package>` is the same package
      # static and laid out for a pm build file to install (docs/nixos.md,
      # "nixpkgs in a pm build"). It is the system's own package set, so a
      # package here and the same package in the image are one store path.
      legacyPackages = forAllSystems (
        system: _: self.nixosConfigurations."losos-desktop-${archOf system}".pkgs
      );

      checks = forAllSystems (
        system: pkgs:
        {
          # Building the toplevel evaluates every module and every assertion in
          # them, which is most of what can go wrong in a configuration.
          toplevel = self.packages.${system}.toplevel;
        }
        # Each program's own test suite runs as part of its build.
        // lib.genAttrs [
          "losos-installer"
          "losos-report"
          "losos-hardware"
          "losos-peripherals"
          "losos-gaming"
          "losos-focus"
          "losos-power"
          "losos-security"
          "losos-swap"
          "losos-windows-installer"
          "derisk"
          "pm"
          "pm-plugins"
          "losos-adblock"
          "losos-backup"
          "losos-boxes"
          "losos-machine-labels"
          "losos-login-bridge"
          "losos-tokens"
        ] (name: self.legacyPackages.${system}.${name})
        // {
          # No source file passes 200 lines (tools/check-lines).
          line-limit = import ./tools/check-lines { inherit pkgs self; };
          home-manager-pm = import ./nixos/tests/home-manager-pm.nix {
            inherit self home-manager pkgs;
          };
          # Fake-sysfs tests for the compositor's DRM/KMS device choice; no GPU.
          losos-kms = self.legacyPackages.${system}.losos-kms.tests.select;
          # A Limine menu rewrite that would leave zero boot entries fails this check instead of shipping "config file contains no valid entries".
          limine-menu = import ./nixos/tests/limine-menu.nix { inherit pkgs; };
        }
        // lib.optionalAttrs (system == "aarch64-linux") {
          # Every GSI module and assertion, libhybris's build, and the
          # images themselves: mkbootimg, avbtool, the ext4 rootfs and its
          # sparse, compressed form only run when the images are built.
          gsi = self.packages.${system}.gsi;
          libhybris = self.legacyPackages.${system}.libhybris;
        }
        # Boots the image under QEMU and checks the systemd pieces are actually
        # in place. Needs KVM, which the test driver asks for, so a builder
        # without it refuses rather than running for hours.
        // lib.optionalAttrs (system == "x86_64-linux") {
          boot = pkgs.testers.runNixOSTest (import ./nixos/tests/boot.nix { inherit self; });
          # Driver choice from facter's report (hardware.nix, nvidia.nix).
          hardware = pkgs.testers.runNixOSTest ./nixos/tests/hardware.nix;
          # The same image on a legacy BIOS, started by Limine (bios.nix).
          boot-bios = pkgs.testers.runNixOSTest (import ./nixos/tests/boot-bios.nix { inherit self; });
          # The same image with Secure Boot on: shim, the signed Limine and
          # the signed UKI, and the Security page's check passing
          # (secure-boot.nix).
          secure-boot = pkgs.testers.runNixOSTest (import ./nixos/tests/secure-boot.nix { inherit self; });
          # hibernate is gone with hibernate.nix: the locked-down kernel
          # refuses to hibernate (kernel-hardening.nix).
          # The start-up sound reaches a sound card, and plays backwards at
          # shutdown (boot-sound.nix).
          boot-sound = pkgs.testers.runNixOSTest ./nixos/tests/boot-sound.nix;
          # LosOS boxes, one announcing _losos._tcp and one from before
          # that, found over mDNS and offered as applications (losos-boxes.nix).
          losos-boxes = pkgs.testers.runNixOSTest ./nixos/tests/losos-boxes.nix;
          # A real LosOS box, from the commit the losos client is pinned to,
          # beside the desktop: found by its announcement, signed in to with
          # losos, and backed up to (losos-box.nix).
          losos-box = pkgs.testers.runNixOSTest ./nixos/tests/losos-box.nix;
          # pm makes a machine from the guest template, which boots, lists its
          # apps and sends an app's window to the host over vsock
          # (machines.nix).
          machines = pkgs.testers.runNixOSTest ./nixos/tests/machines.nix;
          # A red machine reaches the host's DHCP and DNS and the internet and
          # nothing else, and the others only their own label's machines and
          # the LosOS boxes machine (machine-labels.nix).
          machine-labels = pkgs.testers.runNixOSTest ./nixos/tests/machine-labels.nix;
          # Encrypted DNS: names over HTTPS and no plain query leaving while
          # it is on, failing closed when the server is gone (adblock.nix).
          encrypted-dns = pkgs.testers.runNixOSTest ./nixos/tests/encrypted-dns.nix;
          # A security key and a smart card reader on the host, used from a
          # machine's half of the relay over vsock's loopback (tokens.nix).
          tokens = pkgs.testers.runNixOSTest ./nixos/tests/tokens.nix;
          # Signing in with an eID card: homed enrols the certificate that
          # may decrypt and logs a person in with the PIN, through the
          # relay and the eID machine's half, with SoftHSM for the card
          # (eid-signin.nix).
          eid-signin = pkgs.testers.runNixOSTest ./nixos/tests/eid-signin.nix;
          # USB devices plugged into sys-usb's controller wake it and reach
          # their machines, over and over, and it sleeps again once they are
          # gone (peripherals.nix).
          peripherals = pkgs.testers.runNixOSTest ./nixos/tests/peripherals.nix;
          # The network and files machines under load: connections, downloads
          # and DNS through the network machine, nmcli through losos-vm-call,
          # schizo mode cutting the host off, the machine destroyed and
          # started again; drives copied to and ejected from the files
          # machine, which powers off when idle (service-machines.nix).
          service-machines = pkgs.testers.runNixOSTest ./nixos/tests/service-machines.nix;
          # The portal machine: a host app's request starts it, an app in
          # another machine gets a copy of the file picked for it and saves
          # it back to the host, and it stops when idle (portal-machine.nix).
          portal-machine = pkgs.testers.runNixOSTest ./nixos/tests/portal-machine.nix;
          # Opening the Agent starts the person's own machine, whose window
          # reaches the host from its address, whose home is its own
          # encrypted disk, kept across starts, and whose tools channel their
          # session answers (agent.nix).
          agent-machine = pkgs.testers.runNixOSTest ./nixos/tests/agent-machine.nix;
          # Schizo mode: the kill switch before the network, the host's,
          # its names' and a machine's connections through the Tor gateway
          # to a Tor network of the test's own, and nothing out with the
          # gateway down (schizo.nix).
          schizo = pkgs.testers.runNixOSTest ./nixos/tests/schizo.nix;
          # derisk-terminal draws in software with no GPU and through GL when
          # asked, and both show its text and Nerd Font icons (terminal.nix).
          terminal = pkgs.testers.runNixOSTest ./nixos/tests/terminal.nix;
          # A person's backups reach a Nextcloud and a Forgejo laid out as a
          # LosOS box lays them out, files to one and a repository to the
          # other, then again after changes (backup.nix).
          backup = pkgs.testers.runNixOSTest ./nixos/tests/backup.nix;
          # Company accounts: a computer joined to a LosOS box's LosOS Login
          # (Authelia), the first login making each person's homed record,
          # refusals, the offline fallback to homed and a password changed
          # at the box (company.nix).
          company = pkgs.testers.runNixOSTest ./nixos/tests/company.nix;
          # Windows app support's containers: a person's rootless Podman from
          # the image's subordinate IDs, a container run through Windows app
          # support's pm and its podman plugin, and none of either for root
          # (windows-apps.nix).
          windows-apps = pkgs.testers.runNixOSTest ./nixos/tests/windows-apps.nix;
          # The games machine's template lists both launchers, so the
          # palette offers them before the machine has ever run
          # (games-machine.nix).
          games-machine =
            let
              templates = self.nixosConfigurations.losos-desktop-x86_64.config.system.build.machineTemplates;
            in
            pkgs.runCommand "losos-games-machine-apps" { } ''
              apps=${templates}/share/losos/machines/losos-games.apps
              grep -qxP 'losos-epic\tEpic Games Launcher' "$apps"
              grep -qP '^com\.heroicgameslauncher\.hgl\tHeroic Games Launcher$' "$apps"
              touch $out
            '';
          # The gaming machine without a card to give it: the card refused
          # for want of an IOMMU, a boot that carries on, and a definition
          # libvirt's schema accepts with nothing on it that says virtual
          # machine (gaming.nix).
          gaming = pkgs.testers.runNixOSTest ./nixos/tests/gaming.nix;
          # Focus mode as a game turns it on: gamemoderun in a session freezes
          # the background slices and stops what focus stops, and the game
          # exiting or its player logging out undoes it (focus.nix).
          focus = pkgs.testers.runNixOSTest ./nixos/tests/focus.nix;
          # Power saving on battery: the unit a boot on battery would run
          # takes a machine through battery and back through AC, and every
          # setting powertop changed is back as it was (power.nix).
          power = pkgs.testers.runNixOSTest ./nixos/tests/power.nix;
          installer-boot = pkgs.testers.runNixOSTest (
            import ./nixos/tests/installer-boot.nix { inherit self; }
          );
          # The Try entry's initrd attaching the ISO's disk, with the medium
          # plugged in late (try.nix).
          try-attach = import ./nixos/tests/try-attach.nix { inherit self pkgs; };
          installer-boot-bios = pkgs.testers.runNixOSTest (
            import ./nixos/tests/installer-boot.nix {
              inherit self;
              bios = true;
            }
          );
        }
      );

      # VM tests that need the internet, which the sandbox `checks` build
      # in has none of. CI's android-desktop job builds each one's driver
      # and runs it outside the sandbox.
      networkTests = forAllSystems (
        system: pkgs:
        lib.optionalAttrs (system == "x86_64-linux") {
          # Android app support in the booted image: the Pixel set up and
          # booted inside it, and an app as a window of the desktop's
          # (android-apps.nix).
          android-apps = pkgs.testers.runNixOSTest (import ./nixos/tests/android-apps.nix { inherit self; });
        }
      );

      apps = forAllSystems (
        system: pkgs:
        let
          config = configOf system;
          machine =
            {
              x86_64-linux = "q35,accel=kvm:tcg";
              aarch64-linux = "virt,accel=kvm:tcg -cpu max";
            }
            .${system};
          vm = pkgs.writeShellApplication {
            name = "losos-desktop-vm";
            runtimeInputs = [
              pkgs.qemu
              pkgs.coreutils
            ];
            # A writable copy, grown to a size first boot can lay a whole disk
            # out on: repart needs room for slot B, root, /home and swap, and
            # refuses a disk under about 51G with two 16G /usr slots.
            text = ''
              disk=''${LOSOS_DISK:-losos-desktop.qcow2}
              vars=''${disk%.qcow2}-efivars.fd
              if [ ! -e "$disk" ]; then
                qemu-img create -f qcow2 -F qcow2 -b ${config.system.build.qcow2} "$disk" 64G
              fi
              # The firmware's variable store is per machine and writable.
              # Limine records which loader started and which partition
              # the boot came from (LoaderInfo, LoaderDevicePartUUID).
              if [ ! -e "$vars" ]; then
                install -m 0644 ${pkgs.OVMF.variables} "$vars"
              fi
              exec qemu-system-${config.losos.arch.name} -machine ${machine} \
                -drive if=pflash,format=raw,readonly=on,file=${pkgs.OVMF.firmware} \
                -drive if=pflash,format=raw,file="$vars" \
                -m 4096 -smp 4 \
                -device virtio-vga -device virtio-net-pci,netdev=n0 -netdev user,id=n0 \
                -drive if=virtio,file="$disk" "$@"
            '';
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

      devShells = forAllSystems (
        system: pkgs: {
          default = pkgs.mkShell {
            packages = with pkgs; [
              nixfmt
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
        }
      );

      formatter = forAllSystems (system: pkgs: pkgs.nixfmt-tree);
    };
}
