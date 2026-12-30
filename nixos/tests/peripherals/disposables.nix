# The part of the peripherals test (../peripherals.nix) about the devices that
# get a disposable machine each: a sound card, a printer and a camera.
''
  with subtest("a sound card gets a Kicksecure machine, which alice plays to, gone when it is pulled"):
      a_sound_card_gets_a_machine()

  with subtest("a printer gets a Kicksecure machine with CUPS, which alice prints to"):
      # The kernel's own printer gadget on its dummy controller, a port
      # of the host's, saying it takes PostScript; what it is sent comes
      # out of /dev/g_printer0.
      silent("printer")
      machine.succeed("modprobe dummy_hcd")
      machine.succeed("modprobe g_printer iPNPstring='MFG:LosOS;MDL:Test Printer;CMD:POSTSCRIPT;CLS:PRINTER;'")
      wait(lambda ds: any(d["route"] == "printer" and d["attached"] for d in ds), "the printer")
      dom = f"$({virsh} list --name | grep '^disposable-')"
      machine.succeed(f"{virsh} dumpxml {dom} | grep -q \"<title>A printer&apos;s disposable machine</title>\"")
      try:
          retry(lambda _: machine.execute("lpstat -v | grep -q 'losos-peripherals%2Fprinter'")[0] == 0, 1800)
      except Exception:
          diagnose()
          print(machine.execute("ls -l /run/losos-peripherals/printer; lpstat -t; journalctl -b --no-pager -n 40 -u cups -u losos-peripherals-printers")[1])
          raise
      queue = machine.succeed("lpstat -v | sed -n 's/^device for \\([^:]*\\): .*/\\1/p'").strip()
      # Read only now: a read from before its machine reset it gets nothing.
      machine.succeed("systemd-run --unit printed sh -c '/run/current-system/sw/bin/cat /dev/g_printer0 > /tmp/printed'")
      machine.succeed(f"su - alice -c 'lp -d {queue} /etc/os-release'")
      retry(lambda _: machine.execute("head -c 2 /tmp/printed | grep -q '%!'")[0] == 0, 900)
      # Named for the printer, from the machine.
      machine.succeed(f"lpstat -l -p {queue} | grep -q 'Description: LosOS Test Printer'")
      show("printer-in-disposable")
      machine.succeed("rmmod g_printer")
      machine.succeed("systemctl stop silent-printer")
      retry(lambda _: machine.execute(f"{virsh} list --name | grep -q '^disposable-'")[0] != 0, 300)
      retry(lambda _: machine.execute("lpstat -v | grep -q 'losos-peripherals%2Fprinter'")[0] != 0, 120)
      machine.succeed("rmmod dummy_hcd")

  with subtest("a camera gets a Kicksecure machine, which streams to the host only while alice reads it"):
      # A camera of the test's own on the dummy controller, red all over.
      machine.succeed("modprobe dummy_hcd")
      machine.succeed("modprobe raw_gadget")
      # Plugged in twice: the kernel may configure the first one before the
      # router holds the new controller's port, and never the second.
      for _ in range(2):
          machine.execute("systemctl stop camera")
          wait(lambda ds: not any(d["route"] == "camera" for d in ds), "no camera")
          machine.succeed("systemd-run --unit camera python3 ${../uvc-camera.py}")
          wait(lambda ds: any(d["route"] == "camera" and d["attached"] for d in ds), "the camera")
      dom = f"$({virsh} list --name | grep '^disposable-')"
      machine.succeed(f"{virsh} dumpxml {dom} | grep -q \"<title>A camera&apos;s disposable machine</title>\"")
      # The host's camera, named for the camera, from the machine.
      named = "grep -l 'LosOS Test Camera' /sys/devices/virtual/video4linux/*/name"
      try:
          retry(lambda _: machine.execute(named)[0] == 0, 1800)
      except Exception:
          diagnose()
          print(machine.execute("ls -l /run/losos-peripherals/camera; journalctl -b --no-pager -n 40 -u losos-peripherals-cameras -u camera")[1])
          raise
      video = "/dev/" + machine.succeed(named).split("/")[-2]
      # Off until something reads it.
      cameras = "journalctl -b --no-pager -u losos-peripherals-cameras"
      machine.fail(f"{cameras} | grep -q 'the camera is on'")
      # A frame alice reads has the camera's red in its middle.
      out = machine.succeed(
          f"su - alice -c \"timeout 900 ffmpeg -nostdin -loglevel error -f v4l2 -i {video}"
          " -vf 'select=gte(n\\,10),crop=2:2:639:359' -frames:v 1 -f rawvideo -pix_fmt rgb24 -\""
          " | od -An -tu1"
      )
      r, g, b = [int(x) for x in out.split()[:3]]
      assert r > 200 and g < 60 and b < 60, out
      show("camera-in-disposable")
      # And it is off again once she stops.
      retry(lambda _: machine.execute(f"{cameras} | grep -q 'the camera is off'")[0] == 0, 60)
      machine.succeed("systemctl stop camera")
      retry(lambda _: machine.execute(f"{virsh} list --name | grep -q '^disposable-'")[0] != 0, 300)
      retry(lambda _: machine.execute(named)[0] != 0, 120)
      machine.succeed("rmmod raw_gadget dummy_hcd")
''
