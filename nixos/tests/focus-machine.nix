# The machine of the test of focus mode (focus.nix), with work of each kind
# that waits.
{ lib, pkgs, ... }:
let
  # Writes the time five times a second, so a frozen one is plain.
  ticker = file: {
    script = "while true; do date +%s%N > ${file}; sleep 0.2; done";
  };
in
{
  imports = [
    ../modules/assistant.nix
    ../modules/focus.nix
    ../modules/fullscreen.nix
  ];
  nixpkgs.overlays = [ (import ../pkgs) ];

  users.users.alice = {
    isNormalUser = true;
    uid = 1000;
  };
  users.users.bob = {
    isNormalUser = true;
    uid = 1001;
  };
  # An active session on the seat, as signing in at the desktop gives.
  services.getty.autologinUser = "alice";

  systemd.services.ticker = ticker "/run/ticker" // {
    wantedBy = [ "multi-user.target" ];
    serviceConfig.Slice = "losos-background.slice";
  };
  # The timer of some background work, as the updates' is.
  systemd.timers.late = {
    wantedBy = [ "timers.target" ];
    timerConfig.OnUnitActiveSec = "1d";
  };
  systemd.services.late = {
    serviceConfig = {
      Type = "oneshot";
      Slice = "losos-background.slice";
      ExecStart = "${pkgs.coreutils}/bin/true";
    };
  };
  services.ollama.package = lib.mkForce (
    pkgs.writers.writePython3Bin "ollama" { } (builtins.readFile ./stand-in-model.py)
  );
  environment.systemPackages = [ pkgs.netcat ];
  systemd.services."losos-focus@".serviceConfig.ExecStartPre =
    lib.mkForce "${lib.getExe pkgs.losos-focus} system pause ollama.service late.timer";
  systemd.services."losos-fullscreen@".serviceConfig.ExecStartPre =
    lib.mkForce "${lib.getExe pkgs.losos-focus} system pause late.timer";
  # derisk's, which starts it as the test does below.
  systemd.user.targets.derisk-fullscreen = { };
  systemd.user.services.ticker = ticker "$XDG_RUNTIME_DIR/ticker" // {
    wantedBy = [ "default.target" ];
    serviceConfig.Slice = "background.slice";
  };
}
