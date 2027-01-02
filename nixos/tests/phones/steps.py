# The steps of ../phones.nix.
import json

PHONE = "0123456789abcdef0123456789abcdef"
ALICE = "XDG_RUNTIME_DIR=/run/user/1000 runuser -u alice --"


def ask(question, of=None):
    """What Settings' Phones page is told."""
    asked = {"ask": question} | ({} if of is None else {"of": of})
    return json.loads(desktop.succeed(f"{ALICE} ask '{json.dumps(asked)}'"))


def standing():
    """How the phone stands with the computer, if it is there."""
    return {one["id"]: one["standing"] for one in ask("phones")["phones"]}.get(PHONE)


def wait_until_it_is(wanted):
    """Waits until the phone stands as `wanted`, and returns that."""
    with desktop.nested(f"waiting for the phone to be {wanted}"):
        retry(lambda _: wanted in json.dumps(standing()), 180)
    return standing()


def phone_got(text, timeout=60):
    """Waits for the phone to print `text`."""
    phone.wait_until_succeeds(f"journalctl -u phone -o cat | grep -F '{text}'", timeout=timeout)


start_all()
phone.wait_for_unit("avahi-daemon.service")
phone.wait_for_unit("phone.service")
# It makes its key before it listens, and a computer it turns away gives up.
phone.wait_until_succeeds("ss -Hltnp | grep python")
desktop.wait_for_unit("systemd-resolved.service")
desktop.wait_for_unit("user@1000.service")
desktop.wait_until_succeeds("loginctl list-sessions --no-legend | grep -q alice")
desktop.succeed("systemctl --user --machine=alice@ start derisk-connect.service")
desktop.wait_for_file("/run/user/1000/derisk/connect.sock")

with subtest("nothing is looked for until it is turned on"):
    assert ask("phones") == {"on": False, "phones": []}
    phone.fail("journalctl -u phone -o cat | grep hello")

with subtest("the phone is found, and not called before it is picked"):
    ask("turn", True)
    wait_until_it_is("near")
    desktop.sleep(5)
    phone.fail("journalctl -u phone -o cat | grep hello")

with subtest("it pairs, and both show the same code"):
    ask("pair", PHONE)
    # The code is empty until the phone has answered.
    retry(lambda _: standing().get("asking") not in (None, ""), 180)
    code = standing()["asking"]
    print(f"the computer shows {code}")
    phone_got(f"code {code}")
    wait_until_it_is("connected")
    # The computer's name is not sent before the connection is private.
    phone.succeed("journalctl -u phone -o cat | grep hello | grep '\"deviceName\":\"Computer\"'")

with subtest("the phone sees how the computer is"):
    phone.succeed("echo status > /run/phone/do")
    phone_got("kdeconnect.losos.status")
    phone_got('"schizoMode": false')

with subtest("the phone locks the computer, and is told that it is locked"):
    desktop.succeed(
        "busctl monitor --system --match \"type='signal',member='Lock'\" > /tmp/locks 2>&1 &"
    )
    desktop.wait_until_succeeds("grep -q Monitoring /tmp/locks")
    phone.succeed("echo lock > /run/phone/do")
    desktop.wait_until_succeeds("grep -q Member=Lock /tmp/locks", timeout=60)
    # derisk says so once its lock screen is up, and no derisk runs here.
    session = "org.freedesktop.login1 /org/freedesktop/login1/session/auto"
    desktop.succeed(
        "systemd-run --user --machine=alice@ --wait "
        f"busctl call --system {session} org.freedesktop.login1.Session SetLockedHint b true"
    )
    phone_got('{"isLocked": true}')

with subtest("a file from the phone is in Downloads"):
    phone.succeed("echo send > /run/phone/do")
    desktop.wait_until_succeeds("test -s /home/alice/Downloads/hello.txt", timeout=60)
    desktop.succeed("test $(grep -c 'hello from the phone' /home/alice/Downloads/hello.txt) = 5000")

with subtest("nobody can call the computer"):
    desktop.fail("ss -Hltnup | grep derisk-connect")

SINCE = "journalctl -o cat _SYSTEMD_INVOCATION_ID=$(systemctl show -P InvocationID phone.service)"

with subtest("a paired phone connects again after both restart"):
    phone.succeed("systemctl restart phone.service")
    phone.wait_until_succeeds(f"{SINCE} | grep kdeconnect.identity", timeout=180)
    wait_until_it_is("connected")
    desktop.succeed("systemctl --user --machine=alice@ restart derisk-connect.service")
    desktop.wait_until_succeeds(f"{ALICE} ask '{json.dumps({'ask': 'phones'})}'")
    wait_until_it_is("connected")

with subtest("another phone that says it is this one is not let in"):
    phone.succeed("cp /run/phone/key /run/phone/certificate /root/; systemctl stop phone.service")
    phone.succeed("rm -r /run/phone; systemctl start phone.service")
    phone.wait_until_succeeds(f"{SINCE} | grep hello", timeout=180)
    desktop.sleep(5)
    assert standing() == "away"
    phone.fail(f"{SINCE} | grep 'got '")
    phone.succeed("cp /root/key /root/certificate /run/phone/; systemctl restart phone.service")
    wait_until_it_is("connected")

with subtest("a forgotten phone is not called again"):
    ask("forget", PHONE)
    wait_until_it_is("near")
    phone_got("gone")
    desktop.sleep(10)
    assert standing() == "near"

with subtest("the service has not failed once"):
    desktop.fail("journalctl -b | grep -i 'derisk-connect.*failed'")
