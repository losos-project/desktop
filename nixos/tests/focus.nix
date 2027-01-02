# Focus mode (focus.nix, docs/focus-mode.md), the way a game turns it on:
# `gamemoderun` in a person's session asks GameMode, whose start script is
# `losos-focus start`. Checked in the kernel's own cgroup files, not in what
# systemd reports: the system's and the person's background slices are
# frozen while the game runs, the timers and the service focus stops are
# stopped, and all of it carries on when the game exits or the person logs
# out. polkit lets the person on the seat start their own focus unit and
# nobody else's. Ollama (stand-in-model.py) stops too, and nobody can take
# its address meanwhile. A window that fills the screen pauses the same
# without GameMode and leaves Ollama running (fullscreen.nix).
{ lib, ... }:

{
  name = "losos-desktop-focus";

  # losos-focus from the OS's overlay: the derivation the image builds.
  node.pkgsReadOnly = false;

  nodes.machine = ./focus-machine.nix;

  testScript = ''
    import time

    # A dash in a slice's name nests it: losos-background.slice is in
    # losos.slice.
    system = "/sys/fs/cgroup/losos.slice/losos-background.slice/cgroup.events"
    person = "/sys/fs/cgroup/user.slice/user-1000.slice/user@1000.service/background.slice/cgroup.events"

    def frozen(events):
        return machine.succeed(f"grep '^frozen ' {events}").split()[1] == "1"

    def user(command):
        return f"su alice -c 'XDG_RUNTIME_DIR=/run/user/1000 systemctl --user {command}'"

    def user_active(unit):
        return machine.execute(user(f"is-active {unit}"))[0] == 0

    def fullscreen(verb):
        machine.succeed(user(f"--no-block {verb} derisk-fullscreen.target"))

    def wait_for_frozen(value):
        for events in [system, person]:
            machine.wait_until_succeeds(f"grep -qx 'frozen {value}' {events}", timeout=60)

    def moving(file):
        before = machine.succeed(f"cat {file}")
        time.sleep(1.5)
        return machine.succeed(f"cat {file}") != before

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("ticker.service")
    machine.wait_for_unit("ollama.service")
    machine.wait_for_unit("late.timer")
    machine.wait_until_succeeds("pgrep -u alice -t tty1 bash")
    machine.wait_for_unit("ticker.service", "alice")
    shell = machine.succeed("pgrep -u alice -t tty1 bash").split()[0]

    with subtest("polkit lets the person on the seat start their own focus and nothing else"):
        def may(unit, verb="start", pid=shell, action="org.freedesktop.systemd1.manage-units"):
            return machine.execute(
                f"pkcheck --action-id {action} --process {pid} --detail unit {unit} --detail verb {verb}"
            )[0] == 0
        assert may("losos-focus@alice.service")
        assert may("losos-focus@alice.service", "stop")
        assert may("losos-fullscreen@alice.service")
        assert not may("losos-fullscreen@bob.service")
        assert not may("losos-focus@alice.service", "restart")
        assert not may("losos-focus@bob.service")
        assert not may("ollama.service", "stop")
        assert may("-", "-", action="com.feralinteractive.GameMode.governor-helper")
        assert not may("-", "-", action="com.feralinteractive.GameMode.gpu-helper")
        # bob has no session on the seat.
        machine.fail("su bob -c 'systemctl --no-ask-password start losos-focus@bob.service'")

    with subtest("a game turns focus on"):
        assert moving("/run/ticker") and moving("/run/user/1000/ticker")
        assert user_active("systemd-tmpfiles-clean.timer")
        # What the person sees, for the pull request's pictures, without
        # kernel messages landing in the middle of them.
        machine.succeed("dmesg -n 1")
        machine.send_chars("clear; losos-focus status | tee /tmp/off\n")
        machine.wait_until_succeeds("test -s /tmp/off")
        time.sleep(1)
        machine.screenshot("focus-off")
        machine.send_chars("gamemoderun sleep 600 &\n")
        machine.wait_until_succeeds("systemctl is-active losos-focus@alice.service")
        machine.wait_until_succeeds(f"grep -qx 'frozen 1' {system}")
        machine.wait_until_succeeds(f"grep -qx 'frozen 1' {person}")
        machine.send_chars("clear; losos-focus status | tee /tmp/on\n")
        machine.wait_until_succeeds("test -s /tmp/on")
        time.sleep(1)
        machine.screenshot("focus-on")
        assert not moving("/run/ticker") and not moving("/run/user/1000/ticker")
        machine.fail("systemctl is-active ollama.service")
        machine.fail("systemctl is-active late.timer")
        assert not user_active("systemd-tmpfiles-clean.timer")

    with subtest("nobody can stand in for the model server while it is stopped"):
        for host in ["127.0.0.1", "::1"]:
            taken = machine.fail(f"su bob -c 'timeout 5 nc -l {host} 11434' 2>&1")
            assert "in use" in taken, taken
        for host in ["127.0.0.1", "[::1]"]:
            answer = machine.succeed(f"su bob -c 'curl -s http://{host}:11434/v1/models'")
            assert "focus mode" in answer, answer

    with subtest("the game exiting turns it off"):
        machine.send_chars("kill %1\n")
        # GameMode's reaper notices the exit within five seconds.
        machine.wait_until_fails("systemctl is-active losos-focus@alice.service", timeout=60)
        machine.wait_until_succeeds(f"grep -qx 'frozen 0' {system}")
        machine.wait_until_succeeds(f"grep -qx 'frozen 0' {person}")
        machine.wait_for_unit("ollama.service")
        machine.wait_for_unit("late.timer")
        assert user_active("systemd-tmpfiles-clean.timer")
        assert moving("/run/ticker") and moving("/run/user/1000/ticker")

    with subtest("a window that fills the screen pauses the same, but not the model"):
        fullscreen("start")
        wait_for_frozen(1)
        machine.succeed("systemctl is-active losos-fullscreen@alice.service ollama.service")
        machine.fail("systemctl is-active losos-focus@alice.service")
        machine.fail("systemctl is-active late.timer")
        assert not user_active("systemd-tmpfiles-clean.timer")

    with subtest("a game in that window keeps focus when the window goes first"):
        machine.send_chars("gamemoderun sleep 600 &\n")
        machine.wait_until_succeeds("systemctl is-active losos-focus@alice.service")
        fullscreen("stop")
        machine.wait_until_fails("systemctl is-active losos-fullscreen@alice.service")
        assert frozen(system) and frozen(person)
        machine.send_chars("kill $!\n")
        wait_for_frozen(0)
        machine.wait_for_unit("late.timer")
        machine.wait_for_unit("ollama.service")
        assert user_active("systemd-tmpfiles-clean.timer")

    with subtest("a window that fills the screen for a moment leaves nothing paused"):
        fullscreen("start")
        fullscreen("stop")
        machine.wait_until_fails("systemctl is-active losos-fullscreen@alice.service")
        wait_for_frozen(0)
        machine.wait_for_unit("late.timer")
        assert moving("/run/ticker") and moving("/run/user/1000/ticker")

    with subtest("logging out turns it off too"):
        machine.send_chars("gamemoderun sleep 600 &\n")
        machine.wait_until_succeeds("systemctl is-active losos-focus@alice.service")
        machine.wait_until_succeeds(f"grep -qx 'frozen 1' {system}")
        machine.succeed("systemctl stop getty@tty1.service")
        machine.succeed("loginctl terminate-user alice")
        machine.wait_until_fails("systemctl is-active losos-focus@alice.service", timeout=60)
        machine.wait_until_succeeds(f"grep -qx 'frozen 0' {system}")
        machine.wait_for_unit("ollama.service")
        assert moving("/run/ticker")
  '';
}
