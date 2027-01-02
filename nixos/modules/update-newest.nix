# The shell code with which update-serve.nix finds the release to serve. It
# sets `index` to the lines of the newer of two releases: the one on the
# documentation site, and the one on the list of signed releases
# (docs/releases.md). Either may be down or behind, and then the other will do.
#
# Neither is trusted. Which one is newer is read from the manifests, once the
# release key has signed them. The list may name only the channel's own
# releases on GitHub, so it cannot give a nightly to a machine that follows
# another channel.
{ lib }:
cfg:

let
  # sysupdate gives up on a server that sends nothing for a minute, so a site
  # that does not answer has to be given up before that.
  site = ''
    url=${lib.escapeShellArg cfg.index}
    index=$(curl --silent --show-error --fail --location --proto '=https' \
      --connect-timeout 10 --max-time 20 --retry 3 --retry-max-time 20 \
      "''${url//\{channel\}/$channel}") || index=""
  '';

  # Asked while the site is, so that the two waits do not add up.
  ask = ''
    url=${lib.escapeShellArg cfg.list}
    curl --silent --show-error --fail --proto '=https' \
      --max-time 20 --max-filesize 1048576 --output /tmp/listed \
      "''${url%/}/$channel/index" >/dev/null &
    asked=$!
  '';

  compare = ''
    listed=""
    if wait "$asked"; then listed=$(</tmp/listed); fi
    downloads=${lib.escapeShellArg cfg.downloads}
    downloads=''${downloads//\{channel\}/$channel}
    while read -r file length rest; do
      for url in $rest; do
        case $url in
          "$downloads"*) ;;
          *)
            echo "The list of releases names $url, which is none of $channel's." >&2
            listed=""
            ;;
        esac
      done
    done <<<"$listed"

    # Prints the version of the release whose lines are $1, if the release key
    # signed its manifest. Every file name in there has the version.
    version() {
      while read -r file length url; do
        case $file in
          SHA256SUMS | SHA256SUMS.sig)
            curl --silent --show-error --fail --location --proto '=https' --globoff \
              --retry 1 --max-time 20 --max-filesize 1048576 \
              --output "/tmp/$file" --url "$url" >/dev/null || return 0
            ;;
        esac
      done <<<"$1"
      if ${lib.getExe cfg.releaseSigned} /tmp/SHA256SUMS /tmp/SHA256SUMS.sig; then
        sed -En 's/^[0-9a-f]+ .*_([0-9.]+)_[^ ]*\.efi$/\1/p' /tmp/SHA256SUMS | head -n 1
      fi
      rm -f /tmp/SHA256SUMS /tmp/SHA256SUMS.sig
    }
    # The same release on both is the usual case, and needs no comparing.
    if [ -z "$index" ]; then
      index=$listed
    elif [ -n "$listed" ] && [ "''${listed%%$'\n'*}" != "''${index%%$'\n'*}" ]; then
      ours=$(version "$index") theirs=$(version "$listed")
      if [ -n "$theirs" ] && [ "$(printf '%s\n' "$ours" "$theirs" | sort -V | tail -n 1)" != "$ours" ]; then
        index=$listed
      fi
    fi
  '';
  both = lib.optionalString (cfg.list != null && cfg.releaseSigned != null);
in
both ask
+ site
+ both compare
+ ''
  [ -n "$index" ] || answer "502 Bad Gateway"
''
