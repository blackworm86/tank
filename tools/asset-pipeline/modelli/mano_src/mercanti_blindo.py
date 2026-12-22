"""The Merchants' escort armoured car, by hand (2026-12-22, step 119; catalogo.toml mercanti_blindo), on the Studio's
construction sheet references/concepts/mercanti_blindo/mercanti_blindo-c01.png: a high boxy hull of welded plates on
four big wheels, a sloped nose, slit windows, side doors, a small round turret with one thick machine gun on the
roof; purple with a broad white band along the sides and a big white coin on the turret's lid; no Meshy.

Measured on the sheet's views against its 0-6 m bar: 5.9 m from the bumper to the rear face, 2.35 m wide over the
tyres, the roof at 2.3 m, the turret to 2.8 m. The tyres stand in open wells: the wide body starts above them (1.22 m,
their top at full travel), a narrow core and side skirts between the wheels below it.

Out: assets/models/mercanti_blindo.glb and _distrutto (burnt black, the tyres burnt off to the rims, the turret
knocked askew, the left door hanging open), with the vehicle contract: HULL (extras: budget, collision, running),
TYRE.L/R.01 (front, steering) and .02, TURRET with GUN on the trunnions, FX.muzzle, FX.exhaust. Origin on the
ground in the middle of the length; Blender's frame, front -Y, x the car's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_blindo.py -- [export]"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import bpy
from mathutils import Matrix, Vector

L1 = A.L1
LEN = 5.9
TYRE_R, TYRE_W, TYRE_X = 0.54, 0.42, 0.95
AXLES = (('01', 1.02), ('02', 4.60))
WELL = TYRE_R * 2 + A.TRAVEL + 0.025          # the wide body's underside, over the tyres at full travel
SIDE, ROOF_X, ROOF = 1.17, 0.98, 2.30
TUR_S, TUR_R, TUR_TOP = 3.65, 0.62, 2.80
GUN_S, TRUNNION = 3.08, 2.57


def blindo(burnt=False):
    b = A.Build('mercanti_blindo' + ('_distrutto' if burnt else ''), LEN, burnt, drop=0.18 if burnt else 0.0)
    H = 'HULL'
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            b.tyre(tag, sd, sx, s, TYRE_R, TYRE_W, TYRE_X)
    # the body over the wells: the hood rising from the nose, the windscreen leaning back, sides leaning in to the roof
    b.solid(H, [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                ((1.00, 0.25, WELL), (1.00, 0.25, 1.30), (1.12, 1.00, WELL), (1.12, 1.00, 1.58),
                 (SIDE, 1.60, WELL), (SIDE, 1.60, 1.70), (ROOF_X, 1.60, ROOF),
                 (SIDE, LEN, WELL), (SIDE, LEN, 1.70), (ROOF_X, LEN, ROOF))], 'mviola')
    # below it: the nose, the narrow core, the skirts between the wheels, the rear overhang
    b.solid(H, [(sx * 1.00, s, z) for sx in (1, -1) for s, z in ((0.12, 0.72), (0.12, 1.18), (0.46, 0.62), (0.46, WELL))], 'mviola')
    b.box(H, -0.68, 0.68, 0.40, 5.60, 0.55, WELL, 'mporpora')
    b.both(H, 0.68, SIDE, 1.66, 3.96, 0.72, WELL, 'mviola')
    b.box(H, -SIDE, SIDE, 5.18, LEN, 0.72, WELL, 'mviola')
    # the angular arches outside the tyres
    for _, s in AXLES:
        for sx in (1, -1):
            xs = sorted((sx * (SIDE + 0.01), sx * (SIDE + 0.12)))
            b.box(H, *xs, s - 0.56, s + 0.56, WELL, WELL + 0.12, 'mporpora')
            for d in (-1, 1):
                b.solid(H, [(x, s + d * a, z) for x in xs for a, z in ((0.56, WELL), (0.56, WELL + 0.12), (0.80, 0.92), (0.80, 1.02))], 'mporpora')
    # the broad white band along the sides and across the back
    b.both(H, SIDE, SIDE + 0.02, 1.62, LEN, 1.32, 1.62, 'mtela')
    b.box(H, -SIDE, SIDE, LEN, LEN + 0.02, 1.32, 1.62, 'mtela')
    # windows: the windscreen's two slits, the front door's window, four slits along each side
    x0 = lambda z: SIDE - (SIDE - ROOF_X) * (z - 1.70) / (ROOF - 1.70)
    for sx in (1, -1):
        b.solid(H, [(sx * x, s, z) for x in (0.12, 0.92) for s, z in ((1.21, 1.84), (1.37, 2.10), (1.18, 1.84), (1.34, 2.10))], 'glass')
        b.solid(H, [(sx * (x0(z) + e), s, z) for s in (1.70, 2.35) for z in (1.76, 2.14) for e in (-0.03, 0.02)], 'glass')
        for s in (2.55, 3.25, 3.95, 4.65):
            b.solid(H, [(sx * (x0(z) + e), s + ds, z) for ds in (0.0, 0.36) for z in (1.92, 2.06) for e in (-0.03, 0.02)], 'glass')
        if not burnt:                                     # the door's edge and its step
            b.box(H, *sorted((sx * SIDE, sx * (SIDE + 0.02))), 2.42, 2.48, WELL, 2.10, 'mporpora')
        b.box(H, *sorted((sx * 0.9, sx * 1.22)), 1.75, 2.40, 0.62, 0.70, 'steel')
        b.box(H, *sorted((sx * 1.10, sx * 1.34)), 1.55, 1.62, 1.86, 2.10, 'gunmetal')              # the mirror
    # the front: bumper, grille, lamps; the back: bumper, the doors' seam, the tow hook
    b.box(H, -1.15, 1.15, 0.0, 0.14, 0.52, 0.74, 'steel')
    b.box(H, -0.46, 0.46, 0.09, 0.13, 0.80, 1.12, 'gunmetal')
    for sx in (1, -1):
        b.cyl(H, sx * 0.76, 0.12, 1.00, 0.11, 0.05, 'mtela', axis='Y', sides=8)
    b.box(H, -1.10, 1.10, LEN, LEN + 0.12, 0.60, 0.78, 'steel')
    b.box(H, -0.02, 0.02, LEN, LEN + 0.03, 0.85, 2.10, 'mporpora')
    b.box(H, -0.08, 0.08, LEN + 0.10, LEN + 0.28, 0.62, 0.72, 'steel')
    # the roof: a hatch at the front (the coin is on the turret's lid, see below)
    b.box(H, -0.40, 0.40, 1.95, 2.55, ROOF, ROOF + 0.05, 'mporpora')
    # the turret: a low eight-sided cone, its hatch; the gun: mantlet, barrel, the ammo box
    b.m.cyl(b._name('TURRET'), tuple(b.P(0.0, TUR_S, (ROOF + TUR_TOP) / 2 + 0.03 - b.drop)), TUR_R, TUR_TOP - ROOF - 0.06,
            b.key('mviola'), axis='Z', sides=8, r1=TUR_R * 0.74)
    # the Merchants' coin on the turret's lid, whole and white, the car's highest point: from above it says «Merchants»
    # (on the roof behind the turret the turret hid half of it, a half ring under the filter; coordinator 2026-12-22)
    b.cyl('TURRET', 0.0, TUR_S, TUR_TOP + 0.01, TUR_R * 0.70, 0.04, 'mtela', axis='Z', sides=12)
    b.box('GUN', -0.16, 0.16, GUN_S - 0.14, GUN_S + 0.12, TRUNNION - 0.14, TRUNNION + 0.14, 'gunmetal')
    b.cyl('GUN', 0.0, GUN_S - 0.70, TRUNNION, L1 * 0.4, 1.12, 'gunmetal', axis='Y', sides=6)
    b.cyl('GUN', 0.0, GUN_S - 1.22, TRUNNION, 0.09, 0.12, 'gunmetal', axis='Y', sides=6)
    if burnt:                                      # the left door torn open on its front hinge
        a = math.radians(62)
        hinge = (SIDE + 0.02, 1.70)
        pts = []
        for ds in (0.0, 0.72):
            for t in (0.0, 0.05):
                x = hinge[0] + math.sin(a) * ds + math.cos(a) * t
                s = hinge[1] + math.cos(a) * ds - math.sin(a) * t
                for z in (WELL - 0.25, 2.12):
                    pts.append((x, s, z))
        b.solid(H, pts, 'mviola')
    else:
        b.cyl(H, -0.92, 5.62, 1.05, 0.07, 0.45, 'gunmetal', axis='Z', sides=6)                   # the exhaust

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = 1500
    hull['collision'] = {'radius': 3.0}
    hull['running'] = json.dumps({'travel': A.TRAVEL, 'tyres': [
        {'x': TYRE_X, 'y': TYRE_R, 'z': -b.Y(s), 'r': TYRE_R, 'w': TYRE_W} for _, s in AXLES]})
    out = [hull]
    rz = TYRE_R * 0.66 if burnt else TYRE_R
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, rz), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = rz
            out.append(t)
    turret = b.empty('TURRET', b.P(0, TUR_S, ROOF - b.drop), hull)
    gun = b.empty('GUN', b.P(0, GUN_S, TRUNNION - b.drop), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    out.append(b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull))
    out.append(b.join('TURRET', 'TURRET_body', turret.matrix_world.translation.copy(), turret))
    out.append(b.join('GUN', 'GUN_body', gun.matrix_world.translation.copy(), gun))
    out.append(b.empty('FX.muzzle', b.P(0, GUN_S - 1.30, TRUNNION - b.drop), gun))
    out.append(b.empty('FX.exhaust', b.P(-0.92, 5.62, 1.30 - b.drop), hull))
    if burnt:                                      # the turret knocked askew on its ring
        turret.rotation_euler = (math.radians(6), math.radians(-5), math.radians(24))
    b.export(out, 1500)


if __name__ == '__main__':
    blindo(False)
    blindo(True)
