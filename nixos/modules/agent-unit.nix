# The unit that starts one person's Agent machine (agent.nix), with the key
# of its disk, and stops it.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  inherit
    (import ./agent-domain.nix {
      inherit
        config
        lib
        pkgs
        modulesPath
        ;
    })
    guest
    domain
    ;

  # losos-agent-machine's CID_BASE: a person's machine is at this plus
  # their uid on vsock.
  cidBase = 1000000;

  # What the machines' keeper is asked, as root, with the method's own words.
  ask = "busctl call --quiet --timeout=300 org.losos.Machines /org/losos/Machines org.losos.Machines";
in
{
  # The machine's own closure, for `nix build` and the checks.
  system.build.agentMachine = guest.system.build.toplevel;

  # The machine of the person with this uid: the machines' keeper runs it
  # (machine-keeper.nix), and this gives it the key of its disk. Bound to
  # their own systemd, so it runs only while their home, and the disk's key in
  # it, is open. Its main process watches the machine, so the unit ends when
  # the machine powers itself off.
  systemd.services."losos-agent-machine@" = {
    description = "The Agent's machine for uid %i";
    bindsTo = [ "user@%i.service" ];
    after = [
      "user@%i.service"
      "dbus.socket"
      "losos-machine-labels.service"
    ];
    path = [
      config.systemd.package
      pkgs.qemu-utils
      pkgs.coreutils
      pkgs.gnused
      pkgs.getent
      pkgs.util-linux
    ];
    # The instance, for every script below: only ExecStart gets arguments.
    environment.uid = "%i";
    # Defined again at every start, so an update's machine is the one that
    # starts, with the UUID it has.
    preStart = ''
      IFS=: read -r user _ _ gid _ home _ < <(getent passwd "$uid")
      name=agent-$user
      run=/run/losos-agent-machine/$uid
      disk=/var/lib/losos-agent-machine/$uid/home.qcow2
      # Where the keeper looks for the key of an encrypted disk.
      keys=/run/losos-machine-keys
      mkdir -p -m 0700 "$run" "$keys" "''${disk%/*}"
      as() { setpriv --reuid="$uid" --regid="$gid" --clear-groups -- "$@"; }

      # The disk's key, made by the person the first time and read as them
      # every time, so root touches nothing in a home and a link in it reaches
      # only what they can read. 4096 bytes at most: an endless file would
      # fill /run. Only with their home open: a key not found in a home that
      # is not there would be made again, over a disk that still has one.
      as test -d "$home"
      key=$home/.local/share/losos/agent-machine.key
      if ! as test -e "$key"; then
        as ${pkgs.runtimeShell} -c 'umask 077 && mkdir -p "''${1%/*}" && head -c 32 /dev/urandom | base64 -w0 > "$1"' sh "$key"
        # A disk whose key is gone opens for no one.
        rm -f "$disk"
      fi
      (umask 077 && as cat "$key" | head -c 4096 > "$keys/$name")
      [ -s "$keys/$name" ]
      [ -e "$disk" ] || qemu-img create -q -f qcow2 \
        --object secret,id=key,file="$keys/$name" \
        -o encrypt.format=luks,encrypt.key-secret=key "$disk" 32G
      chown root:root "$disk"
      chmod 0600 "$disk"

      if [ -e /dev/kvm ]; then
        type=kvm cpu="<cpu mode='host-passthrough'/>"
      else
        type=qemu cpu="<cpu mode='maximum'/>"
      fi
      sed -e "s|@TYPE@|$type|" -e "s|@CPU@|$cpu|" -e "s|@NAME@|$name|" \
        -e "s|@PERSON@|$user|" -e "s|@CID@|$((${toString cidBase} + uid))|" \
        -e "s|@DISK@|$disk|" ${domain} > "$run/machine.xml"
      ${ask} Define s "$(cat "$run/machine.xml")"
      ${ask} Start s "$name"
      # QEMU has opened the disk with it.
      rm -f "$keys/$name"
    '';
    script = ''
      name=agent-$(getent passwd "$uid" | cut -d: -f1)
      # What the keeper leaves there for as long as the machine runs.
      while [ -e "/run/losos-machines/$name.xml" ]; do
        sleep 5
      done
    '';
    # Asked to shut down, then ended if it has not within half a minute. By
    # its unit, not the keeper, which may have ended with the computer.
    preStop = ''
      name=agent-$(getent passwd "$uid" | cut -d: -f1)
      unit=losos-machine@$(systemd-escape "$name").service
      systemctl stop --no-block "$unit"
      for _ in $(seq 30); do
        [ -e "/run/losos-machines/$name.xml" ] || break
        sleep 1
      done
      systemctl kill --kill-whom=main "$unit" || true
      systemctl stop "$unit"
    '';
    # What a start that failed halfway leaves of the key.
    postStop = ''
      name=agent-$(getent passwd "$uid" | cut -d: -f1)
      rm -f "/run/losos-machine-keys/$name"
    '';
    serviceConfig.Type = "simple";
  };
}
