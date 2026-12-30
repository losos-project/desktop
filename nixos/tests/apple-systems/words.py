"""words.py OUT: what program.c writes on the screen, as a picture of a bit a pixel."""

import sys

from PIL import Image, ImageDraw, ImageFont

WIDTH, HEIGHT = 704, 300
LINES = [
    (0, 64, "LosOS test program"),
    (96, 36, "This is not iOS. It is a small Darwin"),
    (144, 36, "arm64 program of our own, run by the"),
    (192, 36, "same iOS app support on this PC."),
]

picture = Image.new("1", (WIDTH, HEIGHT))
draw = ImageDraw.Draw(picture)
draw.fontmode = "1"
for y, size, line in LINES:
    draw.text((0, y), line, font=ImageFont.load_default(size=size), fill=1)
with open(sys.argv[1], "w") as out:
    out.write(f"enum {{ WORDS_WIDTH = {WIDTH}, WORDS_HEIGHT = {HEIGHT} }};\n")
    out.write(f"static const u8 words[] = {{{','.join(map(str, picture.tobytes()))}}};\n")
