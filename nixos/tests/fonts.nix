# Every language has a font in the image (modules/fonts.nix), and each one
# that shares its characters with others gets its own shapes.
{ pkgs }:

let
  inherit (pkgs) lib;
  # Slop Sans is a package of ours.
  system = (pkgs.extend (import ../pkgs)).nixos ../modules/fonts.nix;
  fonts = system.config.environment.etc.fonts.source;
  expected = {
    "sans-serif" = "Slop Sans";
    "serif" = "Noto Serif";
    "monospace" = "Hack Nerd Font Mono";
    "emoji" = "Noto Color Emoji";
    "sans-serif:lang=zh-cn" = "Noto Sans CJK SC";
    "sans-serif:lang=zh-tw" = "Noto Sans CJK TC";
    "sans-serif:lang=zh-hk" = "Noto Sans CJK HK";
    "sans-serif:lang=ja" = "Noto Sans CJK JP";
    "sans-serif:lang=ko" = "Noto Sans CJK KR";
    # No language named, as in derisk's lists: the characters of one name.
    "sans-serif:charset=6d4f 89c8" = "Noto Sans CJK SC";
    "sans-serif:lang=ar" = "Noto Sans Arabic";
    "sans-serif:lang=hi" = "Noto Sans Devanagari";
    "sans-serif:lang=he" = "Noto Sans Hebrew";
    "sans-serif:lang=th" = "Noto Sans Thai";
    # The terminal's Arabic, whose letters are all one width.
    "DejaVu Sans Mono:lang=ar" = "DejaVu Sans Mono";
  };
in
pkgs.runCommand "fonts"
  {
    nativeBuildInputs = [ pkgs.fontconfig ];
    # The image's fonts.conf reads /etc/fonts, which a build does not have.
    FONTCONFIG_PATH = fonts;
    FONTCONFIG_FILE = pkgs.writeText "fonts.conf" ''
      <fontconfig><include>${fonts}/conf.d</include></fontconfig>
    '';
  }
  (
    ''
      export XDG_CACHE_HOME=$TMPDIR
    ''
    + lib.concatStrings (
      lib.mapAttrsToList (pattern: family: ''
        got=$(fc-match -f '%{family[0]}' ${lib.escapeShellArg pattern})
        echo ${lib.escapeShellArg pattern}": $got"
        [ "$got" = ${lib.escapeShellArg family} ] || { echo "expected ${family}"; bad=1; }
      '') expected
    )
    # fontconfig knows the letters some 250 languages are written with. A
    # file with nothing but another's name in it is a second code for that
    # language, and `und` is mathematics.
    + ''
      tar -xf ${pkgs.fontconfig.src} --strip-components=1
      (cd fc-lang && grep -lE '^[0-9A-Fa-f]{4}' -- *.orth) |
        grep -v '^und' | sed 's/\.orth$//' | tr _ - > languages
      [ "$(wc -l < languages)" -gt 200 ]
      while read -r language; do
        [ -n "$(fc-list ":lang=$language" family)" ] || echo "$language"
      done < languages > missing
      [ ! -s missing ] || { echo "no font has every letter of:" $(cat missing); bad=1; }
      [ -z "''${bad:-}" ]
      touch $out
    ''
  )
