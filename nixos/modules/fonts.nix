# The image's fonts. An app that has no letters for a script asks fontconfig
# for another font, and what none has is drawn as an empty box: names in the
# Store, files, web pages, and Flatpak apps, which see these fonts too.
{ lib, pkgs, ... }:

let
  noto = pkgs.callPackage ../pkgs/noto-fonts { };

  # Chinese, Japanese and Korean. The regular and bold files alone: the seven
  # files of all weights take 130 MB.
  cjk = pkgs.runCommand "noto-sans-cjk-regular-bold" { } ''
    install -Dm 0444 -t "$out/share/fonts/opentype" \
      ${pkgs.noto-fonts-cjk-sans-static}/share/fonts/opentype/noto-cjk/NotoSansCJK-{Regular,Bold}.ttc
  '';

  # The terminal's Arabic: the one font whose letters are made for cells of
  # one width, so that a word's strokes meet.
  cells = pkgs.runCommand "dejavu-sans-mono" { } ''
    install -Dm 0444 -t "$out/share/fonts/truetype" \
      ${pkgs.dejavu_fonts}/share/fonts/truetype/DejaVuSansMono{,-Bold}.ttf
  '';

  # Chinese, Japanese and Korean write many characters differently under one
  # code. A page or an app that says its language gets that language's.
  regional = {
    ja = "JP";
    ko = "KR";
    zh-hk = "HK";
    zh-tw = "TC";
  };
  prefer = language: region: ''
    <match target="pattern">
      <test name="lang" compare="contains"><string>${language}</string></test>
      <test name="family" qual="any"><string>Noto Sans CJK SC</string></test>
      <edit name="family" mode="prepend" binding="same"><string>Noto Sans CJK ${region}</string></edit>
    </match>
  '';
  # Read after NixOS's own 52-nixos-default-fonts.conf, which names the
  # families below.
  shapes = pkgs.writeTextDir "etc/fonts/conf.d/53-losos-regional-shapes.conf" ''
    <?xml version="1.0"?>
    <!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
    <fontconfig>
    ${lib.concatStrings (lib.mapAttrsToList prefer regional)}
    </fontconfig>
  '';
in
{
  # derisk-terminal draws with the theme's monospace family through its Nerd
  # Font build, the same letters with the icons prompts and TUIs print. Hack
  # is the theme's default; the symbols-only Nerd Font gives the icons to a
  # theme that names another family.
  #
  # Slop Sans is the theme's interface font, the one the LosOS web interface
  # is drawn in: Inter's letters, with a red line under stock English phrases
  # (derisk's nix/slop-sans). fontconfig answers sans-serif to an app that
  # asks for the system UI font, so Slop Sans is sans-serif here for what does
  # not read derisk's theme: Danube's pages, Flatpak apps and every
  # `system-ui` stylesheet. derisk's shell and apps look it up by name, so it
  # has to be installed here. Inter stays for pages and themes that name it.
  #
  # Noto has the letters of the other scripts, and the emoji.
  fonts.packages = [
    pkgs.slop-sans
    pkgs.inter
    pkgs.nerd-fonts.hack
    pkgs.nerd-fonts.symbols-only
    noto
    pkgs.noto-fonts-color-emoji
    cells
    cjk
  ];
  fonts.fontconfig = {
    defaultFonts = {
      sansSerif = [
        "Slop Sans"
        "Inter"
        "Noto Sans"
        "Noto Sans Arabic" # not Noto Kufi Arabic, which is for headlines
        "Noto Sans CJK SC"
      ];
      serif = [
        "Noto Serif"
        "Noto Sans CJK SC"
      ];
      monospace = [ "Hack Nerd Font Mono" ];
      emoji = [ "Noto Color Emoji" ];
    };
    confPackages = [ shapes ];
  };
}
