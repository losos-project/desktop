''
  with subtest("camera trial"):
      machine.succeed("modprobe dummy_hcd")
      machine.succeed("modprobe raw_gadget")
      machine.succeed("systemd-run --unit camera python3 ${../uvc-camera.py}")
      wait(lambda ds: any(d["route"] == "camera" and d["attached"] for d in ds), "the camera")
      named = "grep -l 'LosOS Test Camera' /sys/devices/virtual/video4linux/*/name"
      retry(lambda _: machine.execute(named)[0] == 0, 1800)
      video = "/dev/" + machine.succeed(named).split("/")[-2]
      for i in range(2):
          print(machine.execute(
              f"su - alice -c \"timeout 240 ffmpeg -nostdin -loglevel error -f v4l2 -i {video}"
              " -vf 'crop=2:2:639:359' -frames:v 90 -f rawvideo -pix_fmt rgb24 -\""
              " | od -An -tu1 -w12 | uniq -c", timeout=600)[1])
          print("TRIALHOST", machine.execute("uptime; ps -eo pid,pcpu,etime,args --sort=-pcpu | head -8 | cut -c1-150; journalctl -b --no-pager -u losos-peripherals-cameras -u losos-peripherals -u camera | tail -60")[1])
          machine.sleep(20)
      print("TRIALGUEST", machine.execute("tail -c 60000 /var/log/libvirt/qemu/disposable-*-console.log")[1])
''
