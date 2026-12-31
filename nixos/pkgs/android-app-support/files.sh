# The phone's own files, its photos and downloads, for Router
# (docs/router.md#files): a program that speaks SFTP on its standard input and
# output is put on the Pixel, and adb passes both on.

cmd_files() {
  # Nothing but SFTP may be said on standard output.
  cmd_start >&2
  local there
  there=/data/local/tmp/serve-files-$(sha256sum < @serveFiles@ | cut -c 1-16)
  if ! adb -s "$serial" shell -n test -x "$there"; then
    adb -s "$serial" shell -n 'rm -f /data/local/tmp/serve-files-*' >&2
    # Under another name until it is whole.
    adb -s "$serial" push @serveFiles@ "$there.new" >&2
    adb -s "$serial" shell -n "chmod 755 $there.new && mv $there.new $there" >&2
  fi
  # -T: a terminal would change some bytes.
  exec adb -s "$serial" shell -T "HOME=/sdcard exec $there"
}
