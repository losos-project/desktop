# How the peripherals test (../peripherals.nix) plugs devices into the test VM
# and waits for them to be routed, as the start of its script.
{ hostPkgs }:

let
  # A FAT stick with one file, made once at build time. The test VM's QEMU
  # opens it read-only, so every plug can share it.
  stick =
    hostPkgs.runCommand "stick.img"
      {
        nativeBuildInputs = [
          hostPkgs.dosfstools
          hostPkgs.mtools
        ];
      }
      ''
        truncate -s 16M $out
        mkfs.vfat -n STICK $out
        echo hello from a stick > hello.txt
        mcopy -i $out hello.txt ::hello.txt
      '';
in
''
  import json

  pt = "0000:00:0e.0"
  plugs = 0

  # The definition of the one disposable machine that runs.
  disposable = "/run/losos-machines/disposable-*.xml"

  def diagnose():
      for name in ("losos-service-machine-sys-usb", "losos-service-machine-sys-files", "losos-disposable-*"):
          print(machine.execute(f"journalctl -b --no-pager -n 100 -u '{name}'")[1])
      print(machine.execute("ls /run/losos-machines; cat /run/losos-peripherals/devices.json")[1])
      # Whatever is still being waited for.
      print(machine.execute("ps -eo pid,etime,args | grep -E '[s]ystemctl|[q]emu-system|[m]odprobe'")[1])
      print(machine.execute("journalctl -b --no-pager -n 150 -u losos-peripherals -u losos-peripherals-keep -u 'losos-passthrough-sys-usb*' -u 'losos-service-machine-sys-usb*'")[1])

  def devices():
      return json.loads(machine.succeed("cat /run/losos-peripherals/devices.json"))

  def wait(pred, what, timeout=900):
      with machine.nested(f"waiting for {what}"):
          try:
              retry(lambda _: pred(devices()), timeout)
          except Exception:
              diagnose()
              raise

  def plug(driver, **props):
      global plugs
      plugs += 1
      name = f"p{plugs}"
      if driver == "usb-storage":
          machine.send_monitor_command(
              f"drive_add 0 if=none,id=d{name},file=${stick},format=raw,readonly=on"
          )
          props["drive"] = f"d{name}"
      bus = props.pop("controller", "pt")
      extra = "".join(f",{k}={v}" for k, v in props.items())
      out = machine.send_monitor_command(f"device_add {driver},bus={bus}.0,id={name}{extra}")
      # QEMU's monitor answers a device it cannot plug in with a line
      # saying why, and nothing at all otherwise.
      assert "rror" not in out and "arning" not in out, out
      return name

  def unplug(name):
      machine.send_monitor_command(f"device_del {name}")

  def routed(machine_name, count=1):
      return lambda ds: len(
          [d for d in ds if d["machine"] == machine_name and d["attached"]]
      ) >= count

  # Hubs and the driver's own tablet, which the host keeps, stay.
  def nothing_plugged(ds):
      return all(d["route"] in ("hub", "host") for d in ds)

  def controller_driver(controller=pt):
      return machine.succeed(f"basename $(readlink /sys/bus/pci/devices/{controller}/driver)").strip()

  def sys_usb_stopped():
      retry(
          lambda _: machine.execute("systemctl is-active losos-service-machine-sys-usb.service")[0] != 0,
          300,
      )
      retry(lambda _: controller_driver() == "xhci_hcd", 120)

  # What a person would see on the console: which machines run, and
  # where each device went.
  def show(name):
      machine.execute("losos-test-show > /dev/tty1 2>&1")
      machine.screenshot(name)
''
