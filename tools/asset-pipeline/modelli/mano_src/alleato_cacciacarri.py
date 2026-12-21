"""Our tank destroyer, by hand (2026-12-21), on the director's construction sheet
references/concepts/alleato_cacciacarri/alleato_cacciacarri-c01.png (catalogo.toml alleato_cacciacarri, step m109): a
low casemate with sloped sides and glacis, no turret, a very long gun with a muzzle brake in a round mount in the
glacis, five big road wheels a side, a cupola on the right of the roof, boxes on the fenders, the engine deck behind.

Measured on the sheet's side and top views against its 0-6 m bar: 6.47 m brought to the catalogue's 6.6 m along
(x 1.02), the sheet's 3.29 m width to the catalogue's 3.0 m (x 0.91), heights as drawn. The gun's mount is the TURRET:
a round collar in a slot of the glacis, so it turns clear of the cheeks round it; how far the gun itself may swing
before it meets the casemate is the motion check's to say. The sheet's camouflage and fine detail are left out (rules
L3, L8). The origin is on the ground under the middle of the tracks.

Out: tools/asset-pipeline/modelli/mano/alleato_cacciacarri.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame
(front -Y, x the vehicle's left, metres); costruisci.py with ricette/alleato_cacciacarri.toml cuts the parts, lays the
running gear and writes assets/models/alleato_cacciacarri.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_cacciacarri.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, patches, ROOT

m = Model('ALLEATO_CACCIACARRI')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'alleato_cacciacarri.glb')
SL, SW = 1.02, 0.91            # the sheet's metres to the catalogue's: along, across
WL = 0.90                      # the lower hull's half width, between the tracks (0.945-1.365)
GUARD = 1.22                   # the fenders, over the tracks' top run (1.18)
BASE = GUARD + 0.05            # the casemate's underside, on the fenders
ROOF = 2.24
DECK = 1.76
COLLAR = (2.15, 0.36, 1.60, 2.10)     # the gun's mount: along, radius, floor, top (ricette/alleato_cacciacarri.toml)
SLOT_X, SLOT_Z = 0.42, 1.75    # the slot in the glacis round the collar: half width, its back wall
TRUN = (2.49, 1.84)            # the trunnions: along, up, just inside the collar's face (rule M8)


def zd(d):
    """The game's along (z forward) of a point `d` sheet metres behind the front."""
    return (3.26 - d) * SL


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


WIDE, NARROW = 1.40 * SW, 0.96 * SW          # the casemate's sides at its foot and at its roof
FRONT, ROOF_F, ROOF_R, BACK = zd(0.22), zd(2.12), zd(3.99), zd(4.17)


def glacis(z):
    """The glacis' height at `z`: from the bow's edge (1.25 m up) to the roof's front."""
    return 1.25 + (FRONT - z) / (FRONT - ROOF_F) * (ROOF - 1.25)


def glacis_at(h):
    """Where along the glacis reaches height `h`."""
    return FRONT - (h - 1.25) / (ROOF - 1.25) * (FRONT - ROOF_F)


def side_at(h):
    """The casemate's half width at height `h`, its sides leaning in from the foot to the roof."""
    return WIDE - (WIDE - NARROW) * (h - BASE) / (ROOF - BASE)


# ---- HULL: the lower hull, the fenders and their boxes, the engine deck ----------------------------------------------------
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((-3.20, 0.60), (-3.00, 0.42), (2.90, 0.42), (3.25, 0.80), (3.25, GUARD),
                                                  (-3.20, GUARD))], 'paint2', mirror=True)
both('HULL_fender', 1.00, 1.37, zd(6.45), zd(0.0), GUARD, BASE, 'paint2')
both('HULL_mudbox', 1.00, 1.37, zd(0.99), zd(0.0), BASE, 1.42, 'paint2')
both('HULL_box', 1.12, 1.35, zd(6.10), zd(4.25), BASE, 1.55, 'paint2')
m.solid('HULL_deck', [B(x, z, h) for x in (1.10, -1.10) for z, h in ((BACK, BASE), (BACK, DECK), (zd(6.25), DECK),
                                                                     (zd(6.44), 1.30), (zd(6.44), BASE))], 'paint')
both('HULL_grille', 0.10, 0.80, zd(6.00), zd(4.40), DECK - 0.01, DECK + 0.015, 'gunmetal')

# ---- HULL: the casemate behind the slot, its two cheeks beside it and the chin under the collar -----------------------------
hs = glacis(SLOT_Z)
m.solid('HULL_casemate', [B(x, z, h) for s in (1, -1) for x, z, h in
                          ((s * WIDE, SLOT_Z, BASE), (s * side_at(hs), SLOT_Z, hs), (s * NARROW, ROOF_F, ROOF),
                           (s * NARROW, ROOF_R, ROOF), (s * side_at(1.81), BACK, 1.81), (s * WIDE, BACK, BASE))], 'paint')
for s in (1, -1):
    m.solid('HULL_cheek.%d' % s, [B(s * x, z, h) for x, z, h in
                                  ((SLOT_X, FRONT, BASE - 0.05), (WIDE, FRONT, BASE - 0.05), (SLOT_X, FRONT, 1.25),
                                   (WIDE, FRONT, 1.25), (SLOT_X, SLOT_Z, hs), (side_at(hs), SLOT_Z, hs),
                                   (SLOT_X, SLOT_Z, BASE), (WIDE, SLOT_Z, BASE))], 'paint')
m.solid('HULL_chin', [B(s * SLOT_X, z, h) for s in (1, -1) for z, h in
                      ((FRONT, BASE - 0.05), (FRONT, 1.25), (glacis_at(COLLAR[2]), COLLAR[2]), (SLOT_Z, COLLAR[2]),
                       (SLOT_Z, BASE - 0.05))], 'paint')
# the cupola on the right of the roof, a hatch on the left
m.cyl('HULL_cupola', B(-0.48 * SW, zd(3.40), ROOF + 0.10), 0.38, 0.20, 'paint2', sides=8)
box('HULL_hatch', 0.30, 0.70, zd(3.75), zd(3.15), ROOF - 0.01, ROOF + 0.04, 'plate')

# ---- TURRET: the gun's round collar in the slot --------------------------------------------------------------------------
m.cyl('TURRET_collar', B(0, COLLAR[0], (COLLAR[2] + COLLAR[3]) / 2), COLLAR[1], COLLAR[3] - COLLAR[2], 'paint2', sides=12)

# ---- GUN: very long, a heavier sleeve at the root, the muzzle brake ------------------------------------------------------
tip = zd(-2.30)
root, joint, brake = COLLAR[0] + 0.30, COLLAR[0] + 1.40, tip - 0.30
m.cyl('GUN_sleeve', B(0, (root + joint) / 2, TRUN[1]), 0.13, joint - root, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_barrel', B(0, (joint + brake) / 2, TRUN[1]), 0.11, brake - joint, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_brake', B(0, (brake + tip) / 2, TRUN[1]), 0.17, tip - brake, 'gunmetal', axis='Y', sides=8)

# our patches on the faces that show from above, rust one patch in five
paint = [o for o in m.objs if o.name.startswith(('HULL_casemate', 'HULL_cheek', 'HULL_deck'))]
m.camo(paint, patches(53, 26, (-1.3, -3.2, 1.3), (1.3, 3.2, 2.3), ['paint2', 'paint2', 'rust', 'paint2', 'paint2'],
                      r=(0.32, 0.52)), base='paint', cell=0.36)

print('ALLEATO_CACCIACARRI', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, OUT)
