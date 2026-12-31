import shlex

keeper = "org.losos.Machines /org/losos/Machines org.losos.Machines"
definitions = "/var/lib/losos-machine-definitions"
small = "losos-machine@small\\\\x20one.service"
disk = "/dev/vdb"


def asks(what, *arguments, disks=False, by="alice", password=None):
    """The command with which `by` asks the keeper."""
    interface = keeper + ".Disks" if disks else keeper
    words = " ".join(shlex.quote(word) for word in arguments)
    call = f"busctl --timeout=300 call {interface} {what} {words}"
    if password:
        call = f"python3 /etc/machines/with-password.py {password} {call}"
    return call if by == "root" else f"runuser -u {by} -- {call}"


def definition(old="", new="", file="small"):
    text = host.succeed(f"cat /etc/machines/{file}.xml")
    assert old in text, old
    return text.replace(old, new) if old else text


def refused(command, why):
    status, said = host.execute(f"{command} 2>&1")
    assert status != 0 and why in said, f"{status}: {said}"


host.start()
host.wait_for_unit("multi-user.target")
volume = "<source pool='default' volume='small.qcow2'/>"

with subtest("an administrator makes a machine, and nobody else does"):
    refused(asks("Define", "s", definition(), by="bob"), "you may not manage machines")
    host.succeed(asks("Create", "stss", "small.qcow2", "67108864", "", "", disks=True))
    host.succeed(asks("Define", "s", definition()))
    host.succeed(f"runuser -u bob -- grep -q '<uuid>' '{definitions}/small one/machine.xml'")
    refused(asks("Start", "s", "small one", by="bob"), "you may not manage machines")

with subtest("a part of the computer takes the password"):
    parts = {
        "the disk /dev/vdb": (volume, f"<source dev='{disk}'/>"),
        "the file /etc/shadow (to read)": (volume, "<source file='/etc/shadow'/><readonly/>"),
        "the folder /home (to read)": (
            "<vsock ",
            "<filesystem type='mount'><source dir='/home'/><target dir='x'/><readonly/>"
            "</filesystem><vsock ",
        ),
        "the network losos-up": (
            "<interface type='network'>\n      <source network='default'/>",
            "<interface type='bridge'>\n      <source bridge='losos-up'/>",
        ),
        "the device 0000:00:02.0": (
            "<vsock ",
            "<hostdev type='pci'><source><address domain='0' bus='0' slot='2' function='0'/>"
            "</source></hostdev><vsock ",
        ),
    }
    for part, (old, new) in parts.items():
        refused(asks("Define", "s", definition(old, new)), f"you may not give a machine {part}")
    host.fail(f"grep -q {disk} '{definitions}/small one/machine.xml'")
    whole = definition(volume, f"<source dev='{disk}'/>").replace("type='qcow2'", "type='raw'")
    given = asks("Define", "s", whole, password="wrong")
    host.fail(given)
    said = host.succeed(given.replace("wrong", "alices"))
    assert f"to give the machine small one the disk {disk}" in said, said
    # What it has now, it keeps without being asked again.
    host.succeed(asks("Define", "s", whole))

with subtest("what is LosOS's own to say, no person says"):
    service = "<pm:service>true</pm:service></pm:machine>"
    refused(asks("Define", "s", definition("</pm:machine>", service)), "only LosOS itself")
    other = "<pm:person>bob</pm:person></pm:machine>"
    refused(asks("Define", "s", definition("</pm:machine>", other)), "another person's")

with subtest("it runs, confined"):
    host.succeed(asks("Start", "s", "small one"))
    pid = host.succeed(f"systemctl show -P MainPID {small}").strip()
    lines = host.succeed(f"cat /proc/{pid}/status").splitlines()
    status = dict(line.split(":", 1) for line in lines)
    uid = status["Uid"].split()[0]
    assert int(uid) >= 61184, uid
    for caps in ("CapPrm", "CapEff", "CapAmb", "CapBnd"):
        assert int(status[caps], 16) == 0, caps
    assert status["NoNewPrivs"].strip() == "1"
    assert int(status["Seccomp_filters"]) >= 2
    host.succeed(f"systemctl show -P LimitCORE {small} | grep -qx 0")
    host.succeed(f"readlink /proc/{pid}/exe | grep -q qemu")
    # By number: the paths that QEMU's files have are another namespace's.
    number = host.succeed(f"stat -L -c %t:%T {disk}").strip()
    files = host.execute(f"stat -L -c %t:%T /proc/{pid}/fd/*")[1]
    assert number in files.split(), files
    host.fail(f"setpriv --reuid {uid} --clear-groups sh -c ': < {disk}'")
    allowed = host.succeed(f"systemctl show -P DeviceAllow {small}")
    assert disk in allowed and "/dev/vhost-vsock" in allowed and "char-" not in allowed, allowed

