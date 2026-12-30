# The part of windows-app-support-setup (windows-app-support-setup.nix) that
# makes Windows' container the first time: its account, its share of the PC,
# its language, and the Compose file that says so. It uses the setup's
# variables, notify and exists.
{
  image,
  compose,
  losos-container-download,
}:

''
  if ! exists; then
    if ! [ -r /dev/kvm ] || ! [ -w /dev/kvm ]; then
      notify "Windows could not be set up" "This PC has no hardware virtualisation (KVM) for Windows to run on."
      exit 1
    fi
    mkdir -p "$storage"
    losos-app-support windows room # Or nothing is downloaded.

    # The Windows account. Its name is the person's, as far as Windows
    # takes one (letters and digits, at most 20); its password is random
    # and nobody types it: Windows signs in by itself, and the server
    # asks for the token instead.
    user=$(printf %s "$USER" | tr -dc 'A-Za-z0-9' | cut -c1-20)
    [ "''${#user}" -ge 2 ] || user=losos
    password=$(head -c 32 /dev/urandom | base64 | tr -d '+/=\n' | cut -c1-24)

    # Half the PC's memory and processors, within what Windows 11
    # needs and what it makes use of.
    memory=$(awk '/^MemTotal:/ { print int($2 / 1048576 / 2) }' /proc/meminfo)
    memory=$(( memory < 4 ? 4 : memory > 16 ? 16 : memory ))
    cores=$(( $(nproc) / 2 ))
    cores=$(( cores < 2 ? 2 : cores > 8 ? 8 : cores ))

    # Windows in the person's own language where dockur has it.
    case "''${LANG%%[_.@]*}" in
      ar) language=Arabic ;; bg) language=Bulgarian ;; zh) language=Chinese ;;
      hr) language=Croatian ;; cs) language=Czech ;; da) language=Danish ;;
      nl) language=Dutch ;; et) language=Estonian ;; fi) language=Finnish ;;
      fr) language=French ;; de) language=German ;; el) language=Greek ;;
      he) language=Hebrew ;; hu) language=Hungarian ;; it) language=Italian ;;
      ja) language=Japanese ;; ko) language=Korean ;; lv) language=Latvian ;;
      lt) language=Lithuanian ;; nb | nn | no) language=Norwegian ;;
      pl) language=Polish ;; pt) language=Portuguese ;; ro) language=Romanian ;;
      ru) language=Russian ;; sr) language=Serbian ;; sk) language=Slovak ;;
      sl) language=Slovenian ;; es) language=Spanish ;; sv) language=Swedish ;;
      th) language=Thai ;; tr) language=Turkish ;; uk) language=Ukrainian ;;
      *) language=English ;;
    esac

    # JSON is YAML, which is what compose reads the file as. The
    # person's home is shared with Windows as a network drive.
    jq \
      --arg user "$user" --arg password "$password" \
      --arg memory "''${memory}G" --arg cores "$cores" --arg language "$language" \
      --arg storage "$storage:/storage" --arg oem "$oem:/oem" --arg home "$HOME:/shared" \
      --arg download "$state/download:/usr/local/bin/" \
      '.services.windows.environment += {
         USERNAME: $user, PASSWORD: $password,
         RAM_SIZE: $memory, CPU_CORES: $cores, LANGUAGE: $language
       }
       | .services.windows.volumes = [
         $storage, $oem, $home,
         ($download + ("aria2c", "wget") + ":ro")
       ]' \
      ${compose} > "$compose.new"
    # Installed, it keeps its answers: for another language, dockur
    # would put it aside and install a new one.
    if [ -e "$storage/windows.boot" ] && [ -s "$compose" ]; then
      jq '.services.windows.image = "${image}"' "$compose" > "$compose.new"
    fi
    chmod 600 "$compose.new"
    mv "$compose.new" "$compose"
    windows-app-support-card # Its part of the same file.

    notify "Setting up Windows" "Windows is downloading and installing itself. This takes a while; you will be told when it is ready."
    losos-container-pull ${image} "$state"
    # A copy, as the container outlives this image's store.
    install -m 0755 ${losos-container-download} "$state/download"
    # In a scope of its own, as Podman leaves what watches a container and
    # forwards its ports with the unit that started it, to end with it. No
    # pod, as one takes no new container after a restart of the PC.
    systemd-run --user --scope --collect --quiet \
      podman-compose --in-pod=false --file "$compose" up --detach || {
      echo "The virtual machine could not be started." > "$state/problem"
      false
    }
  fi
''
