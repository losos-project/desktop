# A Pixel that started and then answers nothing for four minutes is started
# again (android-app-support/connection.sh), from nothing and not from its
# snapshot, also when only the unit that lists its apps is there to notice:
# that unit ends with the Pixel, so it cannot be what starts it again.
#
# The command and its units are the image's own. The emulator and adb are
# stand-ins: a Pixel's first start is frozen, and its second one answers.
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
          *"emu kill") echo clean >> "$HOME/stops" ;;
          *"getprop sys.boot_completed")
            [ "$(wc -l < "$HOME/starts")" -gt 1 ] && echo 1 ;;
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
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
      # What the setup leaves behind.
      system.activationScripts.pixel.text = ''
        data=/home/alice/.local/share/android-app-support
        image=$data/sdk/system-images/${pkgs.android-app-support.image.target}/${pkgs.android-app-support.image.tag}/x86_64
        mkdir -p $data/avd $data/sdk/emulator $image
        touch $data/avd/pixel.ini $image/system.img
        ln -sfn ${emulator} $data/sdk/emulator/emulator
        chown -R alice:users /home/alice
      '';
      system.activationScripts.pixel.deps = [ "users" ];
    };

  testScript = ''
    def alice(command):
        return f"systemctl --user -M alice@ {command}"

    machine.wait_for_unit("user@1000.service")

    with subtest("a Pixel that answers nothing is started again"):
        machine.succeed(alice("start android-app-support.service"))
        machine.wait_until_succeeds("grep -c . /home/alice/starts | grep -qx 1")
        machine.wait_until_succeeds(alice("is-active android-app-support-apps.service"))
        machine.wait_until_succeeds("grep -c . /home/alice/starts | grep -qx 2", timeout=400)

    with subtest("from nothing, and without saving the frozen one"):
        machine.succeed("tail -n 1 /home/alice/starts | grep -q -e -no-snapshot-load")
        machine.fail("test -e /home/alice/stops")

    with subtest("it stays, and its apps are listed again"):
        machine.wait_until_succeeds(alice("is-active android-app-support.service"))
        machine.wait_until_succeeds(alice("is-active android-app-support-apps.service"))

    with subtest("stopping it saves it"):
        machine.succeed(alice("stop android-app-support.service"))
        machine.succeed("grep -qx clean /home/alice/stops")
  '';
}
