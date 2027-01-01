# The handbook's entry (modules/handbook.nix): it starts Danube's machine, and
# has it open the pages that are on the machine's disc. The machine is this
# one: a guest agent of its own stands in for the one in a machine, and a
# script for Danube.
{ ... }:

{
  name = "losos-desktop-handbook";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      disc = pkgs.runCommand "disc.iso" { nativeBuildInputs = [ pkgs.xorriso ]; } ''
        mkdir tree
        cp -r ${pkgs.callPackage ../pkgs/danube-handbook.nix { }} tree/handbook
        xorriso -as mkisofs -quiet -J -R -V cidata -o $out tree
      '';
      guestRun = pkgs.writeShellScriptBin "losos-guest-run" (
        builtins.replaceStrings [ "@user@" "@display@" ] [ "alice" "wayland-0" ] (
          builtins.readFile ../guest/losos-guest-run.sh
        )
      );
      # It writes down the page, once it has found the script that the page's
      # site is made of.
      danube = pkgs.writeShellScriptBin "danube" ''
        page=''${1#file://}
        site=''${page%/sections/index.html}
        script=$(grep -o 'assets/js/main[^"]*' "$site/index.html")
        test -s "$page" && test -s "$site/$script" &&
          echo "$1 $LOSOS_LANG $WAYLAND_DISPLAY" >> ~/opened
      '';
    in
    {
      imports = [
        ../modules/handbook.nix
        ../modules/machine-keeper.nix
      ];
      options.losos.common.branding.mark = lib.mkOption { default = "/logo.png"; };
      config = {
        nixpkgs.overlays = [ (import ../pkgs) ];
        documentation.nixos.enable = false;
        system.nixos.distroName = "Example OS";
        virtualisation.qemu.options = [ "-cdrom ${disc}" ];
        environment.systemPackages = [
          danube
          guestRun
        ];
        # Arch has the programs of the system in there.
        systemd.tmpfiles.rules = [ "L /usr/local/bin - - - - /run/current-system/sw/bin" ];
        systemd.services."losos-machine@danube" = {
          serviceConfig = {
            RuntimeDirectory = "losos-vm/danube losos-agent";
            ExecStart = lib.concatStringsSep " " [
              "${pkgs.qemu_kvm.ga}/bin/qemu-ga"
              "--method=unix-listen"
              "--path=/run/losos-vm/danube/agent.sock"
              "--statedir=/run/losos-agent"
            ];
          };
        };
        users.users.alice = {
          isNormalUser = true;
          uid = 1000;
          extraGroups = [ "wheel" ];
          linger = true;
        };
      };
    };

  testScript = ''
    import shlex

    session = "export LANG=sk_SK.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; "
    entry = "/run/current-system/sw/share/applications/losos-handbook.desktop"
    pages = "/usr/local/share/doc/losos-handbook"
    opened = f"file://{pages}/site/sections/index.html sk_SK.UTF-8 wayland-0\n"

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@1000.service")

    with subtest("it is called after the system, and NixOS's manual is not there"):
        machine.succeed(f"grep -qx 'Name=Example OS handbook' {entry}")
        machine.succeed("test ! -e /run/current-system/sw/share/applications/nixos-manual.desktop")

    run = machine.succeed(f"sed -n 's/^Exec=//p' {entry}").strip()
    alice = f"su -l alice -c {shlex.quote(session + run)} 2>&1"

    with subtest("without Danube's machine it says so"):
        print(machine.fail(alice))

    machine.succeed(
        "busctl call org.losos.Machines /org/losos/Machines org.losos.Machines Define s "
        "\"<domain type='kvm'><name>danube</name><memory unit='MiB'>64</memory>"
        "<os><type arch='x86_64' machine='q35'>hvm</type></os><devices/></domain>\""
    )

    def opens(times):
        machine.succeed(alice)
        machine.wait_until_succeeds(f"test $(wc -l < ~alice/opened) = {times}", timeout=60)
        assert machine.succeed("cat ~alice/opened") == opened * times

    with subtest("it starts the machine and opens the pages of its disc there"):
        opens(1)
        machine.succeed("systemctl is-active losos-machine@danube.service")

    with subtest("the disc's pages are copied again only when they are others"):
        machine.succeed(f"touch {pages}/kept")
        opens(2)
        machine.succeed(f"test -e {pages}/kept && echo older > {pages}/version")
        opens(3)
        machine.succeed(f"test ! -e {pages}/kept")

    with subtest("the disc is put away"):
        machine.fail("mountpoint -q /run/losos-handbook")
  '';
}
