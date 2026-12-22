"""The Merchants' escort armoured car, by hand (step 119; catalogo.toml mercanti_blindo), redone on 2026-12-22 by the
vehicles' procedure (design/procedura-veicoli.md, the Rats' rover its sample): traced point by point on the Studio's
construction sheet references/concepts/mercanti_blindo/mercanti_blindo-c01.png; no Meshy. The first version summed the
sheet up in boxes.

Measured on the sheet against its 0-6 m bar (73.8 px a metre), the side view for the profile, the front view for the
widths (ricalco/mercanti_blindo.toml places the views):
- 5.88 m from the bumper to the rear face, the roof at 2.31 m, the turret 1.28 m across at its foot to 2.81 m, its
  middle 3.65 m from the nose; the axles 1.08 and 4.67 m from the nose, the tyres 0.54 m in radius and 0.41 m wide;
- the body 2.12 m wide at its sides, 2.5 m over the fender flares and the tyres, the roof 1.68 m;
- a long hood tapering to the nose (1.46 m wide at its top's front), its front face upright with the slatted grille
  and two round lamps, a heavy bumper with two guards; the windscreen leaning back under two louvred shutters;
- the body's sides upright to 1.95 m, then a bevel to the roof; the tail upright, leaning in at the top;
- on each side a door with its window, hinges and handle, a step under it, a bolted panel low behind it, three slit
  windows high along the body, the mirrors on their arms; behind, two doors with their windows, handles and hinges,
  round lamps low at the corners, a bumper and the tow hook; on the roof a hatch behind the turret with the coin;
- the round turret 1.38 m across at its foot, its sides leaning in, the hatch on its lid, two slits beside the gun;
  the machine gun's thick perforated jacket and its barrel to 1.81 m from the nose; on the hood a panel in its outline.
Purple `mviola`, the broad band of white `mtela` along the sides and across the tail, dark `mporpora` outlines round
the doors and panels, steel `steel` bumpers and rims, the glass `glass`; the coin a white ring on the roof's hatch as
the sheet draws it (`moneta_torretta` on the command line: the whole white disc on the turret's lid instead, to compare
at the game's distance). Wheels: ruote.py, as the rover's.

Out: assets/models/mercanti_blindo.glb and _distrutto, as the sheet's strip draws it: the tyres burnt off and the car
down on its rims, burnt face by face (scorched grey steel, blackened patches, the brown rust fruggine, the band a dirty grey:
brucia.py), the glass broken to dark holes, the left door swung wide open, the low panel torn and hanging, the turret
knocked askew. The tail lamps red and orange (frosso, farancio).
The vehicle contract, as before: HULL (extras: budget, collision, running), TYRE.L/R.01 (front, steering) and .02,
TURRET with GUN on the trunnions, FX.muzzle, FX.exhaust. Origin on the ground in the middle of the length; Blender's
frame, front -Y, x the car's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_blindo.py -- [export] [moneta_torretta]"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import bpy
import bmesh
from mathutils import Vector
import ruote
import brucia

L1 = A.L1
LEN = 5.88
TYRE_R, TYRE_W, TYRE_X, RIM_R = 0.54, 0.41, 1.04, 0.30
AXLES = (('01', 1.08), ('02', 4.67))
WELL = TYRE_R * 2 + A.TRAVEL + 0.025          # the body's underside over the tyres at full travel (1.205)
SIDE, ROOF_X, ROOF, BEVEL = 1.06, 0.84, 2.31, 1.95
SCREEN0, SCREEN1 = (1.85, 1.78), (2.30, 2.31)  # the windscreen's foot and top (s, z)
TAIL_TOP = 5.72                                # the tail leans in from BEVEL to the roof
CORE, SKIRT = 0.78, 0.78                       # the core between the wheels, the hull's foot
ARCHES = ((0.51, 0.71, 1.52, 1.90), (3.93, 4.20, 5.08, 5.38))   # each arch: foot ahead, top ahead, top behind, foot behind
ARCH_TOP, FLARE_X = 1.27, 1.25
BAND = (1.33, 1.64)
TUR_S, TUR_R, TUR_TOP, TUR_RT = 3.65, 0.69, 2.81, 0.48
GUN_S, TRUNNION, MUZZLE_S = 3.08, 2.57, 1.81
DROP = TYRE_R - RIM_R - 0.02                   # the wreck down on its rims
COIN = 'torretta' if 'moneta_torretta' in sys.argv else 'botola'


class Blindo(A.Build):
    """The Merchants' builder: in the wreck every piece but the tyres sits DROP lower, and the colours stay as built
    (brucia paints them afterwards) but two: the steel scorched to gunmetal, the dark holes (broken glass, open doors,
    torn panels: rubber) black as pitch (fcatrame), darker than the soot round them so that they read."""

    def key(self, k):
        if self.burnt:
            return {'steel': 'gunmetal', 'rubber': 'fcatrame'}.get(k, k)
        return k

    def sym(self, part, pts, k):
        """One solid of `pts` (x, s, z) and their mirror across the middle."""
        return self.solid(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def pair(self, part, pts, k):
        """A solid of `pts` on each side."""
        for sx in (1, -1):
            self.solid(part, [(sx * x, s, z) for x, s, z in pts], k)


def wheel(b, tag, sd, sx, s):
    """A wheel (ruote.tyre), steel rim; in the wreck the tyre burnt off, the rim on the ground."""
    part = 'TYRE_%s%s' % (sd, tag)
    name = lambda: b._name(part)
    if b.burnt:
        c = b.P(sx * TYRE_X, s, RIM_R + 0.02)
        ruote.tyre(b.m, name, c, sx, TYRE_R, TYRE_W, keep=lambda i: False, rim='gunmetal', hub='mud', rim_r=RIM_R)
        b.m.cyl(name(), tuple(c), RIM_R + 0.02, TYRE_W * 0.5, 'gunmetal', axis='X', sides=10)
        return RIM_R + 0.02
    ruote.tyre(b.m, name, b.P(sx * TYRE_X, s, TYRE_R), sx, TYRE_R, TYRE_W, rim='steel', hub='bare', rim_r=RIM_R)
    return TYRE_R


def body(b):
    """The hood, the cab and the body over the wells, the nose's foot, the core, the hull closed between the wheels,
    the tail's foot, the fender flares."""
    H = 'HULL'
    # the hood: its top from the nose (1.53 m) rising to the windscreen's foot, narrower at the nose, its cheeks down
    b.sym(H, [(0.98, 0.30, WELL), (0.98, 0.30, 1.42), (0.73, 0.42, 1.53), (SIDE, SCREEN0[0], WELL), (SIDE, SCREEN0[0], 1.62),
              (0.95, SCREEN0[0], SCREEN0[1])], 'mviola')
    # the cab and the body: upright sides to BEVEL, the bevel to the roof, the windscreen leaning back, the tail
    b.sym(H, [(SIDE, SCREEN0[0], WELL), (SIDE, SCREEN0[0], SCREEN0[1]), (SIDE, 1.99, BEVEL), (ROOF_X, SCREEN1[0], ROOF),
              (ROOF_X, TAIL_TOP, ROOF), (SIDE, LEN, BEVEL), (SIDE, LEN, WELL)], 'mviola')
    b.sym(H, [(0.98, 0.30, SKIRT), (0.98, 0.30, WELL), (0.98, ARCHES[0][0], SKIRT), (0.98, ARCHES[0][0], WELL)], 'mviola')
    b.sym(H, [(CORE, 0.40, 0.62), (CORE, 0.40, WELL), (CORE, 5.70, 0.62), (CORE, 5.70, WELL)], 'mporpora')
    s0, s1 = ARCHES[0][3], ARCHES[1][0]
    b.pair(H, [(x, s, z) for s in (s0, s1) for x, z in ((SIDE, WELL), (SIDE, SKIRT), (CORE, SKIRT), (CORE, WELL))], 'mviola')
    b.pair(H, [(x, s, z) for s in (ARCHES[1][3], LEN) for x, z in ((SIDE, WELL), (SIDE, SKIRT), (CORE, SKIRT), (CORE, WELL))], 'mviola')
    # the flares: wide faceted arches over the wheels, standing out to FLARE_X
    for f0, t0, t1, f1 in ARCHES:
        for sx in (1, -1):
            for (sa, za), (sb, zb), dv in (((f0, SKIRT + 0.02), (t0, ARCH_TOP), -1), ((t1, ARCH_TOP), (f1, SKIRT + 0.02), 1)):
                b.solid(H, [(sx * x, s + dv * o, z + oz) for x in (SIDE - 0.05, FLARE_X)
                            for (s, z), oz in (((sa, za), 0.0), ((sb, zb), 0.0), ((sa, za), 0.06), ((sb, zb), 0.10))
                            for o in ((0.0,) if oz == 0.0 else (0.16,))], 'mviola')
            b.solid(H, [(sx * x, s, z) for s in (t0 - 0.04, t1 + 0.04) for x, z in ((SIDE - 0.05, ARCH_TOP), (FLARE_X, ARCH_TOP),
                                                                                    (FLARE_X - 0.05, 1.37), (SIDE, 1.40))], 'mviola')


