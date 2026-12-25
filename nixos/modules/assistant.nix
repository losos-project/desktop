# Ask derisk's language model (docs/assistant.md): Ollama on this computer,
# which the palette hands the requests its own rules don't follow, and
# which downloads the model the first time one does. No model is in the
# image: the default is 2.5 GB and the /usr slot has 8 GB for everything.
#
# derisk talks to it on 127.0.0.1:11434, the default in Settings ›
# Assistant, where a person can point it at another Ollama-compatible
# server instead.
#
# Everyone with an account here shares this one server, which sees what is
# on their screens. So Ollama, which asks nobody who they are, runs in a
# network of its own, and ollama-front passes on the three requests derisk
# makes and nothing else.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  ollama = "http://127.0.0.1:${toString config.services.ollama.port}";

  # The model's name in a download, from Ollama's library or Hugging Face:
  # both check what they hand out, and a registry anyone can run doesn't.
  part = ''[\w.-]+'';
  model = "(?:(?:(?:registry\\.ollama\\.ai|hf\\.co|huggingface\\.co)/)?${part}/)?${part}(?::${part})?";

  front = pkgs.writeText "ollama-front.conf" ''
    daemon off;
    pid /tmp/nginx.pid;
    events {}
    http {
      access_log off;
      map $request_body $model {
        '~"model"\s*:\s*"(?<name>${model})"' $name;
      }
      server {
        listen 127.0.0.1:11434;
        listen [::1]:11434;

        # Ollama turns away a web page by its Host and Origin.
        proxy_set_header Host $http_host;
        # Pictures of the screen go through unwritten, and answers as they
        # are thought of, however long that takes.
        client_max_body_size 0;
        proxy_request_buffering off;
        proxy_buffering off;
        proxy_read_timeout 1d;

        default_type application/json;
        error_page 502 504 =503 @stopped;
        location @stopped {
          return 503 '{"error":"The model server is stopped, as it is in focus mode."}\n';
        }
        location / {
          return 403 '{"error":"Only /v1/models, /v1/chat/completions and /api/pull are open to accounts."}\n';
        }

        location = /v1/models {
          proxy_pass ${ollama}/v1/models;
        }
        location = /v1/chat/completions {
          proxy_pass ${ollama}/v1/chat/completions;
        }
        # A download is asked for anew with nothing but the model's name,
        # so none can ask for it unchecked ("insecure").
        location = /api/pull {
          client_max_body_size 16k;
          client_body_buffer_size 16k;
          proxy_request_buffering on;
          proxy_set_body '{"model":"$model"}';
          proxy_pass ${ollama}/api/pull;
        }
      }
    }
  '';

  # Ollama's network, for a unit that talks to it.
  besideOllama = {
    unitConfig.JoinsNamespaceOf = "ollama.service";
    serviceConfig = {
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
  };
in
{
  services.ollama = {
    enable = true;
    # The Vulkan build runs the model on a PC's GPU when it has one (Intel,
    # AMD, NVIDIA's open module), several times as fast as its CPU, and on
    # the CPU otherwise, for 45 MiB more.
    package = pkgs.ollama-vulkan;
    environmentVariables = {
      # The OpenAI wire has no num_ctx; the old backend passed 8192 because
      # the tools and a busy desktop's description take ~3000 tokens and
      # Ollama's default (4096) would cut a long request short.
      OLLAMA_CONTEXT_LENGTH = "8192";
    };
    # NixOS's defaults otherwise: loopback only, a dynamic user, the models
    # in /var/lib/ollama on the root partition, where state lives.
  };

  # The loopback it listens on is its own, and so is the one the program it
  # runs a model in listens on.
  systemd.services.ollama.serviceConfig.PrivateNetwork = true;

  # Carries its downloads out through the host, and nothing in, nor to the
  # host's own loopback. pasta enters a network by a file it may open, which
  # the one in /proc is not to it.
  systemd.services.ollama-way-out = {
    description = "Carry Ollama's downloads out through the host";
    wantedBy = [ "ollama.service" ];
    bindsTo = [ "ollama.service" ];
    after = [ "ollama.service" ];
    path = [
      pkgs.passt
      pkgs.util-linux
    ];
    script = ''
      network=$RUNTIME_DIRECTORY/network
      touch "$network"
      mount --bind "/proc/$(systemctl show --property MainPID --value ollama)/ns/net" "$network"
      exec pasta --foreground --quiet --runas 0 --netns "$network" --config-net \
        --no-map-gw -t none -u none -T none -U none
    '';
    serviceConfig = {
      RuntimeDirectory = "ollama-way-out";
      PrivateMounts = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      Restart = "on-failure";
      RestartSec = 1;
    };
  };

  # systemd holds the addresses from boot, before anyone can sign in, and
  # keeps them while Ollama is stopped (focus.nix), so no program can stand
  # in for the model. `localhost` can mean either of them. Its limits on
  # failed starts are off, because it lets go of a socket that meets them.
  systemd.sockets.ollama-front = {
    description = "Where the desktop reaches its language model";
    wantedBy = [ "sockets.target" ];
    listenStreams = [
      "127.0.0.1:11434"
      "[::1]:11434"
    ];
    socketConfig.TriggerLimitIntervalSec = 0;
  };
  systemd.services.ollama-front = lib.mkMerge [
    besideOllama
    {
      description = "Pass the desktop's requests on to Ollama";
      startLimitIntervalSec = 0;
      # nginx takes over open sockets by their numbers, 3 and 4 here.
      environment.NGINX = "3:4;";
      serviceConfig = {
        NonBlocking = true;
        ExecStart = "${lib.getExe pkgs.nginx} -e stderr -c ${front}";
      };
    }
  ];

  # Models are everybody's, so an administrator deletes one
  # (docs/assistant.md).
  systemd.services."ollama-remove@" = lib.mkMerge [
    besideOllama
    {
      description = "Delete the model %I";
      requires = [ "ollama.service" ];
      after = [ "ollama.service" ];
      environment.HOME = "/tmp";
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${lib.getExe config.services.ollama.package} rm %I";
      };
    }
  ];
}
