# Phinger cursors, the desktop's default cursor theme, with the hand that
# shows over links and buttons swapped for Phinger's own middle-finger
# variant.
#
# Phinger draws both: `pointer` is the pointing hand and `middle_finger` the
# other one, and a theme answers `pointer` for the CSS name, `pointing_hand`
# for Qt and `hand2` for X11's name. Pointing all three at the variant makes
# every toolkit show it on hover, and nothing else changes: the arrow, the
# text beam, the resize and grab shapes stay Phinger's. All four of nixpkgs'
# themes (light and dark, and their left-handed twins, which inherit) are
# kept under their own names, so Settings, Appearance can still name
# `phinger-cursors-light` or `-dark` and derisk's themes name them by
# default (docs/cursor-theme.md).
{ phinger-cursors }:
phinger-cursors.overrideAttrs (old: {
  pname = "losos-phinger-cursors";
  postInstall = (old.postInstall or "") + ''
    for cursors in $out/share/icons/*/cursors; do
      # A theme that does not draw the variant (the left-handed ones ship a
      # mirrored copy of their own) keeps what it has.
      if [ -e "$cursors/middle_finger" ]; then
        for name in pointer pointing_hand hand2; do
          ln -sf middle_finger "$cursors/$name"
        done
      fi
    done
  '';
})
