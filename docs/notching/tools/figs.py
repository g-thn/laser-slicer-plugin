"""Figures for notching-algorithm.md. Schematics are drawn from exact formulas; figures 5 and 8
come from the slicer's own output (c.json, t.json, written by `cargo run --example pieces_json`).
Run: python3 figs.py"""
import json, os, math

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'figures')
os.makedirs(OUT, exist_ok=True)

RED, REDF = '#c33', '#f7d9d9'
BLUE, BLUEF = '#2f5fb3', '#d9e4f6'
GREEN = '#1a8a4a'
GREY = '#888'
INK = '#222'


def esc(t):
    return str(t).replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


class Svg:
    def __init__(self, w, h):
        self.w, self.h, self.items = w, h, []

    def add(self, s):
        self.items.append(s)

    def text(self, x, y, t, size=13, anchor='start', color=INK, weight='normal', style='normal'):
        self.add(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" text-anchor="{anchor}" fill="{color}" '
                 f'font-weight="{weight}" font-style="{style}">{esc(t)}</text>')

    def line(self, x1, y1, x2, y2, color=INK, width=1.2, dash=None, arrow=False):
        d = f' stroke-dasharray="{dash}"' if dash else ''
        m = ' marker-end="url(#arr)"' if arrow else ''
        self.add(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{color}" stroke-width="{width}"{d}{m}/>')

    def rect(self, x, y, w, h, fill='none', stroke=INK, width=1.2, dash=None):
        d = f' stroke-dasharray="{dash}"' if dash else ''
        self.add(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="{fill}" stroke="{stroke}" stroke-width="{width}"{d}/>')

    def poly(self, pts, fill='none', stroke=INK, width=1.2, dash=None, close=True):
        d = f' stroke-dasharray="{dash}"' if dash else ''
        p = ' '.join(f'{x:.1f},{y:.1f}' for x, y in pts)
        tag = 'polygon' if close else 'polyline'
        self.add(f'<{tag} points="{p}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round"{d}/>')

    def path(self, d, fill='none', stroke=INK, width=1.2, rule='evenodd'):
        self.add(f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" fill-rule="{rule}" stroke-linejoin="round"/>')

    def dot(self, x, y, r=3.5, color=INK):
        self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="{color}"/>')

    def save(self, name):
        head = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" width="{self.w}" height="{self.h}" '
                f'font-family="Helvetica, Arial, sans-serif">\n'
                '<defs><marker id="arr" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
                f'<path d="M0,0 L10,5 L0,10 z" fill="{INK}"/></marker></defs>\n'
                '<rect width="100%" height="100%" fill="white"/>\n')
        with open(os.path.join(OUT, name), 'w') as f:
            f.write(head + '\n'.join(self.items) + '\n</svg>\n')


def frame(sx, sy, ox, oy):
    """Model (u, v) -> SVG, v up."""
    return lambda u, v: (ox + u * sx, oy - v * sy)


# ---------------------------------------------------------------------------------------------
# Figure 1: the algorithm as proposed, on a dome z = H (1 - (x^2 + y^2) / R^2).
R, H = 60.0, 40.0
def dome_profile(c):  # section at x = c (or y = c): z(t) over t
    m = R * R - c * c
    if m <= 0:
        return []
    half = math.sqrt(m)
    return [(t, H * (1 - (c * c + t * t) / (R * R))) for t in [-half + 2 * half * k / 60 for k in range(61)]]

def chord(x, y):
    return max(0.0, H * (1 - (x * x + y * y) / (R * R)))

def fig1():
    s = Svg(940, 380)
    lines = [-25.0, 0.0, 25.0]
    w = 4.0
    s.text(20, 24, 'The proposed algorithm on a dome (all three views to scale)', 14, weight='bold')
    # (a) top view
    f = frame(1.5, 1.5, 120, 205)
    s.text(20, 56, '(a) Top view', 13, weight='bold')
    s.text(20, 74, 'A slices (red) across X, B slices (blue) across Y', 12)
    th = [i * math.tau / 80 for i in range(81)]
    s.poly([f(R * math.cos(t), R * math.sin(t)) for t in th], fill='#f2f2f2', stroke=GREY)
    for c in lines:
        hy = math.sqrt(R * R - c * c)
        s.line(*f(c, -hy), *f(c, hy), RED, 2)
        s.line(*f(-hy, c), *f(hy, c), BLUE, 2)
    for i, c in enumerate(lines):
        x, y = f(c, -R - 8)
        s.text(x, y + 6, f'A{i+1}', 12, 'middle', RED)
        x, y = f(-R - 10, c)
        s.text(x, y + 4, f'B{i+1}', 12, 'middle', BLUE)
    s.dot(*f(0, 0), 4, GREEN)
    x, y = f(0, 0)
    s.text(x + 8, y - 8, 'L: where A2 meets B2', 11, color=GREEN)

    def side(ox, col, fill, up):
        f = frame(2.4, 2.4, ox, 330)
        prof = dome_profile(0.0)
        s.poly([f(prof[0][0], 0)] + [f(t, z) for t, z in prof] + [f(prof[-1][0], 0)], fill=fill, stroke=col, width=1.6)
        for c in lines:
            top = chord(0.0, c)
            mid = top / 2
            s.line(*f(c, -4), *f(c, top + 10), GREEN, 1.2, '5,4')
            if up:
                x0, y0 = f(c - w / 2, top + 3)
                s.rect(x0, y0, w * 2.4, (top + 3 - mid) * 2.4, 'white', INK, 1, '3,2')
            else:
                x0, y0 = f(c - w / 2, mid)
                s.rect(x0, y0, w * 2.4, (mid + 3) * 2.4, 'white', INK, 1, '3,2')
            s.dot(*f(c, mid), 3.5, GREEN)
    s.text(330, 56, '(b) A2, seen from the side', 13, weight='bold')
    s.text(330, 74, 'notch from each line\u2019s middle UP through the top', 12, color=RED)
    side(470, RED, REDF, True)
    s.text(630, 56, '(c) B2, seen from the side', 13, weight='bold')
    s.text(630, 74, 'notch from the BOTTOM up to each middle', 12, color=BLUE)
    side(780, BLUE, BLUEF, False)
    s.text(330, 366, 'Green dashes: imprinted crossing lines. Green dots: their middles, where the notches end.', 12, color=GREEN)
    s.save('fig01_proposed.svg')


# ---------------------------------------------------------------------------------------------
# Figure 2: along the shared line, both slices see the same segment.
def bar(s, x, y0, y1, fill, stroke, label=None, w=26, dash=None):
    s.rect(x - w / 2, min(y0, y1), w, abs(y1 - y0), fill, stroke, 1.4, dash)
    if label:
        s.text(x, min(y0, y1) - 6, label, 12, 'middle', stroke)

def fig2():
    s = Svg(900, 350)
    s.text(20, 24, 'Why the notch bottoms always meet: along their shared line L, both slices hold exactly what the body holds', 13, weight='bold')
    base, top = 290, 70
    # body ∩ L
    x = 120
    bar(s, x, base, top, '#eee', GREY, None)
    s.text(x - 20, top + 4, 'the body along L', 12, 'end', GREY)
    s.text(x + 22, base + 4, 'lo', 12)
    s.text(x + 22, top + 4, 'hi', 12)
    s.line(60, (base + top) / 2, 180, (base + top) / 2, GREEN, 1.2, '5,4')
    s.text(60, (base + top) / 2 - 6, 'c = (lo+hi)/2', 12, color=GREEN)
    # A section along L and B section along L
    bar(s, 300, base, top, REDF, RED, 'A2 along L')
    bar(s, 380, base, top, BLUEF, BLUE, 'B2 along L')
    s.text(340, base + 20, 'the same stretch', 12, 'middle')
    # after notching
    c = (base + top) / 2
    bar(s, 560, base, c, REDF, RED, None)
    bar(s, 560, c, top, 'white', RED, None, dash='3,2')
    s.text(560, top - 6, 'A2 keeps lo..c', 12, 'middle', RED)
    bar(s, 640, base, c, 'white', BLUE, None, dash='3,2')
    bar(s, 640, c, top, BLUEF, BLUE, None)
    s.text(640, top - 20, 'B2 keeps c..hi', 12, 'middle', BLUE)
    s.line(520, c, 680, c, GREEN, 1.4, '5,4')
    s.text(600, base + 20, 'both notch bottoms at c', 12, 'middle', GREEN)
    # assembled
    bar(s, 820, base, c, REDF, RED, None)
    bar(s, 820, c, top, BLUEF, BLUE, None)
    s.line(860, top - 30, 860, top + 30, INK, 1.4, arrow=True)
    s.text(868, top + 4, 'B', 12, color=BLUE)
    s.text(820, base + 20, 'together: no gap, no overlap', 12, 'middle')
    s.text(20, 340, 'The A plane and the B plane both contain L, so each section, read along L, is the body read along L: same segments, same middles.', 12, color=GREY)
    s.save('fig02_same_segment.svg')


# ---------------------------------------------------------------------------------------------
# C profile in (x, z): spine x -50..-15, jaws x -15..50 at z 25..45 and -45..-25.
C_OUT = [(-50, -45), (50, -45), (50, -25), (-15, -25), (-15, 25), (50, 25), (50, 45), (-50, 45)]

def fig3():
    s = Svg(900, 320)
    s.text(20, 24, 'Gap 1: "the middle of the line" is ambiguous when the line crosses the section more than once', 13, weight='bold')
    w = 4.0
    xl = 20.0
    def panel(ox, title, per_segment):
        f = frame(2.2, 2.2, ox, 175)
        s.text(ox - 110, 52, title, 13, weight='bold')
        s.poly([f(x, z) for x, z in C_OUT], fill=BLUEF, stroke=BLUE, width=1.6)
        s.line(*f(xl, -55), *f(xl, 55), GREEN, 1.2, '5,4')
        if not per_segment:
            # one middle for the whole chord -45..45 -> 0, in the air
            s.dot(*f(xl, 0), 4, RED)
            x0, y0 = f(xl - w / 2, 0)
            s.rect(x0, y0, w * 2.2, f(0, -47)[1] - y0, 'white', INK, 1, '3,2')
            # tip that comes off
            s.poly([f(xl + w / 2, -45), f(50, -45), f(50, -25), f(xl + w / 2, -25)], fill='#f4c7c7', stroke=RED, width=1.4)
            s.text(*f(30, -52), 'falls off', 12, 'middle', RED)
            x, y = f(xl, 0)
            s.text(x + 8, y + 4, 'middle of the whole chord: in the air', 12, color=RED)
            s.text(ox - 110, 300, 'B notched from the bottom up to that point cuts the lower jaw clean through.', 12, color=RED)
        else:
            for lo, hi in [(-45, -25), (25, 45)]:
                m = (lo + hi) / 2
                x0, y0 = f(xl - w / 2, m)
                s.rect(x0, y0, w * 2.2, (m - (lo - 2)) * 2.2, 'white', INK, 1, '3,2')
                s.dot(*f(xl, m), 4, GREEN)
            x, y = f(xl, 35)
            s.text(x + 10, y + 4, 'segment 2: middle', 12, color=GREEN)
            x, y = f(xl, -35)
            s.text(x + 10, y + 4, 'segment 1: middle', 12, color=GREEN)
            s.text(ox - 110, 300, 'One notch per segment, each from its own middle: nothing is cut through.', 12, color=GREEN)
    panel(170, 'Read as one line', False)
    panel(620, 'Read as one notch per segment', True)
    s.save('fig03_segments.svg')


# ---------------------------------------------------------------------------------------------
def fig4():
    s = Svg(900, 440)
    s.text(20, 24, 'Gap 2: with two segments on one line, two rigid parts can end up interleaved', 13, weight='bold')
    s.text(20, 44, 'Along L, A keeps the lower half of each segment and B the upper half. If A is one part and B is one part, B cannot get down to its place.', 12, color=GREY)
    base, sc = 400, 2.2
    def z(v):
        return base - (v + 50) * sc
    segs = [(-45, -25), (25, 45)]
    ax, bx = 200, 260
    for lo, hi in segs:
        m = (lo + hi) / 2
        bar(s, ax, z(lo), z(m), REDF, RED)
        bar(s, bx, z(m), z(hi), BLUEF, BLUE)
    s.text(ax, z(50), 'A', 13, 'middle', RED, 'bold')
    s.text(bx, z(50), 'B', 13, 'middle', BLUE, 'bold')
    s.line(ax - 22, z(-35), ax - 22, z(35), RED, 1, '2,2')
    s.text(ax - 28, z(0), 'one part', 11, 'end', RED)
    s.line(bx + 22, z(-35), bx + 22, z(35), BLUE, 1, '2,2')
    s.text(bx + 28, z(0), 'one part', 11, 'start', BLUE)
    s.text(230, base + 24, 'as planned (seen along L)', 12, 'middle')
    # B on its way down, 60 mm above its place: its lower piece is level with A's upper piece.
    sh = 60
    ax2, bx2 = 560, 620
    for lo, hi in segs:
        m = (lo + hi) / 2
        bar(s, ax2, z(lo), z(m), REDF, RED)
        bar(s, bx2, z(m + sh), z(hi + sh), BLUEF, BLUE)
    s.line(bx2 + 34, z(100), bx2 + 34, z(60), INK, 1.4, arrow=True)
    s.text(bx2 + 42, z(85), 'B coming down', 12)
    s.rect(ax2 - 20, z(35), bx2 - ax2 + 40, 10 * sc, 'none', RED, 2.0, '5,3')
    s.text(bx2 + 34, z(30) + 4, 'B\u2019s lower piece reaches the height', 12, color=RED)
    s.text(bx2 + 34, z(30) + 20, 'of A\u2019s upper piece: they collide', 12, color=RED)
    s.text(590, base + 24, 'B lowered from above, 60 mm before its place', 12, 'middle')
    s.save('fig04_interleave.svg')


# ---------------------------------------------------------------------------------------------
def fig5():
    """Real parts: the C profile, A4 (two bars) x B3 (the C), from the slicer."""
    d = json.load(open(os.path.join(HERE, 'c.json')))
    P = {p['label']: p for p in d['pieces']}
    s = Svg(960, 470)
    s.text(20, 24, 'Fix for gap 2: turn a segment over where a slice has separate areas (real output, C profile, 15 mm grid)', 13, weight='bold')
    def draw(p, f, col, fill):
        dd = ''
        for ring in p['cut']:
            dd += 'M' + ' L'.join(f'{f(*q)[0]:.1f},{f(*q)[1]:.1f}' for q in ring) + ' Z '
        s.path(dd, fill, col, 1.3)
        for st in p['engrave']:
            s.poly([f(*q) for q in st], 'none', col, 0.8, close=False)
    fa = frame(2.4, 2.4, 160, 260)
    draw(P['A4-1'], fa, RED, REDF)
    draw(P['A4-2'], fa, RED, REDF)
    yb = P['B3']['pos']
    s.line(*fa(yb, -52), *fa(yb, 52), GREEN, 1.2, '5,4')
    s.text(60, 60, 'A4 (x = 7.5): two separate bars', 12, color=RED)
    x, y = fa(-40, 35); s.text(x - 6, y + 4, 'A4-2', 12, 'end', RED)
    x, y = fa(-40, -35); s.text(x - 6, y + 4, 'A4-1', 12, 'end', RED)
    fb = frame(2.4, 2.4, 560, 260)
    draw(P['B3'], fb, BLUE, BLUEF)
    xa = P['A4-1']['pos']
    s.line(*fb(xa, -52), *fb(xa, 52), GREEN, 1.2, '5,4')
    s.text(430, 60, 'B3 (y = 0): one C', 12, color=BLUE)
    # along-line panel
    ox, base, sc = 860, 260, 2.4
    def z(v):
        return base - v * sc
    bar(s, ox - 24, z(-45), z(-35), REDF, RED)
    bar(s, ox + 24, z(-35), z(-25), BLUEF, BLUE)
    bar(s, ox + 24, z(25), z(35), BLUEF, BLUE)
    bar(s, ox - 24, z(35), z(45), REDF, RED)
    s.text(ox, z(52), 'along the line', 12, 'middle')
    s.text(ox - 40, z(-40) + 4, 'A4-1', 11, 'end', RED)
    s.text(ox - 40, z(40) + 4, 'A4-2', 11, 'end', RED)
    s.text(ox + 40, z(0) + 4, 'B3', 11, 'start', BLUE)
    s.text(20, 420, 'Lower segment as proposed (A below, notched from the top). Upper segment turned over: B3 keeps the lower half, A4-2 the upper.', 12)
    s.text(20, 440, 'Each bar is now wholly on one side of the C, so all three slide together. Order: A4-1, then B3, then A4-2, each lowered from above.', 12)
    s.text(20, 460, 'The slicer prints that order in ASSEMBLY NOTES: ' + d['notes'][0].split(':')[-1].strip(), 11, color=GREY)
    s.save('fig05_turn_over.svg')


# ---------------------------------------------------------------------------------------------
def fig6():
    s = Svg(900, 330)
    s.text(20, 24, 'Fix for gap 2 when nothing can be turned: one notch-bottom height H for the whole line', 13, weight='bold')
    s.text(20, 44, 'Both parts rigid and both on both segments (a C crossing a C): A keeps everything below H, B everything above.', 12, color=GREY)
    base, sc = 300, 2.4
    def z(v):
        return base - (v + 50) * sc
    segs = [(-45, -25), (25, 45)]
    ox = 220
    for lo, hi in segs:
        bar(s, ox - 24, z(lo), z(hi), '#eee', GREY)
        bar(s, ox + 24, z(lo), z(hi), '#eee', GREY)
    s.text(ox, base + 24, 'before', 12, 'middle')
    ox = 470
    Hh = -35
    bar(s, ox - 24, z(-45), z(Hh), REDF, RED)
    bar(s, ox - 24, z(Hh), z(-25), 'white', RED, dash='3,2')
    bar(s, ox - 24, z(25), z(45), 'white', RED, dash='3,2')
    bar(s, ox + 24, z(-45), z(Hh), 'white', BLUE, dash='3,2')
    bar(s, ox + 24, z(Hh), z(-25), BLUEF, BLUE)
    bar(s, ox + 24, z(25), z(45), BLUEF, BLUE)
    s.line(ox - 70, z(Hh), ox + 70, z(Hh), GREEN, 1.4, '5,4')
    s.text(ox + 76, z(Hh) + 4, 'H: the middle of a segment, the longest', 12, color=GREEN)
    s.text(ox + 76, z(Hh) + 20, 'whose choice breaks nothing (if any)', 12, color=GREEN)
    s.text(ox + 76, z(35) + 4, 'A is cut through here: if that frees a piece,', 12, color=RED)
    s.text(ox + 76, z(35) + 20, 'it comes off, and a warning names it and its area', 12, color=RED)
    s.text(ox, base + 24, 'after', 12, 'middle')
    s.save('fig06_one_height.svg')


# ---------------------------------------------------------------------------------------------
def fig7():
    s = Svg(900, 320)
    s.text(20, 24, 'Gap 3: the notch has a width, and edges slope', 13, weight='bold')
    k = 1.0   # top edge z = 40 - k t
    slope = [(-20, 0), (20, 0), (20, 40 - 20 * k), (-20, 40 + 20 * k)]
    w = 8.0
    for ox, title, ok in [(230, 'stopped where the edge crosses the line: a corner is left', False),
                          (640, 'run past the edge: clean', True)]:
        f = frame(4.0, 4.0, ox, 280)
        s.poly([f(*p) for p in slope], fill=REDF, stroke=RED, width=1.6)
        s.line(*f(0, -3), *f(0, 66), GREEN, 1.2, '5,4')
        mid = 20.0
        if not ok:
            s.poly([f(-w / 2, mid), f(w / 2, mid), f(w / 2, 40), f(-w / 2, 40)], 'white', INK, 1, '3,2')
            s.poly([f(-w / 2, 40), f(-w / 2, 40 + k * w / 2), f(0, 40)], '#e88', RED, 1.6)
            x, y = f(-w / 2, 40 + k * w / 2)
            s.line(x - 70, y - 30, x - 4, y - 2, RED, 1, arrow=True)
            s.text(x - 72, y - 34, 'this corner stays and hits B', 12, 'end' if False else 'middle', RED)
        else:
            s.poly([f(-w / 2, mid), f(w / 2, mid), f(w / 2, 62), f(-w / 2, 62)], 'white', INK, 1, '3,2')
            x, y = f(w / 2, 58)
            s.text(x + 8, y, 'to halfway to the next material', 12, color=GREEN)
            s.text(x + 8, y + 16, 'along the line, or past the part', 12, color=GREEN)
        s.text(ox, 306, title, 12, 'middle', RED if not ok else GREEN)
    s.save('fig07_width_slope.svg')


# ---------------------------------------------------------------------------------------------
def fig8():
    """Real parts: the table, A2 (through two legs) turned over where it crosses B3 and B4."""
    d = json.load(open(os.path.join(HERE, 't.json')))
    P = {p['label']: p for p in d['pieces']}
    s = Svg(960, 475)
    s.text(20, 24, 'Gap 4: a notch can break a part; first move the notch bottom, then turn it over (real output, table, 15 mm grid)', 13, weight='bold')
    def draw(p, f, col, fill):
        dd = ''
        for ring in p['cut']:
            dd += 'M' + ' L'.join(f'{f(*q)[0]:.1f},{f(*q)[1]:.1f}' for q in ring) + ' Z '
        s.path(dd, fill, col, 1.3)
    fa = frame(2.9, 2.9, 220, 400)
    draw(P['A2'], fa, RED, REDF)
    for b in ('B3', 'B4'):
        y = P[b]['pos']
        s.line(*fa(y, -4), *fa(y, 95), GREEN, 1.2, '5,4')
        x, yy = fa(y, 98)
        s.text(x, yy, b, 11, 'middle', BLUE)
    s.text(40, 56, 'A2 (x = -52.5): table top and a leg; B3 and B4 run along the leg\u2019s sides', 12, color=RED)
    x, yy = fa(-7.5, 20)
    s.line(x - 90, yy, x - 4, yy, RED, 1, arrow=True)
    s.text(x - 94, yy + 4, 'turned notch', 12, 'end', RED)
    s.text(x - 94, yy + 20, '(from the bottom)', 12, 'end', RED)
    fb = frame(2.0, 2.0, 720, 400)
    draw(P['B3'], fb, BLUE, BLUEF)
    s.line(*fb(P['A2']['pos'], -4), *fb(P['A2']['pos'], 140), GREEN, 1.2, '5,4')
    x, yy = fb(P['A2']['pos'], 143)
    s.text(x, yy, 'A2', 11, 'middle', RED)
    s.text(560, 56, 'B3 (y = -7.5)', 12, color=BLUE)
    s.text(20, 442, 'Notched from the middle up, A2 would lose its table-top ends (the notch runs through the top next to the leg). So those two', 12)
    s.text(20, 460, 'notches are turned over: A2 is notched from the bottom, B3 and B4 from the top, and A2 goes in after them (see the order note).', 12)
    s.save('fig08_turn_to_keep_whole.svg')


# ---------------------------------------------------------------------------------------------
def fig9():
    s = Svg(900, 580)
    s.text(20, 24, 'The complete algorithm', 14, weight='bold')
    steps = [
        ('1', 'Section', 'Cut the body with every A and B plane; clean each section (0.4 mm opening); split it into areas.'),
        ('2', 'Imprint', 'For each A slice x B slice, the line L where their planes meet.'),
        ('3', 'Segments', 'Along L, the stretches where an A area and a B area both have material (both read the body along L).'),
        ('4', 'Middles', 'Each segment: notch bottom h = its middle; A keeps below h, B above (A notched from the top).'),
        ('5', 'Check line', 'Every A area against every B area on L: one wholly below the other? If not, turn segments over'),
        ('', '', 'one at a time, fewest first. If none works: one height H for the whole line.'),
        ('6', 'Check order', 'Parts go in one by one, lowered from above: a part goes in after every part below it on a line.'),
        ('', '', 'If those "below" links go round in a circle, the lines that reverse the usual order get one H.'),
        ('7', 'Cut', 'Each notch: width t + clearance - kerf, centred on L, from h to halfway to the next material.'),
        ('', '', 'If it would break a part: move h along the segment (both notches move together), else turn it over.'),
        ('8', 'Mark', 'Engrave the partner name just past each notch bottom, on each part.'),
        ('9', 'Order', 'If the usual order (all A, then all B) jams, write the order that works in ASSEMBLY NOTES.'),
        ('10', 'Nest + export', 'Lay the parts on sheets and write the DXF (unchanged).'),
    ]
    y = 56
    for n, t, d in steps:
        if n:
            s.rect(20, y - 16, 34, 26, '#eef5ef', GREEN, 1.2)
            s.text(37, y + 2, n, 13, 'middle', GREEN, 'bold')
            s.text(66, y + 2, t, 13, weight='bold')
        s.text(180, y + 2, d, 12)
        y += 36 if n == '' or True else 0
    s.text(20, y + 10, 'Steps 1, 2, 4 and the middle notches are the proposed algorithm. 3, 5, 6, 7 (width, overshoot, moving or turning) and 9 fill its gaps.', 12, color=GREY)
    s.save('fig09_steps.svg')


fig1(); fig2(); fig3(); fig4(); fig5(); fig6(); fig7(); fig8(); fig9()
print('ok')
