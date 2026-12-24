"""The Desert Rats' assault hovertank, by hand (2026-12-23; catalogo.toml ratti_hovertank, ratti-nuove-unita.md 1.2),
traced on the Studio's second construction sheet references/concepts/ratti_hovertank/ratti_hovertank-c02.png by
design/procedura-veicoli.md; no Meshy. The first sheet (c01, a radome behind the turret) and its model were discarded by
the director: this one is «a T-90 with no tracks and jets behind», low and heavy, the deck empty round the turret.

Measured on the sheet in its pixels against the 0-7.6 m bar (67.14 px a metre, x 403 to 915), at the sheet's own scale:
the side view for the profile (the nose to the left, the ground at y 513, the hull from x 404 to 905 and the jets to
917.5), the top view for the plan (its middle at y 179.5), the front view (its middle at x 1140.3) and the back view (at
x 203) for the widths, all four at the bar's scale. The sheet's turret stands 0.24 m higher here (LIFT): see below.

Shapes that make it read (procedura-veicoli.md 1.3):
- the hull: a long wedge nose rising to a flat deck 1.57 m off the ground; along each side, where the tracks would be,
  five big square plates with cut corners, each its own piece, and under each a dark lift mouth; it floats 0.29 m off
  the ground; at the back two big round jets and two small steering nozzles at the corners, set in the rear face, their
  mouths deep black, their tops under the deck;
- the deck pink from the glacis' middle to the back, its edge a pink band over the plates, the front and rear corners
  grey; the big black crescent on the glacis, its horns to the back; four flat square flaps at the deck's corners, the
  pulse shield's emitters; two flat dark grilles on the rear deck; nothing on the deck stands higher than the ring;
- the turret: a low octagon, its sides sloping in and going down as a skirt to just over the deck, its roof pink, two round hatches side by side
  behind its middle and two small round lids before them; the square mantlet; one long gun, its fat sleeve, its barrel,
  its fat muzzle.
Sheet grey `fgrigio`, pink `frosa`, tar black `fcatrame` for the crescent, the lift mouths, the grilles and the jets'
mouths, mid grey `fcerchio` for the flaps, the grilles' frames and the jets' rings, dark `fasta` for the seams under
the turret and behind the plates and the nose's underside, the gun and the rear panels `gunmetal`.

The turret stands LIFT px (0.24 m) higher on a taller ring than the sheet draws it, with all it carries, so that every
one of the 21 weapons turns all round level and at the lowest elevation (-8 degrees) clear of the deck, the rear block
and the jets (the weapon test, 2026-12-23: 0.21 m is the least, at 0.12 m eleven weapons touch the deck at -8 over the
back); the deck stays as drawn, the weapons are never shortened. The trunnion, and with it the weapons' mount, sits at
the turret's face (x 580): 0.15 m further back five of the big weapons touch the turret's own sloping foot at -4 to -8.

The contract, as our hulls': HULL (extras: budget, collision, hover = the belly's height off the ground), TURRET
(turning about Z), GUN (lifting about X on its trunnion) with SOCK.gun.1 and WEAPON.1, the gun in firing position, and
FX.muzzle; PLATE.<L|R>.<1-5> (each side plate its own mesh, front to back); FX.thrust.<1-4> in the jets' and the
nozzles' mouths (1, 2 the big jets left and right, 3, 4 the small nozzles left and right); FX.shield over the turret's
middle; four modules' sockets that never meet the turning turret: SOCK.glacis.1, SOCK.side.L.1, SOCK.side.R.1,
SOCK.turret.roof.1. Origin on the ground under the middle of the hull's length; Blender's frame, front -Y, x the
tank's left, metres.

The wreck, as the sheet's strip: down on its belly, the fourth plate of the left side torn and hanging, the fifth torn
off and a burst hole where it was, the second cracked and bent, the left big jet burst, the turret a little turned, the
gun drooping; all burnt face by face (brucia; the rover's soot, rust and dirty pink).
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_hovertank.py -- [export]"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import segni
import brucia
import ratti_rover as R
from mathutils import Matrix, Vector
from forme import tris

PXM = 67.14                       # the sheet's pixels a metre (its 0-7.6 m bar, x 403 to 915)
GROUND, MID = 513, 654.5          # the side view's ground and the hull's middle along (x 404 to 905), px
DECK = 407.5                      # the deck's top (px), flat from x 530 to the back
DECK_X, WALL_X = 113, 117         # half widths, px: the deck, the side wall under the plates
PLATE_X, PLATE_Z0, PLATE_Z1 = 131, 426, 480     # the plates' outer face (3.9 m over them), their top and foot (px)
PLATES = ((489, 556), (560, 626), (631, 697), (701.5, 768), (772.5, 838.5))     # along, front to back (px)
BELLY = 493.5                     # the lift mouths' foot (px): 0.29 m off the ground
LIFT = 16
TURRET_S = 672.5                  # the turret's middle along (px)
TURRET_Z0, TURRET_Z1 = 400 - LIFT, 364 - LIFT   # the turret's foot and roof (px)
SKIRT_A = 97                      # the skirt's half width across its flats over the deck (px)
TURRET_A0, TURRET_A1 = 94, 78     # the octagon's half width across its flats at the foot and at the roof (px; the
                                  # side and front views' roof, the top view's pink is inset in its grey rim)
TRUNNION, GUN_Z = 580, 382.5 - LIFT             # the gun's trunnion along, at the turret's face, its axis' height
JETS = ((38.3, 443.3, 28, 20), (99.5, 458.3, 15.7, 10.7))   # off the middle, height, outer and mouth radius (px)
FLAPS = ((490, 517.5), (795, 825))                # the emitters along (px), across 74.5 to 102 px
BUDGET = 5000
COS8 = math.cos(math.pi / 8)


def Y(s):
    return (s - MID) / PXM


def Z(z):
    return (GROUND - z) / PXM


def L(px):
    return px / PXM


def P(x, s, z):
    """x, s and z all in sheet px: x off the middle (the tank's left +), s along, z down from the top."""
    return Vector((x / PXM, Y(s), Z(z)))


def top_z(s):
    """The hull's top at s (px): the glacis from the nose to x 489, its bevel to the deck at 530, the flat deck."""
    if s <= 489:
        return 446 - (s - 404) * 27 / 85
    if s <= 530:
        return 419 - (s - 489) * 11.5 / 41
    return DECK


class Hover(A.Build):
    def __init__(self, name):
        super().__init__(name, 0.0)

    def hull(self, part, pts, k):
        """One convex solid of (x, s, z) px points."""
        return self.m.solid(self._name(part), [P(x, s, z) for x, s, z in pts], k)

    def mirror(self, part, pts, k):
        return self.hull(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def cbox(self, part, x0, x1, s0, s1, z0, z1, c, k):
        """A box across x0..x1, along s0..s1, up z0..z1 (px), every edge chamfered `c` px."""
        pts = [(x, s, z) for x in (x0 + c, x1 - c) for s in (s0, s1) for z in (z0 + c, z1 - c)]
        pts += [(x, s, z) for x in (x0, x1) for s in (s0 + c, s1 - c) for z in (z0 + c, z1 - c)]
        pts += [(x, s, z) for x in (x0 + c, x1 - c) for s in (s0 + c, s1 - c) for z in (z0, z1)]
        return self.hull(part, pts, k)

    def box(self, part, x0, x1, s0, s1, z0, z1, k):
        return self.hull(part, [(x, s, z) for x in (x0, x1) for s in (s0, s1) for z in (z0, z1)], k)

    def flat(self, part, x0, x1, s0, s1, up, k, down=0.6):
        """A flat plate on the hull's top over x0..x1, s0..s1 (px), `up` px proud of it and `down` px into it."""
        return self.hull(part, [(x, s, top_z(s) + dz) for x in (x0, x1) for s in (s0, s1) for dz in (down, -up)], k)

    def octagon(self, part, a0, z0, a1, z1, k):
        """The turret's octagon, flats to the front, back and sides: `a0` px across its flats' half at z0, `a1` at z1."""
        pts = []
        for a, z in ((a0, z0), (a1, z1)):
            r = a / COS8
            pts += [(r * math.cos(math.radians(22.5 + 45 * i)), TURRET_S + r * math.sin(math.radians(22.5 + 45 * i)), z)
                    for i in range(8)]
        return self.hull(part, pts, k)

    def zdisc(self, part, x, s, z0, z1, r, k, sides=12, r1=None):
        """A round piece standing up, from z0 to z1 (px) at (x, s), `r` px in radius (`r1` at the top)."""
        return self.m.cyl(self._name(part), tuple(P(x, s, (z0 + z1) / 2)), L(r), L(abs(z1 - z0)), k, axis='Z',
                          sides=sides, r1=None if r1 is None else L(r1))

    def ytube(self, part, x, s0, s1, z, r, k, sides=10):
        """A tube along the tank from s0 to s1 (px) at (x, z), `r` px in radius."""
        return self.m.cyl(self._name(part), tuple(P(x, (s0 + s1) / 2, z)), L(r), L(abs(s1 - s0)), k, axis='Y', sides=sides)


# ------------------------------------------------------------------------------------------------------------ the hull
def body(b, wreck=False):
    """The hull: the wedge nose, the deck, the side walls, the belly, the lift mouths, the back and its jets."""
    H = 'HUL'
    # the core: the nose's edge at x 404, the glacis, the deck, the wall under the plates, the belly, the rear face
    b.mirror(H, [(DECK_X, 404, 446), (DECK_X, 404, 466), (DECK_X, 489, 419), (DECK_X, 530, DECK), (DECK_X, 905, DECK),
                 (DECK_X, 489, 424), (DECK_X, 905, 424), (WALL_X, 489, 427), (WALL_X, 905, 427),
                 (WALL_X, 489, 482), (WALL_X, 905, 482), (104, 455, 490), (104, 845, 490), (108, 905, 484)], 'fgrigio')
    # the underside of the nose, dark, from its edge back to the belly
    b.mirror(H, [(DECK_X - 1, 404.4, 466), (DECK_X - 1, 404.4, 467.5), (105, 455.5, 490.5), (105, 455.5, 488.5),
                 (60, 404.4, 466), (60, 455.5, 490.5)], 'fasta')
    # the seam behind the plates, dark, so the gaps between them read
    b.box(H, WALL_X - 0.5, WALL_X + 1.2, 486, 842, 428, 479, 'fasta')
    b.box(H, -WALL_X - 1.2, -WALL_X + 0.5, 486, 842, 428, 479, 'fasta')
    # under each plate its lift mouth, dark, a little shorter than the plate (the wreck has them crushed)
    if not wreck:
        for s0, s1 in PLATES:
            for sx in (1, -1):
                xs = sorted((sx * 98, sx * 128))
                b.cbox(H, xs[0], xs[1], s0 + 5, s1 - 5, 482, BELLY, 3, 'fcatrame')
    # the back: the recessed middle panel and the corner panels, dark, the jets' and the nozzles' rings lighter on them
    b.box(H, -70, 70, 904.5, 906.2, 415, 472, 'gunmetal')
    for sx in (1, -1):
        xs = sorted((sx * 77, sx * 112))
        b.box(H, xs[0], xs[1], 904.5, 906.2, 440, 476, 'gunmetal')
    for (x, z, r, mouth), (s0, s1) in zip(JETS, ((896, 917.5), (899, 909))):
        for sx in (1, -1):
            if wreck and sx == 1 and r > 20:
                b.ytube(H, x, 904, 906.6, z, r - 3, 'fcatrame', sides=12)     # the left big jet burst: its dark hole
                continue
            b.ytube(H, sx * x, s0, s1, z, r, 'fcerchio', sides=14 if r > 20 else 10)
            b.ytube(H, sx * x, s1, s1 + 0.8, z, mouth, 'fcatrame', sides=12 if r > 20 else 8)


def deck(b):
    """The pink: the deck and its edge band from x 489 back to the rear block, the middle of the rear deck, the glacis'
    middle with the crescent; the four emitters' flaps; the two grilles on the rear deck."""
    H = 'HUL'
    lean = lambda z: DECK_X + (z - DECK) / (427 - DECK) * (WALL_X - DECK_X) + 0.6    # the wall leaning out
    b.mirror(H, [(lean(418.4), 489, 418.4), (lean(DECK), 530, DECK - 0.6), (lean(DECK), 836, DECK - 0.6),
                 (lean(423.5), 489, 423.5), (lean(423.5), 836, 423.5)], 'frosa')
    b.flat(H, -68.5, 68.5, 835, 905, 0.6, 'frosa')
    b.flat(H, -70, 70, 404.6, 489.5, 0.6, 'frosa')
    tilt = math.atan2(27, 85)
    place = Matrix.Translation(P(0.0, 475, top_z(475) - 1.4)) @ Matrix.Rotation(tilt, 4, 'X') \
        @ Matrix.Rotation(math.pi / 2, 4, 'Z')
    b.m.add(b._name(H), segni.crescent_bm(place, L(37), t=0.02, steps=20), 'finsegna')
    b.m.add(b._name(H), segni.stripe_bm(place, L(37), t=0.02), 'nstriscia')
    # the pulse shield's emitters: four flat square flaps at the deck's corners, a dark edge round each
    for s0, s1 in FLAPS:
        for sx in (1, -1):
            xs = sorted((sx * 73, sx * 103.5))
            b.flat(H, xs[0], xs[1], s0 - 1.5, s1 + 1.5, 1.0, 'fasta')
            xs = sorted((sx * 76, sx * 100.5))
            b.flat(H, xs[0], xs[1], s0 + 1.5, s1 - 1.5, 2.2, 'fcerchio')
    # the two grilles on the rear deck, flat: a mid grey frame, the dark slats' bed, four slats across
    for sx in (1, -1):
        xs = sorted((sx * 5, sx * 59))
        b.flat(H, xs[0], xs[1], 842.5, 895, 1.2, 'fcerchio')
        xs = sorted((sx * 9, sx * 55))
        b.flat(H, xs[0], xs[1], 846.5, 891, 1.5, 'fcatrame')
        for i in range(4):
            s = 852 + i * 11.3
            b.flat(H, xs[0], xs[1], s - 1.6, s + 1.6, 1.9, 'fcerchio')


def plates(b):
    """The five plates a side, each its own piece: square, their corners cut, standing out of the wall."""
    pieces = []
    for sd, sx in (('L', 1), ('R', -1)):
        xs = sorted((sx * (WALL_X - 1), sx * PLATE_X))
        for i, (s0, s1) in enumerate(PLATES):
            part = 'PL%s%d' % (sd, i + 1)
            b.cbox(part, xs[0], xs[1], s0, s1, PLATE_Z0, PLATE_Z1, 5, 'fgrigio')
            pieces.append((part, 'PLATE.%s.%d' % (sd, i + 1), P(sx * WALL_X, (s0 + s1) / 2, PLATE_Z0)))
    return pieces


# ---------------------------------------------------------------------------------------------------------- the turret
def turret(b):
    """The turret: the ring, the octagon sloping in, the dark seam at its foot, the pink roof, the hatches, the lids."""
    T = 'TUR'
    b.zdisc(T, 0.0, TURRET_S, DECK + 0.5, TURRET_Z0 + 1, 80, 'fasta', sides=16)          # the ring, hidden
    # the turret's sloping sides go on down past its foot as a skirt, to 3 cm over the deck, so the taller ring never
    # shows and the turret sits low as on the sheet; under the skirt only a dark line of shadow on the deck
    b.octagon(T, SKIRT_A, DECK - 2, TURRET_A0, TURRET_Z0, 'fgrigio')
    b.octagon(T, SKIRT_A + 1.2, DECK + 0.6, SKIRT_A + 1.2, DECK - 0.9, 'fasta')
    b.octagon(T, TURRET_A0, TURRET_Z0 + 0.5, TURRET_A1, TURRET_Z1, 'fgrigio')
    b.octagon(T, TURRET_A1 - 0.8, TURRET_Z1 + 0.8, TURRET_A1 - 1.6, TURRET_Z1 - 0.8, 'frosa')
    for sx in (1, -1):
        # the hatches behind the middle, side by side: a dark rim, a pink lid, its low dome
        b.zdisc(T, sx * 37, 690, TURRET_Z1, TURRET_Z1 - 2, 25.5, 'fasta', sides=12)
        b.zdisc(T, sx * 37, 690, TURRET_Z1 - 2, TURRET_Z1 - 6, 23, 'frosa', sides=12)
        b.zdisc(T, sx * 37, 690, TURRET_Z1 - 6, TURRET_Z1 - 11.5, 17, 'frosa', sides=10, r1=11)
        # the small round lids before them
        b.zdisc(T, sx * 40, 640, TURRET_Z1, TURRET_Z1 - 3.5, 11, 'fcerchio', sides=8)


def gun(b):
    """The gun in firing position: the square mantlet, the sleeve, the barrel, the muzzle, its dark mouth."""
    G = 'GUN'
    b.cbox(G, -24.5, 24.5, 562, 605, 366.7 - LIFT, 401.7 - LIFT, 3, 'fgrigio')
    b.ytube(G, 0.0, 563, 515, GUN_Z, 10.7, 'gunmetal', sides=10)
    b.ytube(G, 0.0, 516, 430, GUN_Z, 6.0, 'gunmetal', sides=10)
    b.ytube(G, 0.0, 431, 402.5, GUN_Z, 9.0, 'gunmetal', sides=10)
    b.ytube(G, 0.0, 402.5, 401.8, GUN_Z, 5.0, 'fcatrame', sides=8)


def sockets(b, hull, tur):
    """The modules' sockets, as our hulls' (SOCK.<kind>.<n>, their size in the extras), none in the turret's way."""
    out = []
    for name, at, size, parent in (
            ('SOCK.glacis.1', P(0.0, 440, top_z(440)), [1.8, 0.8, 0.3], hull),
            ('SOCK.side.L.1', P(PLATE_X, 663, 453), [3.4, 0.5, 0.4], hull),
            ('SOCK.side.R.1', P(-PLATE_X, 663, 453), [3.4, 0.5, 0.4], hull),
            ('SOCK.turret.roof.1', P(0.0, 728, TURRET_Z1), [0.8, 0.5, 0.5], tur)):
        s = b.empty(name, at, parent)
        s['size'] = size
        out.append(s)
    return out


def thrusts(b, hull):
    out = []
    for n, ((x, z, r, _), sx) in enumerate(((JETS[0], 1), (JETS[0], -1), (JETS[1], 1), (JETS[1], -1))):
        out.append(b.empty('FX.thrust.%d' % (n + 1), P(sx * x, 918.5 if r > 20 else 910, z), hull))
    return out


def measure(meshes):
    __import__('bpy').context.view_layer.update()
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    lo = [min(p[i] for p in pts) for i in range(3)]
    hi = [max(p[i] for p in pts) for i in range(3)]
    return pts, lo, hi


def build():
    b = Hover('ratti_hovertank')
    body(b); deck(b); turret(b); gun(b)
    pl = plates(b)
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['hover'] = round(Z(BELLY), 2)
    out = [hull, b.join('HUL', 'HULL_body', Vector((0, 0, 0)), hull)]
    for part, name, at in pl:
        out.append(b.join(part, name, at, hull))
    tur = b.join('TUR', 'TURRET', P(0.0, TURRET_S, DECK), hull)
    g = b.empty('GUN', P(0.0, TRUNNION, GUN_Z), tur)
    sock = b.empty('SOCK.gun.1', P(0.0, TRUNNION, GUN_Z), tur)
    sock['size'] = [0.8, 0.6, 0.35]
    out += [tur, g, sock, b.join('GUN', 'WEAPON.1', P(0.0, TRUNNION, GUN_Z), g), b.empty('FX.muzzle', P(0.0, 401.5, GUN_Z), g)]
    out.append(b.empty('FX.shield', P(0.0, TURRET_S, TURRET_Z1 - 40), hull))
    out += thrusts(b, hull)
    out += sockets(b, hull, tur)
    meshes = [o for o in out if o.type == 'MESH']
    pts, lo, hi = measure(meshes)
    span = max(math.hypot(p.x, p.y) for p in pts)
    hull['collision'] = {'radius': round(span, 2)}
    b.export(out, BUDGET)
    _, blo, bhi = measure([o for o in meshes if o.name != 'WEAPON.1'])
    print('HOVER tri', tris(meshes), 'size', [round(h - l, 2) for l, h in zip(lo, hi)],
          'hull (no gun)', [round(h - l, 2) for l, h in zip(blo, bhi)], 'roof', round(Z(TURRET_Z1), 2),
          'hatches', round(Z(TURRET_Z1 - 11.5), 2), 'span', round(span, 2), 'hover', hull['hover'])


def wreck():
    """The wreck: the groups moved whole as the strip lays them, joined in one body and burnt."""
    import bpy
    b = Hover('ratti_hovertank_distrutto')
    body(b, wreck=True); deck(b); turret(b); gun(b)
    plates(b)
    rot = lambda a, ax: Matrix.Rotation(math.radians(a), 4, ax)
    kind = lambda o: o.name.split('_')[0]

    def objs():
        return [o for o in b.m.c.objects if o.type == 'MESH']

    def move(group, m):
        for o in objs():
            if kind(o) in group:
                o.data.transform(m)

    def about(at, m):
        return Matrix.Translation(at) @ m @ Matrix.Translation(-at)

    # the left side's plates: the second cracked and bent out at its foot, the fourth torn from its top and hanging
    # out, the fifth torn off (gone); a dark burst hole in the wall where the fifth was
    move(('PLL2',), about(P(WALL_X, 593, PLATE_Z0), rot(-9, 'Y')))
    move(('PLL4',), about(P(PLATE_X, 768, PLATE_Z0), rot(-28, 'Y') @ rot(8, 'X')))
    for o in [o for o in objs() if kind(o) == 'PLL5']:
        bpy.data.objects.remove(o)
    b.box('HUL', WALL_X - 1, WALL_X + 1.6, 780, 832, 432, 476, 'fasta')
    b.m.cyl(b._name('HUL'), tuple(P(WALL_X + 1.4, 806, 454)), L(17), L(2.5), 'fcatrame', axis='X', sides=10)
    # down on its belly
    move(('HUL', 'TUR', 'GUN') + tuple('PL%s%d' % (s, i) for s in 'LR' for i in range(1, 6)),
         Matrix.Translation((0, 0, -Z(490) - 0.015)))
    sunk = lambda v: v - Vector((0, 0, Z(490) + 0.015))
    # the turret a little turned and down at the back; the gun drooping
    t0 = sunk(P(0.0, TURRET_S, DECK))
    tm = Matrix.Translation((0, 0, -0.03)) @ about(t0, rot(-6, 'Z') @ rot(-2, 'X'))     # its skirt down on the deck
    move(('TUR', 'GUN'), tm)
    g0 = tm @ sunk(P(0.0, TRUNNION, GUN_Z))
    move(('GUN',), about(g0, rot(7, 'X')))
    for i, o in enumerate(objs()):
        o.name = 'HB_%03d' % i
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    body_o = b.join('HB', 'HULL_body', Vector((0, 0, 0)), hull)
    brucia.burn(body_o, {'VC.fgrigio': R.grey, 'VC.fcerchio': R.grey, 'VC.frosa': R.pink}, seed=13, spacing=(0.6, 1.2),
                area=0.30, reach=6.0, cells=(0.9, 0.5), seeds=(4, 5))
    pts, lo, hi = measure([body_o])
    span = max(math.hypot(p.x, p.y) for p in pts)
    hull['collision'] = {'radius': round(span, 2)}
    b.export([hull, body_o], BUDGET)
    print('HOVER WRECK tri', tris([body_o]), 'size', [round(h - l, 2) for l, h in zip(lo, hi)], 'low', round(lo[2], 3),
          'span', round(span, 2))


if __name__ == '__main__':
    build()
    wreck()
