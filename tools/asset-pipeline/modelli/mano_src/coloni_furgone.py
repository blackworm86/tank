"""The Free Peoples' farm van, by hand (2026-12-22, step 128; catalogo.toml coloni_furgone), on the Studio's sheet
references/concepts/coloni_furgone/coloni_furgone-c01.png: an old farm lorry, a short rounded cab, a long open bed with
low plank sides, four chunky wheels on a high chassis, a spare wheel behind the cab, sacks and a crate in the bed; the
cab ultramarine, the planks walnut, the cab's roof pale periwinkle with the Free Peoples' house (an ultramarine
pentagon, its point forward) filling it, so that from above it reads blue; no Meshy.

Measured on the sheet's side view against its 0-5 m bar: 5.0 m from the bumper to the bed's tail, 2.0 m wide, the
cab's roof at 2.1 m, the bed's floor at 1.05 m and its sides to 1.5 m, the wheels 0.9 m across, the axles 0.95 and
3.65 m from the front.

Out: assets/models/coloni_furgone.glb and _distrutto (burnt black, the cab's roof caved in, the tyres burnt off to the
rims, the plank sides broken), with the vehicle contract: HULL (extras: budget, collision, running), TYRE.L/R.01
(front, steering) and .02, FX.exhaust. Origin on the ground in the middle of the length; Blender's frame, front -Y, x
the van's left, metres. The Merchants' builder (mercanti_autotreno.Build) with the factions' colours.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/coloni_furgone.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
from mathutils import Vector

LEN = 5.0
TYRE_R, TYRE_W, TYRE_X = 0.45, 0.32, 0.80
AXLES = (('01', 0.95), ('02', 3.65))
FRAME = 0.78                     # the chassis' top
HOOD_S, CAB_S, BED_S = 0.10, 1.05, 2.15      # where the hood, the cab and the bed start along the length
ROOF, BED_Z, SIDE_Z, HALF = 2.10, 1.08, 1.52, 1.00
WELL = 2 * TYRE_R + 0.10 + 0.02   # over the tyres at full travel: the cab's sides and the bed's floor start here


class Van(A.Build):
    """The builder with the factions' keys burnt as a wreck."""

    def key(self, k):
        if not self.burnt:
            return k
        return {'fblu': 'rubber', 'fpervinca': 'gunmetal', 'boot': 'rubber', 'glass': 'rubber', 'steel': 'gunmetal',
                'canvas': 'rubber', 'mud': 'rubber'}.get(k, k)


