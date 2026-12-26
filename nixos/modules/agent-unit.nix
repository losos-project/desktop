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
  libvirt = config.virtualisation.libvirtd.package;
  qemu = config.virtualisation.libvirtd.qemu.package;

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

  # The libvirt secret that holds the key of the disk of the person with
  # $uid while their machine starts, one for each person.
  secret = "printf '1b0e3f5a-6a1d-4c8e-9f2b-%012x' \"$uid\"";
in
{
  # The machine's own closure, for `nix build` and the checks.
  system.build.agentMachine = guest.system.build.toplevel;

  # The machine of the person with this uid. Bound to their own systemd, so
  # it runs only while their home, and the disk's key in it, is open. Its
  # main process watches the machine, so the unit ends when the machine
  # powers itself off. At shutdown it stops before libvirt-guests, which
  # writes the memory of any machine still running, unencrypted, to disk.
  systemd.services."losos-agent-machine@" = {
    description = "The Agent's machine for uid %i";
    bindsTo = [ "user@%i.service" ];
    requires = [ "libvirtd.service" ];
    after = [
      "user@%i.service"
      "libvirtd.service"
      "libvirt-guests.service"
    ];
    path = [
      libvirt
      qemu
      pkgs.coreutils
      pkgs.gnused
      pkgs.getent
      pkgs.util-linux
    ];
    environment = {
      LIBVIRT_DEFAULT_URI = "qemu:///system";
      # The instance, for every script below: only ExecStart gets arguments.
      uid = "%i";
    };
    # Defined again at every start, so an update's machine is the one that
    # starts, with the UUID it has: libvirt refuses a name it knows without.
    preStart = ''
      IFS=: read -r user _ _ gid _ home _ < <(getent passwd "$uid")
      name=agent-$user
      run=/run/losos-agent-machine/$uid
      disk=/var/lib/losos-agent-machine/$uid/home.qcow2
      mkdir -p -m 0700 "$run"
      # QEMU, as libvirt's own user, opens the disk inside.
      mkdir -p -m 0711 "''${disk%/*}"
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
      (umask 077 && as cat "$key" | head -c 4096 > "$run/key")
      [ -s "$run/key" ]
      [ -e "$disk" ] || qemu-img create -q -f qcow2 \
        --object secret,id=key,file="$run/key" \
        -o encrypt.format=luks,encrypt.key-secret=key "$disk" 32G
      chmod 0600 "$disk"

      # The key, to libvirt for this start alone: kept in its memory, never
      # shown by it, and forgotten once QEMU has opened the disk.
      secret=$(${secret})
      cat > "$run/secret.xml" <<EOF
      <secret ephemeral='yes' private='yes'><uuid>$secret</uuid></secret>
      EOF
      virsh -q secret-define "$run/secret.xml" >/dev/null
      virsh -q secret-set-value "$secret" --file "$run/key" --plain >/dev/null
      rm -f "$run/key"

      if [ -e /dev/kvm ]; then
        type=kvm cpu="<cpu mode='host-passthrough'/>"
      else
        type=qemu cpu="<cpu mode='maximum'/>"
      fi
      uuid=$(virsh -q domuuid "$name" 2>/dev/null) || uuid=
      sed -e "s|@TYPE@|$type|" -e "s|@CPU@|$cpu|" -e "s|@NAME@|$name|" \
        -e "s|@PERSON@|$user|" -e "s|@UUID@|''${uuid:+<uuid>$uuid</uuid>}|" \
        -e "s|@CID@|$((${toString cidBase} + uid))|" -e "s|@DISK@|$disk|" \
        -e "s|@SECRET@|$secret|" ${domain} > "$run/domain.xml"
      virsh -q define "$run/domain.xml" >/dev/null
      # Never from memory saved at a shutdown: --force-boot deletes that.
      [ "$(virsh -q domstate "$name")" = running ] || virsh -q start --force-boot "$name"
      virsh -q secret-undefine "$secret" >/dev/null
    '';
    script = ''
      name=agent-$(getent passwd "$uid" | cut -d: -f1)
      # No answer means that libvirtd is starting again, not that the machine
      # has stopped.
      while [ "$(virsh -q domstate "$name" || echo running)" = running ]; do
        sleep 5
      done
    '';
    # Asked to shut down, then stopped if it has not within half a minute.
    preStop = ''
      name=agent-$(getent passwd "$uid" | cut -d: -f1)
      virsh -q shutdown "$name" 2>/dev/null || true
      for _ in $(seq 30); do
        [ "$(virsh -q domstate "$name" || echo running)" = running ] || break
        sleep 1
      done
      virsh -q destroy "$name" 2>/dev/null || true
    '';
    # What a start that failed halfway leaves of the key.
    postStop = ''
      rm -f /run/losos-agent-machine/$uid/key
      virsh -q secret-undefine "$(${secret})" >/dev/null 2>&1 || true
    '';
    serviceConfig.Type = "simple";
  };
}
