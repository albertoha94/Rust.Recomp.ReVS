"""Draws the Chinese letters the port's words need and the game's font lacks: tools/revs-run/assets/chinese_extra.dat
(src/zhfont.rs puts them in the sheet's empty row below the game's last letters).

  python tools/make-chinese-extra.py NOTO_JP NOTO_SC OUT

NOTO_JP     NotoSansJP-Regular.otf (Noto Sans CJK's Japanese edition): the colours' letters
NOTO_SC     NotoSansCJKsc-Regular.otf (the Simplified Chinese one): the settings page's

Same file as make-chinese-letters.py makes (no Traditional forms), letters of the same size, place and weight.
Needs Pillow. The font: SIL Open Font License 1.1."""
import struct, sys, zlib
from PIL import Image, ImageDraw, ImageFont

JP, SC, OUT = sys.argv[1:4]
COLOURS = "黄黃棕橙灰紫青黑粉"  # src/colorui.rs
SETTINGS = "乐启啟屏帧幀幕律植樂窗螢閉闭"  # src/settingspage.rs
LETTERS = sorted(COLOURS + SETTINGS)
assert len(LETTERS) <= 28, "the sheet's row has 28 places"
CW, CH, K = 18, 19, 16
SIZE, LEFT, BASE, BOLD = 12.8, 2.1, 14.2, 0.22  # as in make-chinese-letters.py (HAN)

fonts = {f: ImageFont.truetype(f, SIZE * K) for f in (JP, SC)}


def picture(c):
    m = Image.new("L", (CW * K, CH * K))
    ImageDraw.Draw(m).text((LEFT * K, BASE * K), c, font=fonts[JP if c in COLOURS else SC], fill=255, stroke_width=BOLD * K, stroke_fill=255, anchor="ls")
    q = [(v + 8) // 17 for v in m.resize((CW * 4, CH * 4), Image.BOX).tobytes()]
    return bytes(q[i] | q[i + 1] << 4 for i in range(0, len(q), 2))


pictures = [picture(c) for c in LETTERS]
assert len(set(pictures)) == len(LETTERS), "a letter is missing in the font"
codes = b"".join(struct.pack("<H", ord(c)) for c in LETTERS)
data = zlib.compress(b"ZHL1" + struct.pack("<HH", len(LETTERS), 0) + codes + b"".join(pictures), 9)
open(OUT, "wb").write(data)
print(OUT, len(LETTERS), "letters,", len(data), "bytes")