def hood_panel(b):
    """The panel on the hood's top in its dark outline, as the sheet shows it from above and at three quarters."""
    H = 'HULL'
    z = lambda s: 1.53 + (SCREEN0[1] - 1.53) * (s - 0.42) / (SCREEN0[0] - 0.42)
    for (x0, x1), (s0, s1), (o0, o1), k in ((((0.50, 0.62)), (0.58, 1.62), (0.004, 0.016), 'mporpora'),
                                            (((0.45, 0.57)), (0.63, 1.57), (0.016, 0.026), 'mviola')):
        b.solid(H, [(sx * (x0 + (x1 - x0) * (s - s0) / (s1 - s0)), s, z(s) + o) for sx in (1, -1) for s in (s0, s1)
                    for o in (o0, o1)], k)


def band(b):
    """The broad white band along the sides and across the tail, standing a little proud."""
    H = 'HULL'
    z0, z1 = BAND
    b.pair(H, [(x, s, z) for x in (SIDE - 0.01, SIDE + 0.012) for s in (SCREEN0[0], LEN - 0.01) for z in (z0, z1)], 'mtela')
    b.box(H, -SIDE - 0.012, SIDE + 0.012, LEN - 0.01, LEN + 0.012, z0, z1, 'mtela')


def front(b, burnt):
    """The nose: the slatted grille in its dark frame, the round lamps in their rims, the bumper and its guards; the
    windscreen behind its two louvred shutters."""
    H = 'HULL'
    b.box(H, -0.48, 0.48, 0.27, 0.31, 0.86, 1.42, 'mporpora')                                    # the grille's frame
    for i in range(7):
        z = 0.92 + i * 0.075
        b.box(H, -0.42, 0.42, 0.25, 0.29, z, z + 0.04, 'steel')
    for sx in (1, -1):                                                                           # the lamps
        b.cyl(H, sx * 0.83, 0.29, 1.20, 0.145, 0.04, 'gunmetal', axis='Y', sides=10)
        if not burnt:
            b.cyl(H, sx * 0.83, 0.265, 1.20, 0.11, 0.03, 'bare', axis='Y', sides=10)
    b.box(H, -1.16, 1.16, 0.05, 0.27, 0.65, 0.87, 'steel')                                      # the bumper
    for sx in (1, -1):
        b.box(H, *sorted((sx * 0.46, sx * 0.60)), 0.0, 0.10, 0.62, 1.05, 'steel')                 # its guards
    # the windscreen's glass and its two shutters, each of five slats over a dark frame
    (sa, za), (sb, zb) = SCREEN0, SCREEN1
    n = Vector((-(zb - za), sb - sa)).normalized() * 0.02
    on = lambda xa, xb, fa, fb, o0, o1, k: b.solid(H, [
        (x, sa + 0.04 + (sb - sa - 0.07) * f + n.x * o, za + 0.04 + (zb - za - 0.07) * f + n.y * o)
        for x in (xa, xb) for f in (fa, fb) for o in (o0, o1)], k)
    on(-0.92, 0.92, 0.0, 1.0, 0.0, 1.0, 'rubber' if burnt else 'glass')          # broken: the dark cab behind
    if burnt:                                                         # a shard of the windscreen left in a corner
        on(0.55, 0.88, 0.05, 0.40, 1.0, 1.3, 'bare')
    for sx in (1, -1):
        if burnt and sx == 1:                                         # a shutter torn off: the dark glass behind
            continue
        xa, xb = sorted((sx * 0.07, sx * 0.86))
        on(xa, xb, 0.05, 0.95, 1.0, 1.6, 'mporpora')
        for i in range(5):
            f = 0.12 + i * 0.17
            on(xa + 0.04, xb - 0.04, f, f + 0.08, 1.6, 2.6, 'mviola')


