# The app's machine of portal-machine.nix. Its app asks for a screenshot,
# without saying that the person should be asked; then for a file to open,
# reads its copy, and saves it with a new line; then for a folder, which it
# changes.
{ pkgs, ... }:
{
  imports = [ ../modules/portal-backend.nix ];
  losos.portalBackend = {
    enable = true;
    inMachine = true;
  };
  boot.kernelModules = [ "vmw_vsock_virtio_transport" ];
  services.dbus.enable = true;
  # sysusers makes only system accounts; this one is the app's.
  users.users.user = {
    isSystemUser = true;
    group = "users";
    uid = 1000;
    home = "/home/user";
    createHome = true;
    linger = true;
  };
  systemd.services.portal-test = {
    wantedBy = [ "multi-user.target" ];
    after = [ "user@1000.service" ];
    requires = [ "user@1000.service" ];
    path = [
      pkgs.systemd
      pkgs.coreutils
      pkgs.gnused
      pkgs.gnugrep
    ];
    environment = {
      DBUS_SESSION_BUS_ADDRESS = "unix:path=/run/user/1000/bus";
      XDG_RUNTIME_DIR = "/run/user/1000";
    };
    serviceConfig = {
      Type = "oneshot";
      User = "user";
      StandardOutput = "journal+console";
    };
    script = ''
      for _ in $(seq 60); do
        [ -S /run/user/1000/bus ] && break
        sleep 2
      done

      busctl --user --timeout=1200 call org.freedesktop.impl.portal.desktop.losos \
        /org/freedesktop/portal/desktop org.freedesktop.impl.portal.Screenshot \
        Screenshot ossa{sv} /org/test/0 org.example.App "" 0
      echo "PORTAL-TEST screenshot"

      reply=$(busctl --user --timeout=1200 call org.freedesktop.impl.portal.desktop.losos \
        /org/freedesktop/portal/desktop org.freedesktop.impl.portal.FileChooser \
        OpenFile osssa{sv} /org/test/1 org.example.App "" Open 0)
      echo "PORTAL-TEST reply: $reply"
      path=$(echo "$reply" | grep -o '"file://[^"]*"' | head -n1 | tr -d '"' | sed 's|^file://||')
      echo "PORTAL-TEST content: $(cat "$path")"
      echo "saved in the machine" >> "$path"
      sleep 10
      echo "PORTAL-TEST done"

      reply=$(busctl --user --timeout=1200 call org.freedesktop.impl.portal.desktop.losos \
        /org/freedesktop/portal/desktop org.freedesktop.impl.portal.FileChooser \
        OpenFile osssa{sv} /org/test/2 org.example.App "" "Open folder" 1 directory b true)
      dir=$(echo "$reply" | grep -o '"file://[^"]*"' | head -n1 | tr -d '"' | sed 's|^file://||')
      echo "PORTAL-TEST folder: $(cat "$dir/notes.txt")"
      echo "edited in the machine" >> "$dir/notes.txt"
      mkdir -p "$dir/new"
      echo "made in the machine" > "$dir/new/file.txt"
      rm "$dir/old.txt"
      sleep 10
      echo "PORTAL-TEST folder done"
    '';
  };
}
