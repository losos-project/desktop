# The terminal's container (modules/terminal-container.nix,
# docs/terminal-container.md): what is in it and what is not, which of the
# computer's commands come out of it, and that derisk's terminal opens in it.
#
# `teller` stands in for a command of the computer's and says where it runs. A
# stand-in for the portal backend answers (folder-answers.py), because the
# portal machine needs KVM. sway, in cage, stands in for derisk's compositor:
# cage itself has no wp_security_context_v1, which windows from inside need.
{
  name = "losos-desktop-terminal-container";

  node.pkgsReadOnly = false;

  # A server on the network.
  nodes.web = {
    services.nginx = {
      enable = true;
      virtualHosts.web = { };
    };
    networking.firewall.allowedTCPPorts = [ 80 ];
  };

  nodes.machine =
    {
      config,
      lib,
      pkgs,
      ...
    }:
    let
      python = pkgs.python3.withPackages (p: [ p.pygobject3 ]);
      teller = pkgs.writeShellScriptBin "teller" ''
        echo "$1 in $PWD, network $(readlink /proc/self/ns/net), ''${SECRET-no secret}"
        [ "$1" != wait ] || { touch ~/desk/waits; exec sleep 1000; }
        [ "$1" != fail ] || exit 7
      '';
      start = pkgs.writeShellScript "terminal-start" ''
        systemctl --user import-environment WAYLAND_DISPLAY
        systemctl --user stop losos-terminal.service
        exec derisk-terminal --renderer software
      '';
      desktop = pkgs.writeText "sway.conf" "exec ${start}";
    in
    {
      imports = [ ../modules/terminal-container.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      losos.terminal.programs.teller = {
        options = [ "--loud" ];
        free = [
          "tell"
          "fail"
          "wait"
        ];
        asks = [ "change *" ];
      };
      environment.etc.python.source = lib.getExe python;
      environment.systemPackages = [
        config.losos.terminal.package
        teller
        pkgs.wayland-utils
      ];
      systemd.user.services.folder-answers = {
        wantedBy = [ "default.target" ];
        environment.GI_TYPELIB_PATH = lib.makeSearchPathOutput "out" "lib/girepository-1.0" [
          pkgs.glib
          pkgs.gobject-introspection
        ];
        serviceConfig.ExecStart = "${python}/bin/python3 ${./folder-answers.py} /home/alice/desk";
      };
      systemd.tmpfiles.rules = [ "d /home/alice/desk 0700 alice users" ];
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
      services.cage = {
        enable = true;
        user = "alice";
        program = "${pkgs.sway-unwrapped}/bin/sway --config ${desktop}";
        environment.WLR_RENDERER = "pixman";
      };
      # The test starts it, once the container was tried without a display.
      systemd.targets.graphical.wants = lib.mkForce [ ];
      systemd.services.cage-tty1.wantedBy = lib.mkForce [ ];
      # A server on the computer, which the container has no way to.
      services.nginx = {
        enable = true;
        virtualHosts.localhost = { };
      };
      hardware.graphics.enable = true;
      fonts.packages = [ pkgs.nerd-fonts.hack ];
      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      virtualisation.memorySize = 2048;
    };

  testScript = builtins.readFile ./terminal-container/steps.py;
}
