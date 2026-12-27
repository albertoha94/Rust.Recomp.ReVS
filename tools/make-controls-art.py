"""The controllers of the controls picture as shape tables: tools/revs-run/src/controls_art.rs.

  python tools/make-controls-art.py RE4_TOOLS [OUT]

RE4_TOOLS   tools/controls-art of the RE4 port (its drawings, traced from photos of the controllers; no logos)

The drawings are the RE4 port's, run with this game's colours and placed and sized as the approved mocks have them
(out/mocks/0.6/settings-controllers/MEASURES.md, "Controls pictures"). Only the drawing itself: the lines, buttons and
names around it are controls.rs (`XBOX`, `PS5`, `SWITCH`, `DECK`), and so are the letters on the face buttons, which
it prints here. The controllers' small icons (notice.rs) too, around (0, 0).
Standard library only."""
import importlib, math, os, re, sys
sys.dont_write_bytecode = True
RE4 = sys.argv[1]
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "revs-run", "src", "controls_art.rs")
sys.path.insert(0, RE4)

T, HI, INK = (.33, .78, .68), (.66, .97, .88), (.02, .07, .07)
import lib2 as L
L.ACCENT, L.ACCENT_HI, L.INK, L.FACE, L.WHITE = T, HI, INK, (.05, .15, .14), (.93, .93, .89)
L.DIM, L.BODY, L.BODY_LOW, L.WELL, L.DEEP = (.30, .38, .37), (.07, .17, .16), (.03, .09, .09), (.02, .05, .05), (.10, .30, .27)
L.STICK_TOP, L.DEEPI, L.HOLE = (.45, .88, .78), L.mul(T, .7), (.03, .14, .13)
import ps_ns, ps7, grp, d3
for m in (ps_ns, ps7, grp, d3):
    for n in ("ACCENT", "ACCENT_HI", "INK", "DIM", "BODY", "BODY_LOW", "WELL", "DEEP", "DEEPI", "HOLE", "STICK_TOP", "FACE", "WHITE"):
        if hasattr(m, n):
            setattr(m, n, getattr(L, n))
d3.TOPB, d3.LOWC, d3.SIDE = (.13, .30, .28), (.03, .085, .08), (.08, .20, .19)
# RE4's own warm colours that aren't in a name.
COOL = {(.085, .055, .03): (.03, .085, .08), (.03, .02, .01): (.01, .03, .03), (.13, .08, .045): (.05, .13, .12), (.055, .035, .02): (.02, .055, .05),
        (.015, .01, .006): (.006, .015, .015), (1, .9, .75): (.85, 1, .95), (.02, .012, .008): (.008, .02, .02)}


def geometry():
    """RE4's clipping and triangulating (conv.py draws everything when it is imported: only its functions)."""
    s = open(os.path.join(RE4, "conv.py"), encoding="utf-8").read()
    a, b = s.index("def area("), s.index("# ----", s.index("def intersect("))
    e = {"math": math}
    exec(s[a:b], e)
    return e["intersect"]


intersect = geometry()


def rgba(c, a=1.0):
    c = tuple(c)
    k = COOL.get(tuple(round(v, 3) for v in c[:3]), c)
    return (*k[:3], (c[3] if len(c) > 3 else 1.0) * a)


class Rec:
    """The calls RE4's drawings make, written down. A place and a size to start with."""
    def __init__(s, at, k):
        s.out, s.st, s.grads, s.defs, s.ids, s.clip, s.kind, s.letters = [], [(at[0], at[1], k)], {}, [], 0, [], [], []
    def P(s, p): x, y, k = s.st[-1]; return (x + p[0] * k, y + p[1] * k)
    def K(s, v): return v * s.st[-1][2]
    def grad(s, top, bot, a=1.0):
        i = "url(#g%d)" % len(s.grads); s.grads[i] = (rgba(top, a), rgba(bot, a)); return i
    def rect(s, r, c, a=1.0):
        if r[2] > 0 and r[3] > 0: s.out.append(("R", (*s.P(r), s.K(r[2]), s.K(r[3])), rgba(c, a)))
    def rr(s, r, rad, top, bot=None, a=1.0): s.out.append(("RR", (*s.P(r), s.K(r[2]), s.K(r[3])), s.K(rad), rgba(top, a), rgba(top if bot is None else bot, a)))
    def circ(s, c, r, col, a=1.0):
        if r > 0: s.out.append(("C", s.P(c), s.K(r), rgba(col, a)))
    def poly(s, pts, top, bot=None, a=1.0):
        pts, top, bot = [s.P(p) for p in pts], rgba(top, a), rgba(top if bot is None else bot, a); pieces = [pts]
        if not s.clip: s.out.append(("P", pts, top, bot)); return
        lo, hi = min(p[1] for p in pts), max(p[1] for p in pts)
        for c in s.clip: pieces = [q for p in pieces for q in intersect(p, c)]
        mix = lambda y: tuple(u + (v - u) * ((y - lo) / (hi - lo) if hi > lo else 0) for u, v in zip(top, bot))
        for q in pieces: s.out.append(("P", q, mix(min(p[1] for p in q)), mix(max(p[1] for p in q))))
    def frame(s, r, c, t):
        for q in ([r[0], r[1], r[2], t], [r[0], r[1] + r[3] - t, r[2], t], [r[0], r[1], t, r[3]], [r[0] + r[2] - t, r[1], t, r[3]]): s.rect(q, c)
    def img(s, name, x, y, w, h): s.letters.append((name[-1], s.P((x + w / 2, y + h / 2)), s.K(h)))
    def raw(s, t):
        num = lambda p: [tuple(map(float, q.split(","))) for q in p.split()]
        if t.startswith("<g clip-path"):
            i = re.search(r"#(cl\d+)", t)[1]; d = [x for x in s.defs if 'id="%s"' % i in x][0]
            s.clip.append([s.P(p) for p in num(re.search(r'points="([^"]+)"', d)[1])]); s.kind.append("clip")
        elif t.startswith("<g transform"):
            m = re.search(r"translate\(([-\d.]+),([-\d.]+)\) scale\(([-\d.]+)\)", t); x, y = s.P((float(m[1]), float(m[2])))
            s.st.append((x, y, s.st[-1][2] * float(m[3]))); s.kind.append("move")
        elif t == "</g>": (s.clip if s.kind.pop() == "clip" else s.st).pop()
        elif t.startswith("<polyline"):
            p = num(re.search(r'points="([^"]+)"', t)[1]); m = re.search(r'stroke="rgba\((\d+),(\d+),(\d+),([\d.]+)\)"', t)
            c = (int(m[1]) / 255, int(m[2]) / 255, int(m[3]) / 255, float(m[4])); w = float(re.search(r'stroke-width="([\d.]+)"', t)[1])
            for (x0, y0), (x1, y1) in zip(p, p[1:]):
                l = math.hypot(x1 - x0, y1 - y0) or 1; n = (-(y1 - y0) / l * w / 2, (x1 - x0) / l * w / 2)
                s.poly([(x0 + n[0], y0 + n[1]), (x1 + n[0], y1 + n[1]), (x1 - n[0], y1 - n[1]), (x0 - n[0], y0 - n[1])], c)
        elif t.startswith("<circle"):
            g = lambda n: float(re.search(n + r'="([-\d.]+)"', t)[1]); a, b = s.grads[re.search(r'(url\(#g\d+\))', t)[1]]
            (x, y), r = s.P((g("cx"), g("cy"))), s.K(g("r")); s.out.append(("RR", (x - r, y - r, 2 * r, 2 * r), r, a, b))
        else: raise SystemExit("not known: " + t[:60])


