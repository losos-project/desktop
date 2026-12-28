# Export a Nix-built program tree as a Flatpak app commit on
# org.freedesktop.Platform — Flathub's runtime under its own ID, patched
# by the flatpak runtime script (runtime.nix is its overlay). The ID is
# Flathub's on purpose: the LosOS remote outranks Flathub, so an app from
# anywhere resolves its runtime here.
#
# A Flatpak runs with /app (files/) and /usr. Staging gets the payload's
# closure in /app/lib, ELFs pointed at the runtime's ld-linux with
# RUNPATH /app/lib:/usr/lib, store prefixes rewritten, hardened_malloc
# linked in (common.nix). Signing/bundling are the build script's.
{
  pkgs,
}:

let
  inherit (pkgs) lib;
  inherit (import ./common.nix { inherit pkgs; }) common;

  genericIcon = pkgs.writeText "losos-flatpak-icon.svg"
    ''<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128"><rect width="128" height="128" rx="24" fill="#f08080"/><circle cx="64" cy="64" r="26" fill="#fff4e6"/></svg>'';

  metaJson = appId: slug: branch:
    pkgs.writeText "flatpak.json" (builtins.toJSON {
      inherit appId slug branch;
      runtime = "org.freedesktop.Platform//25.08";
      tag = "${slug}-x86_64";
    });

  # One app on the runtime. `payload` is the Nix package; `extraBins`
  # packages whose programs ride along, for helpers a wrapper script
  # names. `launchers` maps a name in /app/bin to the script it should
  # be. `desktopSource`, when given, is the .desktop file to ship
  # (derisk's own, for its core apps); otherwise the payload's
  # share/applications/<appId>.desktop, else a generated minimal one.
  mkApp =
    {
      appId,
      slug,
      payload,
      command,
      name,
      summary,
      license,
      homepage ? "https://github.com/losos-project/desktop",
      extraBins ? [ ],
      finishArgs ? [ ],
      desktop ? { },
      desktopSource ? null,
      launchers ? { },
      branch ? "stable",
    }:
    let
      generatedDesktop = pkgs.writeText "${appId}.desktop" ''
        [Desktop Entry]
        Type=Application
        Name=${name}
        Comment=${summary}
        Exec=${command}
        Icon=${appId}
        Categories=${desktop.categories or "Utility;"}
        ${lib.optionalString (desktop.mimeTypes or null != null) "MimeType=${desktop.mimeTypes}\n"}
        ${lib.optionalString (desktop.terminal or false) "Terminal=true\n"}
      '';
      metainfo = pkgs.writeText "${appId}.metainfo.xml" ''
        <?xml version="1.0" encoding="UTF-8"?>
        <component type="desktop-application">
          <id>${appId}</id>
          <name>${name}</name>
          <summary>${summary}</summary>
          <description><p>${summary}</p></description>
          <metadata_license>CC0-1.0</metadata_license>
          <project_license>${license}</project_license>
          <url type="homepage">${homepage}</url>
          <launchable type="desktop-id">${appId}.desktop</launchable>
          <provides><binary>${command}</binary></provides>
        </component>
      '';
      desktopFile =
        if desktopSource != null then
          desktopSource
        else if builtins.pathExists "${payload}/share/applications/${appId}.desktop" then
          "${payload}/share/applications/${appId}.desktop"
        else
          generatedDesktop;
    in
    pkgs.stdenv.mkDerivation {
      pname = "flatpak-${slug}";
      version = "0.1.0";
      dontUnpack = true;
      # Shrink-rpath/strip would mangle RUNPATHs and exported objects.
      dontPatchELF = true;
      dontStrip = true;
      nativeBuildInputs = with pkgs; [
        nix
        flatpak
        ostree
        patchelf
        coreutils
        gnused
        gawk
        gnugrep
      ];
      buildPhase = ''
        runHook preBuild
        ${common}
        mkdir -p app/files/bin app/files/lib app/files/share/applications \
          app/files/share/metainfo app/files/share/icons/hicolor/scalable/apps repo
        cp -aL ${payload}/bin/. app/files/bin/ || true
        [ -d ${payload}/share ] && cp -aL ${payload}/share/. app/files/share/ || true
        copy_closure_libs app/files/lib ${payload} \
          ${lib.concatMapStringsSep " " (d: "${d}") extraBins}
        for d in ${lib.concatMapStringsSep " " (d: "${d}") extraBins}; do
          [ -d "$d/bin" ] && cp -aL "$d"/bin/. app/files/bin/ || true
          [ -d "$d/share" ] && cp -aL "$d"/share/. app/files/share/ || true
        done
        ${lib.concatMapStringsSep "\n" (
          n: ''
            printf '#!/usr/bin/bash\n%s\n' ${lib.escapeShellArg (launchers.${n})} > app/files/bin/${n}
            chmod +x app/files/bin/${n}
          ''
        ) (builtins.attrNames launchers)}
        # derisk's entries launch through the host session; Exec becomes
        # the app's launcher here (apps.nix), actions keep theirs.
        install -Dm644 ${desktopFile} app/files/share/applications/${appId}.desktop
        sed -i \
          -e "s|^Exec=derisk launch ${appId} --action \([A-Za-z-]*\)\$|Exec=${command} \1|" \
          -e "s|^Exec=derisk launch ${appId}\(.*\)\$|Exec=${command}\1|" \
          -e "s|^Exec=.*/bin/${command}\([[:space:]]\|$\)|Exec=${command}\1|" \
          -e "/^TryExec=/d" \
          -e "s|^Icon=.*|Icon=${appId}|" \
          app/files/share/applications/${appId}.desktop || true
        install -Dm644 ${metainfo} app/files/share/metainfo/${appId}.metainfo.xml
        icon=app/files/share/icons/hicolor/scalable/apps/${appId}.svg
        [ -e "$icon" ] || install -Dm644 ${genericIcon} "$icon"
        rewrite_paths /app app/files ${payload} \
          ${lib.concatMapStringsSep " " (d: "${d}") extraBins}
        fix_tree app/files/bin /app/lib:/usr/lib
        fix_tree app/files/lib /app/lib:/usr/lib
        export HOME=$TMPDIR XDG_CACHE_HOME=$TMPDIR/cache
        # The metadata, written by hand from finishArgs (build-finish's
        # own permission spellings, --socket=wayland and friends):
        # build-init asks for an installed SDK, which a Nix sandbox
        # does not have, and build-finish only edits this file.
        finish_args=(${lib.concatMapStringsSep " " (lib.escapeShellArg) finishArgs})
        shared= sockets= devices= filesystems= persistent=
        : > session-policy; : > system-policy; : > env-lines
        for a in "''${finish_args[@]}"; do
          case "$a" in
            --share=*) shared="$shared''${a#--share=};" ;;
            --socket=*) sockets="$sockets''${a#--socket=};" ;;
            --device=*) devices="$devices''${a#--device=};" ;;
            --filesystem=*) filesystems="$filesystems''${a#--filesystem=};" ;;
            --persist=*) persistent="$persistent''${a#--persist=};" ;;
            --talk-name=*) echo "''${a#--talk-name=}=talk" >> session-policy ;;
            --own-name=*) echo "''${a#--own-name=}=own" >> session-policy ;;
            --no-talk-name=*) echo "''${a#--no-talk-name=}=" >> session-policy ;;
            --system-talk-name=*) echo "''${a#--system-talk-name=}=talk" >> system-policy ;;
            --system-own-name=*) echo "''${a#--system-own-name=}=own" >> system-policy ;;
            --env=*) echo "''${a#--env=}" >> env-lines ;;
            *) echo "unknown finish arg: $a" >&2; exit 1 ;;
          esac
        done
        {
          echo "[Application]"
          echo "name=${appId}"
          echo "runtime=org.freedesktop.Platform/x86_64/25.08"
          echo "sdk=org.freedesktop.Platform/x86_64/25.08"
          echo "command=${command}"
          echo ""
          echo "[Context]"
          [ -n "$shared" ] && echo "shared=''${shared%;}"
          [ -n "$sockets" ] && echo "sockets=''${sockets%;}"
          [ -n "$devices" ] && echo "devices=''${devices%;}"
          [ -n "$filesystems" ] && echo "filesystems=''${filesystems%;}"
          [ -n "$persistent" ] && echo "persistent=''${persistent%;}"
          if [ -s session-policy ]; then
            echo ""; echo "[Session Bus Policy]"; cat session-policy
          fi
          if [ -s system-policy ]; then
            echo ""; echo "[System Bus Policy]"; cat system-policy
          fi
          if [ -s env-lines ]; then
            echo ""; echo "[Environment]"; cat env-lines
          fi
        } > app/metadata
        # No icon-validator sandbox: bwrap cannot namespace here.
        flatpak build-finish --no-exports app >/dev/null && \
          flatpak build-export --disable-sandbox repo app ${branch}
        runHook postBuild
      '';
      installPhase = ''
        mkdir -p $out
        cp -a repo $out/repo
        cp ${metaJson appId slug branch} $out/flatpak.json
      '';
    };
in
{
  inherit mkApp genericIcon;
}
