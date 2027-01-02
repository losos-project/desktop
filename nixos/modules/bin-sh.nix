# /bin/sh on a disk that an older version installed.
#
# /usr/bin/sh is in the image, and systemd makes /bin a link to usr/bin where
# there is no /bin yet. Versions before 1 January 2027 made it a folder on the
# root partition instead, with a link to that version's own shell. After an
# update the link led nowhere, and without /bin/sh there is no login screen.
#
# The folder stays. An older version writes its link there at every start, and
# could not where /bin leads to the image, which is read-only. So somebody
# whose update fails still gets the version before it back.
{ lib, ... }:

{
  system.activationScripts.old-bin-sh = lib.stringAfter [ "stdio" ] ''
    if [ -d /bin ] && [ ! -L /bin ]; then
      ln -sfn /usr/bin/sh /bin/.sh.tmp
      mv -f /bin/.sh.tmp /bin/sh # atomically replace /bin/sh
    fi
  '';
}