def sides(b, burnt):
    """Each side: the door in its dark outline, the band across it, its window, hinges and handle; the step; the
    bolted low panel; three slit windows; the mirror on its arm. In the wreck the left door hangs open, the left low
    panel is torn out (its dark hole) and the glass is broken."""
    H = 'HULL'
    d0, d1, foot, top = 2.06, 2.98, 0.86, 2.18
    for sx in (1, -1):
        if burnt and sx == 1:                                         # the dark doorway, the door swung out on its hinges
            b.box(H, *sorted((sx * (SIDE - 0.02), sx * (SIDE + 0.012))), d0, d1, foot, top, 'rubber')
            sw = lambda s, e: (sx * (SIDE + 0.02 + (s - d0) * 0.90 + e), d0 + (s - d0) * 0.42)   # open ~65 degrees
            for z0, z1, k in ((foot, top, 'mviola'), (BAND[0], BAND[1], 'mtela')):
                b.solid(H, [(p[0], p[1], z) for s in (d0, d1) for e in ((0.0, 0.03) if k == 'mviola' else (0.03, 0.04))
                            for p in (sw(s, e),) for z in (z0, z1)], k)
        else:
            b.box(H, *sorted((sx * (SIDE - 0.005), sx * (SIDE + 0.014))), d0 - 0.04, d1 + 0.04, foot - 0.04, top + 0.04, 'mporpora')
            b.solid(H, [(sx * (SIDE + 0.014 + e), s + (0.06 if z < 1.0 else 0.0) * (1 if s == d0 else -1), z)
                        for s in (d0, d1) for z in (foot, top) for e in (0.0, 0.022)], 'mviola')
            b.box(H, *sorted((sx * (SIDE + 0.036), sx * (SIDE + 0.046))), d0, d1, BAND[0], BAND[1], 'mtela')
            b.solid(H, [(sx * (SIDE + 0.036 + e), s, z) for s, z in ((2.25, 1.80), (2.86, 1.80), (2.86, 2.13), (2.36, 2.13))
                        for e in (0.0, 0.015)], 'rubber' if burnt else 'glass')
            if burnt:                                                 # a shard left in the broken window
                b.solid(H, [(sx * (SIDE + 0.052 + e), s, z) for s, z in ((2.27, 1.82), (2.45, 1.82), (2.30, 1.95))
                            for e in (0.0, 0.01)], 'bare')
            for z in (1.0, 1.62):                                     # the hinges at its front edge
                b.box(H, *sorted((sx * (SIDE + 0.03), sx * (SIDE + 0.07))), d0 - 0.06, d0 + 0.06, z, z + 0.12, 'steel')
            b.box(H, *sorted((sx * (SIDE + 0.036), sx * (SIDE + 0.08))), 2.68, 2.86, 1.49, 1.55, 'steel')   # the handle
        if not burnt:                                                 # the step under the door
            b.box(H, *sorted((sx * 0.98, sx * 1.12)), 2.17, 2.88, 0.56, 0.66, 'steel')
            for q in (2.25, 2.80):
                b.box(H, *sorted((sx * 1.00, sx * 1.06)), q - 0.03, q + 0.03, 0.62, SKIRT + 0.02, 'steel')
        # the low panel behind the door, bolted
        torn = burnt and sx == 1
        b.box(H, *sorted((sx * (SIDE - 0.005), sx * (SIDE + 0.014))), 3.16, 3.87, 0.77, 1.32, 'rubber' if torn else 'mporpora')
        if torn:                                                      # the panel torn off its top, hanging down and out
            b.solid(H, [(sx * (SIDE + e + o), s, z) for (s, z, o) in ((3.20, 0.80, 0.0), (3.80, 0.80, 0.0), (3.40, 0.18, 0.30),
                                                                    (3.92, 0.22, 0.30)) for e in (0.01, 0.04)], 'mviola')
        else:
            b.box(H, *sorted((sx * (SIDE + 0.014), sx * (SIDE + 0.036))), 3.20, 3.83, 0.81, 1.28, 'mviola')
            for q in (3.27, 3.76):
                for z in (0.88, 1.21):
                    b.box(H, *sorted((sx * (SIDE + 0.036), sx * (SIDE + 0.055))), q - 0.025, q + 0.025, z - 0.025, z + 0.025, 'steel')
        # three slit windows high along the body, each in a dark frame
        for s0, s1 in ((3.33, 3.70), (4.11, 4.48), (4.92, 5.28)):
            b.box(H, *sorted((sx * (SIDE - 0.005), sx * (SIDE + 0.014))), s0 - 0.04, s1 + 0.04, 1.88, 2.15, 'mporpora')
            b.box(H, *sorted((sx * (SIDE + 0.014), sx * (SIDE + 0.026))), s0, s1, 1.92, 2.11, 'rubber' if burnt else 'glass')
        # the mirror on its arm, out from the cab's front corner
        b.beam(H, (sx * SIDE, 2.02, 1.98), (sx * 1.26, 1.98, 1.98), L1 * 0.5, 'steel')
        b.beam(H, (sx * 1.26, 1.98, 1.98), (sx * 1.26, 1.98, 1.70), L1 * 0.5, 'steel')
        b.box(H, *sorted((sx * 1.20, sx * 1.32)), 1.94, 2.04, 1.68, 2.02, 'steel')


