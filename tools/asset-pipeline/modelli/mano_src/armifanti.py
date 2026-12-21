"""Our soldiers' weapons, by hand (2026-12-19), each measured on its sheet views (references/concepts/armafanti_noi/viste
and armafanti_noi_b/viste) with a grid in metres: the side view gives every part's outline, the top view its width.
Each part is a flat prism of its side outline (`part`) or a short tube (`tube`), in few pieces, as the assault rifle
made over Meshy's model: under the pixel filter a weapon is a few blocks long, so it reads by its silhouette and by
metal against wood or camouflage, not by small detail.

Coordinates in the tables: u from the butt toward the muzzle, v up from the middle line, metres. The model is in
Meshy's frame, as the rifle's recipe wants it (barrel along x, the muzzle toward -x, down -z), its origin at mid-
length; soldato.py lays it on each soldier's weapon of today, at that weapon's length.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/armifanti.py -- export <id ...|all>"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, ROOT

M, W, P = 'gunmetal', 'stock', 'paint'


class Gun:
    """A weapon of length L: parts placed by (u, v) from its sheet."""

    def __init__(self, m, L):
        self.m, self.L, self.n = m, L, 0

    def name(self, tag):
        self.n += 1
        return 'P_%02d_%s' % (self.n, tag)

    def part(self, tag, pts, w, key, y=0.0):
        """A prism of the side outline `pts` (u, v), `w` wide, its middle at `y` across."""
        h = w / 2
        X = [(self.L / 2 - u, v) for u, v in pts]
        solid_poly(self.m, self.name(tag), X, y - h, y + h, key)

    def box(self, tag, u0, u1, v0, v1, w, key, y=0.0):
        self.part(tag, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], w, key, y)

    def tube(self, tag, u0, u1, v, r, key, r1=None, sides=6):
        """A tube along the length from u0 to u1 round the line v, radius r (r1 at u0 for a cone)."""
        xa, xb = self.L / 2 - u0, self.L / 2 - u1
        self.m.cyl(self.name(tag), ((xa + xb) / 2, 0.0, v), r, abs(xa - xb), key, axis='X', sides=sides,
                   r1=r if r1 is None else r1)

    def lathe_x(self, tag, profile, v, key, sides=6):
        """A body of revolution along the length round the line v: `profile` is (u, r) stations in order."""
        import bmesh
        bm = bmesh.new()
        rings = [[bm.verts.new((self.L / 2 - u, r * math.cos(2 * math.pi * i / sides), v + r * math.sin(
            2 * math.pi * i / sides))) for i in range(sides)] for u, r in profile]
        for a, b in zip(rings, rings[1:]):
            for i in range(sides):
                j = (i + 1) % sides
                bm.faces.new((a[i], a[j], b[j], b[i]))
        bm.faces.new(rings[0][::-1]); bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        self.m.add(self.name(tag), bm, key)


def solid_poly(m, name, pts, y0, y1, key):
    """A prism: the polygon `pts` (x, z), any shape, extruded across from y0 to y1."""
    import bmesh
    bm = bmesh.new()
    a = [bm.verts.new((x, y0, z)) for x, z in pts]
    b = [bm.verts.new((x, y1, z)) for x, z in pts]
    bm.faces.new(a[::-1]); bm.faces.new(b)
    n = len(pts)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((a[i], a[j], b[j], b[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return m.add(name, bm, key)


def carabina(g):
    """The carbine (armafanti_noi-carabina): the folding wire stock, a short receiver, the front sight block and a
    thick muzzle device in one metal outline; the strut, the slanted wooden grip, a straight magazine, the wooden
    handguard. 0.80 m."""
    g.part('metal', [(0.01, -0.045), (0.0, 0.055), (0.045, 0.055), (0.045, 0.05), (0.20, 0.05), (0.235, 0.06),
                     (0.255, 0.085), (0.69, 0.085), (0.69, 0.105), (0.71, 0.105), (0.71, 0.06), (0.80, 0.06),
                     (0.80, 0.022), (0.65, 0.022), (0.65, 0.0), (0.20, 0.0), (0.20, 0.035), (0.045, 0.035),
                     (0.045, -0.05)], 0.045, M)
    g.part('strut', [(0.045, -0.025), (0.15, 0.028), (0.16, 0.016), (0.06, -0.045)], 0.02, M)
    g.part('grip', [(0.255, 0.0), (0.30, 0.0), (0.28, -0.105), (0.235, -0.10)], 0.035, W)
    g.part('mag', [(0.38, 0.0), (0.45, 0.0), (0.462, -0.10), (0.395, -0.10)], 0.03, M)
    g.part('handguard', [(0.49, 0.0), (0.49, 0.093), (0.65, 0.093), (0.65, 0.008), (0.52, -0.003)], 0.05, W)


def precisione(g):
    """The sniper rifle (armafanti_noi-precisione): a long wooden stock and forend in one, the receiver and the long
    heavy barrel with its muzzle cap, a box magazine, the big scope on its rings, the bipod folded forward. 1.25 m."""
    g.part('stock', [(0.0, 0.015), (0.24, 0.005), (0.30, 0.01), (0.33, 0.045), (0.80, 0.04), (0.80, -0.005),
                     (0.33, -0.015), (0.30, -0.03), (0.26, -0.095), (0.005, -0.12)], 0.05, W)
    g.part('metal', [(0.34, 0.04), (0.34, 0.075), (1.17, 0.075), (1.17, 0.086), (1.25, 0.086), (1.25, 0.034),
                     (1.17, 0.034), (1.17, 0.045), (0.55, 0.045), (0.55, 0.04)], 0.035, M)
    g.part('mag', [(0.40, -0.01), (0.50, -0.01), (0.50, -0.085), (0.405, -0.09)], 0.035, M)
    g.part('scope', [(0.30, 0.09), (0.30, 0.14), (0.52, 0.14), (0.52, 0.147), (0.64, 0.147), (0.64, 0.083),
                     (0.52, 0.083), (0.52, 0.075), (0.37, 0.075), (0.37, 0.09)], 0.05, M)
    g.part('bipod', [(0.72, 0.0), (0.76, 0.0), (0.92, -0.03), (0.92, -0.05), (0.72, -0.04)], 0.10, M)


def mitragliatrice(g):
    """The machine gun (armafanti_noi-mitragliatrice): a camouflaged stock, the receiver, the long barrel, the tall
    front sight and the muzzle in one metal outline, a slanted wooden grip, the round drum, the carry handle, the
    wooden handguard, the bipod folded down. 1.15 m."""
    g.part('stock', [(0.0, 0.07), (0.17, 0.072), (0.30, 0.09), (0.30, 0.0), (0.25, 0.0), (0.15, -0.05),
                     (0.0, -0.07)], 0.05, P)
    g.part('metal', [(0.30, 0.0), (0.30, 0.10), (0.55, 0.10), (0.58, 0.085), (1.04, 0.085), (1.05, 0.13),
                     (1.07, 0.13), (1.08, 0.085), (1.15, 0.09), (1.15, 0.04), (0.58, 0.045), (0.58, 0.0)], 0.05, M)
    g.part('grip', [(0.355, 0.0), (0.41, 0.0), (0.325, -0.12), (0.27, -0.105)], 0.035, W)
    g.m.cyl(g.name('drum'), (g.L / 2 - 0.50, 0.0, -0.06), 0.07, 0.15, M, axis='Y', sides=6)
    g.part('handle', [(0.53, 0.14), (0.53, 0.16), (0.645, 0.16), (0.645, 0.10), (0.625, 0.10), (0.625, 0.14)],
           0.025, W)
    g.box('handguard', 0.58, 0.75, -0.02, 0.05, 0.06, W)
    g.box('bipod', 0.85, 0.875, -0.155, 0.055, 0.07, M)


def lanciarazzi(g):
    """The launcher (armafanti_noi-lanciarazzi): the flared rear venturi, the olive tube, the boxy optic on its
    mount, the wooden pistol grip and front grip, the front ring and the rocket in the mouth: the fat olive warhead
    and its nose cone. 1.30 m."""
    v = 0.05
    g.tube('venturi', 0.0, 0.13, v, 0.035, M, r1=0.07)
    g.tube('tube', 0.13, 0.95, v, 0.037, P)
    g.part('optic', [(0.58, 0.02), (0.58, 0.15), (0.73, 0.15), (0.73, 0.09), (0.71, 0.09), (0.71, 0.02)], 0.06, M)
    g.part('grip', [(0.61, 0.02), (0.665, 0.02), (0.645, -0.15), (0.585, -0.15)], 0.035, W)
    g.box('front_grip', 0.80, 0.85, -0.135, 0.02, 0.035, W)
    g.tube('ring', 0.93, 1.02, v, 0.046, M)
    g.lathe_x('warhead', [(1.02, 0.06), (1.18, 0.06), (1.30, 0.014)], v, P)


def pistola(g):
    """The pistol (armafanti_noi-pistola): the slide with the hammer behind, the frame, the trigger guard, the grip
    in metal with its wooden panels. 0.22 m."""
    g.part('slide', [(0.01, 0.045), (0.02, 0.07), (0.21, 0.07), (0.215, 0.04), (0.10, 0.04)], 0.028, M)
    g.part('frame', [(0.02, 0.045), (0.215, 0.045), (0.215, 0.02), (0.075, 0.02), (0.06, 0.01), (0.02, 0.03)],
           0.026, M)
    g.part('guard', [(0.075, -0.004), (0.115, -0.004), (0.115, 0.02), (0.125, 0.02), (0.125, -0.012),
                     (0.075, -0.012)], 0.016, M)
    g.part('grip', [(0.01, 0.035), (0.075, 0.025), (0.055, -0.07), (0.005, -0.06)], 0.03, M)
    g.part('panel', [(0.02, 0.025), (0.065, 0.025), (0.05, -0.055), (0.012, -0.05)], 0.034, W)


def recluta(g):
    """The recruit's old bolt rifle (armafanti_noi_b-recluta): a long plain wooden stock to the barrel band, the
    receiver, the long barrel and the front sight in one metal outline, the bolt knob out to the right, the fixed
    magazine with its trigger guard, the front band. 1.20 m."""
    g.part('stock', [(0.005, 0.03), (0.21, 0.045), (0.26, 0.035), (0.38, 0.075), (0.82, 0.085), (0.82, 0.04),
                     (0.40, 0.005), (0.30, -0.06), (0.27, -0.065), (0.02, -0.13), (0.005, -0.12)], 0.05, W)
    g.part('metal', [(0.34, 0.075), (0.34, 0.10), (0.60, 0.10), (0.60, 0.093), (1.16, 0.093), (1.16, 0.115),
                     (1.18, 0.115), (1.18, 0.093), (1.20, 0.093), (1.20, 0.057), (0.82, 0.057), (0.82, 0.075)],
           0.035, M)
    g.box('bolt', 0.395, 0.42, 0.03, 0.09, 0.02, M, y=-0.035)
    g.part('mag', [(0.36, 0.005), (0.44, 0.0), (0.56, 0.005), (0.555, -0.04), (0.44, -0.045), (0.36, -0.03)],
           0.03, M)
    g.box('front_band', 1.03, 1.07, 0.03, 0.10, 0.04, M)


def esploratore(g):
    """The scout's rifle (armafanti_noi_b-esploratore): the butt plate, a camouflaged stock and handguard in one, the
    receiver, the barrel with its gas tube, the front sight and the brake in one metal outline, a short thick scope
    on its rings, a slim curved magazine. 1.00 m."""
    g.box('butt', 0.0, 0.03, -0.11, 0.045, 0.05, M)
    g.part('stock', [(0.03, 0.045), (0.20, 0.05), (0.24, 0.03), (0.33, 0.07), (0.77, 0.09), (0.77, 0.0),
                     (0.33, -0.01), (0.26, -0.08), (0.03, -0.112)], 0.05, P)
    g.part('metal', [(0.32, 0.06), (0.32, 0.095), (0.55, 0.095), (0.55, 0.082), (0.95, 0.082), (0.95, 0.105),
                     (0.97, 0.105), (0.97, 0.087), (1.0, 0.087), (1.0, 0.043), (0.88, 0.043), (0.88, 0.018),
                     (0.77, 0.018)], 0.04, M)
    g.part('scope', [(0.31, 0.115), (0.31, 0.165), (0.55, 0.16), (0.55, 0.168), (0.61, 0.168), (0.61, 0.112),
                     (0.50, 0.112), (0.50, 0.095), (0.40, 0.095), (0.40, 0.115)], 0.05, M)
    g.part('mag', [(0.45, 0.0), (0.50, 0.0), (0.56, -0.145), (0.50, -0.17), (0.46, -0.06)], 0.03, M)


# The Horde's hand weapons (director 2026-12-21, «Armi nuove»), measured on their Gemini sheets (references/concepts/
# armafanti_orda_*/), built at the catalogue's length (the sheets draw them longer than their scale figure).
ST, LE, RR, RB, GR = 'steel', 'leather', 'rred', 'rubber', 'grey'


def orda_lanciafiamme(g):
    """The Horde flamethrower man's lance (armafanti_orda_lanciafiamme): the cut hose stub at the back, the long steel
    pipe with its valve collar and valve wheel on top, the red band like his tanks', the fat nozzle; the slanted leather
    pistol grip with its wire trigger guard, the leather front grip, the pilot tube under the nozzle with its tip turned
    up at the muzzle. 1.10 m, 184 triangles."""
    v = 0.0
    g.tube('hose', 0.0, 0.12, -0.012, 0.026, RB, sides=4)
    g.tube('pipe', 0.11, 0.80, v, 0.044, ST)
    g.tube('valve_collar', 0.28, 0.41, v, 0.052, M)
    g.box('valve_stem', 0.315, 0.345, 0.04, 0.10, 0.02, M)
    g.m.cyl(g.name('valve_wheel'), (g.L / 2 - 0.33, 0.0, 0.105), 0.045, 0.016, M, axis='Z', sides=6)
    g.tube('band', 0.56, 0.60, v, 0.047, RR)
    g.lathe_x('nozzle', [(0.78, 0.05), (0.85, 0.062), (1.10, 0.05)], v, M)
    g.part('grip', [(0.17, -0.035), (0.25, -0.035), (0.225, -0.205), (0.145, -0.205)], 0.045, LE)
    g.part('guard', [(0.36, -0.04), (0.39, -0.04), (0.265, -0.215), (0.235, -0.205)], 0.016, M)
    g.box('front_grip', 0.635, 0.70, -0.225, -0.04, 0.045, LE)
    g.part('pilot', [(0.76, -0.05), (0.80, -0.05), (0.80, -0.072), (1.08, -0.072), (1.10, -0.045), (1.12, -0.045),
                     (1.12, -0.088), (0.76, -0.088)], 0.02, M)


def orda_mortaio(g):
    """The Horde mortarman's light mortar (armafanti_orda_mortaio): the small square base plate with its welded fins,
    the breech collar, the thick steel tube with two clamp collars, the wide muzzle ring, the carry handle with its
    leather wrap on top, the two folding legs strapped under the tube on a bracket, low enough for a fist round them, their foot hanging down as the right hand's grip. 0.90 m."""
    v = 0.0
    g.box('plate', 0.0, 0.03, -0.125, 0.125, 0.25, GR)
    g.part('fin_v', [(0.03, -0.11), (0.03, 0.11), (0.15, 0.05), (0.15, -0.05)], 0.02, M)
    g.tube('breech', 0.15, 0.21, v, 0.058, M)
    g.tube('tube', 0.21, 0.81, v, 0.05, ST)
    g.tube('clamp_a', 0.31, 0.37, v, 0.056, M)
    g.tube('clamp_b', 0.62, 0.68, v, 0.056, M)
    g.tube('muzzle', 0.81, 0.90, v, 0.066, M)
    g.part('handle', [(0.32, 0.04), (0.32, 0.12), (0.55, 0.12), (0.55, 0.04), (0.525, 0.04), (0.525, 0.095),
                      (0.345, 0.095), (0.345, 0.04)], 0.03, M)
    g.box('handle_wrap', 0.37, 0.50, 0.09, 0.125, 0.04, LE)
    g.part('legs', [(0.42, -0.21), (0.455, -0.21), (0.455, -0.14), (0.73, -0.14), (0.73, -0.09), (0.42, -0.09)], 0.04, M)
    g.box('bracket', 0.565, 0.595, -0.095, -0.045, 0.03, M)


