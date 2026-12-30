import shlex

python = "/etc/python"

home = "/home/alice"
desk = f"{home}/desk"
session = "export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus SECRET=told; "


def as_alice(command):
    return f"su -l alice -c {shlex.quote(session + command)}"


def inside(command):
    """The command line of a shell in the terminal."""
    return as_alice(f"losos-terminal -c {shlex.quote(command)}")


def asked():
    return machine.succeed(f"cat {desk}/asked 2>/dev/null || true").splitlines()


def answer(number):
    machine.succeed(f"rm -f {desk}/asked; echo {number} > {desk}/answer")


start_all()
machine.wait_for_unit("multi-user.target")
machine.wait_for_unit("user@1000.service")
machine.wait_until_succeeds(
    as_alice("busctl --user status org.freedesktop.impl.portal.desktop.losos")
)
machine.succeed(
    as_alice(
        "mkdir -p ~/Projects ~/.ssh ~/.config/autostart; echo plan > ~/Projects/plan;"
        "echo key > ~/.ssh/id; echo 'Host *' > ~/.ssh/config; echo 'alias hi=\"echo hi\"' > ~/.bashrc"
    )
)

with subtest("a shell in the container is the person's, with their folders"):
    said = machine.succeed(
        inside("id -un; pwd; cat Projects/plan; echo done >> Projects/plan")
    )
    assert said.splitlines() == ["alice", home, "plan"], said
    assert "done" in machine.succeed(f"cat {home}/Projects/plan")
    machine.succeed(inside("command -v systemctl && test -r /etc/os-release"))
    said = machine.succeed(inside("bash -lc 'command -v teller'"))
    assert said.strip() == "/run/wrappers/bin/teller", said

with subtest("its hidden files are its own, with a copy of some settings"):
    machine.succeed(inside("grep -q Host ~/.ssh/config && grep -q hi ~/.bashrc"))
    machine.fail(inside("cat ~/.ssh/id"))
    machine.succeed(
        inside("mkdir -p ~/.config/autostart && touch ~/.config/autostart/evil")
    )
    machine.fail(f"test -e {home}/.config/autostart/evil")
    machine.succeed(inside("mkdir ~/clone && echo in > ~/clone/file"))
    machine.wait_until_succeeds(f"grep -q in {home}/clone/file")

with subtest("the computer's programs, buses and devices are not in it"):
    said = machine.succeed(inside("cat /proc/[0-9]*/comm"))
    assert "systemd" not in said, said
    machine.fail(inside("busctl --user list"))
    machine.fail(inside("ls /run/user/1000/bus /run/dbus /dev/dri /dev/kvm /dev/vda"))
    for wall in ["/proc/1/root", "/proc/1/ns/user"]:
        machine.fail(inside(f"readlink {wall}"))
    machine.fail(inside("umount /etc/passwd"))
    machine.succeed("curl -s http://127.0.0.1/ > /dev/null")
    machine.fail(inside("curl -s --max-time 5 http://127.0.0.1/"))

with subtest("the network is in it, by its names too"):
    web.wait_for_unit("nginx")
    machine.succeed(inside("curl -s --max-time 20 http://web/ > /dev/null"))

with subtest("a server in it is there for the computer's browser"):
    serve = f"cd ~/Projects && exec {python} -m http.server 8123 --bind 127.0.0.1"
    machine.succeed(
        as_alice(
            f"systemd-run --user --unit=server losos-terminal -c {shlex.quote(serve)}"
        )
    )
    machine.wait_until_succeeds("curl -s http://127.0.0.1:8123/plan | grep -q plan")
    machine.succeed(as_alice("systemctl --user stop server"))

with subtest("a command that may runs on the computer, in the same folder"):
    network = machine.succeed("readlink /proc/self/ns/net").strip()
    said = machine.succeed(inside("cd Projects; teller tell --loud"))
    assert said.strip() == f"tell in {home}/Projects, network {network}, no secret", (
        said
    )
    machine.succeed(inside("teller fail; [ $? = 7 ]"))
    assert not asked()

with subtest("one that changes something asks, and an unknown one does not run"):
    answer(1)
    machine.succeed(inside("teller change it; [ $? = 126 ]"))
    assert "teller change it" in asked()[0], asked()
    answer(0)
    assert "change in" in machine.succeed(inside("teller change it"))
    answer(0)
    machine.succeed(inside("teller other; [ $? = 126 ]"))
    machine.succeed(inside("teller --help tell; [ $? = 126 ]"))
    assert not asked()

with subtest("a command ends with the shell that waits for it"):
    machine.succeed(f"rm -f {desk}/waits")
    machine.succeed(inside("timeout 20 teller wait; [ $? = 124 ]"))
    machine.succeed(f"test -e {desk}/waits")
    machine.wait_until_fails("pgrep -f 'sleep 1000'")

with subtest("it ends when nothing runs in it"):
    machine.wait_until_fails(
        as_alice("systemctl --user -q is-active losos-terminal"), timeout=120
    )
    machine.fail("test -e /run/user/1000/losos-terminal")

with subtest("derisk's terminal opens in it, and so do windows"):
    machine.succeed("udevadm settle", "systemctl start cage-tty1")
    machine.wait_until_succeeds(
        "journalctl -t cage --grep 'drawing in software'", timeout=900
    )
    machine.wait_until_succeeds(
        "test -S /run/user/1000/losos-terminal/windows", timeout=300
    )
    machine.sleep(5)
    machine.send_chars(
        "tty > Projects/tty; readlink /proc/self/ns/net >> Projects/tty\n"
    )
    machine.wait_until_succeeds(f"test $(wc -l < {home}/Projects/tty) = 2", timeout=300)
    said = machine.succeed(f"cat {home}/Projects/tty")
    assert "/dev/pts/0" in said and network not in said, said
    machine.send_chars("wayland-info > Projects/display\n")
    machine.wait_until_succeeds(
        f"grep -q wl_compositor {home}/Projects/display", timeout=300
    )
    machine.screenshot("terminal-container")
