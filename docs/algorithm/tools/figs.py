"""Figures for the Laser Slicer algorithm document, drawn from the engine's own output
(figdata.json, written by `cargo run --example figdata`). Run: python3 figs.py"""
import json, math, os

D = json.load(open(os.path.join(os.path.dirname(__file__), 'figdata.json')))
OUT = os.path.join(os.path.dirname(__file__), '..', 'figures')
os.makedirs(OUT, exist_ok=True)

INK, MUTED, FAINT = '#1f2328', '#59636e', '#d0d7de'
RED, BLUE, GREEN, ORANGE, PURPLE = '#cf222e', '#0969da', '#1a7f37', '#bc4c00', '#8250df'
FILL_A, FILL_B, FILL_G = '#ffebe9', '#ddf4ff', '#dafbe1'


class Fig:
    """An SVG canvas with a world window: x right, y up, uniform scale."""

    def __init__(self, w, h):
        self.w, self.h, self.items, self.defs = w, h, [], set()

    def view(self, x0, y0, x1, y1, box):
        """Map world [x0,x1]x[y0,y1] into pixel box (bx, by, bw, bh), keeping aspect."""
        bx, by, bw, bh = box
        s = min(bw / (x1 - x0), bh / (y1 - y0))
        ox = bx + (bw - s * (x1 - x0)) / 2 - s * x0
        oy = by + (bh - s * (y1 - y0)) / 2 + s * y1
        return View(self, s, ox, oy)

    def add(self, s):
        self.items.append(s)

    def text(self, x, y, s, size=13, color=INK, anchor='start', weight='normal', italic=False):
        st = ' font-style="italic"' if italic else ''
        s = str(s).replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')
        for k, d in (('₁', '1'), ('₂', '2'), ('₃', '3')):
            s = s.replace(k, d)
        self.add(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{color}" text-anchor="{anchor}" font-weight="{weight}"{st}>{s}</text>')

    def line(self, x1, y1, x2, y2, color=INK, w=1.2, dash=None, arrow=False):
        d = f' stroke-dasharray="{dash}"' if dash else ''
        a = ''
        if arrow:
            self.defs.add(color)
            a = f' marker-end="url(#ar{color[1:]})"'
        self.add(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{color}" stroke-width="{w}"{d}{a}/>')

    def rect(self, x, y, w, h, fill='none', stroke=INK, sw=1.2, rx=0, dash=None):
        d = f' stroke-dasharray="{dash}"' if dash else ''
        self.add(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{rx}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"{d}/>')

    def circle(self, x, y, r, fill=INK, stroke='none', sw=1):
        self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>')

    def save(self, name):
        markers = ''.join(
            f'<marker id="ar{c[1:]}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
            f'<path d="M0,0 L10,5 L0,10 z" fill="{c}"/></marker>' for c in sorted(self.defs))
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" width="{self.w}" height="{self.h}" '
               f'font-family="Helvetica, Arial, sans-serif">\n<defs>{markers}</defs>\n'
               f'<rect width="100%" height="100%" fill="white"/>\n' + '\n'.join(self.items) + '\n</svg>\n')
        open(os.path.join(OUT, name), 'w').write(svg)


class View:
    def __init__(self, fig, s, ox, oy):
        self.f, self.s, self.ox, self.oy = fig, s, ox, oy

    def p(self, x, y):
        return self.ox + self.s * x, self.oy - self.s * y

    def path(self, rings, fill='none', stroke=INK, sw=1.2, closed=True, dash=None, opacity=1.0, evenodd=True):
        d = ''
        for r in rings:
            for k, (x, y) in enumerate(r):
                X, Y = self.p(x, y)
                d += f'{"M" if k == 0 else "L"}{X:.2f},{Y:.2f} '
            if closed:
                d += 'Z '
        da = f' stroke-dasharray="{dash}"' if dash else ''
        fr = ' fill-rule="evenodd"' if evenodd else ''
        self.f.add(f'<path d="{d}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="{sw}"{da}{fr} stroke-linejoin="round"/>')

    def line(self, a, b, **k):
        (x1, y1), (x2, y2) = self.p(*a), self.p(*b)
        self.f.line(x1, y1, x2, y2, **k)

    def text(self, x, y, s, dx=0, dy=0, **k):
        X, Y = self.p(x, y)
        self.f.text(X + dx, Y + dy, s, **k)

    def dot(self, x, y, r=3, **k):
        X, Y = self.p(x, y)
        self.f.circle(X, Y, r, **k)

    def rect(self, lo, hi, **k):
        X0, Y1 = self.p(lo[0], hi[1])
        X1, Y0 = self.p(hi[0], lo[1])
        self.f.rect(X0, Y1, X1 - X0, Y0 - Y1, **k)


def bbox(rings):
    xs = [p[0] for r in rings for p in r]
    ys = [p[1] for r in rings for p in r]
    return min(xs), min(ys), max(xs), max(ys)


def caption(f, s, y=None):
    f.text(f.w / 2, y if y else f.h - 12, s, size=12, color=MUTED, anchor='middle', italic=True)


def box(f, x, y, w, h, title, sub, color):
    f.rect(x, y, w, h, fill='white', stroke=color, sw=1.6, rx=8)
    f.text(x + w / 2, y + 22, title, size=13, anchor='middle', weight='bold', color=color)
    for k, s in enumerate(sub):
        f.text(x + w / 2, y + 40 + 15 * k, s, size=11, anchor='middle', color=MUTED)


# ---------------------------------------------------------------- 1. pipeline
def fig_pipeline():
    f = Fig(940, 330)
    steps = [
        ('1 Read', ['document.inspect', 'model.mesh'], INK),
        ('2 Frame', ['up direction,', 'grid rotation, scale'], INK),
        ('3 Section', ['mesh cut by plane →', 'closed loops → regions'], BLUE),
        ('4 Slots', ['line intervals →', 'split → cut strips'], RED),
        ('5 Clean', ['opening 0.4 mm,', 'crumbs, simplify'], GREEN),
        ('6 Label', ['part name,', 'partner marks'], PURPLE),
    ]
    x = 20
    for k, (t, sub, c) in enumerate(steps):
        box(f, x, 40, 135, 78, t, sub, c)
        if k < len(steps) - 1:
            f.line(x + 137, 79, x + 153, 79, color=MUTED, w=1.5, arrow=True)
        x += 155
    # two outputs
    f.line(20 + 5 * 155 + 67, 120, 300, 180, color=MUTED, w=1.5, arrow=True)
    f.line(20 + 5 * 155 + 67, 120, 640, 180, color=MUTED, w=1.5, arrow=True)
    box(f, 170, 182, 260, 92, 'Run: files', ['7 nest on sheets (shelf packing)', '8 DXF R12 per sheet, guide, README;', '   STL per part (kerf 0)'], ORANGE)
    box(f, 510, 182, 260, 92, 'Preview / keep plates (command)', ['9 back to the body frame,', 'one sketch + lines + extrude', 'per slice, in a new part'], ORANGE)
    f.text(470, 26, 'Styles: interlocked (A/B slices) · stacked (layers L) · radial (fins R + rings H)', size=12, anchor='middle', color=MUTED)
    caption(f, 'Figure 1. The pipeline. Steps 1–6 are shared by the files Run writes and the live preview.', 310)
    f.save('fig01_pipeline.svg')


# ---------------------------------------------------------------- 2. frame
def fig_frame():
    f = Fig(860, 360)
    # oblique projection of 3D
    def P(v, c=(210, 230), s=120):
        x, y, z = v
        return c[0] + s * (x - 0.45 * y), c[1] - s * (z + 0.3 * y) + 0 * 0

    def arrow3(v, color, label, c=(210, 230)):
        X0, Y0 = P((0, 0, 0), c)
        X1, Y1 = P(v, c)
        f.line(X0, Y0, X1, Y1, color=color, w=2.2, arrow=True)
        f.text(X1 + 6, Y1 - 4, label, size=14, color=color, weight='bold')

    c = (190, 245)
    for v, lab in (((1, 0, 0), 'X'), ((0, 1, 0), 'Y'), ((0, 0, 1), 'Z')):
        arrow3(tuple(0.9 * a for a in v), FAINT, lab, c)
    tilt, az = math.radians(35), math.radians(30)
    up = (math.sin(tilt) * math.cos(az), math.sin(tilt) * math.sin(az), math.cos(tilt))
    arrow3(up, RED, 'e₃ (up)', c)
    # tilt arc in the plane of Z and up
    pts = []
    for k in range(21):
        t = tilt * k / 20
        v = (0.45 * math.sin(t) * math.cos(az), 0.45 * math.sin(t) * math.sin(az), 0.45 * math.cos(t))
        pts.append(P(v, c))
    f.add('<polyline points="' + ' '.join(f'{x:.1f},{y:.1f}' for x, y in pts) + f'" fill="none" stroke="{RED}" stroke-width="1"/>')
    X, Y = pts[10]
    f.text(X + 4, Y - 6, 'tilt', size=12, color=RED)
    # azimuth arc in XY
    pts = [P((0.35 * math.cos(az * k / 20), 0.35 * math.sin(az * k / 20), 0), c) for k in range(21)]
    f.add('<polyline points="' + ' '.join(f'{x:.1f},{y:.1f}' for x, y in pts) + f'" fill="none" stroke="{ORANGE}" stroke-width="1"/>')
    X, Y = pts[12]
    f.text(X + 2, Y + 16, 'towards', size=12, color=ORANGE)
    # projection of up into XY (dashed)
    X0, Y0 = P((0, 0, 0), c)
    X1, Y1 = P((up[0], up[1], 0), c)
    f.line(X0, Y0, X1, Y1, color=ORANGE, w=1, dash='4 3')
    X2, Y2 = P(up, c)
    f.line(X1, Y1, X2, Y2, color=MUTED, w=0.8, dash='2 3')
    f.text(190, 340, 'Up direction from two angles', size=13, anchor='middle', weight='bold')

    # right: frame in the plane perpendicular to up, grid rotation
    ox, oy, s = 620, 190, 120
    f.add(f'<circle cx="{ox}" cy="{oy}" r="{s}" fill="#f6f8fa" stroke="{FAINT}"/>')
    f.text(ox + s - 4, oy + s - 8, 'plane perpendicular to e₃', size=11, color=MUTED, anchor='end')
    g = math.radians(25)
    for (ang, col, lab) in ((0, FAINT, 'r (least-aligned axis, projected)'), (math.pi / 2, FAINT, '')):
        f.line(ox, oy, ox + 0.9 * s * math.cos(ang), oy - 0.9 * s * math.sin(ang), color='#afb8c1', w=1, dash='4 3')
    f.text(ox + 0.92 * s, oy + 16, 'r', size=12, color=MUTED)
    for (ang, col, lab) in ((g, BLUE, 'e₁  (A slices spaced along it)'), (g + math.pi / 2, GREEN, 'e₂  (B slices)')):
        f.line(ox, oy, ox + 0.95 * s * math.cos(ang), oy - 0.95 * s * math.sin(ang), color=col, w=2.2, arrow=True)
    f.text(ox + 0.98 * s * math.cos(g) + 4, oy - 0.98 * s * math.sin(g), 'e₁', size=14, color=BLUE, weight='bold')
    f.text(ox + 0.98 * s * math.cos(g + math.pi / 2) - 22, oy - 0.98 * s * math.sin(g + math.pi / 2) - 4, 'e₂', size=14, color=GREEN, weight='bold')
    pts = [(ox + 0.45 * s * math.cos(g * k / 16), oy - 0.45 * s * math.sin(g * k / 16)) for k in range(17)]
    f.add('<polyline points="' + ' '.join(f'{x:.1f},{y:.1f}' for x, y in pts) + f'" fill="none" stroke="{PURPLE}" stroke-width="1.2"/>')
    f.text(ox + 0.5 * s, oy - 18, 'grid rotation g', size=12, color=PURPLE)
    f.circle(ox, oy, 4, fill=RED)
    f.text(ox - 8, oy + 18, 'e₃ out of page', size=11, color=RED, anchor='end')
    f.text(620, 340, 'Grid rotation about the up direction', size=13, anchor='middle', weight='bold')
    caption(f, 'Figure 2. The slicing frame (e₁, e₂, e₃). Every point is mapped to (e₁·p, e₂·p, e₃·p) before slicing.', 360)
    f.h = 375
    f.save('fig02_frame.svg')


# ---------------------------------------------------------------- 3. triangle / plane
def fig_triangle():
    f = Fig(900, 360)
    v = f.view(-0.4, -0.5, 7.4, 3.6, (20, 20, 860, 290))
    verts = {0: (0, 0), 1: (2, 3), 2: (3.5, 0.3), 3: (5, 3.1), 4: (6.8, 0.2), 5: (1.2, 0.2)}
    tris = [(0, 5, 1), (5, 2, 1), (1, 2, 3), (2, 4, 3)]
    c = 1.4
    for t in tris:
        v.path([[verts[i] for i in t]], fill='#f6f8fa', stroke='#8c959f', sw=1)
    v.line((-0.3, c), (7.3, c), color=BLUE, w=2)
    v.text(-0.3, c, 'plane  e·p = c', dx=0, dy=-8, size=12, color=BLUE)
    for i, (x, y) in verts.items():
        above = y - c >= 0
        v.dot(x, y, 5, fill=RED if above else INK)
        v.text(x, y, f'v{i}', dx=8, dy=(-6 if above else 16), size=12, color=RED if above else INK)
    # crossing points on edges with a sign change, named by sorted edge
    edges = set()
    for t in tris:
        for e in range(3):
            a, b = t[e], t[(e + 1) % 3]
            if (verts[a][1] >= c) != (verts[b][1] >= c):
                edges.add(tuple(sorted((a, b))))
    pts = {}
    for a, b in edges:
        (x1, y1), (x2, y2) = verts[a], verts[b]
        s = (c - y1) / (y2 - y1)
        pts[(a, b)] = (x1 + s * (x2 - x1), c)
    for t in tris:
        ends = []
        for e in range(3):
            k = tuple(sorted((t[e], t[(e + 1) % 3])))
            if k in pts:
                ends.append(pts[k])
        if len(ends) == 2:
            v.line(ends[0], ends[1], color=ORANGE, w=3.5)
    for k, (x, y) in sorted(pts.items(), key=lambda kv: kv[1][0]):
        v.dot(x, y, 5, fill='white', stroke=ORANGE, sw=2)
        v.text(x, y, f'({k[0]},{k[1]})', dx=-14, dy=-10, size=11, color=ORANGE)
    f.circle(36, 314, 5, fill=RED)
    f.text(48, 318, 'above or on the plane (e·p − c ≥ 0)', size=12, color=RED)
    f.circle(336, 314, 5, fill=INK)
    f.text(348, 318, 'below', size=12, color=INK)
    f.circle(436, 314, 5, fill='white', stroke=ORANGE, sw=2)
    f.text(448, 318, 'crossing point, named by its edge (i, j), i < j', size=12, color=ORANGE)
    caption(f, 'Figure 3. Each triangle with vertices on both sides gives one segment between two edge points.', 348)
    caption(f, 'Neighbouring triangles name the shared point the same way, so the segments chain into closed loops.', 364)
    f.h = 378
    f.save('fig03_triangle_plane.svg')


# ---------------------------------------------------------------- 4. even-odd nesting
def fig_evenodd():
    f = Fig(900, 370)
    rings = D['torus_z0']
    x0, y0, x1, y1 = bbox(rings)
    v = f.view(x0 - 8, y0 - 8, x1 + 8, y1 + 8, (20, 30, 400, 290))
    v.path(rings, fill=FILL_B, stroke=BLUE, sw=1.5)
    outer = max(rings, key=lambda r: abs(sum(r[i][0] * r[(i + 1) % len(r)][1] - r[(i + 1) % len(r)][0] * r[i][1] for i in range(len(r)))))
    inner = [r for r in rings if r is not outer][0]
    v.path([outer], stroke=INK, sw=2.2)
    v.path([inner], stroke=RED, sw=2.2)
    v.text(0, y1, 'depth 0 → outline', dx=-60, dy=-6, size=12, color=INK)
    v.text(0, 0, 'depth 1 → hole', dx=-44, dy=4, size=12, color=RED)
    f.text(220, 340, 'Torus cut through its middle', size=13, anchor='middle', weight='bold')
    # right: nesting rule with three rings, probe and ray
    v2 = f.view(0, 0, 10, 7, (470, 30, 400, 290))
    A = [(0, 0), (10, 0), (10, 7), (0, 7)]
    B = [(1.5, 1.2), (7.2, 1.2), (7.2, 5.8), (1.5, 5.8)]
    C = [(3, 2.5), (5.6, 2.5), (5.6, 4.5), (3, 4.5)]
    v2.path([A, B, C], fill=FILL_A, stroke='none')
    v2.path([A], stroke=INK, sw=2)
    v2.path([B], stroke=RED, sw=2)
    v2.path([C], stroke=GREEN, sw=2)
    v2.text(8.6, 6.4, 'A: depth 0', size=12, color=INK)
    v2.text(1.7, 5.3, 'B inside A: depth 1, hole', size=12, color=RED)
    v2.text(3.15, 3.4, 'C: depth 2', size=12, color=GREEN)
    v2.text(3.15, 2.85, 'island', size=12, color=GREEN)
    # probe on C's first edge, ray to the right
    v2.dot(4.3, 2.5, 4, fill=PURPLE)
    v2.line((4.3, 2.5), (10.6, 2.5), color=PURPLE, w=1.2, dash='5 3', arrow=True)
    for x in (7.2, 10):
        v2.dot(x, 2.5, 3.5, fill='white', stroke=PURPLE, sw=1.5)
    v2.text(5.7, 1.75, '2 crossings: C is inside B and A', size=11, color=PURPLE)
    f.text(670, 340, 'Nesting: sort by area, parent = smallest ring containing it', size=13, anchor='middle', weight='bold')
    caption(f, 'Figure 4. Loops become regions by even-odd depth: even = outline, odd = hole of its parent.', 362)
    f.h = 375
    f.save('fig04_evenodd.svg')


# ---------------------------------------------------------------- 5. slice positions
def fig_positions():
    f = Fig(900, 380)
    I = D['interlock']
    (lo, hi) = I['bbox']
    v = f.view(lo[0] - 25, lo[1] - 30, hi[0] + 25, hi[1] + 18, (20, 20, 520, 320))
    circ = [(60 * math.cos(2 * math.pi * k / 96), 60 * math.sin(2 * math.pi * k / 96)) for k in range(96)]
    v.path([circ], fill='#f6f8fa', stroke=MUTED)
    v.rect((lo[0], lo[1]), (hi[0], hi[1]), stroke=FAINT, dash='4 3')
    for s in I['all_slices']:
        if s['family'] == 'A':
            v.line((s['pos'], s['extent'][0]), (s['pos'], s['extent'][1]), color=RED, w=2)
            v.text(s['pos'], hi[1], f"A{I['xs'].index(s['pos']) + 1}", dx=-8, dy=-6, size=11, color=RED)
        else:
            v.line((s['extent'][0], s['pos']), (s['extent'][1], s['pos']), color=BLUE, w=2)
            v.text(lo[0], s['pos'], f"B{I['ys'].index(s['pos']) + 1}", dx=-22, dy=4, size=11, color=BLUE)
    # spacing and margin dims along the bottom
    yb = lo[1] - 14
    v.line((lo[0], yb), (I['xs'][0], yb), color=ORANGE, w=1.2)
    v.text((lo[0] + I['xs'][0]) / 2, yb, 'm', dx=-4, dy=14, size=12, color=ORANGE)
    v.line((I['xs'][0], yb), (I['xs'][1], yb), color=INK, w=1.2)
    v.text((I['xs'][0] + I['xs'][1]) / 2, yb, 's', dx=-3, dy=14, size=12)
    v.line((I['xs'][-1], yb), (hi[0], yb), color=ORANGE, w=1.2)
    v.text((I['xs'][-1] + hi[0]) / 2, yb, 'm', dx=-4, dy=14, size=12, color=ORANGE)
    for x in (lo[0], I['xs'][0], I['xs'][1], I['xs'][-1], hi[0]):
        v.line((x, yb - 3), (x, yb + 3), color=INK, w=1)
    f.text(600, 70, 'Span L = 120 mm, spacing s = 20 mm', size=13)
    f.text(600, 100, 'n = floor(L / s) = 6 slices', size=13)
    f.text(600, 130, 'first at lo + (L − (n−1)s)/2', size=13)
    f.text(600, 152, '   = −60 + 10 = −50', size=13, color=MUTED)
    f.text(600, 182, 'so the margins m are equal (10 mm)', size=13)
    f.text(600, 222, 'Above 150 slices, s is widened', size=13, color=MUTED)
    f.text(600, 242, 'to L/150 and a warning is given.', size=13, color=MUTED)
    caption(f, 'Figure 5. Interlocked slice planes on a Ø120 sphere, seen from above. Each line is drawn only where its section has material.', 372)
    f.h = 385
    f.save('fig05_positions.svg')


# ---------------------------------------------------------------- 6. crossing intervals and split height
def fig_crossing():
    I = D['interlock']
    f = Fig(940, 430)
    i, j = I['i'], I['j']
    x, y = I['xs'][i], I['ys'][j]
    zs = (I['common'][0][0] + I['common'][0][1]) / 2
    for k, (sec, fam, u0, iv, lab, fill, col, other) in enumerate((
            (I['secA'], 'A', y, I['ia'], f'A{i+1}: plane x = {x:g}, drawn as (y, z)', FILL_A, RED, f'line y = {y:g} (B{j+1})'),
            (I['secB'], 'B', x, I['ib'], f'B{j+1}: plane y = {y:g}, drawn as (x, z)', FILL_B, BLUE, f'line x = {x:g} (A{i+1})'))):
        x0, y0, x1, y1 = bbox(sec)
        v = f.view(x0 - 12, y0 - 12, x1 + 12, y1 + 12, (20 + 460 * k, 40, 420, 300))
        v.path(sec, fill=fill, stroke=col, sw=1.6)
        v.line((u0, y0 - 10), (u0, y1 + 10), color=PURPLE, w=1.5, dash='6 4')
        v.text(u0, y1 + 10, other, dx=6, dy=4, size=11, color=PURPLE)
        for a, b in iv:
            v.line((u0, a), (u0, b), color=PURPLE, w=4)
            v.dot(u0, a, 4, fill=PURPLE)
            v.dot(u0, b, 4, fill=PURPLE)
        v.line((x0 - 10, zs), (x1 + 10, zs), color=ORANGE, w=1.2, dash='3 3')
        v.text(x0 - 10, zs, 'z_s', dx=0, dy=-6, size=12, color=ORANGE, weight='bold')
        f.text(230 + 460 * k, 30, lab, size=13, anchor='middle', weight='bold', color=col)
    f.text(470, 372, f'Material along the crossing line: A{i+1} has [{I["ia"][0][0]:.1f}, {I["ia"][0][1]:.1f}], '
                     f'B{j+1} has [{I["ib"][0][0]:.1f}, {I["ib"][0][1]:.1f}] → common [{I["common"][0][0]:.1f}, {I["common"][0][1]:.1f}]',
           size=12, anchor='middle')
    f.text(470, 392, f'split height z_s = middle of the longest common interval = {zs:.1f}', size=12, anchor='middle', color=ORANGE)
    caption(f, 'Figure 6. Where two slices cross, both sections are cut by the vertical crossing line (purple). '
               'Their intervals are intersected and the split height is the middle.', 420)
    f.save('fig06_crossing.svg')


# ---------------------------------------------------------------- 7. slots on real parts
def fig_slots():
    I = D['interlock']
    f = Fig(940, 440)
    i, j = I['i'], I['j']
    zs = (I['common'][0][0] + I['common'][0][1]) / 2
    for k, (P, col, fill, u0, msg) in enumerate(((I['A'][0], RED, FILL_A, I['ys'][j], 'notched from the top, down to z_s'),
                                                  (I['B'][0], BLUE, FILL_B, I['xs'][i], 'notched from the bottom, up to z_s'))):
        x0, y0, x1, y1 = bbox(P['cut'])
        v = f.view(x0 - 8, y0 - 14, x1 + 8, y1 + 10, (20 + 460 * k, 40, 420, 320))
        v.path(P['cut'], fill=fill, stroke=col, sw=1.5)
        v.path(P['engrave'], stroke=BLUE if col == RED else RED, sw=0.9, closed=False)
        v.line((x0 - 6, zs), (x1 + 6, zs), color=ORANGE, w=1, dash='3 3')
        # the highlighted crossing
        w = I['w']
        if k == 0:
            v.rect((u0 - w / 2, zs), (u0 + w / 2, y1 + 2), stroke=PURPLE, sw=1.8, dash='4 2')
            v.text(u0 + w / 2, (y1 + zs) / 2, f'B{j+1}', dx=6, size=12, color=PURPLE, weight='bold')
        else:
            v.rect((u0 - w / 2, y0 - 2), (u0 + w / 2, zs), stroke=PURPLE, sw=1.8, dash='4 2')
            v.text(u0 + w / 2, (y0 + zs) / 2, f'A{i+1}', dx=6, size=12, color=PURPLE, weight='bold')
        f.text(230 + 460 * k, 30, f"{P['label']}: {msg}", size=13, anchor='middle', weight='bold', color=col)
    f.text(470, 392, f'Every slot is a strip of width w = t + c − k = 3 + 0.05 − 0.10 = {I["w"]:.2f} mm, centred on the crossing line.', size=12, anchor='middle')
    f.text(470, 410, 'Blue / red strokes are the engraved labels: the part name, and the partner\'s name past each slot\'s closed end.', size=12, anchor='middle', color=MUTED)
    caption(f, 'Figure 7. The real parts the engine cut, before nesting (y and z in mm).', 432)
    f.h = 445
    f.save('fig07_slots.svg')


# ---------------------------------------------------------------- 8. assembly (iso)
def iso(p):
    x, y, z = p
    return (x - y) * math.cos(math.radians(30)), (x + y) * math.sin(math.radians(30)) + z


def draw_plates(v, plates, colorfn, view_dir=(1, 1, -0.6)):
    def depth(p):
        c = [sum(p['o'][a] + 0 for a in range(1)) for _ in range(1)]
        pts = [[p['o'][a] + u * p['x'][a] + w * p['y'][a] for a in range(3)] for r in p['rings'] for u, w in r]
        cx = sum(q[0] for q in pts) / len(pts)
        cy = sum(q[1] for q in pts) / len(pts)
        cz = sum(q[2] for q in pts) / len(pts)
        return cx + cy - 0.3 * cz
    for p in sorted(plates, key=depth):
        rings = [[iso([p['o'][a] + u * p['x'][a] + w * p['y'][a] for a in range(3)]) for u, w in r] for r in p['rings']]
        col, fill = colorfn(p)
        v.path(rings, fill=fill, stroke=col, sw=0.8, opacity=0.85)


def fig_assembly():
    f = Fig(940, 420)
    # left: one crossing, two square plates with exaggerated slots, A lifted above its place
    H, U, S = 40.0, 30.0, 3.0   # height, half width, slot half width (exaggerated)

    def plate(axis, lift, col, fill):
        if axis == 'B':   # plane y = 0, spans x; open from below up to H/2
            P = lambda u, z: (u, 0, z + lift)
            ring = [(-U, 0), (-S, 0), (-S, H / 2), (S, H / 2), (S, 0), (U, 0), (U, H), (-U, H)]
        else:             # plane x = 0, spans y; open from above down to H/2
            P = lambda u, z: (0, u, z + lift)
            ring = [(-U, 0), (U, 0), (U, H), (S, H), (S, H / 2), (-S, H / 2), (-S, H), (-U, H)]
        return [[iso(P(u, z)) for u, z in ring]], col, fill
    shapes = [plate('A', 0, RED, FILL_A), plate('B', 34, BLUE, FILL_B)]
    pts = [q for r, _, _ in shapes for q in r[0]]
    v = f.view(min(q[0] for q in pts) - 20, min(q[1] for q in pts) - 10, max(q[0] for q in pts) + 60, max(q[1] for q in pts) + 40, (10, 30, 440, 340))
    for r, col, fill in shapes:
        v.path(r, fill=fill, stroke=col, sw=1.6, opacity=0.92)
    X, Y = v.p(*iso((0, 0, 34 + H + 34)))
    X2, Y2 = v.p(*iso((0, 0, 34 + H + 6)))
    f.line(X, Y, X2, Y2, color=BLUE, w=2, arrow=True)
    f.text(X + 10, Y + 6, 'B is lowered on from above', size=12, color=BLUE)
    xb, yb = v.p(*iso((0, U, 0)))
    f.text(xb + 8, yb + 16, 'A stands first', size=12, color=RED)
    f.text(225, 395, 'One crossing: complementary slots (slot width exaggerated)', size=13, anchor='middle', weight='bold')
    # right: the whole sphere's plates from the preview
    pl = D['plates_interlock']
    allp = [iso([p['o'][a] + u * p['x'][a] + w * p['y'][a] for a in range(3)]) for p in pl for r in p['rings'] for u, w in r]
    xs = [q[0] for q in allp]
    ys = [q[1] for q in allp]
    v2 = f.view(min(xs), min(ys), max(xs), max(ys), (500, 30, 420, 340))
    draw_plates(v2, pl, lambda p: (RED, FILL_A) if 'Slice A' in p['name'] else (BLUE, FILL_B))
    f.text(710, 395, 'All 12 plates of the Ø120 sphere, assembled', size=13, anchor='middle', weight='bold')
    caption(f, 'Figure 8. A is open above z_s, B below, so no material is shared and every B slides down over the row of A.', 414)
    f.save('fig08_assembly.svg')


# ---------------------------------------------------------------- 9. kerf
def fig_kerf():
    f = Fig(900, 300)
    v = f.view(-14, -2, 14, 13, (40, 20, 520, 230))
    t, c, k = 3.0, 0.05, 0.10
    w = t + c - k
    # part with slot drawn (w) and burnt kerf band (k/2 each side), exaggerated k for visibility
    K = 0.9
    W = 3.0
    v.path([[(-13, 0), (-W / 2, 0), (-W / 2, 9), (W / 2, 9), (W / 2, 0), (13, 0), (13, 12), (-13, 12)]], fill=FILL_A, stroke=RED, sw=1.5)
    v.rect((-W / 2 - K / 2, -1), (-W / 2 + K / 2, 9 + K / 2), fill='#ffd8b5', stroke='none')
    v.rect((W / 2 - K / 2, -1), (W / 2 + K / 2, 9 + K / 2), fill='#ffd8b5', stroke='none')
    v.line((-W / 2, 0), (-W / 2, 9), color=RED, w=1.5)
    v.line((W / 2, 0), (W / 2, 9), color=RED, w=1.5)
    v.line((-W / 2, 10.5), (W / 2, 10.5), color=INK, w=1)
    v.text(0, 10.5, 'w (drawn)', dx=-28, dy=-6, size=12)
    v.line((-W / 2 - K / 2, -1.6), (W / 2 + K / 2, -1.6), color=ORANGE, w=1)
    v.text(0, -1.6, 'w + k (as cut)', dx=-40, dy=16, size=12, color=ORANGE)
    f.text(600, 70, 'drawn slot   w = t + c − k', size=14, weight='bold')
    f.text(600, 100, 't = 3.00  material thickness', size=13)
    f.text(600, 122, 'c = 0.05  clearance (fit)', size=13)
    f.text(600, 144, 'k = 0.10  kerf (beam width)', size=13)
    f.text(600, 176, '→ drawn w = 2.95 mm', size=13, color=RED)
    f.text(600, 198, '→ cut w + k = 3.05 mm = t + c', size=13, color=ORANGE)
    f.text(600, 230, 'The beam (orange) removes k/2 on each', size=12, color=MUTED)
    f.text(600, 248, 'side of the line, so the slot comes out', size=12, color=MUTED)
    f.text(600, 266, 'exactly t + c wide. Dowel holes: d − k.', size=12, color=MUTED)
    caption(f, 'Figure 9. Kerf compensation (kerf drawn exaggerated). Outlines are not offset: only slots and holes, where fit matters.', 292)
    f.save('fig09_kerf.svg')


# ---------------------------------------------------------------- 10. radial
def fig_radial():
    R = D['radial']
    f = Fig(960, 470)
    c = R['axis']
    # top view: ring outlines and fins
    outl = [r for rs in R['ring_outlines'] for r in rs]
    x0, y0, x1, y1 = bbox(outl)
    v = f.view(x0 - 14, y0 - 14, x1 + 14, y1 + 14, (10, 40, 330, 330))
    for rs in R['ring_outlines']:
        v.path(rs, stroke=BLUE, sw=1, opacity=1)
    for s in R['slices']:
        if s['family'] != 'R':
            continue
        a = math.radians(s['pos'])
        p0 = (c[0] + s['extent'][0] * math.cos(a), c[1] + s['extent'][0] * math.sin(a))
        p1 = (c[0] + s['extent'][1] * math.cos(a), c[1] + s['extent'][1] * math.sin(a))
        v.line(p0, p1, color=RED, w=2.2)
    hub = [(c[0] + R['hub'] * math.cos(2 * math.pi * k / 40), c[1] + R['hub'] * math.sin(2 * math.pi * k / 40)) for k in range(40)]
    v.path([hub], stroke=MUTED, sw=1, dash='3 2')
    f.text(175, 30, 'Top view: 12 fins (red), ring outlines (blue)', size=13, anchor='middle', weight='bold')
    # hub geometry
    v2 = f.view(-2, -3, 16, 9, (350, 60, 250, 200))
    th = math.radians(30)
    t = R['t']
    r = R['hub']
    for a in (0, th):
        d = (math.cos(a), math.sin(a))
        n = (-d[1], d[0])
        poly = [(r * d[0] + s * n[0] * t / 2 + q * d[0], r * d[1] + s * n[1] * t / 2 + q * d[1]) for s, q in ((-1, 0), (-1, 8), (1, 8), (1, 0))]
        v2.path([poly], fill=FILL_A, stroke=RED, sw=1.2)
        v2.line((0, 0), (r * d[0], r * d[1]), color=MUTED, w=1, dash='3 2')
    v2.dot(0, 0, 3, fill=INK)
    v2.text(0, 0, 'axis', dx=-30, dy=4, size=11, color=MUTED)
    v2.text(r * 0.55, -0.9, 'r_hub', size=11, color=MUTED)
    v2.text(1.2, 0.35, '2π/n', size=11, color=PURPLE)
    f.text(475, 290, 'r_hub = t / (2 sin(π/n)) + t/2', size=13, anchor='middle', weight='bold')
    f.text(475, 310, f'= 3 / (2 sin 15°) + 1.5 = {R["hub"]:.2f} mm', size=12, anchor='middle', color=MUTED)
    f.text(475, 330, 'neighbouring fins never touch', size=12, anchor='middle', color=MUTED)
    # fin and ring parts
    fin = R['fins'][0]
    ring = R['rings'][1]
    x0, y0, x1, y1 = bbox(fin['cut'])
    v3 = f.view(x0 - 6, y0 - 6, x1 + 6, y1 + 6, (620, 40, 150, 330))
    v3.path(fin['cut'], fill=FILL_A, stroke=RED, sw=1.3)
    v3.path(fin['engrave'], stroke=BLUE, sw=0.8, closed=False)
    f.text(695, 30, f"{fin['label']}: slots open towards the axis", size=12, anchor='middle', weight='bold', color=RED)
    x0, y0, x1, y1 = bbox(ring['cut'])
    v4 = f.view(x0 - 4, y0 - 4, x1 + 4, y1 + 4, (790, 90, 160, 220))
    v4.path(ring['cut'], fill=FILL_B, stroke=BLUE, sw=1.3)
    v4.path(ring['engrave'], stroke=RED, sw=0.8, closed=False)
    f.text(870, 75, f"{ring['label']}: slots from the rim", size=12, anchor='middle', weight='bold', color=BLUE)
    f.text(480, 395, 'Fin i is the half-plane at angle 2πi/n + g from the hub outward; ring k is the section at height z_k.', size=12, anchor='middle')
    f.text(480, 413, 'Along each fin–ring line: common interval → split radius r_s. The fin is cut for r < r_s, the ring for r > r_s.', size=12, anchor='middle')
    caption(f, 'Figure 10. Radial fins and rings on the Ø120 sphere (12 fins, rings 25 mm apart). Each fin slides onto the rings from outside.', 448)
    f.h = 460
    f.save('fig10_radial.svg')


# ---------------------------------------------------------------- 11. stacked
def fig_stacked():
    S = D['stacked']
    f = Fig(940, 420)
    lo, hi = S['bbox']
    t = 6
    v = f.view(-70, lo[2] - 6, 70, hi[2] + 6, (20, 40, 400, 320))
    circ = [(60 * math.cos(2 * math.pi * k / 96), 60 * math.sin(2 * math.pi * k / 96)) for k in range(96)]
    v.path([circ], stroke=MUTED, sw=1, dash='4 3')
    for z, rings in zip(S['z'], S['layers']):
        if not rings:
            continue
        x0, _, x1, _ = bbox(rings)
        v.rect((x0, z - t / 2), (x1, z + t / 2), fill=FILL_G, stroke=GREEN, sw=0.8)
        v.line((x0, z), (x1, z), color=GREEN, w=0.6, dash='2 2')
    v.text(62, S['z'][0], 'L1', dx=4, dy=4, size=11, color=GREEN)
    v.text(62, S['z'][-1], f"L{len(S['z'])}", dx=4, dy=4, size=11, color=GREEN)
    f.text(220, 30, 'Side view: layer k cut through its middle', size=13, anchor='middle', weight='bold')
    f.text(220, 380, 'z_k = lo + (k + ½)·t,   n = round(height / t)', size=12, anchor='middle')
    # a middle layer with holes and guide
    P = [p for p in S['pieces'] if p['label'] == 'L13'][0]
    x0, y0, x1, y1 = bbox(P['cut'])
    v2 = f.view(x0 - 6, y0 - 6, x1 + 6, y1 + 6, (480, 40, 440, 320))
    v2.path(P['cut'], fill=FILL_G, stroke=GREEN, sw=1.4)
    v2.path(P['engrave'], stroke=BLUE, sw=0.9, closed=False)
    f.text(700, 30, f"{P['label']}: dowel holes (red cut), outline of L14 engraved (blue)", size=13, anchor='middle', weight='bold')
    f.text(700, 380, 'Dowels: farthest pair of grid points ≥ d from the edge of', size=12, anchor='middle')
    f.text(700, 396, 'the region shared by every layer of ≥ 30% of the largest area.', size=12, anchor='middle')
    caption(f, 'Figure 11. Stacked layers on the Ø120 sphere, 6 mm stock, 6 mm dowels.', 414)
    f.save('fig11_stacked.svg')


# ---------------------------------------------------------------- 12. opening
def fig_opening():
    f = Fig(940, 400)
    raw = D['table_graze']
    x0, y0, x1, y1 = bbox(raw)
    v = f.view(x0 - 6, y0 - 6, x1 + 6, y1 + 6, (20, 40, 430, 280))
    v.path(raw, fill=FILL_B, stroke=BLUE, sw=1.2)
    # find the thin parts: highlight rings with tiny area
    f.text(235, 30, 'Raw section of the table at y = −10 (grazing both legs)', size=12, anchor='middle', weight='bold')
    parts = D['table_B2']
    allr = [r for p in parts for r in p['cut']]
    v2 = f.view(x0 - 6, y0 - 6, x1 + 6, y1 + 6, (490, 40, 430, 280))
    for p in parts:
        v2.path(p['cut'], fill=FILL_B, stroke=BLUE, sw=1.2)
        v2.path(p['engrave'], stroke=RED, sw=0.8, closed=False)
    f.text(705, 30, 'B2 after slots and the 0.4 mm opening', size=12, anchor='middle', weight='bold')
    f.text(470, 345, 'opening: shrink every edge in by 0.4 mm, then grow back out by 0.4 mm. It removes anything thinner than 0.8 mm,', size=12, anchor='middle')
    f.text(470, 363, 'keeps gaps (slots) and inside corners, rounds outside corners to 0.4 mm.', size=12, anchor='middle')
    caption(f, 'Figure 12. Clean-up: the hairline legs (where the plane only grazes the round legs) disappear.', 392)
    f.save('fig12_opening.svg')


# ---------------------------------------------------------------- 13. Douglas-Peucker
def fig_dp():
    f = Fig(900, 300)
    pts = [(0, 0), (1, 0.15), (2, -0.1), (3, 0.6), (4, 2.2), (5, 2.4), (6, 2.1), (7, 2.35), (8, 0.3), (9, 0.1), (10, 0)]
    v = f.view(-0.5, -0.8, 10.5, 3, (30, 30, 520, 220))
    v.path([pts], stroke=FAINT, sw=6, closed=False)
    v.path([pts], stroke=MUTED, sw=1.2, closed=False)
    for p in pts:
        v.dot(*p, 3, fill=MUTED)

    def dp(P, e):
        if len(P) < 3:
            return P
        a, b = P[0], P[-1]
        dx, dy = b[0] - a[0], b[1] - a[1]
        L = math.hypot(dx, dy)
        dmax, k = max(((abs((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / L, i) for i, p in enumerate(P[1:-1], 1)))
        if dmax <= e:
            return [a, b]
        return dp(P[:k + 1], e)[:-1] + dp(P[k:], e)
    s = dp(pts, 0.4)
    v.path([s], stroke=GREEN, sw=2.4, closed=False)
    for p in s:
        v.dot(*p, 4.5, fill=GREEN)
    v.line(pts[0], pts[-1], color=PURPLE, w=1, dash='4 3')
    v.line((5, 2.4), (5, 0), color=PURPLE, w=1, arrow=True)
    v.text(5, 1.1, 'd_max', dx=5, size=12, color=PURPLE)
    f.text(600, 70, 'Douglas–Peucker, tolerance ε:', size=13, weight='bold')
    f.text(600, 96, '1. chord from first to last point', size=12)
    f.text(600, 116, '2. farthest point: if d_max > ε keep it', size=12)
    f.text(600, 136, '   and recurse on both halves', size=12)
    f.text(600, 156, '3. else drop everything between', size=12)
    f.text(600, 190, 'Closed rings: split at the vertex', size=12, color=MUTED)
    f.text(600, 208, 'farthest from vertex 0 first.', size=12, color=MUTED)
    f.text(600, 236, 'ε = 0.02 mm (DXF), 0.05 / 0.2 mm (plates)', size=12, color=MUTED)
    caption(f, 'Figure 13. Outline simplification keeps the shape within ε of the original (shown with ε exaggerated).', 290)
    f.save('fig13_simplify.svg')


# ---------------------------------------------------------------- 14. label placement
def fig_label():
    I = D['interlock']
    P = I['A'][0]
    f = Fig(900, 400)
    rings = P['cut']
    x0, y0, x1, y1 = bbox(rings)
    v = f.view(x0 - 4, y0 - 4, x1 + 4, y1 + 4, (20, 30, 520, 330))

    def inside(p):
        c = 0
        for r in rings:
            n = len(r)
            for i in range(n):
                a, b = r[i], r[(i + 1) % n]
                if (a[1] > p[1]) != (b[1] > p[1]):
                    xx = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                    if p[0] < xx:
                        c += 1
        return c % 2 == 1

    def dist(p):
        d = 1e9
        for r in rings:
            n = len(r)
            for i in range(n):
                a, b = r[i], r[(i + 1) % n]
                dx, dy = b[0] - a[0], b[1] - a[1]
                l2 = dx * dx + dy * dy
                tt = max(0, min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) if l2 else 0
                d = min(d, math.hypot(a[0] + tt * dx - p[0], a[1] + tt * dy - p[1]))
        return d
    step = max(x1 - x0, y1 - y0) / 40
    cells = []
    yy = y0 + step / 2
    while yy < y1:
        xx = x0 + step / 2
        while xx < x1:
            if inside((xx, yy)):
                cells.append(((xx, yy), dist((xx, yy))))
            xx += step
        yy += step
    dm = max(d for _, d in cells)
    for (xx, yy), d in cells:
        g = int(255 - 150 * d / dm)
        v.rect((xx - step / 2, yy - step / 2), (xx + step / 2, yy + step / 2), fill=f'rgb({g},{g},255)', stroke='none')
    v.path(rings, stroke=RED, sw=1.4)
    v.path(P['engrave'], stroke=INK, sw=1.1, closed=False)
    best = max(cells, key=lambda c: c[1])[0]
    v.dot(*best, 4, fill=ORANGE)
    f.text(610, 70, 'Part name:', size=13, weight='bold')
    f.text(610, 94, '1. grid 40×40 over the part', size=12)
    f.text(610, 114, '2. distance to the edge (blue = far)', size=12)
    f.text(610, 134, '3. try the 60 farthest points:', size=12)
    f.text(610, 154, '   text box + 30% padding inside', size=12)
    f.text(610, 174, '   the part and clear of other text', size=12)
    f.text(610, 194, '4. none fits: shrink ×0.8, down to 2 mm', size=12)
    f.text(610, 228, 'Partner marks (0.6 × height):', size=13, weight='bold')
    f.text(610, 252, 'just past each slot\'s closed end,', size=12)
    f.text(610, 272, 'same fit test; skipped if no room', size=12)
    f.text(610, 306, 'Single-stroke font: one engraving', size=12, color=MUTED)
    f.text(610, 324, 'pass per stroke, no filling.', size=12, color=MUTED)
    caption(f, f"Figure 14. Labelling {P['label']}: the clearance map, the most open point (orange), and the engraved text.", 390)
    f.save('fig14_labels.svg')


# ---------------------------------------------------------------- 15. nesting
def fig_nest():
    N = D['nest']
    f = Fig(940, 470)
    s = N[0]
    v = f.view(0, 0, s['w'], s['h'], (20, 30, 900, 390))
    v.rect((0, 0), (s['w'], s['h']), fill='#f6f8fa', stroke=MUTED, sw=1.2)
    v.rect((5, 5), (s['w'] - 5, s['h'] - 5), stroke=FAINT, dash='4 3')
    shelves = {}
    for p in s['pieces']:
        bx0, by0, bx1, by1 = bbox(p['cut'])
        key = round(by0)
        shelves.setdefault(key, []).append(by1)
        col, fill = (RED, FILL_A) if p['label'].startswith('A') else (BLUE, FILL_B)
        v.path(p['cut'], fill=fill, stroke=col, sw=1)
        v.path(p['engrave'], stroke=INK, sw=0.6, closed=False)
        v.rect((bx0, by0), (bx1, by1), stroke=col, sw=0.5, dash='2 2')
    for y, tops in shelves.items():
        v.line((0, max(tops)), (s['w'], max(tops)), color=ORANGE, w=1, dash='6 3')
    f.text(470, 445, f'Sheet 600 × 400 mm, margin 5, gap 3 · {len(s["pieces"])} parts · orange = shelf tops', size=12, anchor='middle', color=MUTED)
    caption(f, 'Figure 15. Shelf packing: parts laid on their long side, tallest first, first shelf with room, else a new shelf or sheet.', 464)
    f.save('fig15_nest.svg')


# ---------------------------------------------------------------- 16. preview plates radial
def fig_preview():
    f = Fig(940, 400)
    pl = D['plates_radial']
    allp = [iso([p['o'][a] + u * p['x'][a] + w * p['y'][a] for a in range(3)]) for p in pl for r in p['rings'] for u, w in r]
    xs = [q[0] for q in allp]
    ys = [q[1] for q in allp]
    v = f.view(min(xs), min(ys), max(xs), max(ys), (20, 30, 420, 320))
    draw_plates(v, pl, lambda p: (RED, FILL_A) if 'Slice R' in p['name'] else (BLUE, FILL_B))
    f.text(230, 22, 'Radial plates as the preview builds them', size=13, anchor='middle', weight='bold')
    rows = [
        ('component.create', 'name "Laser slices", activate', '1'),
        ('browser.visibility', 'hide the sliced bodies', '1'),
        ('sketch.create', 'plane {origin, x_dir, y_dir}', '1 / slice'),
        ('sketch.line', 'one closed polyline per outline', '1 / ring'),
        ('solid.extrude', 'symmetric t, new body, profiles by point', '1 / slice'),
        ('component.activate.parent', '', '1'),
        ('view.fit', '', '1'),
    ]
    y = 70
    f.text(470, 50, 'Command', size=12, weight='bold')
    f.text(650, 50, 'Arguments', size=12, weight='bold')
    f.text(905, 50, 'Calls', size=12, weight='bold', anchor='end')
    for a, b, c in rows:
        f.line(470, y - 14, 910, y - 14, color=FAINT, w=0.8)
        f.text(470, y + 2, a, size=12, color=BLUE)
        f.text(650, y + 2, b, size=10.5, color=MUTED)
        f.text(905, y + 2, c, size=12, anchor='end')
        y += 30
    f.text(470, y + 10, 'plate point (u, v) → o + u·x + v·y, all mapped back by', size=12)
    f.text(470, y + 28, 'p = e₁p₁ + e₂p₂ + e₃p₃ and divided by the scale', size=12)
    f.text(470, y + 56, f'Here: {len(pl)} slices, {sum(len(p["rings"]) for p in pl)} outlines → '
                        f'{2 * len(pl) + sum(len(p["rings"]) for p in pl) + 4} commands (+ reads)', size=12, color=ORANGE)
    caption(f, 'Figure 16. The preview rebuilds each slice as a plate of thickness t, standing where it goes, in a new part.', 392)
    f.save('fig16_preview.svg')


# ---------------------------------------------------------------- 17. concave, area by area
def fig_concave():
    C = D['concave']
    ps = {p['label']: p for p in C['pieces']}
    f = Fig(960, 470)
    panels = [(['B3'], 'B3: the C profile', [(BLUE, FILL_B)]),
              (['A5-2', 'A5-1'], 'A5: through the jaws, two areas', [(RED, FILL_A), (ORANGE, '#fff1e5')]),
              (['A2'], 'A2: through the back web', [(RED, FILL_A)])]
    for k, (labels, title, cols) in enumerate(panels):
        rings = [r for l in labels for r in ps[l]['cut']]
        x0, y0, x1, y1 = bbox(rings)
        v = f.view(x0 - 6, y0 - 6, x1 + 6, y1 + 6, (15 + 318 * k, 50, 295, 300))
        for l, (col, fill) in zip(labels, cols):
            v.path(ps[l]['cut'], fill=fill, stroke=col, sw=1.3)
            v.path(ps[l]['engrave'], stroke=INK, sw=0.7, closed=False)
        f.text(162 + 318 * k, 36, title, size=13, anchor='middle', weight='bold')
    f.text(480, 382, 'Each separate area is its own rigid part: slots are cut only from the area they belong to.', size=12, anchor='middle')
    f.text(480, 400, 'B3\'s lower jaw is notched from below as usual; its upper jaw is turned over (notched from above), so A5-2 sits on it.', size=12, anchor='middle')
    f.text(480, 418, f'Order: the lower jaw bars, then the B slices, then the upper jaw bars. {C["parts"]} parts, none cut in two.', size=12, anchor='middle', color=MUTED)
    caption(f, 'Figure 17. The C profile (100 × 80 × 90 mm, open towards +x), 15 mm spacing: real parts from the engine.', 452)
    f.save('fig17_concave.svg')


for fn in (fig_concave, fig_pipeline, fig_frame, fig_triangle, fig_evenodd, fig_positions, fig_crossing, fig_slots, fig_assembly,
           fig_kerf, fig_radial, fig_stacked, fig_opening, fig_dp, fig_label, fig_nest, fig_preview):
    fn()
print(sorted(os.listdir(OUT)))
