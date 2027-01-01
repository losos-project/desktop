# The Agent's machine (docs/agent.md, "Its own machine"): derisk's Agent,
# with the Claude Code it runs and everything that runs, in a machine of
# each person's own rather than in their session. modules/agent.nix makes
# one per person, `agent-<user>`, when they first open the Agent.
#
# A service machine (service.nix): booted from the host's store, part of
# the image and updated with it, hidden from Machines, and Kicksecure, as
# every machine too large for BusyBox is (kicksecure.nix): its hardening
# holds here, so the Agent's programs cannot trace or read one another's
# memory, and nothing is SUID but PAM's account check, which the template
# keeps for this machine's lingering user: Claude Code's sandbox needs no
# SUID bubblewrap, making do with user namespaces.
# Unlike the others it has a screen's worth of userland, the Agent's window
# drawn in software and carried to the desktop by waypipe as any machine's
# are (agent/window.nix), and a home of its own, on the
# encrypted disk agent.nix gives each person's machine. Nothing of the
# host's is shared with it: the person's files, their drives' and their
# network shares' come as they come to every machine, a copy of what they
# pick in the portal machine's dialog, saved back when the Agent saves it
# (docs/portal-machine.md). What it has of the desktop beyond its window
# and those dialogs is losos-agent-machine's tools channel, which takes
# derisk's desktop tools and web links to open, and refuses the rest.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # The one account, whose home is the machine's disk. Nobody signs
  # in as it: its systemd manager runs from boot (linger), and the
  # Agent's window, its chats and routines all run there.
  user = "user";

  channels = lib.getExe pkgs.losos-agent-machine;

  # Links the Agent opens, such as Claude Code's sign-in page, open in the
  # person's browser on the desktop; files leave it only through the portal.
  xdgOpen = pkgs.writeShellScriptBin "xdg-open" ''
    exec ${channels} open-uri "$@"
  '';
in
{
  imports = [
    ./agent/window.nix
    ./agent/portals.nix
    ./agent/idle.nix
  ];

  # Its root is a tmpfs as every service machine's, here as large as half
  # its memory: /tmp, and what the Agent's previews build there.
  fileSystems."/".options = lib.mkForce [
    "mode=0755"
    "size=50%"
  ];
  # The home, the disk agent.nix gives the machine, made the first time it
  # boots there, and handed back to the host as the Agent frees it.
  losos.service.state = "/home/${user}";
  fileSystems."/home/${user}".options = [ "discard" ];
  systemd.tmpfiles.rules = [ "d /home/${user} 0700 ${user} users -" ];
  # vsock, for the window, the launch port and the tools channel.
  boot.kernelModules = [ "vmw_vsock_virtio_transport" ];

  # A system account to sysusers, which makes no others, with the uid and
  # group a person's first account has elsewhere.
  users.users.${user} = {
    isSystemUser = true;
    uid = 1000;
    group = "users";
    home = "/home/${user}";
    shell = pkgs.bashInteractive;
    linger = true;
    # The disk is the home; tmpfiles above gives it to this user.
    createHome = false;
  };

  # One network card on the machines' network, which reaches out
  # through the host's NAT and so through the network machine when there is
  # one, as every machine does. networkd, as the other service machines
  # have: one card, one DHCP lease, nothing a person configures.
  networking = {
    useNetworkd = true;
    useDHCP = true;
  };
  services.resolved.enable = true;

  # derisk's agent socket, where `derisk mcp` and the Agent look for it,
  # carried to the host's tools channel.
  systemd.user.services.losos-agent-relay = {
    description = "Carry derisk's desktop tools to the host";
    wantedBy = [ "default.target" ];
    serviceConfig = {
      ExecStart = "${channels} relay";
      Restart = "always";
    };
  };

  # Opens the window, or hands a link to the one open: what the host's
  # desktop entry asks for, through its root end, which alone may connect.
  systemd.user.sockets.losos-agent-launch = {
    description = "Open the Agent when the desktop asks";
    wantedBy = [ "sockets.target" ];
    socketConfig = {
      ListenStream = "vsock::7365";
      Accept = true;
    };
  };
  systemd.user.services."losos-agent-launch@" = {
    description = "Open the Agent";
    # systemd-run finds the Agent on the unit's PATH, which NixOS keeps to
    # a handful of tools.
    path = [ pkgs.derisk.agent ];
    serviceConfig = {
      ExecStart = "${channels} launch";
      StandardInput = "socket";
      StandardError = "journal";
    };
  };

  # perlless.nix, through service.nix, refuses Perl anywhere in the
  # closure. Here it came with `derisk mcp`, when derisk linked a library
  # that carried syslinux's Perl scripts. It links that no more, so this may
  # no longer be needed: dropping it is a change to try on its own,
  # with the machine's VM test.
  system.forbiddenDependenciesRegexes = lib.mkForce [ ];

  # Claude Code is not in the image (docs/agent.md, "Where it ships"); a
  # person who installs it here with Anthropic's installer gets it in
  # ~/.local/bin, on PATH, and its glibc binary finds a loader through
  # nix-ld. It stays on the machine's disk, so it outlasts each boot.
  environment.localBinInPath = true;
  programs.nix-ld.enable = true;

  # The icons of the files in a project, and the MIME types that say which
  # file has which. The minimal profile (service.nix) leaves both out.
  xdg.icons.enable = true;
  xdg.mime.enable = true;

  environment.systemPackages = [
    pkgs.xdg-desktop-portal
    pkgs.derisk.agent
    # `derisk mcp`, the desktop's tools for every chat, which the Agent
    # runs from PATH and which reach the desktop through the relay above.
    pkgs.derisk
    # Without Perl, which the perlless profile refuses: no send-email or
    # git-svn, which an agent has no use for.
    pkgs.gitMinimal
    # Claude Code's sandbox for the commands it runs: bubblewrap, here
    # without SUID, in user namespaces, which kicksecure.nix leaves on, and
    # socat, which carries its network through the sandbox's proxy.
    pkgs.bubblewrap
    pkgs.socat
    pkgs.papirus-icon-theme
    pkgs.adwaita-icon-theme
    (lib.hiPrio xdgOpen)
  ]
  # The portal backend's definition, which xdg.portal would have linked.
  ++ config.xdg.portal.extraPortals;
}
