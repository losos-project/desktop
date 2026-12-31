# systemd's and NetworkManager's commands in the terminal's container
# (terminal-commands.nix). Their options for another computer or another root
# folder are left out, and what would show a password.
{
  systemctl = {
    options = [
      "--all"
      "--failed"
      "--full"
      "--lines="
      "--no-legend"
      "--no-pager"
      "--now"
      "--plain"
      "--state="
      "--system"
      "--type="
      "--user"
      "-a"
      "-l"
    ];
    free = [
      "is-active ..."
      "is-enabled ..."
      "is-failed ..."
      "is-system-running"
      "list-dependencies ..."
      "list-sockets ..."
      "list-timers ..."
      "list-unit-files ..."
      "list-units ..."
      "status ..."
    ];
    asks = [
      "cat ..."
      "daemon-reload"
      "disable ..."
      "enable ..."
      "kill *"
      "mask ..."
      "reload ..."
      "reset-failed ..."
      "restart ..."
      "show ..."
      "start ..."
      "stop ..."
      "unmask ..."
    ];
  };
  journalctl = {
    options = [
      "--boot"
      "--boot="
      "--dmesg"
      "--follow"
      "--grep="
      "--identifier="
      "--lines="
      "--no-pager"
      "--output="
      "--priority="
      "--reverse"
      "--since="
      "--system"
      "--unit="
      "--until="
      "--user"
      "--user-unit="
      "-b"
      "-e"
      "-f"
      "-k"
      "-n"
      "-p"
      "-r"
      "-t"
      "-u"
      "-x"
    ];
    # What programs wrote down can have anything in it.
    asks = [ "..." ];
  };
  nmcli = {
    free = [
      ""
      "connection"
      "connection show"
      "device"
      "device status"
      "device wifi"
      "device wifi list"
      "general"
      "general status"
      "radio"
    ];
    asks = [
      "connection down *"
      "connection up *"
      "device connect *"
      "device disconnect *"
      "device wifi connect * ..."
      "device wifi rescan"
      "networking *"
      "radio * *"
    ];
  };
}