def pad_dim(s, r):
    """A trackpad that does nothing in the game yet."""
    s.rr(r, 2.2, L.DIM); s.rr([r[0] + .7, r[1] + .7, r[2] - 1.4, r[3] - 1.4], 1.8, INK)


d3.pad_lit = pad_dim
L.CAPS = {**{"f" + c: ("L" + c, 24, 24, 12) for c in "ABXY"}, "L": ("LL", 24, 24, 12), "R": ("LR", 24, 24, 12)}
L.ps_shape.__defaults__ = (1.0, HI, INK)

# name, what it is, RE4's drawing, its middle and size
PICTURES = [("XBOX", "An Xbox controller", d3.xbox, (240, 182), 1.1),
            ("PS5", "A PS5 controller", grp.ps5, (240, 180), 1.22),
            ("SWITCH", "A Switch 2 Pro Controller", d3.switch, (240, 186), 1.1),
            ("DECK", "A Steam Deck", d3.deck, (240, 168), .2 / d3.KD)]
icon = lambda draw: lambda r, x, y: draw(r, (x, y))
PICTURES += [("ICON_PS5", "The PS5 controller's icon", icon(ps_ns.icon_ps5), (0, 0), 1),
             ("ICON_SWITCH", "The Switch controller's icon", icon(ps_ns.icon_switch2), (0, 0), 1),
             ("ICON_DECK", "The Steam Deck's icon", icon(L.icon_deck), (0, 0), .86)]

f = lambda v: "%.2f" % v
col = lambda c: "[" + ", ".join("%.3f" % v for v in c) + "]"
pt = lambda p: "(%s, %s)" % (f(p[0]), f(p[1]))
rect = lambda r: "[" + ", ".join(f(v) for v in r) + "]"
o = ["//! The controllers of the controls picture (controls.rs), as shapes in the game's points: made by",
     "//! tools/make-controls-art.py. Don't edit by hand.",
     "#![cfg_attr(rustfmt, rustfmt_skip)]", "",
     "/// One shape, its colours RGBA (two: at its top and at its foot).", "pub enum Art {",
     "    /// Rectangle.", "    R([f32; 4], [f32; 4]),", "    /// Rounded rectangle, its corners' radius.", "    RR([f32; 4], f32, [f32; 4], [f32; 4]),",
     "    /// Circle.", "    C((f32, f32), f32, [f32; 4]),", "    /// Polygon.", "    P(&'static [(f32, f32)], [f32; 4], [f32; 4]),", "}", "use Art::*;"]
for name, what, draw, at, k in PICTURES:
    r = Rec(at, k); draw(r, 0, 0); o += ["", "/// %s." % what, "pub const %s: &[Art] = &[" % name]
    for a in r.out:
        if a[0] == "R": o.append("    R(%s, %s)," % (rect(a[1]), col(a[2])))
        elif a[0] == "RR": o.append("    RR(%s, %s, %s, %s)," % (rect(a[1]), f(a[2]), col(a[3]), col(a[4])))
        elif a[0] == "C": o.append("    C(%s, %s, %s)," % (pt(a[1]), f(a[2]), col(a[3])))
        else: o.append("    P(&[%s], %s, %s)," % (", ".join(pt(p) for p in a[1]), col(a[2]), col(a[3])))
    o.append("];"); print(name, len(r.out), "shapes", *("%s (%.1f, %.1f) %.1f" % (c, *p, z) for c, p, z in r.letters))
open(OUT, "w", encoding="utf-8", newline="\n").write("\n".join(o) + "\n")
