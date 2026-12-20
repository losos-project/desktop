# Real-time Skydive desktop overlay and local vision/voice defaults.
#
# Exposes local-only inference settings for derisk-agent (preferring a
# configured LosOS Box and falling back to on-device loopback, never a
# cloud API) plus optional PipeWire + local Whisper STT configuration.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.losos.skydive;
in
{
  options.losos.skydive = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Enable Skydive local desktop overlay and inference defaults.";
    };

    inference = {
      boxUrl = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "http://losos-box.local:11434/v1";
        description = "Optional LosOS Box OpenAI-compatible VLM base URL.";
      };

      localUrl = lib.mkOption {
        type = lib.types.str;
        default = "http://127.0.0.1:11434/v1";
        description = "On-device loopback OpenAI-compatible VLM base URL.";
      };

      model = lib.mkOption {
        type = lib.types.str;
        default = "qwen2.5vl:7b";
        description = "Local vision-language model identifier.";
      };
    };

    voice = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Enable on-demand PipeWire + local Whisper STT defaults.";
      };

      sttUrl = lib.mkOption {
        type = lib.types.str;
        default = "http://127.0.0.1:8178/inference";
        description = "Local Whisper STT HTTP endpoint URL.";
      };

      model = lib.mkOption {
        type = lib.types.str;
        default = "whisper-base.en";
        description = "Local Whisper STT model identifier.";
      };
    };
  };

  config = lib.mkIf cfg.enable {
    environment.sessionVariables = {
      DERISK_SKYDIVE_LOCAL_URL = cfg.inference.localUrl;
      DERISK_SKYDIVE_MODEL = cfg.inference.model;
    }
    // lib.optionalAttrs (cfg.inference.boxUrl != null) {
      LOSOS_BOX_VLM_URL = cfg.inference.boxUrl;
    }
    // lib.optionalAttrs cfg.voice.enable {
      DERISK_SKYDIVE_STT_URL = cfg.voice.sttUrl;
      DERISK_SKYDIVE_STT_MODEL = cfg.voice.model;
    };

    environment.systemPackages = lib.mkIf cfg.voice.enable [ pkgs.pipewire ];
  };
}
