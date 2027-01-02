# The script update-source.nix runs for each request. `current` sets
# `channel` to the one the machine follows; `cfg` is
# services.losos-update-source.
{
  lib,
  pkgs,
  current,
}:
cfg:

let
  # Sets `index` to the newest signed release's.
  newest = import ./update-newest.nix { inherit lib; } cfg;

  # GitHub's word that the release is this repository's, asked for last: the
  # signatures need no further connection.
  attested = lib.optionalString (
    cfg.releaseAttested != null
  ) ''${lib.getExe cfg.releaseAttested} /tmp/manifest || answer "502 Bad Gateway"'';

  # The manifest is what every other file is checked against, so it is handed
  # on only when the release key signed it and GitHub attested it, and as the
  # bytes that were checked. A release that fails either is refused like one
  # that is not there; the reason goes to the journal.
  manifest = ''
    if [ "$name" = SHA256SUMS ]; then
      # One URL, whatever the index says: curl gives --output to the first
      # alone, and the body of a second would go to sysupdate unchecked.
      fetch() {
        curl --silent --show-error --fail --location --proto '=https' --globoff \
          --retry 3 --max-time 60 --max-filesize 1048576 \
          --output "$1" --url "$urls" >/dev/null || answer "502 Bad Gateway"
      }
      fetch /tmp/manifest
      look_up SHA256SUMS.sig
      if [ -z "$urls" ]; then
        echo "The release carries no signature by the LosOS Desktop release key." >&2
        answer "502 Bad Gateway"
      fi
      fetch /tmp/signature
      ${lib.getExe cfg.releaseSigned} /tmp/manifest /tmp/signature || answer "502 Bad Gateway"
      ${attested}
      printf 'HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: %s\r\nConnection: close\r\n\r\n' \
        "$(stat --format=%s /tmp/manifest)"
      cat /tmp/manifest
      exit 0
    fi
  '';
in
pkgs.writeShellApplication {
  name = "losos-update-source";
  runtimeInputs = [ pkgs.curl ];
  text = ''
    answer() {
      printf 'HTTP/1.1 %s\r\nContent-Length: 0\r\nConnection: close\r\n\r\n' "$1"
      exit 0
    }

    IFS=' ' read -r method target _ || exit 0
    # The rest of the header says nothing this needs; it is read so the
    # client is not cut off while still sending it.
    while IFS= read -r line; do
      [ -z "''${line%$'\r'}" ] && break
    done
    case $method in
      GET | HEAD) ;;
      *) answer "405 Method Not Allowed" ;;
    esac
    # A file name as a release asset can have one, and nothing else: no
    # slash, no leading dot, no query.
    name=''${target#/}
    case $name in
      "" | .* | */* | *[!A-Za-z0-9._+-]*) answer "404 Not Found" ;;
    esac

    ${current}
    ${newest}
    # Sets `size` and `urls` to those of the index's line for $1.
    look_up() {
      size="" urls=""
      while read -r file length rest; do
        if [ "$file" = "$1" ]; then
          size=$length urls=$rest
          break
        fi
      done <<<"$index"
    }
    look_up "$name"
    [ -n "$urls" ] || answer "404 Not Found"
    case $size in
      "" | *[!0-9]*) answer "502 Bad Gateway" ;;
    esac

    if [ "$method" = HEAD ]; then
      printf 'HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: %s\r\nConnection: close\r\n\r\n' "$size"
      exit 0
    fi

    ${lib.optionalString (cfg.releaseSigned != null) manifest}
    # Do not promise a complete response until every asset is reachable.
    # Otherwise an unavailable release asset makes curl exit after we've
    # sent 200, leaving sysupdate with a truncated body (reported as a
    # connection reset instead of a useful HTTP error).
    # HEAD follows GitHub's redirect without downloading the potentially
    # multi-GiB asset. If any part is unavailable, answer before streaming.
    for url in $urls; do
      curl --silent --show-error --fail --head --location --proto '=https' \
        --retry 3 --max-time 60 --url "$url" >/dev/null || answer "502 Bad Gateway"
    done

    printf 'HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: %s\r\nConnection: close\r\n\r\n' "$size"

    # A connection that breaks off is picked up where it stopped, from the
    # github.com URL again, which redirects to a fresh signed address. A
    # /usr of 2 GiB is a long download, and one dropped connection made
    # sysupdate throw it all away and the timer start over hours later.
    # --continue-at fails, rather than send the file again from its start,
    # when the server ignores the range. A part that still cannot be had
    # ends the file there, so it comes up short and sysupdate refuses it.
    # shellcheck disable=SC2086 # the URLs are words of the index line
    for url in $urls; do
      sent=0 tries=0
      until
        rc=0
        curl --silent --show-error --fail --location --proto '=https' \
          --retry 3 --continue-at "$sent" \
          --write-out '%output{/tmp/received}%{size_download}' --url "$url" || rc=$?
        [ "$rc" = 0 ]
      do
        tries=$((tries + 1))
        # 23: sysupdate hung up, and nothing is reading any more.
        [ "$rc" != 23 ] && [ "$tries" -lt 10 ] || exit 1
        sent=$((sent + $(cat /tmp/received)))
      done
    done
  '';
}