def tail(b, burnt):
    """The tail: the two doors in their dark outline with the line between them, the band across, their windows,
    handles and hinges; the round lamps; the bumper and the tow hook; the exhaust."""
    H = 'HULL'
    b.box(H, -0.64, 0.64, LEN - 0.005, LEN + 0.012, 0.90, 2.20, 'mporpora')
    for sx in (1, -1):
        x0, x1 = sorted((sx * 0.02, sx * 0.62))
        b.box(H, x0, x1, LEN + 0.012, LEN + 0.034, 0.92, 2.18, 'mviola')
        b.box(H, x0, x1, LEN + 0.034, LEN + 0.044, BAND[0], BAND[1], 'mtela')
        b.box(H, *sorted((sx * 0.15, sx * 0.50)), LEN + 0.034, LEN + 0.046, 1.90, 2.05, 'rubber' if burnt else 'glass')
        b.box(H, *sorted((sx * 0.08, sx * 0.20)), LEN + 0.044, LEN + 0.08, 1.48, 1.54, 'steel')            # the handle
        for z in (1.0, 1.95):                                                                          # the hinges
            b.box(H, *sorted((sx * 0.56, sx * 0.68)), LEN + 0.03, LEN + 0.07, z, z + 0.10, 'steel')
        for x, k in ((0.95, 'frosso'), (1.07, 'farancio')):                                         # the lamps
            b.cyl(H, sx * x, LEN + 0.02, 0.98, 0.055, 0.04, 'gunmetal', axis='Y', sides=8)
            if not burnt:
                b.cyl(H, sx * x, LEN + 0.04, 0.98, 0.042, 0.02, k, axis='Y', sides=8)
    b.box(H, -1.10, 1.10, LEN - 0.02, LEN + 0.12, 0.61, 0.84, 'steel')                               # the bumper
    b.box(H, -0.08, 0.08, LEN + 0.12, LEN + 0.24, 0.68, 0.80, 'steel')                               # the tow hook
    b.cyl(H, -0.92, 5.62, 1.05, 0.07, 0.45, 'gunmetal', axis='Z', sides=6)                           # the exhaust


