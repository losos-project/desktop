# The part of the boot test about who may do what as root
# (docs/privileges.md): alice, an administrator signed in at the desktop, is
# refused by systemd itself and asked to authenticate by everything the OS
# offers instead. A refusal where a question belongs is what left Settings'
# switches dead, so the two are told apart here.
''
  with subtest("the system service administers the machine as its own user, and nothing else does"):
      machine.fail("command -v sudo")
      machine.fail("test -e /run/wrappers/bin/su")
      # Root is never asked by polkit, so this is the daemon end to end:
      # bus activation, polkit and the unit job. Units and updates are all
      # it does: there is no command to run one as root, and the debug
      # shell, a root shell by another name, is not a unit it may start.
      machine.succeed("losos-system restart systemd-hostnamed")
      machine.fail("losos-system run id")
      machine.fail("losos-system start debug-shell")
      machine.fail("systemctl is-active debug-shell.service")
      machine.succeed("ps -o user= -C losos-systemd | grep -qx losos-system")
      # pkcheck: 0 authorized, 1 refused, 2 needs authentication. The
      # service may manage units unasked; alice, an administrator, may not
      # herself, which is what kept run0 and `systemctl restart` from her,
      # and must authenticate before the service does it for her.
      machine.succeed(
          "pkcheck --action-id org.freedesktop.systemd1.manage-units"
          " --process $(pgrep -x losos-systemd | head -1)"
      )
      alice = "$(pgrep -u alice -f 'derisk session' | head -1)"
      status, _ = machine.execute(
          f"pkcheck --action-id org.freedesktop.systemd1.manage-units --process {alice}"
      )
      assert status == 1, status
      status, _ = machine.execute(
          "pkcheck --action-id org.losos1.system.manage-units"
          f" --detail verb restart --detail unit sshd.service --process {alice}"
      )
      assert status == 2, status
      # pkexec and `machinectl shell` would be ways around all of it. pkexec
      # runs only the programs with an action of their own: GameMode's.
      for action in ["policykit.exec", "machine1.host-shell"]:
          status, _ = machine.execute(
              f"pkcheck --action-id org.freedesktop.{action} --process {alice}"
          )
          assert status == 1, (action, status)
      own = machine.succeed(
          "grep -Rl policykit.exec.path /run/current-system/sw/share/polkit-1/actions/"
      ).split()
      assert [name.rsplit("/", 1)[1] for name in own] == ["com.feralinteractive.GameMode.policy"], own
      # Without an agent nobody is there to authenticate, so it is refused.
      machine.fail("runuser -u alice -- losos-system restart systemd-hostnamed")

  with subtest("what Settings and the commands change asks alice instead of refusing her"):
      # The units derisk's Settings has losos-system start.
      for unit in [
          "losos-schizo@on",
          "losos-schizo@off",
          "losos-adblock-encrypted-dns@strict",
          "losos-update-channel@weekly",
          "losos-secure-boot-enroll",
          "losos-secure-boot-cancel",
          "losos-eid-fetch",
      ]:
          machine.succeed(f"systemctl show -p LoadState {unit}.service | grep -qx LoadState=loaded")
      # No agent answers for runuser's process, so being asked reads as
      # "needs an administrator to authenticate"; being refused does not.
      for command in ["losos-schizo on", "losos-system start losos-schizo@on"]:
          status, output = machine.execute(f"runuser -u alice -- {command} 2>&1")
          assert status != 0 and "needs an administrator to authenticate" in output, output
      for action in ["losos-vpn", "losos-edge"]:
          status, _ = machine.execute(
              f"pkcheck --action-id org.losos.admin-call.{action} --process {alice}"
          )
          assert status == 2, (action, status)
      machine.fail("runuser -u alice -- losos-vpn off")
      machine.fail("runuser -u alice -- losos-edge off")
''
