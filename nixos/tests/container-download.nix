# losos-container-download (nixos/pkgs/container-download.nix), which runs in
# place of dockur's aria2c and wget while Windows and macOS download: a
# download goes on after the network was gone, one whose server fails ends,
# and one that is stopped stops.
#
# Without a container: the paths it uses inside one are made here.
{ ... }:

{
  name = "losos-desktop-container-download";
  node.pkgsReadOnly = false;

  # The router: DNS, and the web server a guest downloads from. It listens on
  # 443 as well, which is where losos-container-download looks for a host.
  nodes.lan =
    { config, pkgs, ... }:
    {
      networking.firewall.enable = false;
      environment.etc."web/system.iso".source =
        pkgs.runCommand "system.iso" { }
          "head -c 32M /dev/urandom > $out";
      services.dnsmasq = {
        enable = true;
        resolveLocalQueries = false;
        settings.address = [ "/lan.test/${config.networking.primaryIPAddress}" ];
        # No IPv6 addresses, said at once: dnsmasq otherwise asks a resolver
        # that never answers in a build, and each lookup takes 20 seconds.
        settings.local = [ "/lan.test/" ];
      };
      services.nginx = {
        enable = true;
        virtualHosts."lan.test" = {
          listen =
            map
              (port: {
                addr = "0.0.0.0";
                inherit port;
              })
              [
                80
                443
              ];
          root = "/etc/web";
          # Half a minute for the whole file.
          extraConfig = "limit_rate 1m;";
        };
      };
    };

  nodes.machine =
    { nodes, pkgs, ... }:
    {
      nixpkgs.overlays = [ (import ../pkgs) ];
      networking.nameservers = [ nodes.lan.networking.primaryIPAddress ];
      systemd.tmpfiles.rules = [
        "L+ /bin/bash - - - - ${pkgs.bash}/bin/bash"
        "L+ /usr/bin/aria2c - - - - ${pkgs.aria2}/bin/aria2c"
        "L+ /usr/bin/wget - - - - ${pkgs.wget}/bin/wget"
        "L+ /usr/local/bin/aria2c - - - - ${pkgs.losos-container-download}"
        "L+ /usr/local/bin/wget - - - - ${pkgs.losos-container-download}"
      ];
    };

  testScript = ''
    aria2c = (
        "/usr/local/bin/aria2c --no-conf=true --dir=/root --out={0} --split=2 --max-tries=2"
        " --retry-wait=2 --connect-timeout=10 --timeout=10 --async-dns=false"
        " --allow-overwrite=true --log=/root/{0}.log --log-level=error -- http://lan.test/{1}"
    )
    wget = "/usr/local/bin/wget --no-verbose --timeout=10 --output-document=/root/{0} -- http://lan.test/{1}"

    def start(unit, command):
        machine.succeed(
            f"systemd-run --unit={unit} --setenv=PATH=/run/current-system/sw/bin"
            f" --property=RemainAfterExit=yes --property=KillMode=process {command}"
        )

    def waits(unit):
        machine.wait_until_succeeds(f"systemctl status {unit} | grep -q 'sleep 10'", timeout=180)

    start_all()
    lan.wait_for_open_port(443)
    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds("curl -fsSI http://lan.test/system.iso", timeout=120)
    whole = lan.succeed("sha256sum < /etc/web/system.iso")

    with subtest("downloads go on after the network was gone"):
        start("windows", aria2c.format("windows.iso", "system.iso"))
        start("macos", wget.format("macos.dmg", "system.iso"))
        machine.wait_until_succeeds("test $(du -m /root/macos.dmg | cut -f1) -ge 4", timeout=120)
        machine.succeed("ip link set eth1 down")
        waits("windows")
        waits("macos")
        machine.succeed("test -e /root/windows.iso.aria2")
        machine.succeed("ip link set eth1 up")
        for unit, file in [("windows", "windows.iso"), ("macos", "macos.dmg")]:
            machine.wait_until_succeeds(f"systemctl show -P SubState {unit} | grep -qx exited", timeout=300)
            assert machine.succeed(f"sha256sum < /root/{file}") == whole, file

    with subtest("a download whose server fails ends"):
        machine.fail("timeout 120 " + aria2c.format("none", "none"))
        assert lan.succeed("grep -c 'GET /none' /var/log/nginx/access.log").strip() == "3"

    with subtest("an address is never run as a command"):
        machine.fail("cd /root && timeout 30 /usr/local/bin/wget --tries=1 --output-document=odd -- 'http://$(id>ran)/x'")
        machine.fail("test -e /root/ran")

    with subtest("a download that waits can be stopped"):
        machine.succeed("ip link set eth1 down")
        start("stopped", aria2c.format("stopped", "system.iso"))
        waits("stopped")
        machine.succeed("systemctl stop stopped")
        machine.fail("pgrep -f '[/]usr/local/bin/aria2c'")
  '';
}