def ring(b, part, c, ro, ri, t, k, sides=20):
    """A flat ring round `c` (its foot), `ro` out, `ri` in, `t` thick: the coin's circle."""
    bm = bmesh.new()
    rings = [[bm.verts.new((c.x + r * math.cos(2 * math.pi * i / sides), c.y + r * math.sin(2 * math.pi * i / sides), c.z + z))
              for i in range(sides)] for r, z in ((ri, t), (ro, t), (ro, 0.0))]
    for a, bb in zip(rings, rings[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            bm.faces.new((a[i], a[j], bb[j], bb[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    for v in bm.verts:
        v.co.z -= b.dz(part)
    return b.m.add(b._name(part), bm, k)


def roof(b):
    """The hatch behind the turret with the coin, a white ring as the sheet draws it (or nothing, the coin on the
    turret's lid), the small hatch ahead of the turret."""
    H = 'HULL'
    b.box(H, -0.58, 0.58, 4.37, 5.58, ROOF - 0.01, ROOF + 0.012, 'mporpora')
    b.box(H, -0.55, 0.55, 4.40, 5.55, ROOF + 0.012, ROOF + 0.035, 'mviola')
    if COIN == 'botola':
        ring(b, H, b.P(0.0, 4.95, ROOF + 0.035), 0.34, 0.27, 0.012, 'mtela')
    b.box(H, -0.86, -0.56, 2.47, 2.73, ROOF - 0.01, ROOF + 0.05, 'mviola')


def turret(b):
    """The round turret, its sides leaning in, the dark collar at its foot, the hatch and its handles on the lid, two
    slits beside the gun; the coin's disc on the lid when asked."""
    T = 'TURRET'
    b.m.cyl(b._name(T), tuple(b.P(0.0, TUR_S, ROOF + 0.03 - b.drop)), TUR_R + 0.03, 0.06, 'mporpora', axis='Z', sides=12)
    b.m.cyl(b._name(T), tuple(b.P(0.0, TUR_S, (ROOF + TUR_TOP) / 2 + 0.03 - b.drop)), TUR_R, TUR_TOP - ROOF - 0.06,
            'mviola', axis='Z', sides=12, r1=TUR_RT)
    b.cyl(T, 0.0, TUR_S + 0.05, TUR_TOP + 0.015, 0.30, 0.03, 'mporpora', axis='Z', sides=12)          # the hatch
    for sx in (1, -1):
        b.box(T, *sorted((sx * 0.12, sx * 0.18)), TUR_S - 0.05, TUR_S + 0.15, TUR_TOP + 0.03, TUR_TOP + 0.08, 'steel')
        b.box(T, *sorted((sx * 0.20, sx * 0.30)), TUR_S - 0.60, TUR_S - 0.48, 2.52, 2.66, 'rubber')    # the slits
    if COIN == 'torretta':
        b.cyl(T, 0.0, TUR_S + 0.05, TUR_TOP + 0.035, 0.28, 0.02, 'mtela', axis='Z', sides=16)


def gun(b):
    """The machine gun on its trunnions: the receiver, the thick perforated jacket, the barrel, the muzzle."""
    G = 'GUN'
    b.box(G, -0.16, 0.16, GUN_S - 0.16, GUN_S + 0.12, TRUNNION - 0.14, TRUNNION + 0.14, 'gunmetal')
    b.cyl(G, 0.0, (2.57 + GUN_S - 0.16) / 2, TRUNNION, L1 / 2, GUN_S - 0.16 - 2.57, 'gunmetal', axis='Y', sides=8)
    for q in (2.66, 2.76, 2.86):                                                                     # the jacket's holes
        b.cyl(G, 0.0, q, TRUNNION, L1 / 2 + 0.008, 0.035, 'rubber', axis='Y', sides=8)
    b.cyl(G, 0.0, (MUZZLE_S + 2.57) / 2, TRUNNION, L1 * 0.4, 2.57 - MUZZLE_S, 'gunmetal', axis='Y', sides=6)
    b.cyl(G, 0.0, MUZZLE_S + 0.06, TRUNNION, L1 / 2, 0.12, 'gunmetal', axis='Y', sides=6)


def paint_purple(n1, n2):
    """The purple burnt, as the sheet's strip (the coordinator, 2026-12-22: not stripped, burnt): dark soot all over
    (rubber and gunmetal, as the rover's and the van's), the brown rust (fruggine) on about a quarter, a scorched mid
    grey on few faces; no purple left, no sand. The holes stay blacker (fcatrame, Blindo.key)."""
    return 'fruggine' if n1 > 0.60 else 'steel' if n2 > 0.84 else 'rubber' if n2 < 0.45 else 'gunmetal'


def paint_dark(n1, n2):
    """The dark purple of the outlines and the underside burnt: soot and blackened steel, a little rust."""
    return 'fruggine' if n1 > 0.70 else 'rubber' if n2 < 0.5 else 'gunmetal'


def paint_white(n1, n2):
    """The band burnt: a scorched mid grey in streaks, under soot and rust like the rest."""
    return 'fruggine' if n1 > 0.62 else 'steel' if n2 > 0.55 else 'gunmetal' if n2 > 0.25 else 'rubber'


BUDGET = 5000


def blindo(burnt=False):
    name = 'mercanti_blindo' + ('_distrutto' if burnt else '') + ('_moneta' if COIN == 'torretta' else '')
    b = Blindo(name, LEN, burnt, drop=DROP if burnt else 0.0)
    rz = {}
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            rz[sd + tag] = wheel(b, tag, sd, sx, s)
    body(b)
    band(b)
    hood_panel(b)
    front(b, burnt)
    sides(b, burnt)
    tail(b, burnt)
    roof(b)
    turret(b)
    gun(b)

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 3.0}
    hull['running'] = json.dumps({'travel': A.TRAVEL, 'tyres': [
        {'x': TYRE_X, 'y': TYRE_R, 'z': -b.Y(s), 'r': TYRE_R, 'w': TYRE_W} for _, s in AXLES]})
    out = [hull]
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            r = rz[sd + tag]
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, r), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = r
            out.append(t)
    tur = b.empty('TURRET', b.P(0, TUR_S, ROOF - b.drop), hull)
    g = b.empty('GUN', b.P(0, GUN_S, TRUNNION - b.drop), tur)
    bpy.context.view_layer.update()
    out += [tur, g]
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    tur_o = b.join('TURRET', 'TURRET_body', tur.matrix_world.translation.copy(), tur)
    if burnt:
        brucia.burn(body_o, {'VC.mviola': paint_purple, 'VC.mtela': paint_white, 'VC.mporpora': paint_dark},
                    spacing=(0.45, 0.85), area=0.2, reach=4.2, cells=(0.45, 0.3))
        brucia.burn(tur_o, {'VC.mviola': paint_purple, 'VC.mporpora': paint_dark}, spacing=(0.3, 0.6), area=0.05, reach=4.2, cells=(0.5, 0.3), seed=11)
    out += [body_o, tur_o]
    out.append(b.join('GUN', 'GUN_body', g.matrix_world.translation.copy(), g))
    out.append(b.empty('FX.muzzle', b.P(0, MUZZLE_S, TRUNNION - b.drop), g))
    out.append(b.empty('FX.exhaust', b.P(-0.92, 5.62, 1.30 - b.drop), hull))
    if burnt:                                      # the turret knocked askew on its ring
        tur.rotation_euler = (math.radians(3), math.radians(-3), math.radians(8))
    b.export(out, BUDGET)


if __name__ == '__main__':
    blindo(False)
    if COIN == 'botola':
        blindo(True)
