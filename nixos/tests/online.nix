# Whether the PC is online, as `nmcli` says it to first-boot setup and Settings
# (losos-nmcli.sh, docs/network-machine.md). The real script runs in the build
# sandbox against stand-ins for both NetworkManagers, whose answers are files.
# The host's is always connected, by its link to the network machine.
{ pkgs }:

let
  stand-ins = pkgs.symlinkJoin {
    name = "stand-ins";
    paths = [
      # losos-vm-call call nmcli -g DEVICE device, or general.
      (pkgs.writeShellScriptBin "losos-vm-call" ''
        [ -e machine ] || exit 1
        case "''${*: -1}" in
          device) cut -d: -f1 machine ;;
          general) grep -q ':connected$' machine && echo connected || echo disconnected ;;
        esac
      '')
      (pkgs.writeShellScriptBin "host-nmcli" ''
        case "''${*: -1}" in
          device) cat host ;;
          general) echo connected ;;
        esac
      '')
    ];
  };
in
pkgs.runCommand "losos-online" { nativeBuildInputs = [ stand-ins ]; } ''
  export HOST_NMCLI=host-nmcli MACHINE_CARDS=given NETWORK_CARDS=interfaces
  link=losos-up0:connected

  # online EXPECTED WHAT: what is said of the PC the files describe.
  online() {
    said=$(bash -euo pipefail ${../modules/losos-nmcli.sh} -t -f STATE general) || said=
    if [ "$said" != "$1" ]; then
      echo "$2: '$said' instead of '$1'"
      exit 1
    fi
  }

  mkdir -p interfaces/losos-up0
  : > given
  echo $link > host

  online "" "no card, and the machine is not up yet"
  : > machine
  online disconnected "no card"

  mkdir -p interfaces/enp1s0/device
  printf '%s\n' $link enp1s0:unavailable > host
  online disconnected "a card the host kept, without a cable"
  printf '%s\n' $link enp1s0:connected > host
  online connected "a card the host kept, with one"

  echo wlan0:disconnected > machine
  online connected "a card in both places, the host's connected"
  printf '%s\n' $link enp1s0:unavailable > host
  online disconnected "a card in both places, neither connected"
  echo wlan0:connected > machine
  online connected "a card in both places, the machine's connected"

  rm -r interfaces/enp1s0
  echo 0000:01:00.0 > given
  online connected "the machine's card alone, connected"
  echo wlan0:disconnected > machine
  online disconnected "the machine's card alone, not connected"
  touch $out
''
