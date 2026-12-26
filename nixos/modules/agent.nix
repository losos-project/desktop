# derisk's Agent (docs/agent.md), on the PC image, which is the desktop and
# tablet image alike, and in a machine of each person's own rather than in
# their session (docs/agent.md, "Its own machine").
#
# The Agent runs Claude Code, which runs whatever it decides to, with the
# person's say-so or without. In their session that was everything they
# have; in the machine it is the machine's own disk, the files the person
# picks for it in the portal machine's dialogs, the desktop's tools derisk
# offers agents, and the network. Their files reach it the way they reach
# every machine, through the portal, files and network shares machines
# (docs/portal-machine.md), and never by a share of the host's own.
# guest/agent.nix is the machine. The rest is the host's half. agent-unit.nix
# is the machine for each person, `agent-<user>`, made the first time they
# open the Agent and started whenever they do. Here are the root end that
# starts it for them and the Agent's desktop entry, which opens it there.
# agent-tools.nix is the host's half of its tools channel.
#
# Sonne, the project's fork of Zed with this agent inside, was here before.
# It took half a gigabyte of /usr and is not coming back. The text files it
# claimed are derisk's Text Editor's now (desktop.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  channels = lib.getExe pkgs.losos-agent-machine;
in
{
  imports = [
    ./agent-tools.nix
    ./agent-unit.nix
  ];

  # The Agent's desktop entry, as derisk ships it, opening the Agent in the
  # person's machine: the app grid's Agent, and the derisk-agent: links of
  # the palette's "Ask the agent".
  environment.systemPackages = [
    pkgs.losos-agent-machine
    (pkgs.runCommand "derisk-agent-entry" { } ''
      install -Dm644 -t $out/share/applications \
        ${pkgs.derisk.agent}/share/applications/org.derisk.agent.desktop
      substituteInPlace $out/share/applications/org.derisk.agent.desktop \
        --replace-fail "Exec=${lib.getExe pkgs.derisk.agent}" "Exec=${channels} open"
    '')
  ];

  # Where a person's session asks for their machine. Anyone may connect;
  # the machine started is the one of whoever the kernel says connected.
  systemd.sockets.losos-agent-machine-open = {
    description = "Open the Agent in its machine";
    wantedBy = [ "sockets.target" ];
    socketConfig = {
      ListenStream = "/run/losos-agent-machine/open.sock";
      SocketMode = "0666";
      Accept = true;
    };
  };
  systemd.services."losos-agent-machine-open@" = {
    description = "Open the Agent in its machine";
    path = [ config.systemd.package ];
    serviceConfig = {
      ExecStart = "${channels} serve-open";
      StandardInput = "socket";
      StandardError = "journal";
    };
  };
}
