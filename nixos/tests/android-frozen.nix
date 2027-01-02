# A Pixel that started and then answers nothing for four minutes is started
# again (android-app-support/connection.sh), from nothing and not from its
# snapshot, also when only the unit that lists its apps is there to notice:
# that unit ends with the Pixel, so it cannot be what starts it again.
#
# A new Pixel that refuses this computer's key is started again too, with an
# empty disk. That is bob's; alice's has been used.
#
# A stop saves the Pixel first, and only the start after it goes on from there.
#
# The command and its units are the image's own. The emulator and adb are
# stand-ins: a Pixel's first start does not answer, and its second one does.
{ ... }:

{
  name = "losos-desktop-android-frozen";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      adb = pkgs.writeShellScriptBin "adb" ''
        case "$*" in
          keygen*) touch "$2" && echo key > "$2.pub" ;;
          "nodaemon server")
            exec ${pkgs.socat}/bin/socat \
              "UNIX-LISTEN:''${ADB_SERVER_SOCKET#localfilesystem:},fork,unlink-early" /dev/null ;;
          devices)
            if [ -e "$HOME/.local/share/android-app-support/avd/pixel.avd/new" ]; then
              printf 'emulator-5572\tunauthorized\n'
            fi ;;
          *"emu avd snapshot save default_boot") echo saved >> "$HOME/stops"; echo OK ;;
          *"emu kill") echo clean >> "$HOME/stops" ;;
          *"getprop sys.boot_completed")
            [ "$(wc -l < "$HOME/starts")" -gt 1 ] && echo 1 ;;
          *"am get-started-user-state 0")
            [ -e "$HOME/restarts" ] || echo RUNNING_UNLOCKED ;;
        esac
      '';
      emulator = pkgs.writeShellScript "emulator" ''
        echo "$*" >> "$HOME/starts"
        echo "INFO | Boot completed in 1000 ms"
        exec sleep infinity
      '';
    in
    {
      imports = [ ../modules/android-apps.nix ];
      nixpkgs.overlays = [
        (import ../pkgs)
        (final: prev: {
          android-app-support = prev.android-app-support.override {
            android-tools = adb;
            buildFHSEnv = { name, ... }: final.writeShellScriptBin name ''exec "$@"'';
          };
        })
      ];
      users.users = {
        alice = {
          isNormalUser = true;
          uid = 1000;
          linger = true;
        };
        bob = {
          isNormalUser = true;
          uid = 1001;
          linger = true;
        };
      };
      # What the setup leaves behind.
      system.activationScripts.pixel.text = ''
        for person in alice bob; do
          data=/home/$person/.local/share/android-app-support
          image=$data/sdk/system-images/${pkgs.android-app-support.image.target}/${pkgs.android-app-support.image.tag}/x86_64
          mkdir -p $data/avd/pixel.avd $data/sdk/emulator $image
          touch $data/avd/pixel.ini $image/system.img
          ln -sfn ${emulator} $data/sdk/emulator/emulator
        done
        touch /home/bob/.local/share/android-app-support/avd/pixel.avd/new
        chown -R alice:users /home/alice
        chown -R bob:users /home/bob
      '';
      system.activationScripts.pixel.deps = [ "users" ];
    };

  testScript = ''
    def alice(command):
        return f"systemctl --user -M alice@ {command}"

    def bob(command):
        return f"systemctl --user -M bob@ {command}"

    machine.wait_for_unit("user@1000.service")
    machine.wait_for_unit("user@1001.service")

    with subtest("a new Pixel that refuses this computer is started again soon"):
        machine.succeed(bob("start android-app-support.service"))
        machine.wait_until_succeeds("grep -c . /home/bob/starts | grep -qx 2", timeout=200)

    with subtest("with an empty disk, until it has let this computer in"):
        machine.succeed("tail -n 1 /home/bob/starts | grep -q -e -wipe-data")
        machine.wait_until_fails(
            "test -e /home/bob/.local/share/android-app-support/avd/pixel.avd/new"
        )
        machine.succeed(bob("restart android-app-support.service"))
        machine.wait_until_succeeds("grep -c . /home/bob/starts | grep -qx 3")
        machine.fail("tail -n 1 /home/bob/starts | grep -q -e -wipe-data")
        machine.succeed(bob("stop android-app-support.service"))

    with subtest("a Pixel that answers nothing is started again"):
        machine.succeed(alice("start android-app-support.service"))
        machine.wait_until_succeeds("grep -c . /home/alice/starts | grep -qx 1")
        machine.wait_until_succeeds(alice("is-active android-app-support-apps.service"))
        machine.wait_until_succeeds("grep -c . /home/alice/starts | grep -qx 2", timeout=400)

    with subtest("from nothing, and without saving the frozen one"):
        machine.succeed("tail -n 1 /home/alice/starts | grep -q -e -no-snapshot-load")
        machine.fail("test -e /home/alice/stops")
        machine.fail("grep -q -e -wipe-data /home/alice/starts")

    with subtest("it stays, and its apps are listed again"):
        machine.wait_until_succeeds(alice("is-active android-app-support.service"))
        machine.wait_until_succeeds(alice("is-active android-app-support-apps.service"))

    with subtest("Android whose core starts again by itself is waited for"):
        begin = "su -l alice -c 'XDG_RUNTIME_DIR=/run/user/1000 timeout 15 android-app-support start'"
        machine.succeed("touch /home/alice/restarts")
        machine.fail(begin)
        machine.succeed("rm /home/alice/restarts")
        machine.succeed(begin)
        machine.succeed("grep -c . /home/alice/starts | grep -qx 2")

    with subtest("stopping it saves it"):
        machine.succeed(alice("stop android-app-support.service"))
        machine.succeed("printf 'saved\\nclean\\n' | cmp - /home/alice/stops")

    with subtest("the next start goes on from there, and only that one"):
        machine.succeed(alice("start android-app-support.service"))
        machine.wait_until_succeeds("grep -c . /home/alice/starts | grep -qx 3")
        machine.fail("tail -n 1 /home/alice/starts | grep -q -e -no-snapshot-load")
        machine.succeed(alice("kill --signal=KILL android-app-support.service"))
        machine.wait_until_fails(alice("is-active android-app-support.service"))
        machine.succeed(alice("start android-app-support.service"))
        machine.wait_until_succeeds("grep -c . /home/alice/starts | grep -qx 4")
        machine.succeed("tail -n 1 /home/alice/starts | grep -q -e -no-snapshot-load")
  '';
}
