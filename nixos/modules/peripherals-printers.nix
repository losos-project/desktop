# Printing, for printers in machines of their own: a queue in the host's
# CUPS for each, IPP Everywhere to the machine's own queue, made when the
# router makes the machine's socket and removed with it. The host has no
# printer drivers and nothing it finds on the network: the machine's
# CUPS drives the printer, and only documents the person prints are
# parsed here.
{ config, pkgs, ... }:

{
  services.printing = {
    enable = true;
    browsing = false;
    browsed.enable = false;
    webInterface = false;
  };
  systemd.paths.losos-peripherals-printers = {
    wantedBy = [ "multi-user.target" ];
    pathConfig.PathChanged = "/run/losos-peripherals/printer";
  };
  systemd.services.losos-peripherals-printers = {
    description = "Print to printers in machines of their own";
    after = [ "cups.socket" ];
    path = [
      config.services.printing.package
      pkgs.gnugrep
      pkgs.gnused
      pkgs.coreutils
    ];
    serviceConfig.Type = "oneshot";
    # CUPS reaches a socket by its path as the URI's host. The printer's
    # name comes from the machine, which is the device's, so only plain
    # characters of it show.
    script = ''
      dir=/run/losos-peripherals/printer
      seen=$(ls -i "$dir")
      for sock in "$dir"/*; do
        [ -S "$sock" ] || continue
        name=''${sock##*/}
        lpstat -p "$name" >/dev/null 2>&1 && continue
        # A machine that never answers must not keep the others' printers away.
        options=$(timeout 30 lpoptions -h "$sock" -p printer 2>/dev/null) ||
          [ $? != 124 ] || continue
        desc=$(printf %s "$options" |
          grep -o "printer-info='[^']*'" | cut -d "'" -f 2 |
          tr -cd '[:alnum:] ._()-' | cut -c 1-60)
        timeout 120 lpadmin -p "$name" -D "''${desc:-USB printer}" -E \
          -v "ipp://$(printf %s "$sock" | sed 's|/|%2F|g')/printers/printer" -m everywhere ||
          echo "$name's printer cannot be added" >&2
      done
      lpstat -v 2>/dev/null | sed -n 's|^device for \([^:]*\): ipp://%2Frun%2Flosos-peripherals%2Fprinter%2F\([^/]*\)/.*|\1 \2|p' |
        while read -r queue machine; do
          [ -S "$dir/$machine" ] || lpadmin -x "$queue"
        done
      # The path unit does not watch while this runs.
      [ "$(ls -i "$dir")" = "$seen" ] || exec "$0"
    '';
  };
}
