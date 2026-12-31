import shlex

home = "/home/alice"
ubuntu = "/run/user/1000/losos-router/files/Ubuntu"


def alice(command):
    inner = f"export XDG_RUNTIME_DIR=/run/user/1000; {command}"
    return f"su - alice -c {shlex.quote(inner)}"


def opened(line):
    machine.wait_until_succeeds(f"grep -Fx '{line}' {home}/desk/opened", timeout=60)
    machine.succeed(f"rm {home}/desk/opened")


machine.wait_for_unit("multi-user.target")
machine.wait_for_unit("user@1000.service")
machine.succeed(alice("echo '# Notes' > notes.md; echo 'PK' > 'my report.docx'"))

with subtest("Each kind of file opens in the app for it"):
    machine.succeed(alice("xdg-open notes.md"))
    opened(f"editor {home}/notes.md")
    machine.succeed(alice(f"xdg-open 'file://{home}/my%20report.docx'"))
    opened(f"writer file://{home}/my%20report.docx")
    listed = machine.succeed(alice("losos-router apps notes.md"))
    assert listed.splitlines()[0] == "text/markdown", listed
    assert "ubuntu.gedit.desktop\tubuntu.gedit\t\tUbuntu" in listed, listed

with subtest("What Ubuntu's app saves is in the file here"):
    machine.succeed(alice("losos-router open --with ubuntu.gedit notes.md"))
    machine.wait_until_succeeds(f"grep -Fx 'added in ubuntu' {home}/notes.md", timeout=60)
    machine.succeed(f"grep -Fx '# Notes' {home}/notes.md")
    # And no copy stays behind once the app has ended.
    machine.wait_until_fails("find /srv/ubuntu/home -name notes.md | grep .", timeout=60)

with subtest("Word opens reports from now on, in the folder Windows shares"):
    machine.succeed(alice("losos-router open --always --with windows.word 'my report.docx'"))
    share = r"windows open word \\host.lan\Data\my report.docx"
    told = f"grep -Fxc {shlex.quote(share)} {home}/desk/told"
    machine.wait_until_succeeds(f"[ $({told}) = 1 ]", timeout=60)
    machine.succeed(alice("xdg-open 'my report.docx'"))
    machine.wait_until_succeeds(f"[ $({told}) = 2 ]", timeout=60)

with subtest("Ubuntu's files are a folder here"):
    folder = machine.succeed(alice("losos-router files ubuntu")).strip()
    assert folder == ubuntu, folder
    machine.succeed(alice("cp notes.md /srv/ubuntu/home/its.md; ln -s /etc/passwd /srv/ubuntu/home/link"))
    machine.succeed(alice(f"cmp {ubuntu}/srv/ubuntu/home/its.md notes.md"))
    # A link of Ubuntu's must not lead to a file of this PC.
    machine.fail(alice(f"cat {ubuntu}/srv/ubuntu/home/link"))
    machine.succeed(alice("losos-router systems | grep -P '^ubuntu\tUbuntu\t/run/'"))
    # An app here opens a file of Ubuntu's, and Ubuntu's own app opens it there.
    machine.succeed(alice(f"xdg-open {ubuntu}/srv/ubuntu/home/its.md"))
    opened(f"editor {ubuntu}/srv/ubuntu/home/its.md")
    machine.succeed(alice(f"losos-router open --with ubuntu.gedit {ubuntu}/srv/ubuntu/home/its.md"))
    machine.wait_until_succeeds(f"grep -F 'ubuntu open gedit /srv/ubuntu/home/its.md' {home}/desk/told", timeout=60)

with subtest("The folder stays while Ubuntu sleeps, and wakes it"):
    starts = f"grep -Fxc 'ubuntu files' {home}/desk/told"
    before = int(machine.succeed(starts))
    machine.succeed(alice("losos-router close ubuntu"))
    machine.wait_until_fails("pgrep -u alice serve-files", timeout=60)
    machine.succeed(f"grep {ubuntu} /proc/mounts")
    assert int(machine.succeed(starts)) == before
    machine.succeed(alice(f"cmp {ubuntu}/srv/ubuntu/home/its.md /srv/ubuntu/home/its.md"))
    assert int(machine.succeed(starts)) == before + 1

with subtest("A folder goes into Ubuntu whole"):
    machine.succeed(alice("mkdir -p disc/data; echo setup > disc/setup.exe; echo cab > disc/data/a.cab"))
    there = machine.succeed(alice(f"losos-router put ubuntu {home}/disc")).strip()
    assert there == "/srv/ubuntu/home/Downloads/disc", there
    machine.succeed(f"diff -r {home}/disc {there}")

with subtest("The folder goes with the system, also when its server is killed"):
    unit = "systemctl --user {} losos-router-files@ubuntu.service"
    machine.succeed(alice(unit.format("stop")))
    machine.fail(f"grep {ubuntu} /proc/mounts")
    machine.succeed(alice("losos-router files ubuntu"))
    machine.succeed("pkill -KILL sshfs")
    machine.wait_until_fails(f"grep {ubuntu} /proc/mounts", timeout=60)
    machine.succeed(alice(f"losos-router files ubuntu && ls {ubuntu}/etc/passwd"))
