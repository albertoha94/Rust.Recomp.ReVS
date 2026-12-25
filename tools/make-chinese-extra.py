"""Draws the Chinese letters the port's words need and the game's font lacks: tools/revs-run/assets/chinese_extra.dat
(src/zhfont.rs puts them in the sheet's empty row below the game's last letters).

  python tools/make-chinese-extra.py NOTO_JP OUT

NOTO_JP     NotoSansJP-Regular.otf (Noto Sans CJK's Japanese edition; it has all of these)

Same file as make-chinese-letters.py makes (no Traditional forms), letters of the same size, place and weight.
Needs Pillow. The font: SIL Open Font License 1.1."""
import struct, sys, zlib
from PIL import Image, ImageDraw, ImageFont

FONT, OUT = sys.argv[1:3]
LETTERS = sorted("黄黃棕橙灰紫青黑粉")  # the names of colours (src/colorui.rs)
CW, CH, K = 18, 19, 16
SIZE, LEFT, BASE, BOLD = 12.8, 2.1, 14.2, 0.22  # as in make-chinese-letters.py (HAN)

font = ImageFont.truetype(FONT, SIZE * K)


def picture(c):
    m = Image.new("L", (CW * K, CH * K))
    ImageDraw.Draw(m).text((LEFT * K, BASE * K), c, font=font, fill=255, stroke_width=BOLD * K, stroke_fill=255, anchor="ls")
    q = [(v + 8) // 17 for v in m.resize((CW * 4, CH * 4), Image.BOX).tobytes()]
    return bytes(q[i] | q[i + 1] << 4 for i in range(0, len(q), 2))


pictures = [picture(c) for c in LETTERS]
assert len(set(pictures)) == len(LETTERS), "a letter is missing in the font"
codes = b"".join(struct.pack("<H", ord(c)) for c in LETTERS)
data = zlib.compress(b"ZHL1" + struct.pack("<HH", len(LETTERS), 0) + codes + b"".join(pictures), 9)
open(OUT, "wb").write(data)
print(OUT, len(LETTERS), "letters,", len(data), "bytes")
