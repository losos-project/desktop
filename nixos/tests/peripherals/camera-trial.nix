''
  def camera_trial(turn):
      machine.succeed(f"systemd-run --unit camera-{turn} python3 ${../uvc-camera.py}")
      wait(lambda ds: any(d["route"] == "camera" and d["attached"] for d in ds), "the camera")
      named = "grep -ls 'LosOS Test Camera' /sys/devices/virtual/video4linux/*/name"
      try:
          retry(lambda _: machine.execute(named)[0] == 0, 900)
          video = "/dev/" + machine.succeed(named).split("/")[-2]
          for i in range(3):
              print("TRIALREAD", turn, i, machine.execute(
                  f"su - alice -c \"time timeout 200 ffmpeg -nostdin -loglevel error -f v4l2 -i {video}"
                  " -vf 'select=gte(n\\,10),crop=2:2:639:359' -frames:v 1 -f rawvideo -pix_fmt rgb24 - | od -An -tu1\" 2>&1", timeout=600)[1])
              machine.sleep(4)
      except Exception as e:
          print("TRIALFAILED", turn, e)
      print("TRIALHOST", turn, machine.execute(
          f"uptime; journalctl -b --no-pager -o short-monotonic -u losos-peripherals-cameras -u losos-peripherals -u camera-{turn} | tail -n 400;"
          " cat /sys/bus/usb/devices/9-1/authorized; ls -l /sys/bus/usb/devices/9-1/ /sys/bus/usb/devices/9-1:*/driver; ls -lR /run/losos-peripherals;"
          " ss --vsock -anp; ps -eLo pid,tid,comm,stat,wchan:32,etime | grep -E 'peripher|qemu|vhost|python'; dmesg | tail -40")[1])
      print("TRIALGUEST", turn, machine.execute("for f in $(ls -t /var/log/libvirt/qemu/disposable-*-console.log); do echo $f; tail -c 150000 $f | tr '\\r' '\\n' | tr -cd '[:print:]\\n' | grep -v '^$'; done; tail -n 40 /var/log/libvirt/qemu/disposable-*.log")[1])
      machine.succeed(f"systemctl stop camera-{turn}")
      retry(lambda _: machine.execute("virsh -c qemu:///system list --name | grep -q '^disposable-'")[0] != 0, 300)
      retry(lambda _: machine.execute(named)[0] != 0, 120)

  with subtest("camera trial"):
      machine.succeed("modprobe dummy_hcd")
      machine.succeed("modprobe raw_gadget")
      camera_trial(1)
      camera_trial(2)
''
