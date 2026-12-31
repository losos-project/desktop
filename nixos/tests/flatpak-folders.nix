# The person's folders for a Flatpak app that was published to have the home
# folder (modules/flatpak-folders.nix, docs/flatpak-folders.md): it sees their
# names, and waits for the person when it opens one. A stand-in for the portal
# backend answers (folder-answers.py), because the portal machine needs KVM.
{ lib, pkgs, ... }:

{
  name = "losos-desktop-flatpak-folders";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [ ../modules/flatpak.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      environment.etc."flatpak-probe".source = pkgs.callPackage ./flatpak-probe.nix { };
      # What opens apps on the image (modules/flatpak-apps.nix).
      environment.systemPackages = [ (lib.hiPrio pkgs.losos-app-machine.flatpak) ];
      systemd.user.services.folder-answers = {
        wantedBy = [ "default.target" ];
        environment.GI_TYPELIB_PATH = lib.makeSearchPathOutput "out" "lib/girepository-1.0" [
          pkgs.glib
          pkgs.gobject-introspection
        ];
        serviceConfig.ExecStart = "${
          pkgs.python3.withPackages (p: [ p.pygobject3 ])
        }/bin/python3 ${./folder-answers.py} /home/alice/desk";
      };
      systemd.tmpfiles.rules = [ "d /home/alice/desk 0700 alice users" ];
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
    };

  testScript = ''
    import shlex

    session = "export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; "
    home = "/home/alice"
    asked = f"{home}/desk/asked"

    def as_alice(command):
        return f"su -l alice -c {shlex.quote(session + command)}"

    def app(script):
        return as_alice(f"flatpak run --command=sh org.losos.Probe -c {shlex.quote(script)}")

    def answer(number):
        machine.succeed(f"echo {number} > {home}/desk/answer; rm -f {asked}")

    def questions():
        return machine.succeed(f"cat {asked} 2>/dev/null || true").splitlines()

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@1000.service")
    machine.wait_until_succeeds("mountpoint -q /run/user/1000/losos-folders || grep -q losos-folders /proc/mounts")
    machine.succeed(
        as_alice(
            "mkdir -p Documents Music Pictures .secrets"
            " && echo song > Music/song && echo letter > Documents/letter && echo key > .secrets/key"
            " && flatpak remote-add --user --no-gpg-verify probe file:///etc/flatpak-probe"
            " && flatpak install --user --noninteractive -y probe org.losos.Probe"
        )
    )

    with subtest("an app sees which folders there are, and nobody is asked"):
        answer(0)
        names = machine.succeed(app("ls -a ~")).split()
        print(names)
        assert {"Documents", "Music", "Pictures"} <= set(names), names
        assert ".secrets" not in names, names
        assert questions() == []

    with subtest("the person is asked once, and the app has the folder"):
        assert machine.succeed(app("cat ~/Music/song; echo new > ~/Music/made")).strip() == "song"
        machine.succeed(f"grep -qx new {home}/Music/made")
        assert machine.succeed(f"stat -c %U {home}/Music/made").strip() == "alice"
        asks = questions()
        print(asks)
        assert len(asks) == 1 and "Let Probe open your Music folder?" in asks[0], asks
        answer(1)
        machine.succeed(app("ls ~/Music"))
        machine.succeed(as_alice("systemctl --user restart losos-folders"), app("ls ~/Music"))
        assert questions() == []

    with subtest("a no holds, and says nothing of what is in the folder"):
        machine.fail(app("cat ~/Documents/letter"))
        machine.fail(app("ls ~/Documents"))
        machine.fail(app("echo x > ~/Documents/letter"))
        machine.succeed(f"grep -qx letter {home}/Documents/letter")
        assert len(questions()) == 1, questions()

    with subtest("a dialog that was closed is no answer: the next start asks again"):
        answer(2)
        machine.fail(app("ls ~/Pictures || ls ~/Pictures"))
        assert len(questions()) == 1, questions()
        answer(0)
        machine.succeed(app("ls ~/Pictures"))
        assert len(questions()) == 1, questions()

    with subtest("the person takes an answer back, and the app loses the folder at once"):
        own = f"{home}/.var/app/org.losos.Probe/home"
        waits = "exec 3< ~/Music/song; echo up > ~/up; while [ -e ~/up ]; do sleep 1; done; ls ~/Music > ~/got; cat <&3 >> ~/got; echo end > ~/end"
        machine.succeed(f"systemd-run --unit=reader {app(waits)}")
        machine.wait_for_file(f"{own}/up")
        answer(1)
        machine.succeed(as_alice("flatpak permission-remove losos-folders Music org.losos.Probe"))
        machine.succeed(f"rm {own}/up")
        machine.wait_for_file(f"{own}/end")
        machine.succeed(f"test ! -s {own}/got")
        assert len(questions()) == 1, questions()

    with subtest("an app that was opened ahead of time asks once it is shown"):
        machine.succeed(as_alice("flatpak permission-remove losos-folders Music org.losos.Probe"))
        answer(0)
        looks = "echo up > ~/up; ls ~/Music > ~/seen; echo end > ~/shown"
        ready = f"flatpak run --ready --command=sh org.losos.Probe -c {shlex.quote(looks)}"
        machine.succeed(f"systemd-run --unit=ahead {as_alice(ready)}")
        machine.wait_for_file(f"{own}/up")
        machine.sleep(3)
        assert questions() == []
        waiting = "/run/user/1000/losos-app-machine/waiting/org.losos.Probe"
        machine.succeed(as_alice(f"${lib.getExe pkgs.socat} -u /dev/null UNIX-CONNECT:{waiting}"))
        machine.wait_for_file(f"{own}/shown")
        machine.succeed(f"grep -qx song {own}/seen")
        assert len(questions()) == 1, questions()

    with subtest("an app that is killed while it waits ends, and its dialog closes"):
        machine.succeed(as_alice("flatpak permission-remove losos-folders Music org.losos.Probe"))
        machine.succeed(f"rm -f {home}/desk/answer {asked}")
        machine.succeed(f"systemd-run --unit=waits {app('ls ~/Music')}")
        machine.wait_for_file(asked)
        machine.succeed(as_alice("flatpak kill org.losos.Probe"))
        machine.wait_until_succeeds(f"grep -qx 'org.losos.Probe|closed' {asked}", timeout=30)
        machine.wait_until_fails("systemctl is-active waits", timeout=30)

    with subtest("a program outside the sandbox gets nothing here and asks nothing"):
        answer(0)
        machine.fail(as_alice("ls /run/user/1000/losos-folders/by-app/org.losos.Probe/Music"))
        assert questions() == []

    with subtest("what the person gave the app needs no question"):
        machine.succeed(as_alice("flatpak override --user --filesystem=home org.losos.Probe"))
        assert machine.succeed(app("cat ~/Music/song ~/.secrets/key")).split() == ["song", "key"]
        assert questions() == []
  '';
}
