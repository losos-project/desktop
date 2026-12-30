# The terminal opens in a container of its own (docs/terminal-container.md):
# the kernel and the programs are the computer's, and the person's folders are
# there, but not their hidden files, the desktop, other programs or devices.
# terminal-commands.nix says which commands reach the computer from inside.
#
# A shell outside of it is on the text console, Ctrl+Alt+F3.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.terminal;
  inherit (lib) mkOption types;

  settings = (pkgs.formats.json { }).generate "losos-terminal.json" {
    inherit (cfg) shared settings programs;
    tools = "${pkgs.losos-terminal.tools}/bin";
    # The portal machine's dialog, which asks for Flatpak apps too.
    backend = "org.freedesktop.impl.portal.desktop.losos";
  };

  command = pkgs.runCommand "losos-terminal" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
    makeWrapper ${lib.getExe pkgs.losos-terminal} $out/bin/losos-terminal \
      --set LOSOS_TERMINAL_CONFIG ${settings}
  '';

  # derisk's terminal opens $SHELL when it is not given a command. One it is
  # given is the desktop's own, such as a LosOS box's, and runs as before.
  terminal =
    pkgs.runCommand "derisk-terminal-contained" { nativeBuildInputs = [ pkgs.makeWrapper ]; }
      ''
        mkdir -p $out/share/applications
        makeWrapper ${lib.getExe pkgs.derisk.terminal} $out/bin/derisk-terminal \
          --set SHELL ${command}/bin/losos-terminal
        substitute ${pkgs.derisk.terminal}/share/applications/org.derisk.terminal.desktop \
          $out/share/applications/org.derisk.terminal.desktop \
          --replace-fail ${pkgs.derisk.terminal} $out
      '';
in
{
  imports = [ ./terminal-commands.nix ];

  options.losos.terminal = {
    contained = mkOption {
      type = types.bool;
      default = true;
      description = "Whether the terminal's shells are in a container.";
    };

    shared = mkOption {
      type = types.enum [
        "folders"
        "none"
        "all"
      ];
      default = "folders";
      description = ''
        What of the person's home folder the terminal has: the `folders` in
        it that are not hidden, `none` of it, or `all`. With `all`, a program
        in the terminal reads the keys and passwords in hidden files, and can
        change what starts with the desktop.
      '';
    };

    settings = mkOption {
      type = types.listOf types.str;
      default = [
        ".bash_profile"
        ".bashrc"
        ".config/fish"
        ".config/git"
        ".config/helix"
        ".config/nvim"
        ".config/starship.toml"
        ".config/tmux"
        ".config/zellij"
        ".gitconfig"
        ".inputrc"
        ".profile"
        ".ssh/config"
        ".ssh/known_hosts"
        ".tmux.conf"
        ".vimrc"
        ".zprofile"
        ".zshenv"
        ".zshrc"
      ];
      description = ''
        The hidden files and folders that the terminal gets a copy of when it
        opens for the first time. SSH keys are not among them: every program
        in the terminal could read them.
      '';
    };

    package = mkOption {
      type = types.package;
      readOnly = true;
      default = if cfg.contained then terminal else pkgs.derisk.terminal;
      defaultText = lib.literalMD "derisk's terminal, with its shells in the container";
      description = "The desktop's terminal.";
    };
  };

  config = lib.mkIf cfg.contained {
    # derisk's terminal from Flatpak looks for the command by its name.
    environment.systemPackages = [ command ];

    # The first shell starts it, and it ends some seconds after the last
    # program in it.
    systemd.user.services.losos-terminal = {
      description = "The terminal's container";
      # The computer's commands run from here, as the person would run them:
      # with the user manager's PATH.
      enableDefaultPath = false;
      serviceConfig = {
        Type = "notify";
        ExecStart = "${command}/bin/losos-terminal serve";
        Slice = "app.slice";
        # A program that runs out of memory in the terminal is not the
        # terminal's end.
        OOMPolicy = "continue";
        Delegate = true;
      };
    };
  };
}
