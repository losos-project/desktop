# Part of peripherals.nix's test script, which has `machine`, `plug`,
# `unplug`, `wait` and the rest.


# A machine whose socket is there and which never answers on it, before the
# others' in the folder: it must not keep them from being set up.
def silent(folder):
    path = f"/run/losos-peripherals/{folder}/a-silent"
    listen = (
        "import os, socket, time; s = socket.socket(socket.AF_UNIX);"
        f" s.bind('{path}'); os.chmod('{path}', 0o666); s.listen(); time.sleep(10**6)"
    )
    machine.succeed(f'systemd-run --unit silent-{folder} python3 -c "{listen}"')
    machine.wait_for_file(path)


def a_sound_card_gets_a_machine():
    silent("sound")
    card = plug("usb-audio", audiodev="snd")
    wait(lambda ds: any(d["route"] == "audio" and d["attached"] for d in ds), "the sound card")
    dom = f"$({virsh} list --name | grep '^disposable-')"
    machine.succeed(f"{virsh} dumpxml {dom} | grep -q '<pm:service>true</pm:service>'")
    machine.succeed(f"{virsh} dumpxml {dom} | grep -q \"<title>A sound card&apos;s disposable machine</title>\"")
    # The router's socket for it, once its sound server has the card,
    # and the sink alice's PipeWire tunnels to it.
    pactl = "su - alice -c 'XDG_RUNTIME_DIR=/run/user/1000 pactl list sinks short'"
    try:
        retry(lambda _: machine.execute(f"{pactl} | grep -q losos-disposable-")[0] == 0, 1800)
    except Exception:
        diagnose()
        print(machine.execute(f"ls -l /run/losos-peripherals/sound; {pactl}; journalctl -b --no-pager -n 40 _UID=1000")[1])
        raise
    # And a stream plays to it.
    machine.succeed("su - alice -c 'XDG_RUNTIME_DIR=/run/user/1000 timeout 3 pacat -d $(XDG_RUNTIME_DIR=/run/user/1000 pactl list sinks short | grep -o \"losos-disposable-[0-9]*\") /dev/urandom' || [ $? = 124 ]")
    show("sound-card-in-disposable")

    # It is there for whoever is in front, and for nobody else.
    sock = machine.succeed("ls /run/losos-peripherals/sound/disposable-*").strip()

    def asks(user, uid):
        return f"su - {user} -c 'XDG_RUNTIME_DIR=/run/user/{uid} timeout 60 pactl --server=unix:{sock} info'"

    machine.succeed("test -d /run/user/1001", asks("alice", 1000))
    machine.fail(asks("bob", 1001))
    # Off the screen alice loses it, sink and all, and it is hers again after.
    machine.succeed("chvt 2")
    machine.wait_until_fails(f"{pactl} | grep losos-disposable-", timeout=60)
    machine.fail(asks("alice", 1000))
    machine.succeed("chvt 1")
    machine.wait_until_succeeds(f"{pactl} | grep losos-disposable-", timeout=300)
    unplug(card)
    retry(lambda _: machine.execute(f"{virsh} list --name | grep -q '^disposable-'")[0] != 0, 300)
    retry(lambda _: machine.execute(f"{pactl} | grep -q losos-disposable-")[0] != 0, 120)
    machine.fail("ls /run/losos-peripherals/sound/disposable-*")
    machine.succeed("systemctl stop silent-sound")
