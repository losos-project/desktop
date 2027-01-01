# What a Flatpak app is let do when it runs on the host, without a machine
# around it (modules/flatpak-sandbox.nix, docs/flatpak-sandbox.md). Alice
# installs a small app that asks for the network, her home folder and the way
# out through Flatpak itself, and the app says what it got.
{ ... }:

{
  name = "losos-desktop-flatpak-sandbox";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/flatpak.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      environment.etc."flatpak-probe".source = pkgs.callPackage ./flatpak-probe.nix { };
      environment.etc."flatpak/overrides/losos/org.losos.Probe".text = ''
        [Context]
        filesystems=home;
      '';
      environment.systemPackages = [ pkgs.socat ];
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
    };

  testScript = ''
    import shlex

    session = "export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; "

    def alice(command):
        return machine.succeed(f"su -l alice -c {shlex.quote(session + command)}")

    run = "flatpak run --share=network"

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@1000.service")
    alice(
        "flatpak remote-add --user --no-gpg-verify probe file:///etc/flatpak-probe"
        " && flatpak install --user --noninteractive -y probe org.losos.Probe"
    )

    machine_code = ("jit_both", "jit_turned", "jit_file", "jit_shared")

    with subtest("the system calls and sockets an app does without are refused"):
        machine.execute("socat ABSTRACT-LISTEN:losos-host,fork - >/dev/null 2>&1 &")
        machine.wait_until_succeeds("grep -q @losos-host /proc/net/unix")
        out = alice(f"{run} --command=sandbox-probe org.losos.Probe losos-host")
        print(out)
        got = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
        for name in ("tcp", "tcp_named", "udp", "netlink_route", "netlink_uevent", "own_abstract", "own_memory", "own_program"):
            assert got[name] == "ok", (name, got[name])
        refused = {
            "Function not implemented": (
                "io_uring_setup", "io_uring_enter", "io_uring_register", "userfaultfd", "open_tree_attr",
            ),
            "Operation not permitted": (
                "bpf", "fanotify_init", "open_by_handle_at", "process_vm_writev", "pidfd_getfd",
                "ptrace", "line_discipline", "host_abstract",
            ),
            "Protocol not supported": (
                "sctp", "sctp_unnamed", "udplite", "netlink_netfilter", "netlink_sockets",
            ),
            "Permission denied": machine_code,
        }
        for error, names in refused.items():
            for name in names:
                assert got[name] == error, (name, got[name])

    with subtest("an app makes machine code once the person lets it"):
        def refused(options=""):
            out = alice(f"flatpak run {options} --command=sandbox-probe org.losos.Probe")
            return [name for name in machine_code if f"{name}=ok" not in out]

        assert refused("--allow=jit") == []
        alice("flatpak override --user --allow=jit org.losos.Probe")
        assert refused() == []
        assert refused("--disallow=jit") == list(machine_code)
        alice("flatpak override --user --reset org.losos.Probe")
        assert refused() == list(machine_code)

    with subtest("an app sees none of the person's files, and keeps its own"):
        alice("echo private > ~/letter")
        asks = "--command=sh org.losos.Probe -c"
        alice(f"flatpak run {asks} 'test ! -e ~/letter && echo mine > ~/kept'")
        alice(f"flatpak run {asks} 'grep -qx mine ~/kept'")
        alice("test ! -e ~/kept && grep -qx mine ~/.var/app/org.losos.Probe/home/kept")
        # Apps look for a folder `data` where they start, and take it for theirs.
        alice(f"flatpak run {asks} 'cd && test ! -e data && test ! -e config && test -d $XDG_DATA_HOME'")
        # One that watches its home for changes goes round for ever if that contains itself.
        alice(f"flatpak run {asks} 'test ! ~ -ef ~/.var/app/org.losos.Probe/home'")
        # An app that keeps a folder itself still finds it.
        alice("mkdir ~/.var/app/org.losos.Probe/.old && echo old > ~/.var/app/org.losos.Probe/.old/kept")
        alice(f"flatpak run --persist=.old {asks} 'grep -qx old ~/.old/kept && grep -qx mine ~/kept'")

    with subtest("an app reads derisk's themes, and cannot change them"):
        themes = {"~/.themes/derisk": "~/.themes", "~/.config/gtk-4.0": "$XDG_CONFIG_HOME/gtk-4.0",
                  "~/.config/Kvantum": "$XDG_CONFIG_HOME/Kvantum"}
        for folder, inside in themes.items():
            alice(f"mkdir -p {folder} && echo look > {folder}/theme")
            alice(f"flatpak run {asks} 'grep -rqx look {inside} && ! touch {inside}/app'")
        alice("echo private > ~/.config/letter")
        alice(f"flatpak run {asks} 'test ! -e ~/.config/letter && test ! -e $XDG_CONFIG_HOME/letter'")

    with subtest("bubblewrap lets nothing in that it did not mount"):
        assert "with Petronell-Carnuntum patches" in alice("flatpak --version")
        # A folder that the caller left open leads to every file on the computer.
        alice(f"flatpak run {asks} 'test ! -e /proc/self/fd/9' 9< /")
        # What the app may read, it may not open again to write.
        alice("echo mine > ~/input")
        alice(f"flatpak run {asks} 'grep -qx mine /dev/stdin && ! echo app > /proc/self/fd/0' < ~/input")
        alice("grep -qx mine ~/input")
        alice(f"flatpak run {asks} 'echo said > /dev/stderr' 2> ~/output && grep -qx said ~/output")
        alice(f"flatpak run {asks} 'test -e /proc/1/environ && ! grep -q . /proc/1/environ'")
        alice(f"flatpak run {asks} 'test -e /proc/cmdline && ! grep -q . /proc/cmdline /proc/interrupts'")

    with subtest("what the person gives one app holds"):
        alice("flatpak override --user --filesystem=home org.losos.Probe")
        alice(f"flatpak run {asks} 'grep -qx private ~/letter'")
        alice("flatpak override --user --reset org.losos.Probe")
        alice(f"flatpak run {asks} 'test ! -e ~/letter'")

    with subtest("what the image gives one app is for that app from its own remote"):
        machine.succeed(
            "for remote in other losos; do"
            " flatpak remote-add --system --no-gpg-verify $remote file:///etc/flatpak-probe; done"
            " && flatpak install --system --noninteractive -y losos org.losos.Probe"
        )
        given = f"flatpak run --system {asks} 'grep -qx private ~/letter'"
        alice(given)
        alice(f"flatpak run --user {asks} 'test ! -e ~/letter'")
        machine.succeed(
            "flatpak uninstall --system --noninteractive -y org.losos.Probe"
            " && flatpak install --system --noninteractive -y other org.losos.Probe"
        )
        machine.fail(f"su -l alice -c {shlex.quote(session + given)}")
        machine.succeed("flatpak uninstall --system --noninteractive -y org.losos.Probe")
        alice(
            "flatpak uninstall --user --noninteractive -y org.losos.Probe"
            " && flatpak remote-add --user --no-gpg-verify losos file:///etc/flatpak-probe/"
            " && flatpak install --user --noninteractive -y losos org.losos.Probe"
        )
        alice(given.replace("--system", "--user"))
        alice("flatpak remote-modify --user --url=file:///etc/static/flatpak-probe losos")
        alice(f"flatpak run --user {asks} 'test ! -e ~/letter'")

    with subtest("Flatpak's own way out of the sandbox is shut"):
        permissions = alice("flatpak info --show-permissions org.losos.Probe")
        print(permissions)
        assert "org.freedesktop.Flatpak=talk" not in permissions, permissions
        assert "session-bus" not in permissions.replace("!session-bus", ""), permissions

    with subtest("one app cannot take the whole computer"):
        machine.execute(
            f"su -l alice -c {shlex.quote(session + f'flatpak run {asks} "sleep 60"')} >/dev/null 2>&1 &"
        )
        find = "systemctl --user list-units --plain --no-legend 'app-flatpak-*.scope'"
        machine.wait_until_succeeds(f"su -l alice -c {shlex.quote(session + find + ' | grep -q .')}")
        scope = alice(find).split()[0]
        limits = alice(f"systemctl --user show -p TasksMax -p MemoryHigh {scope}")
        print(limits)
        assert "TasksMax=8192" in limits and "MemoryHigh=infinity" not in limits, limits
  '';
}
