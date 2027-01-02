# The part of the boot test about who may do what as root
# (docs/privileges.md): alice, an administrator signed in at the desktop, is
# refused by systemd itself and asked to authenticate by everything the OS
# offers instead, except Settings' Network switches, which the person at the
# screen may start without a password. A refusal where a question belongs is
# what left Settings' switches dead, so the two are told apart here.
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
      # Nor may it stop what keeps schizo mode and the VPN closed.
      units = [("start", "emergency.target"), ("start", "rescue.service")]
      units += [("start", "factory-reset.target"), ("stop", "losos-schizo.target")]
      units += [("stop", "losos-vpn-hold.service"), ("restart", "losos-net-schizo.service")]
      for verb, unit in units:
          machine.succeed(f"systemctl show -P LoadState {unit} | grep -qx loaded")
          machine.fail(f"losos-system {verb} {unit}")
      machine.succeed("ps -o user= -C losos-systemd | grep -qx losos-system")
      # Nor does root touch files in wpa_supplicant's folder (network.nix).
      machine.succeed("systemctl cat wpa_supplicant.service")
      machine.fail("systemctl cat wpa_supplicant.service | grep ^ExecStartPre")
      # pkcheck: 0 authorized, 1 refused, 2 needs authentication. The
      # service may start, stop, restart and reload units unasked, and do
      # nothing else to them; alice, an administrator, may not herself,
      # which is what kept run0 and `systemctl restart` from her, and must
      # authenticate before the service does it for her. Settings' Network
      # switches are the exception: the person at the screen may start those
      # without a password.
      def service_may(verb):
          return machine.execute(
              "pkcheck --action-id org.freedesktop.systemd1.manage-units"
              f" --detail verb {verb} --detail unit sshd.service"
              " --process $(pgrep -x losos-systemd | head -1)"
          )[0]
      assert service_may("restart") == 0
      assert service_may("set-property") != 0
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
      for unit in [
          "losos-schizo@on.service",
          "losos-schizo@off.service",
          "losos-store-tor@on.service",
          "losos-store-tor@off.service",
          "losos-adblock-encrypted-dns@strict.service",
      ]:
          status, _ = machine.execute(
              "pkcheck --action-id org.losos1.system.manage-units"
              f" --detail verb start --detail unit {unit} --process {alice}"
          )
          assert status == 0, (unit, status)
      status, _ = machine.execute(
          "pkcheck --action-id org.losos1.system.manage-units"
          " --detail verb start --detail unit losos-update-channel@weekly.service"
          f" --process {alice}"
      )
      assert status == 2, status
      # Homed users are not in /etc/group, so unix-group:wheel would name
      # nobody and the dialog would ask for root. The admin rule names her.
      # polkit takes the first rule's answer, so it is before NixOS's own.
      rules = machine.succeed("grep -l addAdminRule /etc/polkit-1/rules.d/*").split()
      assert rules[0].endswith("/05-losos-administrators.rules"), rules
      machine.succeed(f"grep -qF '[\"unix-user:\" + subject.user]' {rules[0]}")
      machine.succeed("id -nG alice | grep -qw wheel")
      # pkexec, systemd's other services and udisks on the system's own
      # disks would be ways around all of it (admin-call.nix has every one).
      # The programs with a pkexec action of their own are refused as well,
      # but for GameMode's.
      actions = machine.succeed("pkaction --verbose").split("\n\n")
      own = [a.split(":")[0].strip() for a in actions if "policykit.exec.path" in a]
      assert "com.feralinteractive.GameMode.governor-helper" in own, own
      others = [a for a in own if not a.startswith("com.feralinteractive.GameMode.")]
      for action in [
          "org.freedesktop.policykit.exec",
          "org.freedesktop.machine1.host-shell",
          "org.freedesktop.import1.import",
          "org.freedesktop.portable1.attach-images",
          "org.freedesktop.udisks2.modify-system-configuration",
          *others,
      ]:
          status, _ = machine.execute(f"pkcheck --action-id {action} --process {alice}")
          assert status == 1, (action, status)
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
      # Network switches are granted only to the session on the seat, so
      # runuser is still asked; update cadence and Secure Boot always are.
      for command in [
          "losos-schizo on",
          "losos-update-channel set nightly",
          "losos-secure-boot enroll",
      ]:
          status, output = machine.execute(f"runuser -u alice -- {command} 2>&1")
          assert status != 0 and "needs an administrator to authenticate" in output, output
      for action in ["losos-vpn", "losos-edge", "losos-adblock", "losos-account"]:
          status, _ = machine.execute(
              f"pkcheck --action-id org.losos.admin-call.{action} --process {alice}"
          )
          assert status == 2, (action, status)
      # A slower cadence is refused to everyone (docs/releases.md).
      for command in ["losos-update-channel set weekly", "systemctl start losos-update-channel@weekly"]:
          machine.fail(command)
      machine.succeed("losos-update-channel | grep -qx nightly")
      machine.fail("runuser -u alice -- losos-vpn off")
      machine.fail("runuser -u alice -- losos-edge off")
      machine.fail("runuser -u alice -- losos-adblock allow add shop.example.com")

  with subtest("polkit knows an administrator while nscd is away"):
      # Machines are an administrator's to manage unasked (machine-keeper-bus.nix).
      # Her process is looked up first: pgrep finds no alice without nscd.
      session = machine.succeed(f"echo {alice}").strip()
      manages = f"pkcheck --action-id org.losos.machines.manage --process {session}"
      machine.succeed(manages)
      machine.succeed("systemctl stop nscd.service")
      machine.succeed(manages)
      machine.succeed("systemctl start nscd.service")
      machine.succeed(manages)

  with subtest("anyone is told whether an edge is set"):
      # losos-edge-chain takes the file away every two seconds while no edge
      # is set (edge-exit-chain.nix), sooner than a slow machine's runuser
      # gets to look.
      machine.succeed(
          "systemctl stop losos-edge-chain.service",
          "install -m 600 /dev/null /run/losos-schizo/edge/edge.json",
          "runuser -u alice -- losos-schizo status | grep -x edge=set",
      )
      machine.succeed("systemctl start losos-edge-chain.service")
      machine.wait_until_succeeds(
          "runuser -u alice -- losos-schizo status | grep -x edge=none"
      )
''
