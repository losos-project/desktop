# The package portal (modules/packages.nix, docs/packages.md): each kind of
# package is told by what is in it and goes to its own system, once the person
# says yes, and an app in Flatpak's sandbox can ask for that and is named.
#
# Windows, Android, macOS, Ubuntu and Fedora are stand-ins that write down what
# they are told (packages/guest.sh). iOS is the image's own app support, with a
# program of our own in Apple's place (apple-systems.nix). Flatpak is itself. A
# stand-in for the portal backend answers (folder-answers.py), because the
# portal machine needs KVM.
{
  name = "losos-desktop-packages";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      python = pkgs.python3.withPackages (p: [ p.pygobject3 ]);
      typelibs = lib.makeSearchPathOutput "out" "lib/girepository-1.0" [
        pkgs.glib
        pkgs.gobject-introspection
      ];
      standIn = command: {
        wantedBy = [ "default.target" ];
        environment.GI_TYPELIB_PATH = typelibs;
        serviceConfig.ExecStart = "${python}/bin/python3 ${command}";
      };
      probe = pkgs.callPackage ./flatpak-probe.nix { };
    in
    {
      imports = [
        ../modules/flatpak.nix
        ../modules/packages.nix
        ../modules/apple-systems.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      environment.etc = {
        "flatpak-probe".source = probe;
        "test-system".source = import ./apple-systems { inherit pkgs; };
        "samples".source =
          pkgs.runCommand "samples"
            {
              nativeBuildInputs = [
                pkgs.flatpak
                pkgs.cdrkit
              ];
            }
            ''
              ${python}/bin/python3 ${./packages/samples.py} $TMPDIR/samples
              cp -r $TMPDIR/samples $out
              export HOME=$TMPDIR
              flatpak build-bundle ${probe} $out/probe.flatpak org.losos.Probe stable
            '';
      };
      environment.systemPackages = [
        pkgs.xdg-utils
        pkgs.glib.bin
        # Router itself has a test of its own (router.nix).
        (pkgs.writeShellScriptBin "losos-router" ''
          echo "router $*" >> ~/desk/told
          echo 'C:\Users\Ann\Downloads\OFFICE'
        '')
        (lib.hiPrio pkgs.losos-app-machine.flatpak)
      ]
      ++
        map (name: pkgs.writeShellScriptBin "${name}-app-support" (builtins.readFile ./packages/guest.sh))
          [
            "windows"
            "android"
            "macos"
            "ubuntu"
            "fedora"
          ];
      systemd.user.services = {
        folder-answers = standIn "${./folder-answers.py} /home/alice/desk";
        notices = standIn "${./packages/notices.py} /home/alice/desk/said /home/alice/.local/share/ios-app-support/idroid-daemon.sock";
        android-app-support-setup.serviceConfig = {
          Type = "oneshot";
          ExecStart = "/run/current-system/sw/bin/android-app-support setup";
        };
      };
      systemd.tmpfiles.rules = [ "d /home/alice/desk 0700 alice users" ];
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
      virtualisation.memorySize = 2048;
    };

  testScript = builtins.readFile ./packages/steps.py + builtins.readFile ./packages/installers.py;
}
