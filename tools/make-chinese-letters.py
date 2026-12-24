"""Draws the letters of the game's Chinese font again at 4x, from open fonts: tools/revs-run/assets/chinese_letters.dat
(src/zhfont.rs puts them in the game's own cells).

  python tools/make-chinese-letters.py LOG DUMP NOTO_CJK NOTO_SERIF OUT [PREVIEW.png]

LOG         output of a run with REVS_FONTDUMP=1 REVS_LANG=4: the font's table (which letter is in which cell)
DUMP        folder with the two halves saved by --dump-textures (1bf4a893a5c6de2e, 0322a99c508b1037): only used to
            measure where the game's letters sit and to leave out empty ones; nothing of them goes into the file
NOTO_CJK    NotoSansCJK-Regular.ttc (faces 2 = SC, 3 = TC)
NOTO_SERIF  NotoSerif-CondensedBold.ttf (the game's Latin letters of this font are narrow serif ones)

The file (zlib): "ZHL1", u16 number of letters, u16 number of Traditional forms, their codes (u16 each, sorted), then
the pictures in the same order: 72 x 76 (a cell of 18 x 19 at 4x), 4 bits a pixel, the left one in the low bits.
Needs Pillow. Both fonts: SIL Open Font License 1.1."""
import math, re, struct, sys, zlib
from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageStat

LOG, DUMP, CJK, SERIF, OUT = sys.argv[1:6]
CW, CH, K = 18, 19, 16
HALF = 494  # the second texture starts at this row of the font's image
# Near the best fit to the game's letters (13.4, 2, 14.4, 0.29), a little smaller and lighter: the game draws only the
# 13 texels of a letter's advance, and cuts its own letters' sides off there. Size, left, baseline, added weight on each side (texels).
HAN = (12.8, 2.1, 14.2, 0.22)
SERIF_SIZE, SERIF_BASE = 16, 15

pages = [Image.open(f"{DUMP}/{h}_512x512.png").convert("RGBA").getchannel("A") for h in ("1bf4a893a5c6de2e", "0322a99c508b1037")]
table, drawn = {}, {}  # code -> column and row; -> the columns of the cell the game draws
for line in open(LOG, encoding="utf-8", errors="replace"):
    m = re.search(r"  glyph 0x([0-9a-f]+) .* x\+(\d+) w=(\d+) col=(\d+) row=(\d+)", line)
    if m:
        table[int(m[1], 16)] = (int(m[4]), int(m[5]))
        drawn[int(m[1], 16)] = (int(m[2]), int(m[2]) + int(m[3]))


def cell(c):
    col, row = table[c]
    page, y = (1, row * CH - HALF) if row * CH >= HALF else (0, row * CH)
    return pages[page].crop((col * CW, y, col * CW + CW, y + CH))


def small(m):
    return m.resize((CW, CH), Image.BOX)


def loss(m, c):
    return ImageStat.Stat(ImageChops.difference(small(m), cell(c))).sum2[0]


faces = {}


def sans(c, face, dx=0.0, k=K):
    size, x, base, bold = HAN
    f = faces.setdefault((face, k), ImageFont.truetype(CJK, size * k, index=face))
    m = Image.new("L", (CW * k, CH * k))
    ImageDraw.Draw(m).text(((x + dx) * k, base * k), chr(c), font=f, fill=255, stroke_width=bold * k, stroke_fill=255, anchor="ls")
    return m


def narrow(c, font, size, base, sx, cx, k=K):
    """A letter of ASCII: height and baseline as the others', width (`sx`) and centre (`cx`) the game's letter's."""
    index, bold = (2, 0.2) if font == CJK else (0, 0)
    f = faces.setdefault((font, size, k), ImageFont.truetype(font, size * k, index=index))
    x0, y0, x1, y1 = f.getbbox(chr(c), anchor="ls", stroke_width=bold * k)
    x0, y0, x1, y1 = int(x0), int(y0), math.ceil(x1), math.ceil(y1)
    g = Image.new("L", (x1 - x0, y1 - y0))
    ImageDraw.Draw(g).text((-x0, -y0), chr(c), font=f, fill=255, stroke_width=bold * k, stroke_fill=255, anchor="ls")
    g = g.resize((max(1, round(g.width * sx)), g.height), Image.LANCZOS)
    m = Image.new("L", (CW * k, CH * k))
    m.paste(g, (round(cx * k - g.width / 2), round(base * k + y0)))
    return m


