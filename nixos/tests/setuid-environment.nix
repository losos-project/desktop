# No program with more rights than the person starting it gets the variables
# glibc misreads (docs/privileges.md). Such a program only ever starts through
# NixOS's wrapper, which removes them first and, asked to, says which.
{ pkgs, config }:

pkgs.runCommand "setuid-environment"
  {
    inherit (config.systemd.services.suid-sgid-wrappers) script;
    passAsFile = [ "script" ];
  }
  ''
    grep -oE '${builtins.storeDir}/[^ "]+/bin/security-wrapper' "$scriptPath" | sort -u > wrappers
    test -s wrappers
    while read -r wrapper; do
      WRAPPER_DEBUG=1 timeout 10 "$wrapper" --version < /dev/null > said 2>&1 || true
      # CVE-2026-136270: root through the charset of translated messages.
      for variable in OUTPUT_CHARSET LD_PRELOAD GCONV_PATH; do
        grep -qx "unsetting $variable" said || {
          echo "$wrapper passes $variable on"
          exit 1
        }
      done
    done < wrappers
    cp wrappers $out
  ''
