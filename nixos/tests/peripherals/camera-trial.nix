''
  def camera_trial(mode):
      machine.succeed(f"systemd-run --unit camera-{mode} python3 ${../uvc-camera.py} {mode}")
      wait(lambda ds: any(d["route"] == "camera" and d["attached"] for d in ds), "the camera")
      named = "grep -ls 'LosOS Test Camera' /sys/devices/virtual/video4linux/*/name"
      retry(lambda _: machine.execute(named)[0] == 0, 1800)
      video = "/dev/" + machine.succeed(named).split("/")[-2]
      for i in range(4):
          print("TRIALREAD", mode, i, machine.execute(
              f"su - alice -c \"time timeout 200 ffmpeg -nostdin -loglevel error -f v4l2 -i {video}"
              " -vf 'select=gte(n\\,10),crop=2:2:639:359' -frames:v 1 -f rawvideo -pix_fmt rgb24 - | od -An -tu1\" 2>&1", timeout=600)[1])
          machine.sleep(8)
      print("TRIALHOST", machine.execute(f"uptime; journalctl -b --no-pager -o short-monotonic -u losos-peripherals-cameras -u losos-peripherals -u camera-{mode} | tail -n 1500")[1])
      print("TRIALGUEST", machine.execute("tail -c 200000 $(ls -t /var/log/libvirt/qemu/disposable-*-console.log | head -1) | tr '\\r' '\\n' | tr -cd '[:print:]\\n'")[1])
      machine.succeed(f"systemctl stop camera-{mode}")
      retry(lambda _: machine.execute("virsh -c qemu:///system list --name | grep -q '^disposable-'")[0] != 0, 300)
      retry(lambda _: machine.execute(named)[0] != 0, 120)

  with subtest("camera trial"):
      machine.succeed("modprobe dummy_hcd")
      machine.succeed("modprobe raw_gadget")
      camera_trial("unpaced")
      camera_trial("paced")
''
