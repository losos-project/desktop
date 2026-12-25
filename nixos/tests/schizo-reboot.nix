# Schizo mode's reboot (schizo-reboot.nix), started by hand rather than after
# four hours: a shutdown lock that root holds, as a firmware update does,
# keeps the machine up until it is released, turning the mode off drops the
# reboot that waits, and a lock of the person's does not count.
{ ... }:

{
  name = "losos-desktop-schizo-reboot";

  nodes.machine = {
    imports = [ ../modules/schizo-reboot.nix ];
    # logind asks it whether alice may take a lock.
    security.polkit.enable = true;
    # schizo.nix's, whose other units need the gateway.
    systemd.targets.losos-schizo.unitConfig.ConditionPathExists = "/var/lib/losos/schizo";

    # alice is at the screen, whose programs may take one.
    users.users.alice = {
      isNormalUser = true;
      password = "alice";
    };
    services.getty.autologinUser = "alice";
  };

  testScript = ''
    lock = "systemd-inhibit --what=shutdown:sleep --mode=block --why=test sleep infinity"
    state = "systemctl show -P ActiveState losos-schizo-reboot"

    def start_reboot(waiting):
        machine.succeed("systemctl start --no-block losos-schizo-reboot.service")
        machine.wait_until_succeeds(
            "test $(journalctl -b -o cat -u losos-schizo-reboot"
            f" | grep -c 'the reboot waits') = {waiting}"
        )

    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds("pgrep -u alice -t tty1 bash")
    machine.succeed("mkdir -p /var/lib/losos && touch /var/lib/losos/schizo")
    machine.succeed("systemctl start losos-schizo.target")

    machine.send_chars(f"{lock} &\n")
    machine.succeed(f"systemd-run --unit=firmware -E PATH=$PATH {lock}")
    for user in ["alice", "root"]:
        machine.wait_until_succeeds(f"systemd-inhibit --list --no-legend | grep shutdown | grep -w {user}")

    with subtest("turning the mode off drops a reboot that waits"):
        start_reboot(waiting=1)
        machine.succeed("systemctl stop losos-schizo.target")
        assert machine.succeed(state).strip() != "activating"
        machine.succeed("systemctl start losos-schizo.target")

    with subtest("it waits for root's lock and not for alice's"):
        start_reboot(waiting=2)
        machine.succeed("sleep 15")
        assert machine.succeed(state).strip() == "activating"
        machine.fail("systemctl reboot")
        machine.succeed("systemctl stop --no-block firmware.service")
        # QEMU ends where the guest would start again.
        machine.wait_for_shutdown()
  '';
}
