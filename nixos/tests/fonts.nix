# Every script has a font in the image (modules/fonts.nix), and each language
# that shares its characters with others gets its own shapes.
{ pkgs }:

let
  inherit (pkgs) lib;
  fonts = (pkgs.nixos ../modules/fonts.nix).config.environment.etc.fonts.source;
  expected = {
    "sans-serif" = "Inter";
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
    + ''
      [ -z "''${bad:-}" ]
      touch $out
    ''
  )
