# What another computer on the network reaches of the host's: the port where
# LosOS Connect waits for a new computer (network-addresses.nix, `reached`), and
# no other one that something listens at.
''
  def reaches_only_moving(computer, address):
      for port in (1765, 1766):
          host.succeed(
              f"systemd-run --unit=waits-{port} "
              f"systemd-socket-activate --accept --inetd -l 0.0.0.0:{port} cat /etc/machine-id"
          )
      said = f"timeout 10 bash -c 'cat < /dev/tcp/{address}/%d'"
      computer.wait_until_succeeds(said % 1765, timeout=60)
      assert computer.succeed(said % 1765) == host.succeed("cat /etc/machine-id")
      computer.fail(said % 1766)
      host.succeed("systemctl stop waits-1765 waits-1766")
''
