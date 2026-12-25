# The part of the peripherals test (../peripherals.nix) about USB sticks, which
# go to the files machine: one at a time, again and again, and six at once.
''
  with subtest("a stick wakes sys-usb, reaches the files machine, and sys-usb sleeps again"):
      for cycle in range(3):
          s = plug("usb-storage")
          wait(routed("sys-files"), f"stick {s} in the files machine")
          if cycle == 0:
              show("stick-in-sys-files")
          machine.succeed("systemctl is-active losos-service-machine-sys-usb.service")
          assert controller_driver() == "vfio-pci", controller_driver()
          unplug(s)
          wait(nothing_plugged, f"stick {s} to go")
          sys_usb_stopped()

  s = plug("usb-storage")
  wait(routed("sys-files"), "sys-usb up for the rest")

  with subtest("a stick in and out ten times"):
      for _ in range(10):
          n = plug("usb-storage")
          wait(routed("sys-files", 2), f"stick {n}")
          unplug(n)
          wait(lambda ds: not routed("sys-files", 2)(ds), f"stick {n} to go")

  with subtest("six sticks at once, twice"):
      for _ in range(2):
          many = [plug("usb-storage") for _ in range(6)]
          wait(routed("sys-files", 7), "six sticks")
          show("six-sticks")
          for n in many:
              unplug(n)
          wait(lambda ds: not routed("sys-files", 2)(ds), "six sticks to go")
''