def best(c, font, size, base):
    b = cell(c).getbbox()
    mid = (b[0] + b[2]) / 2
    ups = [base]
    if not chr(c).isalnum():  # signs: also as high as the game's, which sit elsewhere than Noto's
        n = small(narrow(c, font, size, base, 1, mid, k=4)).getbbox()
        ups += [base + (b[1] + b[3] - n[1] - n[3]) / 2 + d / 4 for d in range(-3, 4)]
    tries = [(up, sx / 20, mid + d / 4) for up in ups for sx in range(9, 50) for d in range(-4, 5)]
    return min((loss(narrow(c, font, size, *t, k=4), c), t) for t in tries)


def latin(c):
    """The game's ASCII: serif letters, digits without serifs; the signs as whichever is nearer."""
    if chr(c).isalpha():
        ways = [(SERIF, SERIF_SIZE, SERIF_BASE)]
    elif chr(c).isdigit():
        ways = [(CJK, *digit)]
    else:
        ways = [(SERIF, SERIF_SIZE, SERIF_BASE), (CJK, *digit)]
    (_, t), way = min((best(c, *w), w) for w in ways)
    return narrow(c, *way[:2], *t)


# The digits' size and baseline, common to all of them.
digit = min(((s / 2, b / 4) for s in range(28, 38) for b in range(57, 64)), key=lambda w: sum(best(ord(d), CJK, *w)[0] for d in "0258"))
print("digits", digit)


# Half-width kana start further right in the game's cells than in Noto's: one shift for all of them.
kana = [c for c in table if 0xFF61 <= c <= 0xFF9F and cell(c).getbbox()]
shift = min((d / 4 for d in range(0, 25)), key=lambda d: sum(loss(sans(c, 2, d, 8), c) for c in kana)) if kana else 0
print("half-width kana shift", shift)


def missing(c, face):
    """No such letter in Noto (its box is drawn instead)."""
    return c != 0x10FFFF and sans(c, face, k=4).tobytes() == sans(0x10FFFF, face, k=4).tobytes()


def inside(m, c):
    """Moved (and narrowed, if it must be) into the part of the cell the game draws."""
    x0, y0, x1, y1 = m.point(lambda v: 255 if v > 60 else 0).getbbox()
    a, b = (round((v + d) * K) for v, d in zip(drawn[c], (0.1, -0.1)))
    if x0 >= a and x1 <= b:
        return m
    g = m.crop((x0, y0, x1, y1))
    if g.width > b - a:
        g = g.resize((b - a, g.height), Image.LANCZOS)
    o = Image.new("L", m.size)
    o.paste(g, (min(max(a, x0), b - g.width), y0))
    return o


def pack(m):
    px = m.resize((CW * 4, CH * 4), Image.BOX).tobytes()
    q = [(v + 8) // 17 for v in px]
    return bytes(q[i] | q[i + 1] << 4 for i in range(0, len(q), 2))


sc, tc, left_out = {}, {}, []
for c in sorted(table):
    if not cell(c).getbbox():
        continue  # empty in the game's font too
    if c < 0x80:
        sc[c] = pack(inside(latin(c), c))
        continue
    if missing(c, 2):
        left_out.append(c)
        continue
    sc[c] = pack(inside(sans(c, 2, shift if c in kana else 0), c))
    # Letters only: the game's commas and stops sit where the Simplified ones do, in both languages.
    if 0x4E00 <= c <= 0x9FFF and not missing(c, 3):
        t = pack(inside(sans(c, 3), c))
        if t != sc[c]:
            tc[c] = t
print(len(table), "in the table,", len(sc), "drawn,", len(tc), "with a Traditional form of their own; not in Noto:", [hex(c) for c in left_out])
codes = b"".join(struct.pack("<H", c) for c in [*sc, *tc])
data = zlib.compress(b"ZHL1" + struct.pack("<HH", len(sc), len(tc)) + codes + b"".join(sc.values()) + b"".join(tc.values()), 9)
open(OUT, "wb").write(data)
print(OUT, len(data), "bytes")

if len(sys.argv) > 6:  # the game's (enlarged) over the new ones, 32 a row
    def picture(p):
        return Image.frombytes("L", (CW * 4, CH * 4), bytes(v for b in p for v in ((b & 15) * 17, (b >> 4) * 17)))
    cs = list(sc)
    o = Image.new("L", (74 * 32, 156 * ((len(cs) + 31) // 32)), 60)
    for i, c in enumerate(cs):
        x, y = 74 * (i % 32), 156 * (i // 32)
        o.paste(cell(c).resize((72, 76), Image.NEAREST), (x, y))
        o.paste(picture(sc[c]), (x, y + 77))
    o.save(sys.argv[6])
