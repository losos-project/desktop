# Saves power on battery (docs/battery.md): while no mains supply is online
# the machine runs `powertop --auto-tune`, sets PCIe ASPM to its deepest
# policy, and undervolts what a machine allows; on AC all of it is put back.
#
# One unit does both. Its start is the battery's half and its stop is AC's,
# so systemd's own bookkeeping says which side the machine is on. It starts
# at boot where the machine is on battery (ConditionACPower is true for a
# machine with no supply to ask, a desktop or a VM among them, so those
# never run it), and a udev rule starts it when the charger is unplugged
# and stops it when one is plugged in.
#
# powertop's --auto-tune has no undo, so losos-power (src/losos-power)
# records what it is about to change first, and `ac` writes that back. It
# keeps USB keyboards, mice and touchpads out of autosuspend, which
# --auto-tune would otherwise put to sleep.
#
# CPU undervolting is what kernel lockdown refuses (a raw MSR write), so
# the PC image no longer boots locked down by default (kernel-hardening.nix).
# It is applied only on bare metal: Intel through the voltage MSR, AMD
# Ryzen's Curve Optimizer through ryzenadj and the ryzen_smu module, AMD
# graphics through amdgpu's overdrive file. A CPU that ignores or refuses the
# offset is logged and left alone.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.losos.power;
  inherit (pkgs.stdenv.hostPlatform) isx86;
  pc = config.boot.kernel.enable;

  millivolts =
    default: what:
    mkOption {
      type = types.nullOr types.int;
      inherit default;
      example = -30;
      description = ''
        The offset in millivolts for ${what} on battery, or null to leave it
        alone. Offsets stay small: a machine that is undervolted too far
        crashes, and each chip tolerates a different amount.
      '';
    };

  intel = lib.filterAttrs (_: mv: mv != null) cfg.undervolt.intel;

  args = lib.escapeShellArgs (
    lib.optional cfg.aspm "--aspm"
    ++ lib.optionals cfg.powertop [
      "--powertop"
      (lib.getExe pkgs.powertop)
    ]
    ++ lib.optionals isx86 (
      lib.concatLists (
        lib.mapAttrsToList (plane: mv: [
          "--intel"
          "${plane}=${toString mv}"
        ]) intel
      )
      ++ lib.optionals (cfg.undervolt.amd.curveOffset != null) [
        "--ryzenadj"
        (lib.getExe pkgs.ryzenadj)
        (toString cfg.undervolt.amd.curveOffset)
      ]
    )
    ++ lib.optionals (cfg.undervolt.amdgpu.offsetMv != null) [
      "--amdgpu"
      (toString cfg.undervolt.amdgpu.offsetMv)
    ]
  );

  losos-power = lib.getExe pkgs.losos-power;
  systemctl = "${config.systemd.package}/bin/systemctl";
in
{
  options.losos.power = {
    enable = mkOption {
      type = types.bool;
      default = true;
      description = ''
        Save power while the machine is on battery. Nothing happens on a
        machine that has no battery, and nothing on one that is plugged in.
      '';
    };
    powertop = mkOption {
      type = types.bool;
      default = true;
      description = "Run `powertop --auto-tune` on battery.";
    };
    aspm = mkOption {
      type = types.bool;
      default = true;
      description = ''
        Set PCIe ASPM's policy to `powersupersave` on battery. A machine
        whose firmware keeps ASPM for itself refuses it, which is logged.
      '';
    };
    undervolt = {
      intel = {
        core = millivolts (-30) "an Intel CPU's cores";
        cache = millivolts (-30) "an Intel CPU's cache, which shares a rail with the cores";
        gpu = millivolts (-30) "an Intel CPU's integrated graphics";
        uncore = millivolts (-30) "an Intel CPU's system agent";
        analogio = millivolts (-30) "an Intel CPU's analog I/O";
      };
      amd.curveOffset = mkOption {
        type = types.nullOr types.int;
        default = -10;
        example = -10;
        description = ''
          Curve Optimizer's offset for every core of a Ryzen CPU on battery,
          in its own counts (about 3 to 5 mV each), or null to leave it
          alone. Mobile Zen 3 and newer take it; older ones refuse it.
        '';
      };
      amdgpu.offsetMv = millivolts (-30) "an AMD GPU that takes a voltage offset (RDNA 3 and newer)";
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.services.losos-power = {
      description = "Save power while on battery";
      wantedBy = [ "multi-user.target" ];
      # modprobe, for the msr and ryzen_smu modules.
      path = [ pkgs.kmod ];
      unitConfig.ConditionACPower = false;
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${losos-power} battery ${args}";
        ExecStop = "${losos-power} ac";
      };
    };

    # The charger. Every supply that can be the mains (a USB-C charger
    # reports itself as USB), so one that is online ends battery and the last
    # one going offline starts it: ConditionACPower looks at all of them.
    services.udev.extraRules = ''
      SUBSYSTEM=="power_supply", ATTR{type}=="Mains|USB*", ATTR{online}=="0", TAG+="systemd", ENV{SYSTEMD_WANTS}+="losos-power.service"
      SUBSYSTEM=="power_supply", ATTR{type}=="Mains|USB*", ATTR{online}=="1", RUN+="${systemctl} --no-block stop losos-power.service"
    '';

    environment.systemPackages = [ pkgs.losos-power ];

    # The module ryzenadj reaches a Ryzen's power management through. Loaded
    # by losos-power on AMD CPUs only; every other machine never loads it.
    boot.extraModulePackages = lib.mkIf (pc && isx86 && cfg.undervolt.amd.curveOffset != null) [
      config.boot.kernelPackages.ryzen-smu
    ];

    # amdgpu keeps overdrive, the interface a voltage offset goes through,
    # off unless bit 14 of its feature mask is set. 0xfff7bfff is the mask
    # it defaults to.
    boot.kernelParams = lib.mkIf (pc && cfg.undervolt.amdgpu.offsetMv != null) [
      "amdgpu.ppfeaturemask=0xfff7ffff"
    ];
  };
}
