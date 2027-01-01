# The part of the Secure Boot test (../secure-boot.nix) about schizo mode's
# kernel settings (../../modules/schizo-kernel.nix): the second command line in
# the signed UKI. `esp` is set there.
{ nodes }:

''
  with subtest("schizo mode's command line starts from the same signed UKI"):
      # The mode itself is not on, which would take the test's network:
      # the file is there only while the menu is written.
      for unit in ["losos-limine-update", "losos-limine-menu"]:
          machine.wait_for_unit(f"{unit}.service")
      params = ${builtins.toJSON nodes.machine.losos.schizo.kernelParams}
      running = machine.succeed("cat /proc/cmdline").split()
      assert not set(params) & set(running), running
      machine.succeed("mkdir -p /var/lib/losos && touch /var/lib/losos/schizo")
      machine.succeed(f"losos-limine-menu --esp {esp}")
      machine.succeed("rm /var/lib/losos/schizo && sync")
      machine.crash()
      machine.start()
      machine.wait_for_unit("multi-user.target")
      running = machine.succeed("cat /proc/cmdline").split()
      assert set(params) <= set(running), running
      machine.succeed("grep -q '\\[confidentiality\\]' /sys/kernel/security/lockdown")
      # The mode is off, so the next start is to bring the others back.
      machine.succeed("losos-schizo status | grep -qx kernel=restart")
      # This start has written the menu without the mode again.
      machine.wait_for_unit("losos-limine-menu.service")
      machine.fail(f"grep -q 'cmdline: @' {esp}/EFI/BOOT/limine.conf")
''
