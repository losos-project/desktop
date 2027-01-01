# Noto for every script but Chinese, Japanese and Korean, with Noto Sans
# Bengali written so that every app joins its letters.
#
# GPUI, which derisk and Danube are drawn with, and every other app that lays
# its text out with cosmic-text take the letters' joined forms from harfrust
# 0.5. It overlooks a rule of the kind this font writes its below-base forms
# with, so a word such as Bengali's "prothom" (first) came out as separate
# letters, in about one word of ten. contexts.py writes the same rules in the
# other kind the format has, and HarfBuzz shows that nothing else moved.
# harfrust 0.16 reads both: this goes when cosmic-text takes it.
{
  runCommand,
  noto-fonts,
  python3,
  harfbuzz,
}:

runCommand "${noto-fonts.name}-joined"
  {
    nativeBuildInputs = [
      (python3.withPackages (packages: [ packages.fonttools ]))
      harfbuzz.dev
    ];
    inherit (noto-fonts) meta;
  }
  ''
    font=share/fonts/noto/NotoSansBengali.ttf
    cp -r --no-preserve=mode ${noto-fonts} $out
    python3 ${./contexts.py} ${noto-fonts}/$font $out/$font

    shape() { hb-shape --text-file=${./bengali.txt} "$1"; }
    shape ${noto-fonts}/$font > before
    shape $out/$font > after
    diff before after
  ''