def orda_detonatore(g):
    """The Horde bomber's dead man's switch (the old raider kit's r_switch, redrawn): a black box held upright in the
    fist like a pistol's grip, its red button on top under the thumb, a wire stub out of its top behind the button (the
    foot is free for the left hand cupped under it, as under a pistol's butt). 0.06 m along the
    aim, 0.12 m tall, 40 triangles."""
    g.box('box', 0.0, 0.055, -0.10, 0.0, 0.042, RB)
    g.box('button', 0.012, 0.04, 0.0, 0.018, 0.024, RR)
    g.box('wire', 0.042, 0.052, 0.0, 0.03, 0.012, M)


BUILD = {'carabina': (carabina, 0.80), 'precisione': (precisione, 1.25), 'mitragliatrice': (mitragliatrice, 1.15),
         'lanciarazzi': (lanciarazzi, 1.30), 'pistola': (pistola, 0.22), 'recluta': (recluta, 1.20),
         'esploratore': (esploratore, 1.00),
         'orda_lanciafiamme': (orda_lanciafiamme, 1.10), 'orda_mortaio': (orda_mortaio, 0.90),
         'orda_detonatore': (orda_detonatore, 0.06)}

if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        m = Model('ARMAFANTI_' + i)
        f, L = BUILD[i]
        f(Gun(m, L))
        print('ARMAFANTI', i, len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
        if 'export' in args:
            export(m, os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'armafanti_%s.glb' % i))
