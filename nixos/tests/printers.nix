# Printers (../modules/peripherals-printers.nix, docs/peripherals.md): a USB
# printer's queue keeps its name when it is plugged in again, and a printer on
# the network is found, printed to from a print dialog without adding it
# (../modules/avahi.nix), and added as Settings does it.
#
# `office` is the network printer, and its CUPS stands in for the machine a USB
# printer gets, reached through a socket where the router puts one. The
# peripherals test has the real machine.
{ pkgs, ... }:

{
  name = "losos-desktop-printers";

  # The desktop's packages come from the OS's overlay.
  node.pkgsReadOnly = false;

  nodes.office = ./printers/office.nix;

  nodes.desktop =
    { pkgs, ... }:
    {
      imports = [
        ../modules/avahi.nix
        ../modules/peripherals-printers.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      security.polkit.enable = true;
      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
      };
      users.users.bob.isNormalUser = true;
      # A socket of its own for each printer that is plugged in.
      systemd.services."plug@".serviceConfig = {
        User = "cups";
        ExecStartPre = "+${pkgs.coreutils}/bin/install -d -o cups /run/losos-peripherals/printer";
        ExecStart = "${pkgs.socat}/bin/socat UNIX-LISTEN:/run/losos-peripherals/printer/disposable-%i,fork,mode=600 TCP:office:3245";
      };
      # network.nix's mDNS, as in losos-boxes.nix.
      networking.useNetworkd = true;
      systemd.network.networks."40-eth1".networkConfig.MulticastDNS = true;
      services.resolved = {
        enable = true;
        settings.Resolve.MulticastDNS = true;
      };
      networking.firewall.allowedUDPPorts = [ 5353 ];
    };

  testScript = ''
    import json

    start_all()
    office.wait_for_unit("machine-queue.service", timeout=300)
    desktop.wait_for_unit("multi-user.target")

    def queues(names):
        listed = "lpstat -v 2>/dev/null | sed 's/device for \\([^:]*\\):.*/\\1/' | sort | xargs"
        desktop.wait_until_succeeds(f"test \"$({listed})\" = '{names}'", timeout=90)
        # A queue is listed before its printer has said what it can do.
        desktop.wait_until_fails("systemctl is-active losos-peripherals-printers | grep activating", timeout=90)

    def prints(queue, title, user="alice"):
        desktop.succeed(f"su - {user} -c 'lp -d {queue} -t {title} /etc/os-release'")
        office.wait_until_succeeds(f"ls /var/lib/office | grep -i {title}", timeout=90)

    with subtest("a USB printer's queue has the printer's name, and its settings when it is back"):
        desktop.succeed("systemctl start plug@4120")
        queues("LosOS_Test_Printer_USB")
        desktop.succeed("lpstat -l -p LosOS_Test_Printer_USB | grep -q 'Description: LosOS Test Printer (USB)'")
        chosen = "su - alice -c 'lpoptions -p LosOS_Test_Printer_USB -l' | grep -q '^Duplex.*\\*DuplexTumble'"
        desktop.fail(chosen)
        desktop.succeed("su - alice -c 'lpoptions -p LosOS_Test_Printer_USB -o Duplex=DuplexTumble'")
        prints("LosOS_Test_Printer_USB", "first")
        # CUPS alone reaches the printer itself.
        reach = "${pkgs.curl}/bin/curl -s -o /dev/null http://127.0.0.1:4120/"
        desktop.succeed(reach)
        desktop.fail(f"su - alice -c '{reach}'")
        desktop.succeed("systemctl stop plug@4120")
        queues("")
        desktop.succeed("systemctl start plug@4121")
        queues("LosOS_Test_Printer_USB")
        desktop.succeed(chosen)

    with subtest("a queue from before CUPS 2.4.21 goes, which would hide every printer"):
        conf = "/var/lib/cups/printers.conf"
        old = "ipp://%2Frun%2Flosos-peripherals%2Fprinter%2Fdisposable-4119/printers/printer"
        desktop.succeed("systemctl stop cups.socket cups.service")
        desktop.succeed(f"sed -i 's|^DeviceURI.*|DeviceURI {old}|' {conf}")
        desktop.succeed("systemctl start cups.socket")
        desktop.wait_until_succeeds("lpstat -r | grep 'is running'", timeout=30)
        # As a print dialog asks.
        desktop.fail("lpstat -e | grep LosOS")
        desktop.succeed("systemctl start losos-peripherals-printers")
        queues("LosOS_Test_Printer_USB")
        desktop.succeed("lpstat -e | grep LosOS")

    with subtest("a second one of the kind gets a name of its own"):
        desktop.succeed("systemctl start plug@4122")
        queues("LosOS_Test_Printer_USB LosOS_Test_Printer_USB_2")
        desktop.succeed("systemctl stop plug@4121 plug@4122")
        queues("")

    with subtest("a printer on the network is found"):
        record = json.dumps({"name": "_ipp._tcp.local", "type": 12})
        resolve = "varlinkctl call /run/systemd/resolve/io.systemd.Resolve io.systemd.Resolve.ResolveRecord"
        desktop.wait_until_succeeds(f"{resolve} '{record}' | grep -q Office", timeout=60)

    with subtest("print dialogs list it, though nobody added it, and it prints"):
        desktop.wait_until_succeeds("su - bob -c 'lpstat -e' | grep -x Office", timeout=60)
        queues("")
        # What CUPS has itself: it puts what the network says over that.
        own = "DBUS_SYSTEM_BUS_ADDRESS=unix:path=/dev/null lpoptions -p Office"
        avahi = "busctl --system -- call org.freedesktop.Avahi / org.freedesktop.Avahi.Server"
        print(desktop.succeed(f"su - bob -c '{avahi} ResolveService iisssiu -1 -1 Office _ipp._tcp local -1 0' | grep office.local"))
        said = desktop.fail(f"su - bob -c '{avahi} EntryGroupNew' 2>&1")
        assert "other services are looked for here" in said, said
        prints("Office", "unadded", "bob")
        # CUPS removes the queue it got for that, five minutes after the last job.
        desktop.succeed(f"{own} | grep printer-is-temporary=true")

    def add(user):
        call = "busctl --system -- call org.opensuse.CupsPkHelper.Mechanism / org.opensuse.CupsPkHelper.Mechanism"
        address = "ipp://office.local:8631/ipp/print"
        return desktop.execute(
            f"su - {user} -c '{call} PrinterAdd sssss Office {address} everywhere Office \"\""
            f" && {call} PrinterSetEnabled sb Office true"
            f" && {call} PrinterSetAcceptJobs sbs Office true \"\""
            # Shared for a moment, a queue that CUPS would remove is one it keeps.
            f" && {call} PrinterSetShared sb Office true"
            f" && {call} PrinterSetShared sb Office false' 2>&1"
        )

    with subtest("only an administrator adds it, and it prints"):
        status, said = add("bob")
        assert status != 0 and "Not Authorized" in said, said
        status, said = add("alice")
        assert status == 0, said
        prints("Office", "second")
        # It stays, though it had a queue that CUPS removes.
        desktop.succeed("systemctl stop cups.service")
        queues("Office")
        desktop.succeed(f"{own} | grep printer-is-shared=false")
  '';
}
