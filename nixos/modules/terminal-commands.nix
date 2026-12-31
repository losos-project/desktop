# The commands of the computer that work in the terminal's container
# (docs/terminal-container.md), and what each may be asked.
#
# A command here runs outside of the container, as the person. What only
# tells something, or does what any app may do, is `free`. For the rest the
# person says yes to the whole command line. Nothing here may start a program
# of the caller's choice or print a password, except behind that question.
{ config, lib, ... }:

let
  cfg = config.losos.terminal;
  inherit (lib) mkOption types;

  rules =
    description:
    mkOption {
      type = types.listOf types.str;
      default = [ ];
      inherit description;
    };

  # LosOS's own: all of it can be asked, and these are the ones that only
  # tell something.
  own = free: {
    inherit free;
    asks = [ "anything" ];
  };
  system = own [ "status" ];
in
{
  options.losos.terminal.programs = mkOption {
    type = types.attrsOf (
      types.submodule (
        { name, ... }:
        {
          options = {
            path = mkOption {
              type = types.str;
              default = "/run/current-system/sw/bin/${name}";
              description = "The program. The terminal has no such command where it is missing.";
            };
            options = rules ''
              Options that change nothing about what a command may do. A rule
              refuses every other one. One that ends in `=` has a value.
            '';
            free = rules ''
              The commands that run at once. In a rule, `*` is any one word,
              `https://*` one that begins so, `...` any more words, and
              `anything` alone is every command with any option.
            '';
            asks = rules "The commands that run once the person says yes.";
          };
        }
      )
    );
    default = { };
    description = "The computer's commands that work in the terminal's container.";
  };

  config = lib.mkIf cfg.contained {
    losos.terminal.programs = {
      losos-adblock = own [
        "check ..."
        "list"
        "status"
      ];
      losos-backup = system;
      losos-focus = system;
      losos-gaming = own [
        "gpus"
        "show"
        "status"
      ];
      losos-machine = own [ "list" ];
      losos-power = system;
      losos-schizo = own [
        ""
        "status"
      ];
      losos-secure-boot = own [ ];
      losos-shares = own [ "list" ];
      losos-system = system;
      losos-update-channel = own [ "" ];
      losos-vpn = own [
        ""
        "providers"
        "status"
      ];
      # Not `keyring-password`, which prints one.
      losos-boxes = {
        free = [
          "list"
          "search ..."
        ];
        asks = [
          "terminal *"
          "wake *"
        ];
      };
      losos-files = own [
        "drives"
        "list"
      ];
      losos-packages.asks = [ "open ..." ];
      derisk.asks = [ "launch * ..." ];

      android-app-support = system;
      fedora-app-support = system;
      homeview-app-support = system;
      ios-app-support = system;
      ipados-app-support = system;
      macos-app-support = system;
      macos-arm64-app-support = system;
      tvos-app-support = system;
      ubuntu-app-support = system;
      watchos-app-support = system;
      windows-app-support = system;

      flatpak = {
        options = [
          "--all"
          "--app"
          "--assumeyes"
          "--bundle"
          "--columns="
          "--delete-data"
          "--from"
          "--if-not-exists"
          "--noninteractive"
          "--or-update"
          "--reinstall"
          "--runtime"
          "--show-permissions"
          "--system"
          "--unused"
          "--user"
          "-y"
        ];
        free = [
          "--version"
          "history"
          "info *"
          "list"
          "ps"
          "remote-info * *"
          "remote-ls ..."
          "remotes"
          # An app without a file or a page, as a click on its icon.
          "run *"
          "search ..."
        ];
        # Not `override`, which would take the sandbox from an app.
        asks = [
          "install ..."
          "kill *"
          "remote-add * *"
          "remote-delete *"
          "run * ..."
          "uninstall ..."
          "update ..."
        ];
      };
      xdg-open = {
        # As any Flatpak app may.
        free = [
          "http://*"
          "https://*"
        ];
        asks = [ "*" ];
      };
    }
    // import ./terminal-commands-system.nix;
  };
}
