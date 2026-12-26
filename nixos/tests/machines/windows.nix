# The part of the machines test (../machines.nix) about a Windows machine, as far
# as libvirt goes without Windows, and the CDs of guest tools.
''
  with subtest("the image carries the CDs of guest tools where losos-machine looks"):
      tools = "/run/current-system/sw/share/losos/machines"
      machine.succeed(f"test -s {tools}/windows-tools.iso")
      machine.succeed(f"test -s {tools}/linux-tools.iso")
      # losos-machine finds them through the session's XDG_DATA_DIRS, so a login
      # shell's environment, not the test driver's.
      machine.succeed("bash -lc 'echo \"$XDG_DATA_DIRS\" | grep -q /run/current-system/sw/share'")

  with subtest("a Windows machine gets the drivers CD, a TPM and a screen, and starts"):
      # Windows itself cannot be installed here, so its CD is a stand-in:
      # what is checked is that libvirt takes the machine losos-machine defines for it
      # and starts it, swtpm and all, with the host's drivers CD beside it.
      machine.succeed("head -c 1048576 /dev/zero > /tmp/win11.iso")
      machine.succeed(
          "bash -lc 'losos-machine create win --installer /tmp/win11.iso"
          " --system windows --label red --memory 512 --disk 4'"
      )
      xml = machine.succeed(f"{virsh} dumpxml --inactive win")
      for expected in [
          "<tpm model='tpm-crb'>",
          "<graphics type='spice'>",
          "<clock offset='localtime'>",
          "pm-media-win11-",
          "pm-media-windows-tools-",
      ]:
          assert expected in xml, f"{expected} is not in {xml}"
      assert "<vsock" not in xml, xml
      machine.succeed("losos-machine start win")
      machine.wait_until_succeeds(f"{virsh} domstate win | grep -qx running", timeout=60)
      machine.succeed("pgrep -x swtpm")
      assert qemu_is_unprivileged(machine) >= 1

  with subtest("removing it keeps the CDs another machine may share"):
      machine.succeed("losos-machine remove win")
      machine.fail(f"{virsh} dominfo win")
      machine.fail(f"{virsh} vol-info --pool default pm-machine-win.qcow2")
      machine.succeed(f"{virsh} vol-list default | grep -q 'pm-media-windows-tools-'")
      machine.succeed(f"{virsh} vol-list default | grep -q 'pm-media-win11-'")
''