with subtest("everyone knows that it runs, and its network was told what it is"):
    record = "/run/losos-machines/small one.xml"
    host.succeed(f"runuser -u bob -- grep -q \"address='1000\" '{record}'")
    port = host.succeed(f"sed -n \"s/.*<target dev='\\(vnet[0-9a-f]*\\)'.*/\\1/p\" '{record}'").strip()
    host.succeed(f"ip -o link show {port} | grep -q 'master virbr0'")
    host.succeed(f"nft list ruleset | grep -q {port}")

with subtest("its screen is for whoever may manage it"):
    socket = host.succeed(asks("Screen", "s", "small one")).split('"')[1]
    assert socket == "/run/losos-machine-screens/small~20one/screen.sock", socket
    connect = f"-- python3 -c 'import socket, sys; socket.socket(socket.AF_UNIX).connect(sys.argv[1])' '{socket}'"
    host.succeed(f"runuser -u alice {connect}")
    host.fail(f"runuser -u bob {connect}")
    refused(asks("Agent", "ssu", "small one", '{"execute":"guest-ping"}', "2"), "not answered")
    status = host.succeed(asks("Status", "s", "small one", by="bob")).strip()
    assert status == '(sb) "running" false' or status == 'sb "running" false', status

with subtest("off, it leaves nothing behind"):
    refused(asks("Remove", "s", "small one"), "small one runs")
    host.succeed(asks("PowerOff", "s", "small one"))
    host.fail(f"test -e '{record}'")
    host.fail(f"ip link show {port}")
    host.succeed(asks("Define", "s", definition()))
    host.succeed(asks("Start", "s", "small one"))
    assert disk not in host.succeed(f"systemctl show -P DeviceAllow {small}")
    refused(asks("Delete", "s", "small.qcow2", disks=True), "has the disk")

with subtest("a file that was given is not swapped for another"):
    mine = "/home/alice/mine"
    host.succeed(f"runuser -u alice -- truncate -s 1M {mine}")
    image = definition(volume, f"<source file='{mine}'/>").replace("small one", "swapped")
    image = image.replace("type='qcow2'", "type='raw'")
    host.succeed(asks("Define", "s", image, by="root"))
    host.succeed(asks("Start", "s", "swapped"), asks("PowerOff", "s", "swapped"))
    host.succeed(f"runuser -u alice -- ln -sf /etc/shadow {mine}")
    refused(asks("Start", "s", "swapped"), "a link to somewhere else")
    host.succeed(asks("Remove", "s", "swapped"))

with subtest("a machine that libvirt kept comes along"):
    images = "/var/lib/libvirt/images"
    host.succeed(
        f"qemu-img create -q -f qcow2 {images}/pm-template-a 64M",
        f"qemu-img create -q -f qcow2 -b {images}/pm-template-a -F qcow2 {images}/pm-win-10.qcow2",
        "mkdir -p /var/lib/libvirt/qemu",
        "cp /etc/machines/libvirts.xml /var/lib/libvirt/qemu/win-10.xml",
        "losos-machine-keeper carry",
        f"grep -q pm-template-a {definitions}/win-10/machine.xml",
    )
    host.succeed(asks("Start", "s", "win-10"))
    pid = host.succeed("systemctl show -P MainPID losos-machine@win\\\\x2d10.service").strip()
    command = host.succeed(f"tr '\\0' '\\n' < /proc/{pid}/cmdline")
    assert "disk0-under0" in command and "tpm-crb" in command, command
    host.succeed(
        "test -s /var/lib/libvirt/qemu/nvram/win-10_VARS.fd",
        "find /var/lib/libvirt/swtpm/2f1c7c1e-7d0e-4d7e-9a53-0b6a5a3f9d11/tpm2 -name '*.permall' | grep .",
    )

with subtest("what ran runs again after a restart"):
    host.succeed(asks("SetAutostart", "sb", "win-10", "false"))
    host.shutdown()
    host.start()
    host.wait_for_unit("losos-machines-resume.service")
    host.wait_for_unit(small)
    host.wait_for_unit("losos-machine@win\\\\x2d10.service")
    host.succeed(asks("PowerOff", "s", "win-10"))
    # Its TPM ended after it, and neither was waited for in vain.
    host.succeed("systemctl show -P Result losos-machine@win\\\\x2d10.service | grep -qx success")
    host.wait_until_succeeds(
        "systemctl show -P ActiveState losos-machine-tpm@win\\\\x2d10.service | grep -qx inactive",
        timeout=60,
    )
    host.succeed(asks("Remove", "s", "win-10"))
    host.succeed("test ! -e /var/lib/libvirt/qemu/win-10.xml", "losos-machine-keeper carry")
    host.fail(f"test -e {definitions}/win-10")