def furgone(burnt=False):
    b = Van('coloni_furgone' + ('_distrutto' if burnt else ''), LEN, burnt, drop=0.16 if burnt else 0.0)
    H = 'HULL'
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            b.tyre(tag, sd, sx, s, TYRE_R, TYRE_W, TYRE_X)
    # the chassis rails, high, and the round fenders over the front wheels
    b.both(H, 0.30, 0.45, 0.25, LEN - 0.05, 0.55, FRAME, 'gunmetal')
    s1 = AXLES[0][1]
    for sx in (1, -1):
        b.solid(H, [(sx * x, s1 + ds, z) for x in (0.60, HALF - 0.02) for ds, z in
                    ((-0.58, 0.80), (-0.42, WELL + 0.02), (0.42, WELL + 0.02), (0.58, 0.80), (-0.40, WELL + 0.14),
                     (0.40, WELL + 0.14))], 'fblu')
    # the hood, rounded: narrower at its top, falling to the grille
    roof = ROOF - (0.35 if burnt else 0.0)
    b.solid(H, [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                ((0.62, HOOD_S, FRAME), (0.55, HOOD_S, 1.32), (0.62, CAB_S, FRAME), (0.66, CAB_S, 1.45),
                 (0.45, HOOD_S + 0.10, 1.40), (0.50, CAB_S, 1.52))], 'fblu')
    # the cab: walls to the windows, the windscreen in two panes leaning back, the roof (caved in on the wreck)
    b.box(H, -0.60, 0.60, CAB_S, BED_S - 0.05, FRAME, WELL + 0.02, 'fblu')
    b.solid(H, [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                ((HALF - 0.05, CAB_S, WELL), (HALF - 0.05, CAB_S, 1.55), (HALF - 0.05, BED_S - 0.05, WELL),
                 (HALF - 0.05, BED_S - 0.05, 1.55))], 'fblu')
    b.solid(H, [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                ((HALF - 0.05, CAB_S, 1.55), (HALF - 0.05, BED_S - 0.05, 1.55), (HALF - 0.12, CAB_S + 0.25, roof - 0.05),
                 (HALF - 0.12, BED_S - 0.05, roof - 0.05))], 'glass')
    b.solid(H, [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                ((HALF - 0.10, CAB_S + 0.22, roof - 0.06), (HALF - 0.10, BED_S - 0.03, roof - 0.06),
                 (HALF - 0.16, CAB_S + 0.32, roof), (HALF - 0.16, BED_S - 0.08, roof))], 'fpervinca')
    # the windscreen's middle bar and the side windows' frames
    b.box(H, -0.04, 0.04, CAB_S + 0.0, CAB_S + 0.28, 1.55, roof - 0.04, 'fblu')
    b.both(H, HALF - 0.06, HALF - 0.03, CAB_S + 0.60, CAB_S + 0.68, 1.55, roof - 0.06, 'fblu')
    # the Free Peoples' house on the roof: an ultramarine pentagon, its point toward the front, filling the roof
    hs, he, hw = CAB_S + 0.36, BED_S - 0.14, 0.62
    if not burnt:
        b.solid(H, [(x, s, roof + dz) for dz in (0.0, 0.025) for x, s in
                    ((-hw, he), (hw, he), (hw, hs + 0.30), (0.0, hs), (-hw, hs + 0.30))], 'fblu')
    # the front: bumper, grille, round lamps; the doors' line
    b.box(H, -HALF + 0.02, HALF - 0.02, -0.05, 0.10, 0.62, 0.78, 'steel')
    b.box(H, -0.36, 0.36, 0.08, 0.13, 0.85, 1.28, 'gunmetal')
    for sx in (1, -1):
        b.cyl(H, sx * 0.48, 0.10, 1.20, 0.10, 0.06, 'canvas', axis='Y', sides=8)
        b.box(H, *sorted((sx * (HALF - 0.05), sx * (HALF - 0.03))), CAB_S + 0.05, CAB_S + 0.08, WELL, 1.52, 'gunmetal')
    # the bed: its floor, the low plank sides, the tailgate (broken on the wreck)
    b.box(H, -0.60, 0.60, BED_S, LEN, FRAME, WELL, 'gunmetal')
    b.box(H, -HALF, HALF, BED_S, LEN, WELL, BED_Z, 'boot')
    if burnt:
        b.both(H, HALF - 0.06, HALF, BED_S + 0.10, BED_S + 1.30, BED_Z, SIDE_Z - 0.12, 'boot')
        b.both(H, HALF - 0.06, HALF, BED_S + 1.90, LEN - 0.40, BED_Z, BED_Z + 0.22, 'boot')
        b.box(H, -HALF, -0.10, LEN - 0.06, LEN, BED_Z, BED_Z + 0.30, 'boot')
    else:
        b.both(H, HALF - 0.06, HALF, BED_S, LEN, BED_Z, SIDE_Z, 'boot')
        b.box(H, -HALF, HALF, LEN - 0.06, LEN, BED_Z, SIDE_Z, 'boot')
        b.box(H, -HALF, HALF, BED_S, BED_S + 0.06, BED_Z, SIDE_Z + 0.10, 'boot')
        # the stakes along the sides, darker, and the spare wheel standing behind the cab
        for s in (BED_S + 0.95, BED_S + 1.90):
            b.both(H, HALF - 0.01, HALF + 0.03, s - 0.04, s + 0.04, BED_Z - 0.10, SIDE_Z, 'gunmetal')
        b.cyl(H, -0.55, BED_S + 0.25, BED_Z + TYRE_R, TYRE_R, 0.26, 'rubber', axis='Y', sides=10)
        # the load: two sacks and a crate
        b.box(H, 0.05, 0.65, BED_S + 0.55, BED_S + 1.15, BED_Z, BED_Z + 0.50, 'mud')
        for x, s in ((-0.35, BED_S + 1.25), (0.10, BED_S + 1.55)):
            b.solid(H, [(x + dx, s + ds, z) for dx, ds, z in
                        ((-0.22, -0.18, BED_Z), (0.22, -0.18, BED_Z), (-0.22, 0.18, BED_Z), (0.22, 0.18, BED_Z),
                         (-0.15, -0.12, BED_Z + 0.36), (0.15, -0.12, BED_Z + 0.36), (-0.15, 0.12, BED_Z + 0.36),
                         (0.15, 0.12, BED_Z + 0.36))], 'canvas')
        b.cyl(H, 0.78, BED_S - 0.20, 0.70, 0.05, 0.30, 'gunmetal', axis='Y', sides=6)               # the exhaust's tail
    # the back: bumper, the tow hook
    b.box(H, -0.85, 0.85, LEN - 0.02, LEN + 0.10, 0.62, 0.74, 'steel')
    b.box(H, -0.06, 0.06, LEN + 0.08, LEN + 0.22, 0.60, 0.70, 'gunmetal')

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = 1000
    hull['collision'] = {'radius': 2.6}
    hull['running'] = json.dumps({'travel': A.TRAVEL, 'tyres': [
        {'x': TYRE_X, 'y': TYRE_R, 'z': -b.Y(s), 'r': TYRE_R, 'w': TYRE_W} for _, s in AXLES]})
    out = [hull]
    rz = TYRE_R * 0.66 if burnt else TYRE_R
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, rz), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = rz
            out.append(t)
    out.append(b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull))
    out.append(b.empty('FX.exhaust', b.P(0.78, BED_S - 0.36, 0.70 - b.drop), hull))
    b.export(out, 1000)


if __name__ == '__main__':
    furgone(False)
    furgone(True)
