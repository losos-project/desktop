# Android app support inside the image itself (docs/android-apps.md): the
# image boots as firmware would boot it, a person signs in to the derisk
# desktop, Android app support sets their Pixel up and boots it in a
# virtual machine of the image's own, and an Android app opens as a window
# of the desktop's, beside the Android app support window. Screenshots of
# each go in the test's output.
#
# The setup downloads the emulator and Android from Google, which may not
# be handed on, so this test needs the internet and runs outside the Nix
# sandbox: its driver is built and run by hand (CI's android-desktop job).
# It is not in `checks`, whose VM tests run in the sandbox with none. The
# Pixel runs on the image's KVM, so the machine running the test has to
# pass virtualisation on to the image's VM (nested KVM).
{ self }:

{ lib, ... }:

let
  image = import ./image.nix { inherit self; };
in
{
  name = "losos-desktop-android-apps";

  # Two hours twenty: the Pixel's first start, three levels of KVM down, took
  # more than half an hour of the default hour on some runners, and the
  # setup is run again when it fails (below), which needs the time of a
  # second start. CI stops the driver at two and a half hours.
  globalTimeout = 8400;

  node.pkgsReadOnly = false;

  nodes.machine = {
    imports = [ image.node ];

    # The Pixel's own 4 GB and the desktop beside it, and four cores, as
    # the emulator asks for.
    virtualisation = {
      memorySize = 10240;
      cores = 4;
    };

    # The network machine runs three levels of KVM down on the runner, and
    # with Kicksecure's kernel command line (slab_debug=FZ, init_on_free,
    # a shuffled page allocator) it sat at full CPU for the test's whole hour
    # in some runs with nothing on its console, before its init ran. The test
    # is of Android and the network, not of that hardening.
    losos.busyboxGuests.sys-net.kicksecure.enable = lib.mkForce false;
  };

  testScript =
    { nodes, ... }:
    # The emulator, Android and the Pixel's data partition take 20 GB of
    # the person's home (android-app-support.sh, cmd_setup).
    image.diskOfSize "80G" nodes.machine
    + ''
      import json
      import shlex
      import signal

      uid = 60001
      runtime = f"/run/user/{uid}"

      # As alice, in her session's user manager. The image has no su
      # (accounts.nix), so runuser, as boot.nix uses.
      def alice(command, **kwargs):
          return machine.succeed(
              f"runuser -u alice -- env XDG_RUNTIME_DIR={runtime}"
              f" DBUS_SESSION_BUS_ADDRESS=unix:path={runtime}/bus sh -c "
              + shlex.quote(command),
              **kwargs,
          )

      def status():
          return json.loads(alice("android-app-support status"))

      # A key that types nothing, so the desktop never sees the person go
      # idle: the setup takes longer than derisk waits before dimming and
      # locking the screen, and the screenshots would show the lock screen.
      def nudge():
          machine.send_key("shift")

      def wait(seconds):
          for _ in range(seconds // 5):
              nudge()
              machine.sleep(5)

      class Stuck(Exception):
          pass

      def stuck(signum, frame):
          raise Stuck()

      def boot():
          # The VM can hang before it has a shell (a kernel stuck loading
          # modules; a disk whose partition links never came up): the driver
          # waits for the shell with no limit and a run used its whole hour
          # on it. A boot of fifteen minutes is not coming; start it again.
          signal.signal(signal.SIGALRM, stuck)
          for attempt in range(3):
              signal.alarm(900)
              try:
                  machine.wait_for_unit("multi-user.target")
                  return
              except Stuck:
                  print(f"the VM had not booted after 15 minutes (try {attempt + 1} of 3)", flush=True)
                  machine.crash()
              finally:
                  signal.alarm(0)
          raise Exception("the VM did not boot in three tries")

      boot()
      machine.wait_for_unit("display-manager.service")

      with subtest("the image's VM can run the Pixel's"):
          machine.succeed("test -c /dev/kvm")
          print(machine.succeed("grep -m1 -o -w -E 'vmx|svm' /proc/cpuinfo"))
          print(machine.succeed("cat /sys/module/kvm_*/parameters/nested 2>/dev/null || true"))

      with subtest("a person signs in to the desktop"):
          # Directory storage, so the Pixel's 20 GB need no LUKS volume of
          # that size made first; the storage is boot.nix's to test. Wheel,
          # because first-boot setup makes its account an administrator
          # (docs/first-boot.md) and derisk manages machines only for one:
          # without it the session's libvirt connection sits behind a polkit
          # password prompt nobody in the test answers, and neither the
          # machines nor, with them, sys-net's DNS is reached.
          machine.succeed(
              f"NEWPASSWORD=correct-horse homectl create alice --uid={uid} --storage=directory"
              " --member-of=wheel --enforce-password-policy=no"
          )
          # The first login after setup, as boot.nix has it.
          machine.succeed("umask 077; printf 'alice\\0correct-horse' > /run/derisk-first-login")
          machine.succeed("systemctl restart display-manager.service")
          machine.wait_until_succeeds("loginctl list-sessions --no-legend | grep -q alice", timeout=300)
          machine.wait_until_succeeds("pgrep -u alice -f 'derisk session'", timeout=120)
          machine.wait_until_succeeds(f"test -S {runtime}/derisk/agent.sock", timeout=120)
          machine.sleep(10)
          # Escape ends the tour derisk opens at a first login, which would
          # sit over every window in the screenshots.
          machine.send_key("esc")
          machine.sleep(2)
          machine.screenshot("desktop")

      def sys_net_report(only=None):
          # sys-net answers DNS at 10.139.0.1 as the forwarder. When it does
          # not, say why: each command is its own call with its own time
          # limit, so one that hangs (libvirt's does, when QEMU's monitor
          # does) costs its section and not the rest. Its console log and
          # QEMU's say what the guest did; /proc says what QEMU is doing.
          for title, command in [
              ("domain", "virsh list --all; virsh dominfo sys-net"),
              (
                  "qemu process",
                  "ps -eo pid,pcpu,stat,etime,wchan:24,args | grep '[q]emu' | cut -c1-260",
              ),
              (
                  "qemu threads",
                  "for p in $(pgrep -f 'guest=sys-net'); do echo \"pid $p\";"
                  " for t in /proc/$p/task/*; do echo \"$(cat $t/comm) $(cat $t/stat | cut -d' ' -f3)"
                  " $(cat $t/wchan)\"; done; done",
              ),
              (
                  "logs",
                  "ls -la /var/log/libvirt/qemu/; echo '--- console'; tail -n 60 /var/log/libvirt/qemu/sys-net-console.log;"
                  " echo '--- qemu'; tail -n 40 /var/log/libvirt/qemu/sys-net.log",
              ),
              (
                  "kvm",
                  "ls -l /dev/kvm; cat /sys/module/kvm_*/parameters/nested;"
                  " lscpu | grep -iE 'hypervisor|virtualization';"
                  " dmesg | grep -iE 'kvm|vmx|hyper|nested' | tail -n 20; dmesg | tail -n 25",
              ),
              (
                  "units",
                  "systemctl status --no-pager -n 25 losos-service-machine-sys-net.service"
                  " losos-service-machine-sys-net-graph.service losos-netd-host.service",
              ),
              (
                  "journal",
                  "journalctl --no-pager -n 50 -u libvirtd -u systemd-machined -u 'qemu-1-sys-net'",
              ),
              (
                  "guest files",
                  "echo '--- console, first lines'; head -n 45 /var/log/libvirt/qemu/sys-net-console.log;"
                  " echo '--- the guest init'; init=$(ls -d /nix/store/*-losos-guest-sys-net-init | head -n 1); echo $init;"
                  " grep -n 'netd.conf\\|mdev.conf\\|nix-store' $init | head -n 10;"
                  " echo '--- the store paths the host has'; ls -ld /nix/store/*-losos-netd.conf;"
                  " for f in $(grep -o '/nix/store/[a-z0-9]*-losos-netd.conf' $init | head -n 1); do ls -ld $f; head -n 3 $f; done;"
                  " mount | grep ' /nix/'",
              ),
              ("monitor", "virsh qemu-monitor-command sys-net --hmp 'info status'; virsh qemu-monitor-command sys-net --hmp 'info cpus'"),
              ("vsock", "losos-vm-call call nmcli -t -f GENERAL.DEVICE device show"),
              ("load", "top -b -n1 | head -n 15"),
          ]:
              if only is not None and title not in only:
                  continue
              print(f"=== sys-net: {title}", flush=True)
              print(machine.execute(f"timeout 20 sh -c {shlex.quote(command)} 2>&1")[1], flush=True)

      with subtest("sys-net answers"):
          # The network machine is a guest of the test's VM, three levels
          # down on the runner, and its boot takes as long as the runner
          # lets it: 12 s in one run, and in another its init said "started"
          # after two minutes and "devices made" after ten, with nothing on
          # its console before that. Starting it again throws that progress
          # away (a restart at four minutes never let one reach its init), so
          # the test waits half an hour for it, and says every six minutes
          # where it is.
          for waited in range(5):
              try:
                  machine.wait_until_succeeds("ping -c 1 -W 2 10.139.0.1", timeout=360)
                  break
              except Exception:
                  print(f"sys-net did not answer in {6 * (waited + 1)} minutes", flush=True)
                  sys_net_report(["logs", "qemu threads"])
                  if waited == 4:
                      sys_net_report()
                      raise

      with subtest("the network reaches Google"):
          # The report is read when the wait gives up, which is when sys-net's
          # state says why, not at its start, when it is still booting.
          try:
              machine.wait_until_succeeds(
                  "curl -fsS -o /dev/null https://dl.google.com/android/repository/repository2-3.xml",
                  timeout=300,
              )
          except Exception:
              sys_net_report()
              raise

      with subtest("Android app support sets up and boots the Pixel"):
          print(alice("android-app-support status"))
          # The Android app support window, which starts the setup for a
          # person with no Pixel yet.
          alice("derisk launch org.derisk.android --action apps")
          machine.sleep(10)
          machine.screenshot("android-app-support-new")
          if status()["state"] == "new":
              alice("systemctl --user start android-app-support-setup.service")
          last = None
          retries = 0
          for tick in range(1500):
              now = status()
              if (now["state"], now["detail"]) != last:
                  print(f"[{tick * 5:4d}s] {now['state']}: {now['detail']}")
                  last = (now["state"], now["detail"])
              if now["state"] == "running":
                  break
              if now["state"] in ("failed", "unsupported"):
                  # The emulator's reasons are only in the units' log.
                  print(machine.execute(
                      "journalctl --no-pager -n 300 _UID=60001 | grep -v __unw_add_dynamic_fde"
                  )[1])
                  # The Pixel's first start, three levels of KVM down, has
                  # not come up in some runs; the setup keeps what it
                  # downloaded, so it is run again, twice at most.
                  if now["state"] == "failed" and retries < 2:
                      retries += 1
                      print(f"the setup stopped: {now['detail']}; running it again ({retries} of 2)", flush=True)
                      alice("systemctl --user start android-app-support-setup.service")
                      last = None
                      machine.sleep(30)
                      continue
                  raise Exception(f"the setup stopped: {now['detail']}")
              # The window as the setup goes, once every five minutes.
              if tick % 60 == 30:
                  machine.screenshot(f"android-app-support-setup-{tick // 60}")
              nudge()
              machine.sleep(5)
          else:
              raise Exception("the Pixel was not running in time")
          machine.screenshot("android-app-support-running")
          # What Android draws with, and that it is Google's Android 17.
          print(alice("android-app-support gpu"))

      with subtest("an Android app opens as a window of the desktop's"):
          alice(
              "curl -fsSL --retry 5 -o /tmp/fdroid.apk https://f-droid.org/repo/org.fdroid.fdroid_1023052.apk"
              " || curl -fsSL --retry 5 -o /tmp/fdroid.apk https://f-droid.org/archive/org.fdroid.fdroid_1023052.apk"
          )
          alice(
              "echo '985f5181d48bb6bafd54083a048b391271e0ab28385881cc41294fb01a222762  /tmp/fdroid.apk'"
              " | sha256sum -c -"
          )
          # The emulator runs three levels of KVM down, and its adb link has
          # dropped mid-install ("connection terminated: read failed"): the
          # install starts it again if it is down, so it is tried again.
          for attempt in range(3):
              try:
                  alice("android-app-support install /tmp/fdroid.apk")
                  break
              except Exception:
                  print(machine.execute(
                      "journalctl --no-pager -n 80 _UID=60001 | grep -v __unw_add_dynamic_fde"
                  )[1])
                  if attempt == 2:
                      raise
                  machine.sleep(30)
          alice("test -e /home/alice/.local/share/applications/android-org.fdroid.fdroid.desktop")
          # As the app grid opens it: by its desktop entry.
          alice("derisk launch android-org.fdroid.fdroid.desktop")
          machine.wait_until_succeeds("pgrep -u alice -f 'scrcpy.*org.fdroid.fdroid'", timeout=300)
          wait(60)
          machine.screenshot("f-droid-window")
          # The app's frames, drawn on its own display of the Pixel's.
          print(alice("android-app-support gpu org.fdroid.fdroid"))
    '';
}
