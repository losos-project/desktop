# Printing, for printers in machines of their own: a queue in the host's
# CUPS for each, IPP Everywhere to the machine's own queue, made when the
# router makes the machine's socket and removed with it. The host has no
# printer drivers: the machine's CUPS drives the printer, and only documents
# the person prints are parsed here. CUPS adds nothing it finds on the
# network by itself. A person adds those printers in Settings, which asks
# cups-pk-helper, and NixOS has that beside CUPS.
{
  config,
  pkgs,
  ...
}:

let
  sockets = "/run/losos-peripherals/printer";
  # Where CUPS finds the printers. Each machine's vsock address, which is in its
  # socket's name, is its port here, so the ports are peripherals-router.nix's
  # `disposable_cids`. CUPS in the machine answers to no other name than this.
  address = "127.0.0.1";
  ports = "4120-4199";
in
{
  services.printing = {
    enable = true;
    browsing = false;
    browsed.enable = false;
    webInterface = false;
  };
  systemd.paths.losos-peripherals-printers = {
    wantedBy = [ "multi-user.target" ];
    pathConfig.PathChanged = sockets;
  };
  # CUPS takes no socket's path for a printer's address since 2.4.21, so each
  # machine's socket is joined to a port of the loopback's. A socket is CUPS's
  # alone, and so is the port: every other user is turned away.
  systemd.sockets."losos-peripherals-printer@" = {
    description = "The address of the printer in machine %i";
    socketConfig.ListenStream = "${address}:%i";
  };
  systemd.services."losos-peripherals-printer@" = {
    description = "Reach the printer in machine %i";
    requires = [ "losos-peripherals-printer@%i.socket" ];
    after = [ "losos-peripherals-printer@%i.socket" ];
    serviceConfig = {
      ExecStart = "${config.systemd.package}/lib/systemd/systemd-socket-proxyd --exit-idle-time=1min ${sockets}/disposable-%i";
      User = "cups";
      CapabilityBoundingSet = "";
      NoNewPrivileges = true;
      PrivateDevices = true;
      PrivateNetwork = true;
      ProtectHome = true;
      ProtectSystem = "strict";
      RestrictAddressFamilies = [ "AF_UNIX" ];
      SystemCallFilter = [ "@system-service" ];
    };
  };
  networking.nftables = {
    enable = true;
    tables.losos-printers = {
      family = "ip";
      content = ''
        chain output {
          type filter hook output priority filter; policy accept;
          ip daddr ${address} tcp dport ${ports} meta skuid != { 0, ${toString config.users.users.cups.uid} } reject
        }
      '';
    };
  };

  systemd.services.losos-peripherals-printers = {
    description = "Print to printers in machines of their own";
    # At the start too, to take out what an older image left.
    wantedBy = [ "multi-user.target" ];
    after = [ "cups.socket" ];
    path = [
      config.systemd.package
      config.services.printing.package
      pkgs.gnugrep
      pkgs.gnused
      pkgs.coreutils
    ];
    serviceConfig.Type = "oneshot";
    # The printer's name comes from the machine, which is the device's, so only
    # plain characters of it show.
    #
    # A queue is named after its printer, not after the machine, which is a new
    # one each time: what a person chose for the printer, and that it is their
    # default, is kept under the queue's name. So the queues of printers that
    # are gone go first, and leave their names to the same printers.
    script = ''
      dir=${sockets}
      seen=$(ls -i "$dir" 2>/dev/null || true)
      # The question that starts CUPS can go unanswered.
      for _ in $(seq 60); do
        lpstat -r 2>/dev/null | grep -q "is running" && break
        sleep 1
      done
      # Images before CUPS 2.4.21 had sockets' paths for addresses, and a queue
      # with one left from then has CUPS's programs list no printer at all.
      for queue in $(sed -n -e 's/^<.*Printer \(.*\)>$/\1/;t name' \
        -e '/^DeviceURI ipp:\/\/%2Frun%2Flosos-/{g;p};b' -e ':name;h' \
        /var/lib/cups/printers.conf 2>/dev/null); do
        lpadmin -x "$queue"
      done
      # Each queue made here and its machine.
      queues() {
        lpstat -v 2>/dev/null |
          sed -n 's|^device for \([^:]*\): ipp://${address}:\([0-9]*\)/.*|\1 \2|p'
      }
      queues | while read -r queue cid; do
        [ -S "$dir/disposable-$cid" ] && continue
        lpadmin -x "$queue"
        systemctl stop "losos-peripherals-printer@$cid.socket" "losos-peripherals-printer@$cid.service" || true
      done
      for sock in "$dir"/disposable-*; do
        [ -S "$sock" ] || continue
        cid=''${sock##*-}
        queues | grep -q " $cid\$" && continue
        # A machine that never answers must not keep the others' printers away.
        options=$(timeout 30 lpoptions -h "$sock" -p printer 2>/dev/null) ||
          [ $? != 124 ] || continue
        desc=$(printf %s "$options" |
          grep -o "printer-info='[^']*'" | cut -d "'" -f 2 |
          tr -cd '[:alnum:] ._()-' | cut -c 1-60)
        desc=''${desc:-USB printer}
        base=$(printf %s "$desc" | tr -cs '[:alnum:]' _ | sed 's/^_//; s/_$//')
        name=''${base:=USB_printer}
        number=2
        while lpstat -p "$name" >/dev/null 2>&1; do
          name=''${base}_$number
          number=$((number + 1))
        done
        systemctl start "losos-peripherals-printer@$cid.socket"
        timeout 120 lpadmin -p "$name" -D "$desc" -E \
          -v "ipp://${address}:$cid/printers/printer" -m everywhere ||
          echo "$desc in machine $cid cannot be added" >&2
      done
      # The path unit does not watch while this runs.
      [ "$(ls -i "$dir" 2>/dev/null || true)" = "$seen" ] || exec "$0"
    '';
  };
}
