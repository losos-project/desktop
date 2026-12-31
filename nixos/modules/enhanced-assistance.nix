# Enhanced Assistance (docs/enhanced-assistance.md): the overlay on
# Super+Shift+Space whose agent looks at the screen and does or shows what it
# is asked.
#
# derisk starts the agent with Enhanced Assistance and ends it with Stop. Its
# model runs in Ollama (assistant.nix), which downloads it the first time it is
# asked something. Speech goes to whisper.cpp on this computer, started by the
# first thing said to it. A LosOS box can do the model's part instead, and
# nothing goes to a cloud API.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.losos.enhancedAssistance;

  # Only its server is used, which reads the WAV the agent sends by itself.
  # Everyone with an account here shares it, so it can't be asked to load
  # another model.
  whisper =
    (pkgs.whisper-cpp.override {
      withSDL = false;
      withFFmpegSupport = false;
    }).overrideAttrs
      (old: {
        postPatch = (old.postPatch or "") + ''
          substituteInPlace examples/server/server.cpp --replace-fail \
            'svr->Post(sparams.request_path + "/load"' \
            'if (false) svr->Post(sparams.request_path + "/load"'
        '';
      });

  # Whisper's base.en in 8 bits, pinned (docs/trust.md): it wrote down six
  # spoken requests exactly as the full one does, in 82 MB instead of 148,
  # where the 5-bit one got "good morning" wrong.
  whisperModel = pkgs.fetchurl {
    url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.en-q8_0.bin";
    hash = "sha256-pNSgdoB14Tz9fhnfOuLbxKaNN9Nqfa1F6EEMmjT4yH4=";
  };

  # The server and what passes connections on to it, which share a loopback
  # of their own and see no other network. Only the socket systemd listens
  # on leads in.
  whisperSandbox = {
    DynamicUser = true;
    PrivateNetwork = true;
    PrivateDevices = true;
    ProtectHome = true;
    ProtectKernelTunables = true;
    ProtectKernelModules = true;
    ProtectControlGroups = true;
    RestrictNamespaces = true;
    RestrictAddressFamilies = [
      "AF_UNIX"
      "AF_INET"
    ];
    LockPersonality = true;
    MemoryDenyWriteExecute = true;
    CapabilityBoundingSet = "";
    SystemCallFilter = [ "@system-service" ];
  };
in
{
  # It was called Skydive before.
  imports = [
    (lib.mkRenamedOptionModule [ "losos" "skydive" ] [ "losos" "enhancedAssistance" ])
  ];

  options.losos.enhancedAssistance = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Ship what Enhanced Assistance needs: its agent, and where its models are.";
    };

    inference = {
      boxUrl = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "https://losos-box.local/v1";
        description = ''
          Optional LosOS Box OpenAI-compatible VLM base URL. It has to be
          https, with a certificate this system trusts: add your own authority
          to security.pki.certificateFiles.
        '';
      };

      localUrl = lib.mkOption {
        type = lib.types.str;
        default = "http://127.0.0.1:11434/v1";
        description = "OpenAI-compatible VLM base URL on this computer. No other port is tried.";
      };

      model = lib.mkOption {
        type = lib.types.str;
        default = "qwen3-vl:4b-instruct";
        description = ''
          The vision-language model, by its name in Ollama. It has to take
          pictures, answer to a JSON schema, and place things on a scale of 0
          to 1000, as the Qwen3-VL models do.
        '';
      };
    };

    voice = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Run Whisper on this computer for the pill's Mic button.";
      };

      sttUrl = lib.mkOption {
        type = lib.types.str;
        default = "http://127.0.0.1:8178/inference";
        description = ''
          Where speech is sent. The default is the service set up here. On
          another computer it has to be https.
        '';
      };

      model = lib.mkOption {
        type = lib.types.str;
        default = "whisper-base.en";
        description = "The model's name, for a server at sttUrl that has several.";
      };
    };
  };

  config = lib.mkIf cfg.enable {
    environment.sessionVariables = {
      # The Agent's window is in a machine of its own (agent.nix); on the
      # host the same program is only Enhanced Assistance's agent, which
      # derisk starts.
      DERISK_ENHANCED_ASSISTANCE_AGENT = lib.getExe pkgs.derisk.agent;
      DERISK_ENHANCED_ASSISTANCE_LOCAL_URL = cfg.inference.localUrl;
      DERISK_ENHANCED_ASSISTANCE_MODEL = cfg.inference.model;
    }
    // lib.optionalAttrs (cfg.inference.boxUrl != null) {
      LOSOS_BOX_VLM_URL = cfg.inference.boxUrl;
    }
    // lib.optionalAttrs cfg.voice.enable {
      DERISK_ENHANCED_ASSISTANCE_STT_URL = cfg.voice.sttUrl;
      DERISK_ENHANCED_ASSISTANCE_STT_MODEL = cfg.voice.model;
    };

    # The agent records with pw-record.
    environment.systemPackages = lib.mkIf cfg.voice.enable [ pkgs.pipewire ];

    # systemd listens for the first thing said, then starts the server, which
    # takes 100 MB with its model, and stops it once nobody has spoken for a
    # while. As in assistant.nix it keeps the address whatever fails, so that
    # no other program hears what is said.
    systemd.sockets.enhanced-assistance-whisper = lib.mkIf cfg.voice.enable {
      description = "Speech recognition for Enhanced Assistance";
      wantedBy = [ "sockets.target" ];
      listenStreams = [ "127.0.0.1:8178" ];
      socketConfig.TriggerLimitIntervalSec = 0;
    };
    systemd.services.enhanced-assistance-whisper = lib.mkIf cfg.voice.enable {
      description = "Speech recognition for Enhanced Assistance, on demand";
      requires = [ "enhanced-assistance-whisper-server.service" ];
      after = [ "enhanced-assistance-whisper-server.service" ];
      startLimitIntervalSec = 0;
      unitConfig.JoinsNamespaceOf = "enhanced-assistance-whisper-server.service";
      serviceConfig = whisperSandbox // {
        ExecStart = "${config.systemd.package}/lib/systemd/systemd-socket-proxyd --exit-idle-time=10min 127.0.0.1:8178";
      };
    };
    systemd.services.enhanced-assistance-whisper-server = lib.mkIf cfg.voice.enable {
      description = "whisper.cpp for Enhanced Assistance";
      startLimitIntervalSec = 0;
      unitConfig.StopWhenUnneeded = true;
      serviceConfig = whisperSandbox // {
        ExecStart = "${lib.getExe' whisper "whisper-server"} --no-gpu --model ${whisperModel} --port 8178";
        # It listens once the model is loaded.
        ExecStartPost = pkgs.writeShellScript "enhanced-assistance-whisper-ready" ''
          until (: </dev/tcp/127.0.0.1/8178) 2>/dev/null; do
            ${lib.getExe' pkgs.coreutils "sleep"} 0.1
          done
        '';
        TimeoutStartSec = 300;
      };
    };
  };
}
