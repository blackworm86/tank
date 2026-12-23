"""The main weapons, by hand (2026-12-19), each on its construction sheet in references/concepts/arma_<id>/ and on
the standard mount (design/pipeline-modelli.md 4.1): MANT_* is fixed to the turret (the plate 0.8 x 0.6 x 0.35 m
behind the elevation axis, the housing in front of it), GUN_* elevates. The mount's frame: the origin on the
elevation axis at the plate's front face, front -Y, x the game's left, metres. Measured with profilo.py, the sheets'
own scale bars being wrong: every sheet is scaled by its plate (0.6 m tall in the side view, 0.8 m wide in the top
view). The effects' points are empties named as agreed with the weapons session (production/piano-armi.md): FX.muzzle
on every mouth, FX.muzzle.2 on a second one, FX.launch.N on each tube, FX.exhaust behind tubes, FX.wire, FX.heat,
PILOT. Detail is drawn to read in the pixel filter's blocks (B = 0.18 m): big parts in contrasting colours, not
micro-geometry.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/armi.py -- export <id ...|all>"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, patches, tris, export, ROOT, B


def plate(m, key='paint'):
    """The standard mount's plate, behind the axis, its bolted rim a shade darker."""
    m.box('MANT_plate', -0.40, 0.40, 0.0, 0.35, -0.30, 0.30, key)
    m.box('MANT_rim', -0.36, 0.36, -0.02, 0.0, -0.26, 0.26, 'paint2' if key == 'paint' else 'gunmetal')


def trunnion_drum(m, r, half):
    """A dark drum on the elevation axis, fixed with the plate, half sunk in it: the elevating part's root turns
    inside it at every elevation, so no gap opens between the plate and what elevates (the coordinator, 2026-12-23:
    the starting guns came away from their plates at +35 degrees). `r` past the root's farthest corner from the axis,
    `half` its half length across."""
    m.cyl('MANT_drum', (0.0, 0.0, 0.0), r, 2 * half, 'gunmetal', axis='X', sides=12)


def wear(m, names, seed, keys=('rust', 'paint2'), n=10, base='paint', lo=(-0.6, -3.2, -0.4), hi=(0.6, 0.4, 0.4)):
    """Rust and darker patches on the pieces of `base` colour, in cells of 2 x 2 blocks."""
    objs = [o for o in m.objs if o.type == 'MESH' and o.name in names]
    m.camo(objs, patches(seed, n, lo, hi, list(keys), r=(0.14, 0.26)), base=base)


def c75(m):
    """The 75 mm gun (arma_c75-c02.png): a flat mantlet face on the plate, a curved yoke, a sleeve, a long barrel
    stepping down, a box muzzle brake with a window each side. All gunmetal, rust spots."""
    plate(m, 'gunmetal')
    m.box('MANT_face', -0.34, 0.34, -0.14, 0.0, -0.26, 0.22, 'gunmetal')
    m.box('MANT_sight', 0.20, 0.30, -0.16, -0.14, 0.02, 0.10, 'rubber')
    trunnion_drum(m, 0.28, 0.28)                       # the yoke's root, cut 0.16 m ahead (M8), turns 0.26 m out
    m.solid('GUN_yoke', [(x, y, z) for x in (-0.26, 0.26) for y, z in ((-0.14, 0.20), (-0.14, -0.20), (-0.27, 0.15),
                                                                       (-0.27, -0.16))], 'gunmetal')
    m.lathe('GUN_barrel', [(-0.22, 0.14), (-0.35, 0.14), (-0.35, 0.11), (-1.19, 0.10), (-1.19, 0.075), (-1.82, 0.075)],
            'gunmetal')
    m.box('GUN_brake', -0.13, 0.13, -2.12, -1.82, -0.12, 0.12, 'gunmetal')
    for sx in (1, -1):
        m.box('GUN_window.%d' % sx, *sorted((sx * 0.125, sx * 0.135)), -2.07, -1.94, -0.07, 0.07, 'rubber')
    m.box('GUN_bore', -0.05, 0.05, -2.125, -2.12, -0.05, 0.05, 'rubber')
    wear(m, ('MANT_plate', 'MANT_face', 'GUN_yoke'), 75, keys=('rust',), n=6, base='gunmetal')
    m.empty('FX.muzzle', (0.0, -2.12, 0.0))


def ac25(m):
    """The 25 mm autocannon (arma_ac25-c01.png): an olive receiver with the cocking lever, the ammunition box on the
    left, an armoured ring, a thick barrel jacket then the long barrel, the flash hider."""
    plate(m)
    m.box('MANT_neck', -0.13, 0.13, -0.21, 0.0, -0.10, 0.15, 'gunmetal')
    trunnion_drum(m, 0.30, 0.18)                       # the receiver's root, cut 0.20 m ahead (M8), turns 0.30 m out
    Z = 0.03                                                          # the barrel's line, a little over the axis
    m.box('GUN_receiver', -0.16, 0.16, -0.86, -0.11, -0.15, 0.22, 'paint')
    m.box('GUN_top', -0.11, 0.11, -0.80, -0.20, 0.22, 0.25, 'gunmetal')
    m.slab('GUN_lever', (-0.17, -0.40, -0.05), (0.04, 0.34, 0.07), 'gunmetal', rx=-18)
    m.solid('GUN_nose', [(x, y, z) for x in (-0.16, 0.16) for y, z in ((-0.86, 0.20), (-0.86, -0.15), (-0.97, 0.17),
                                                                       (-0.97, -0.11))], 'paint')
    m.box('GUN_ammo', 0.17, 0.50, -0.80, -0.50, -0.20, 0.18, 'paint2')
    m.box('GUN_ammolid', 0.15, 0.52, -0.82, -0.48, 0.18, 0.22, 'paint')
    m.box('GUN_chute', 0.10, 0.18, -0.74, -0.56, -0.02, 0.10, 'gunmetal')
    m.cyl('GUN_ring', (0.0, -1.04, Z), 0.24, 0.08, 'paint', axis='Y', sides=12)
    m.lathe('GUN_barrel', [(-0.97, 0.12), (-1.67, 0.12), (-1.67, 0.075), (-2.80, 0.075), (-2.80, 0.11), (-3.06, 0.11),
                           (-3.06, 0.08)], 'gunmetal', centre=(0.0, Z))
    wear(m, ('MANT_plate', 'GUN_receiver', 'GUN_nose', 'GUN_ring', 'GUN_ammolid'), 25)
    m.empty('FX.muzzle', (0.0, -3.06, Z))


def c105(m):
    """The 105 mm gun (arma_c105-c01.png): an olive breech housing on the plate, a big leaning shield with a
    sight, the collar, the barrel with its fume extractor, olive with rust. The housing elevates with the gun and runs
    into the shield (2026-12-23: fixed, it left a slit before the shield at 0 degrees and fell 0.4 m below it at +35),
    its back turning in the dark drum on the plate."""
    plate(m)
    trunnion_drum(m, 0.30, 0.24)                       # the housing's root, cut 0.17 m ahead (M8), turns 0.27 m out
    m.box('GUN_housing', -0.20, 0.20, -0.72, 0.0, -0.19, 0.20, 'paint')
    m.box('GUN_band', -0.21, 0.21, -0.30, -0.22, -0.20, 0.21, 'paint2')
    m.slab('GUN_shield', (0.0, -0.73, 0.0), (0.82, 0.12, 0.58), 'paint', rx=-12)
    m.box('GUN_sight', -0.36, -0.24, -0.81, -0.74, 0.04, 0.16, 'glass')
    m.lathe('GUN_barrel', [(-0.62, 0.15), (-0.88, 0.15), (-0.88, 0.115), (-1.22, 0.115), (-1.22, 0.08), (-1.57, 0.08),
                           (-1.57, 0.115), (-1.98, 0.115), (-1.98, 0.08), (-3.00, 0.08), (-3.00, 0.095), (-3.06, 0.095)],
            'gunmetal')
    wear(m, ('MANT_plate', 'GUN_housing', 'GUN_shield'), 105)
    m.empty('FX.muzzle', (0.0, -3.06, 0.0))


def gl(m):
    """The drum grenade launcher (arma_gl-c01.png): a receiver, the big ribbed drum on the left, an olive front
    housing, a short fat barrel with a lip."""
    plate(m)
    m.box('MANT_neck', -0.13, 0.13, -0.21, 0.0, -0.11, 0.13, 'gunmetal')
    Z = 0.05
    m.box('GUN_receiver', -0.15, 0.15, -0.87, -0.21, -0.12, 0.20, 'gunmetal')
    m.cyl('GUN_drum', (0.36, -0.75, -0.11), 0.22, 0.42, 'paint', axis='Y', sides=14)
    for i, y in enumerate((-0.60, -0.75, -0.90)):
        m.cyl('GUN_rib%d' % i, (0.36, y, -0.11), 0.235, 0.05, 'paint2', axis='Y', sides=14)
    m.cyl('GUN_hub', (0.36, -0.53, -0.11), 0.08, 0.04, 'gunmetal', axis='Y', sides=8)
    m.solid('GUN_housing', [(x, y, z) for x in (-0.25, 0.25) for y, z in ((-0.87, 0.28), (-0.87, -0.17), (-1.20, 0.28),
                                                                          (-1.24, 0.22), (-1.24, -0.12), (-1.18, -0.17))],
            'paint')
    m.lathe('GUN_barrel', [(-1.24, 0.13), (-1.86, 0.13), (-1.86, 0.155), (-1.96, 0.155), (-1.96, 0.10)], 'gunmetal',
            centre=(0.0, Z))
    wear(m, ('MANT_plate', 'GUN_drum', 'GUN_housing'), 40)
    m.empty('FX.muzzle', (0.0, -1.96, Z))


def tubes(m, prefix, y, cols, rows, r, key_rim='steel'):
    """Launch tubes' mouths on a face at `y`: a rim and a dark bore each, and an FX.launch.N at each mouth, numbered
    left to right (+x first) and top to bottom."""
    n = 0
    for z in rows:
        for x in cols:
            n += 1
            m.cyl('%s_tube%d' % (prefix, n), (x, y - 0.015, z), r, 0.05, key_rim, axis='Y', sides=10)
            m.cyl('%s_bore%d' % (prefix, n), (x, y - 0.04, z), r * 0.72, 0.01, 'rubber', axis='Y', sides=10)
            m.empty('FX.launch.%d' % n, (x, y - 0.04, z))
    return n


def rl(m):
    """The shaped-charge rocket launcher (arma_rl-c01.png): an olive pod on trunnions over a grey bracket, four
    tubes in its front face, the two cover flaps swung open."""
    plate(m)
    m.box('MANT_neck', -0.20, 0.20, -0.20, 0.0, -0.18, 0.18, 'gunmetal')
    m.solid('GUN_pod', [(x, y, z) for x in (-0.27, 0.27) for y, z in ((-0.20, 0.20), (-0.20, -0.20), (-0.24, 0.24),
                                                                      (-0.24, -0.24), (-1.44, 0.24), (-1.44, -0.24))],
            'paint')
    for i, y in enumerate((-0.30, -1.36)):
        m.box('GUN_band%d' % i, -0.28, 0.28, y - 0.04, y + 0.04, -0.25, 0.25, 'paint2')
    m.solid('GUN_bracket', [(x, y, z) for x in (-0.12, 0.12) for y, z in ((-0.45, -0.24), (-0.88, -0.24), (-0.58, -0.37),
                                                                          (-0.80, -0.37))], 'gunmetal')
    m.cyl('GUN_trunnion', (0.0, -0.66, 0.0), 0.11, 0.68, 'gunmetal', axis='X', sides=10)
    m.box('GUN_face', -0.26, 0.26, -1.46, -1.44, -0.23, 0.23, 'gunmetal')
    n = tubes(m, 'GUN', -1.46, (0.12, -0.12), (0.11, -0.11), 0.095)
    for sx in (1, -1):
        # the cover flaps hinged on the face's side edges, swung open forward and out
        m.slab('GUN_flap.%d' % sx, (sx * 0.38, -1.56, 0.0), (0.03, 0.30, 0.46), 'paint', rz=sx * 40)
    m.empty('FX.muzzle', (0.0, -1.50, 0.0))
    m.empty('FX.exhaust', (0.0, -0.22, 0.0), rot=(0, 0, 180))
    wear(m, ('MANT_plate', 'GUN_pod'), 14)


def flamer(m):
    """The flamethrower (arma_flamer-c01.png): a leaning shield, the fuel tank on top with its filler cap, the feed
    pipe down to the barrel, the side pipes round it, the perforated nozzle shroud, the igniter under the mouth where
    the pilot flame burns (plumes.rs, never a polygon flame)."""
    plate(m)
    m.box('MANT_neck', -0.12, 0.12, -0.27, 0.0, -0.14, 0.14, 'gunmetal')
    m.slab('GUN_shield', (0.0, -0.38, 0.0), (0.78, 0.10, 0.58), 'paint', rx=-14)
    m.lathe('GUN_tank', [(-0.52, 0.06), (-0.56, 0.13), (-0.62, 0.155), (-1.07, 0.155), (-1.13, 0.13), (-1.16, 0.06)],
            'paint', centre=(0.0, 0.33))
    for i, y in enumerate((-0.66, -1.02)):
        m.cyl('GUN_strap%d' % i, (0.0, y, 0.33), 0.165, 0.04, 'paint2', axis='Y', sides=12)
    m.cyl('GUN_cap', (0.0, -0.84, 0.50), 0.07, 0.06, 'gunmetal', sides=8)
    m.lathe('GUN_barrel', [(-0.43, 0.09), (-2.45, 0.09)], 'gunmetal')
    m.lathe('GUN_nozzle', [(-2.45, 0.11), (-2.70, 0.11), (-2.70, 0.07)], 'gunmetal')
    for sx in (1, -1):
        m.box('GUN_holes.%d' % sx, *sorted((sx * 0.105, sx * 0.115)), -2.64, -2.50, -0.04, 0.04, 'rubber')
        # the side pipes running round the barrel from the shield to the nozzle's root
        m.solid('GUN_pipe.%d' % sx, [(sx * x, y, z) for x in (0.18, 0.26) for y in (-0.45, -1.48)
                                     for z in (-0.04, 0.04)], 'gunmetal')
        m.solid('GUN_pipein.%d' % sx, [(sx * x, y, z) for x, y in ((0.18, -1.48), (0.26, -1.48), (0.06, -1.64),
                                                                   (0.12, -1.64)) for z in (-0.04, 0.04)], 'gunmetal')
    # the feed pipe from the tank's front down to the barrel, the lower pipe to the igniter
    m.solid('GUN_feed', [(x, y, z) for x in (-0.04, 0.04) for y, z in ((-1.10, 0.30), (-1.18, 0.30), (-1.46, 0.08),
                                                                       (-1.38, 0.08))], 'gunmetal')
    m.box('GUN_lowpipe', -0.035, 0.035, -2.70, -0.45, -0.19, -0.12, 'gunmetal')
    m.box('GUN_igniter', -0.05, 0.05, -2.78, -2.66, -0.16, -0.06, 'steel')
    m.empty('FX.muzzle', (0.0, -2.70, 0.0))
    m.empty('PILOT', (0.0, -2.72, -0.06))
    wear(m, ('MANT_plate', 'GUN_shield', 'GUN_tank'), 33)


def railgun(m):
    """The railgun (arma_railgun-c01.png): an olive capacitor box with heat-sink fins on both sides, two long rails
    above and below the bore, copper bands along their sides, four clamps."""
    plate(m)
    m.box('MANT_neck', -0.22, 0.22, -0.30, 0.0, -0.22, 0.20, 'gunmetal')
    m.solid('GUN_caps', [(x, y, z) for x in (-0.32, 0.32) for y, z in ((-0.30, 0.17), (-0.30, -0.26), (-0.42, 0.27),
                                                                       (-0.42, -0.29), (-0.80, 0.27), (-0.80, -0.29))],
            'paint')
    for i in range(7):
        y = -0.45 - i * 0.05
        for sx in (1, -1):
            m.box('GUN_fin%d.%d' % (i, sx), *sorted((sx * 0.32, sx * 0.38)), y - 0.015, y + 0.015, -0.22, 0.22, 'gunmetal')
    for sz, nm in ((1, 'U'), (-1, 'D')):
        z0, z1 = sorted((sz * 0.03, sz * 0.21))
        m.box('GUN_rail' + nm, -0.11, 0.11, -2.75, -0.80, z0, z1, 'gunmetal')
        for sx in (1, -1):
            m.box('GUN_copper%s.%d' % (nm, sx), *sorted((sx * 0.11, sx * 0.125)), -2.75, -0.82,
                  *sorted((sz * 0.07, sz * 0.17)), 'rust')
    for i, y in enumerate((-1.05, -1.50, -1.98, -2.43)):
        m.box('GUN_clamp%d' % i, -0.16, 0.16, y - 0.05, y + 0.05, -0.25, 0.25, 'steel')
    # two mouths, one at each rail's end (the agreed FX.muzzle.2 for the railgun); the slug leaves between them
    m.empty('FX.muzzle', (0.0, -2.75, 0.12))
    m.empty('FX.muzzle.2', (0.0, -2.75, -0.12))
    wear(m, ('MANT_plate', 'GUN_caps'), 51)


def laser(m):
    """The laser (arma_laser-c01.png): an olive power box fixed on the plate, the cable over the top to the lens
    housing, the tube with its ring radiator (FX.heat: the game reddens it with heat), the red lens."""
    plate(m)
    m.solid('MANT_box', [(x, y, z) for y, w in ((0.0, 0.30), (-0.54, 0.30), (-0.58, 0.25)) for x in (-w, w)
                         for z in (-0.22, 0.22)], 'paint')
    m.box('MANT_plug', 0.04, 0.18, -0.36, -0.20, 0.22, 0.30, 'gunmetal')
    m.lathe('GUN_tube', [(-0.58, 0.17), (-1.70, 0.17)], 'gunmetal')
    for i in range(5):
        y = -1.15 - i * 0.09
        m.cyl('GUN_fin%d' % i, (0.0, y, 0.0), 0.31, 0.045, 'gunmetal', axis='Y', sides=12)
    m.lathe('GUN_house', [(-1.66, 0.17), (-1.72, 0.21), (-2.06, 0.21), (-2.06, 0.20), (-2.10, 0.20)], 'paint')
    m.cyl('GUN_ring', (0.0, -2.11, 0.0), 0.20, 0.03, 'gunmetal', axis='Y', sides=12)
    m.cyl('GUN_lens', (0.0, -2.125, 0.0), 0.155, 0.03, 'red', axis='Y', sides=12)
    # the cable: up off the box's top, along over the tube, down into the lens housing
    m.box('GUN_cableup', 0.06, 0.14, -0.66, -0.58, 0.18, 0.38, 'gunmetal')
    m.box('GUN_cable', 0.06, 0.14, -1.70, -0.58, 0.32, 0.38, 'gunmetal')
    m.solid('GUN_cabledown', [(x, y, z) for x in (0.06, 0.14) for y, z in ((-1.62, 0.38), (-1.70, 0.38), (-1.80, 0.20),
                                                                           (-1.72, 0.20))], 'gunmetal')
    m.empty('FX.muzzle', (0.0, -2.14, 0.0))
    m.empty('FX.heat', (0.0, -1.33, 0.31))
    wear(m, ('MANT_plate', 'MANT_box', 'GUN_house'), 66)


def howitzer(m):
    """The howitzer (arma_howitzer-c01.png): an olive cradle housing on the plate, a tall flange, three recoil
    cylinders round the barrel's sleeve, the barrel, the slotted box muzzle brake."""
    plate(m)
    m.box('MANT_cradle', -0.20, 0.20, -0.44, 0.0, -0.22, 0.17, 'paint')
    m.box('MANT_pin', -0.24, 0.24, -0.30, -0.14, -0.10, 0.06, 'gunmetal')
    m.box('GUN_flange', -0.41, 0.41, -0.52, -0.44, -0.29, 0.29, 'paint')
    m.lathe('GUN_sleeve', [(-0.44, 0.13), (-1.13, 0.13)], 'gunmetal')
    for i, (x, z, r) in enumerate(((0.15, 0.12, 0.085), (-0.15, 0.12, 0.085), (0.0, -0.17, 0.08))):
        m.lathe('GUN_cyl%d' % i, [(-0.52, r), (-1.10, r), (-1.10, r * 0.6), (-1.14, r * 0.6)], 'paint', centre=(x, z))
    m.lathe('GUN_barrel', [(-1.13, 0.105), (-2.24, 0.10)], 'gunmetal')
    m.box('GUN_brake', -0.14, 0.14, -2.66, -2.24, -0.13, 0.11, 'gunmetal')
    for sx in (1, -1):
        for j, (y0, y1) in enumerate(((-2.36, -2.44), (-2.50, -2.58))):
            m.box('GUN_slot%d.%d' % (j, sx), *sorted((sx * 0.135, sx * 0.145)), y0, y1, -0.07, 0.05, 'rubber')
    m.empty('FX.muzzle', (0.0, -2.66, 0.0))
    wear(m, ('MANT_plate', 'MANT_cradle', 'GUN_flange'), 90)


def mlrs(m):
    """The multiple rocket launcher (arma_mlrs-c01.png): a grey hinge between olive cheeks on the plate, the long
    olive launcher box on it, a hatch on its top, twelve tubes in four columns and three rows in its front face."""
    plate(m)
    for sx in (1, -1):
        m.box('MANT_cheek.%d' % sx, *sorted((sx * 0.20, sx * 0.30)), -0.50, 0.0, -0.28, 0.12, 'paint')
    m.box('MANT_base', -0.36, 0.36, -0.56, 0.0, -0.36, -0.28, 'paint2')
    m.box('GUN_hinge', -0.20, 0.20, -0.52, -0.06, -0.14, 0.10, 'gunmetal')
    m.cyl('GUN_pin', (0.0, -0.30, 0.0), 0.08, 0.66, 'steel', axis='X', sides=10)
    m.solid('GUN_box', [(x, y, z) for x in (-0.40, 0.40) for y in (-0.52, -2.05) for z in (-0.25, 0.31)], 'paint')
    m.box('GUN_hatch', -0.30, 0.30, -1.10, -0.58, 0.31, 0.34, 'paint2')
    for i, y in enumerate((-0.60, -1.96)):
        m.box('GUN_band%d' % i, -0.41, 0.41, y - 0.04, y + 0.04, -0.26, 0.32, 'paint2')
    m.box('GUN_face', -0.38, 0.38, -2.07, -2.05, -0.23, 0.29, 'gunmetal')
    tubes(m, 'GUN', -2.07, (0.27, 0.09, -0.09, -0.27), (0.19, 0.03, -0.13), 0.072)
    m.empty('FX.muzzle', (0.0, -2.10, 0.03))
    m.empty('FX.exhaust', (0.0, -0.54, 0.03), rot=(0, 0, 180))
    wear(m, ('MANT_plate', 'MANT_cheek.1', 'MANT_cheek.-1', 'GUN_box'), 19)


def torus(m, name, centre, R, r, key, seg=16, sides=6):
    """A ring round the Y axis through `centre`: radius R to the tube's middle, the tube's radius r."""
    import bmesh
    bm = bmesh.new()
    rings = []
    for i in range(seg):
        a = 2 * math.pi * i / seg
        ring = []
        for j in range(sides):
            b = 2 * math.pi * j / sides
            rr = R + r * math.cos(b)
            ring.append(bm.verts.new((centre[0] + rr * math.cos(a), centre[1] + r * math.sin(b), centre[2] + rr * math.sin(a))))
        rings.append(ring)
    for i in range(seg):
        a, b = rings[i], rings[(i + 1) % seg]
        for j in range(sides):
            k = (j + 1) % sides
            bm.faces.new((a[j], a[k], b[k], b[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return m.add(name, bm, key)


def ball(m, name, centre, r, key):
    """A low sphere (8 x 6) round `centre`."""
    import bmesh
    from mathutils import Matrix
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=8, v_segments=6, radius=r)
    bmesh.ops.transform(bm, matrix=Matrix.Translation(centre), verts=bm.verts)
    return m.add(name, bm, key)


def tilt(o, rx, at):
    """Turn a piece built along -Y from the origin by `rx` degrees about X (negative raises its front) and set it
    at `at`."""
    o.rotation_euler = (math.radians(rx), 0.0, 0.0)
    o.location = at
    return o


def gat40(m):
    """The Super Gatling 40 mm (arma_gat40-c01.png), loot of the Horde: a red octagonal receiver in a welded frame
    of scrap bars, a yellow band, six barrels round one axis with a clamp ring, the red muzzle shroud with its six
    mouths, the green ammunition box low on the left with its belt chute. Blood red and yellow over bare scrap."""
    plate(m, 'rgrey')
    m.box('MANT_neck', -0.16, 0.16, -0.27, 0.0, -0.16, 0.16, 'gunmetal')
    m.lathe('GUN_receiver', [(-0.20, 0.18), (-0.26, 0.25), (-0.80, 0.25), (-0.85, 0.20)], 'rred', sides=8)
    m.cyl('GUN_band', (0.0, -0.72, 0.0), 0.26, 0.09, 'ryel', axis='Y', sides=8)
    m.box('GUN_yplate', 0.24, 0.27, -0.62, -0.38, -0.10, 0.08, 'ryel')
    for sz in (1, -1):
        m.box('GUN_frame.%d' % sz, -0.05, 0.05, -0.88, -0.20, *sorted((sz * 0.27, sz * 0.33)), 'rgrey')
    m.box('GUN_frameup', -0.05, 0.05, -0.92, -0.86, -0.33, 0.33, 'rgrey')
    for i in range(6):
        a = math.radians(30 + 60 * i)
        m.lathe('GUN_barrel%d' % i, [(-0.85, 0.05), (-1.47, 0.05)], 'gunmetal', centre=(0.12 * math.cos(a), 0.12 * math.sin(a)),
                sides=6)
    m.cyl('GUN_clamp', (0.0, -1.12, 0.0), 0.20, 0.08, 'rgrey', axis='Y', sides=8)
    m.lathe('GUN_shroud', [(-1.45, 0.21), (-1.86, 0.23), (-1.86, 0.20)], 'rred', sides=8)
    for i in range(6):
        a = math.radians(30 + 60 * i)
        m.cyl('GUN_mouth%d' % i, (0.12 * math.cos(a), -1.865, 0.12 * math.sin(a)), 0.045, 0.01, 'rubber', axis='Y', sides=6)
    m.box('GUN_ammo', 0.42, 0.72, -0.78, -0.44, -0.40, -0.10, 'rolive')
    m.box('GUN_ammolid', 0.40, 0.74, -0.80, -0.42, -0.10, -0.06, 'rgrey')
    m.solid('GUN_chute', [(x, y, z) for y in (-0.56, -0.68) for x, z in ((0.48, -0.06), (0.40, -0.06), (0.22, 0.20),
                                                                         (0.16, 0.14))], 'gunmetal')
    m.empty('FX.muzzle', (0.0, -1.87, 0.0))
    wear(m, ('GUN_receiver', 'GUN_shroud'), 400, keys=('rgrey', 'rust'), base='rred')


def c120(m):
    """The 120 mm smoothbore (arma_c120-c01.png): a grey breech housing on the plate, the bent olive shield with a
    sight, the olive sleeve, the segmented olive fume extractor, the long barrel, the square muzzle ring."""
    plate(m)
    m.lathe('MANT_housing', [(0.0, 0.20), (-0.45, 0.20)], 'gunmetal', sides=10)
    for sx in (1, -1):
        # the shield bent back at its wings
        m.slab('GUN_shield.%d' % sx, (sx * 0.24, -0.50, 0.0), (0.48, 0.10, 0.46), 'paint', rz=sx * -14)
    m.box('GUN_sight', 0.24, 0.40, -0.58, -0.48, 0.14, 0.30, 'paint')
    m.box('GUN_sightglass', 0.27, 0.37, -0.59, -0.58, 0.18, 0.26, 'glass')
    m.lathe('GUN_sleeve', [(-0.50, 0.135), (-0.86, 0.13)], 'paint', sides=10)
    m.lathe('GUN_barrel', [(-0.80, 0.095), (-2.80, 0.09)], 'gunmetal')
    for i in range(5):
        y = -1.36 - i * 0.122
        m.lathe('GUN_seg%d' % i, [(y, 0.11), (y - 0.012, 0.13), (y - 0.108, 0.13), (y - 0.12, 0.11)], 'paint', sides=8)
    m.box('GUN_muzzle', -0.11, 0.11, -2.92, -2.78, -0.11, 0.11, 'gunmetal')
    for sx in (1, -1):
        m.box('GUN_mwin.%d' % sx, *sorted((sx * 0.105, sx * 0.115)), -2.89, -2.82, -0.05, 0.05, 'rubber')
    m.empty('FX.muzzle', (0.0, -2.92, 0.0))
    wear(m, ('MANT_plate', 'GUN_shield.1', 'GUN_shield.-1', 'GUN_sleeve'), 120)


def twin(m):
    """The double barrel (arma_twin-c01.png): an olive housing trimmed in yellow, a sloped chin, a steel patch, the
    sight on top, two barrels side by side with their muzzle brakes."""
    plate(m)
    m.box('MANT_neck', -0.22, 0.22, -0.29, 0.0, -0.16, 0.20, 'gunmetal')
    m.solid('GUN_housing', [(x, y, z) for x in (-0.31, 0.31) for y, z in ((-0.29, 0.25), (-0.29, -0.19), (-0.47, -0.35),
                                                                          (-0.72, -0.35), (-0.72, 0.25))], 'paint')
    for sx in (1, -1):
        m.box('GUN_trim.%d' % sx, *sorted((sx * 0.31, sx * 0.325)), -0.72, -0.29, 0.20, 0.25, 'yel')
        m.box('GUN_trimf.%d' % sx, *sorted((sx * 0.26, sx * 0.31)), -0.735, -0.72, -0.35, 0.25, 'yel')
        m.box('GUN_patch.%d' % sx, *sorted((sx * 0.31, sx * 0.32)), -0.68, -0.46, -0.30, -0.06, 'steel')
        m.cyl('GUN_hub.%d' % sx, (sx * 0.32, -0.50, 0.06), 0.08, 0.03, 'paint2', axis='X', sides=8)
    m.box('GUN_sight', -0.09, 0.09, -0.66, -0.40, 0.25, 0.45, 'paint')
    m.box('GUN_lens', -0.06, 0.06, -0.67, -0.66, 0.30, 0.42, 'glass')
    for sx in (1, -1):
        x = sx * 0.12
        m.lathe('GUN_barrel.%d' % sx, [(-0.72, 0.085), (-1.17, 0.08), (-1.17, 0.06), (-1.87, 0.06)], 'gunmetal',
                centre=(x, 0.06))
        m.box('GUN_brake.%d' % sx, x - 0.075, x + 0.075, -2.20, -1.87, -0.015, 0.135, 'gunmetal')
        m.box('GUN_bwin.%d' % sx, *sorted((x + sx * 0.07, x + sx * 0.08)), -2.12, -1.95, 0.02, 0.10, 'rubber')
    m.empty('FX.muzzle', (0.12, -2.20, 0.06))
    m.empty('FX.muzzle.2', (-0.12, -2.20, 0.06))
    wear(m, ('MANT_plate', 'GUN_housing', 'GUN_sight'), 22)


def drum(m):
    """The drum magazine gun (arma_drum-c01.png), loot of the Horde: a red receiver with yellow plates and a big
    cocking link, the red drum on top with its strap and yellow arms, the yellow octagonal collar, the red sleeve,
    the grey barrel with its lip."""
    plate(m, 'rgrey')
    m.box('MANT_neck', -0.15, 0.15, -0.20, 0.0, -0.15, 0.15, 'gunmetal')
    m.box('GUN_receiver', -0.20, 0.20, -0.82, -0.14, -0.23, 0.19, 'rred')
    for sx in (1, -1):
        m.box('GUN_yplate.%d' % sx, *sorted((sx * 0.20, sx * 0.215)), -0.78, -0.56, -0.18, 0.02, 'ryel')
    m.slab('GUN_link', (-0.22, -0.38, -0.06), (0.04, 0.42, 0.10), 'gunmetal', rx=-20)
    m.cyl('GUN_linkpin', (-0.23, -0.20, 0.0), 0.06, 0.05, 'gunmetal', axis='X', sides=8)
    m.cyl('GUN_drum', (0.0, -0.61, 0.40), 0.22, 0.38, 'rred', axis='Y', sides=14)
    m.cyl('GUN_strap', (0.0, -0.61, 0.40), 0.23, 0.09, 'gunmetal', axis='Y', sides=14)
    for sx in (1, -1):
        m.slab('GUN_arm.%d' % sx, (sx * 0.20, -0.70, 0.26), (0.05, 0.08, 0.34), 'ryel', rx=-25)
    m.lathe('GUN_collar', [(-0.80, 0.23), (-0.93, 0.23)], 'ryel', sides=8)
    m.lathe('GUN_sleeve', [(-0.93, 0.16), (-1.36, 0.16)], 'rred')
    m.lathe('GUN_barrel', [(-1.36, 0.13), (-1.77, 0.13), (-1.77, 0.145), (-1.85, 0.145), (-1.85, 0.09)], 'gunmetal')
    m.empty('FX.muzzle', (0.0, -1.85, 0.0))
    wear(m, ('GUN_receiver', 'GUN_drum', 'GUN_sleeve'), 77, keys=('rgrey', 'rust'), base='rred')


def hv(m):
    """The high-velocity gun (arma_hv-c01.png): a gunmetal receiver with a vent grille, the big light grey front
    housing with chamfered corners, the sight box on top, the collar, the long thin barrel with a ring."""
    plate(m, 'gunmetal')
    m.box('MANT_receiver', -0.24, 0.24, -0.54, 0.0, -0.21, 0.24, 'gunmetal')
    for sx in (1, -1):
        m.box('MANT_vent.%d' % sx, *sorted((sx * 0.24, sx * 0.25)), -0.40, -0.16, -0.06, 0.10, 'rubber')
    m.solid('GUN_housing', [(x, y, z) for y, w, h in ((-0.56, 0.36, 0.24), (-0.66, 0.39, 0.24), (-1.14, 0.39, 0.24),
                                                      (-1.26, 0.30, 0.20)) for x in (-w, w) for z in (-h, h)], 'grey')
    m.box('GUN_sight', -0.14, 0.14, -0.94, -0.62, 0.24, 0.53, 'grey')
    m.box('GUN_sightglass', -0.10, 0.10, -0.95, -0.94, 0.30, 0.48, 'glass')
    m.lathe('GUN_barrel', [(-1.26, 0.13), (-1.37, 0.13), (-1.37, 0.10), (-1.95, 0.10), (-1.95, 0.07), (-2.95, 0.07)],
            'gunmetal')
    m.cyl('GUN_ring', (0.0, -2.62, 0.0), 0.09, 0.08, 'gunmetal', axis='Y', sides=10)
    m.empty('FX.muzzle', (0.0, -2.95, 0.0))
    wear(m, ('MANT_plate', 'MANT_receiver'), 88, keys=('rust',), n=6, base='gunmetal')


def mortar(m):
    """The turret mortar (arma_mortar-c01.png): an olive base plate in front of the mount, the fat tube raised at
    45 degrees in its collars, two struts to the base. The tube is drawn raised as on the sheet: FX.muzzle at its
    mouth points along it, 45 degrees up (the game's own elevation adds to it)."""
    plate(m)
    m.box('MANT_base', -0.39, 0.39, -1.10, -0.05, -0.38, -0.33, 'paint')
    for sx in (1, -1):
        m.box('MANT_cheek.%d' % sx, *sorted((sx * 0.20, sx * 0.28)), -0.30, 0.0, -0.33, 0.10, 'paint')
    m.cyl('GUN_pivot', (0.0, -0.18, 0.0), 0.07, 0.56, 'gunmetal', axis='X', sides=8)
    tilt(m.lathe('GUN_tube', [(0.0, 0.16), (-0.10, 0.20), (-1.10, 0.20), (-1.10, 0.24), (-1.25, 0.24), (-1.25, 0.17)],
                 'gunmetal'), -45, (0.0, -0.40, -0.10))
    for i, d in enumerate((0.30, 0.62)):
        tilt(m.lathe('GUN_collar%d' % i, [(-d, 0.215), (-d - 0.10, 0.215)], 'paint'), -45, (0.0, -0.40, -0.10))
    for sx in (1, -1):
        # the struts from the base's front corners up to the upper collar's pin
        m.solid('GUN_strut.%d' % sx, [(sx * x, y, z) for x in (0.22, 0.27) for y, z in ((-0.98, -0.33), (-0.92, -0.33),
                                                                                         (-0.89, 0.40), (-0.83, 0.40))],
                'gunmetal')
        m.cyl('GUN_pin.%d' % sx, (sx * 0.24, -0.86, 0.40), 0.05, 0.06, 'steel', axis='X', sides=8)
    d = 1.25
    m.empty('FX.muzzle', (0.0, -0.40 - d * math.cos(math.radians(45)), -0.10 + d * math.sin(math.radians(45))), rot=(-45, 0, 0))
    wear(m, ('MANT_plate', 'MANT_base'), 81)


def minelayer(m):
    """The mine launcher (arma_minelayer-c01.png): an olive magazine box, its lid swung open over five mines
    standing in a row, an under-frame sloping up to the six launch tubes, raised 30 degrees."""
    plate(m)
    m.box('MANT_neck', -0.20, 0.20, -0.32, 0.0, -0.20, 0.14, 'gunmetal')
    m.box('GUN_box', -0.30, 0.30, -1.10, -0.15, -0.12, 0.28, 'paint')
    m.box('GUN_boxin', -0.25, 0.25, -1.04, -0.21, 0.27, 0.285, 'paint2')
    m.slab('GUN_lid', (0.0, -0.40, 0.46), (0.62, 0.55, 0.04), 'paint', rx=-35)
    for i in range(5):
        m.cyl('GUN_mine%d' % i, (0.0, -0.30 - i * 0.17, 0.25), 0.15, 0.12, 'rolive', axis='Y', sides=10)
    for sx in (1, -1):
        m.solid('GUN_rail.%d' % sx, [(sx * x, y, z) for x in (0.26, 0.32) for y, z in ((-0.15, -0.27), (-0.15, -0.21),
                                                                                       (-1.10, -0.27), (-1.10, -0.21),
                                                                                       (-1.32, -0.04), (-1.36, 0.02))],
                'paint')
        for y in (-0.45, -0.85):
            m.box('GUN_hanger%d.%d' % (y < -0.6, sx), *sorted((sx * 0.30, sx * 0.34)), y - 0.04, y + 0.04, -0.27, -0.05,
                  'paint')
    m.slab('GUN_rack', (0.0, -1.20, 0.10), (0.48, 0.10, 0.34), 'paint', rx=-30)
    n = 0
    for z in (0.10, -0.06):
        for x in (0.15, 0.0, -0.15):
            n += 1
            t = tilt(m.lathe('GUN_tube%d' % n, [(0.0, 0.065), (-0.46, 0.065)], 'gunmetal', sides=10), -30,
                     (x, -1.18, z + 0.06))
            mouth = (x, -1.18 - 0.46 * math.cos(math.radians(30)), z + 0.06 + 0.46 * math.sin(math.radians(30)))
            m.empty('FX.launch.%d' % n, mouth, rot=(-30, 0, 0))
    m.empty('FX.muzzle', (0.0, -1.58, 0.33), rot=(-30, 0, 0))
    wear(m, ('MANT_plate', 'GUN_box', 'GUN_lid'), 26)


def atgm(m):
    """The wire-guided missile (arma_atgm-c01.png): four rails round the olive missile with its two pairs of fins
    and the steel nose, a square frame holding them, the olive guidance box on the left. FX.wire at the missile's
    tail, where the wire pays out; FX.launch.1 at its nose, FX.exhaust behind."""
    plate(m)
    m.box('MANT_housing', -0.22, 0.22, -0.20, 0.0, -0.22, 0.22, 'gunmetal')
    for sx in (1, -1):
        for sz in (1, -1):
            m.lathe('GUN_rod.%d%d' % (sx, sz), [(-0.18, 0.045), (-1.95, 0.045)], 'gunmetal', centre=(sx * 0.18, sz * 0.20),
                    sides=8)
    for i, y in enumerate((-0.20, -1.25)):
        m.box('GUN_frame%d' % i, -0.23, 0.23, y - 0.04, y + 0.04, -0.25, 0.25, 'gunmetal')
    m.lathe('GUN_motor', [(-0.20, 0.06), (-0.38, 0.105)], 'gunmetal', sides=10)
    m.lathe('GUN_missile', [(-0.38, 0.105), (-1.48, 0.105)], 'paint', sides=10)
    m.lathe('GUN_nose', [(-1.48, 0.105), (-1.95, 0.015)], 'steel', sides=10)
    m.cyl('GUN_mband', (0.0, -1.42, 0.0), 0.108, 0.04, 'paint2', axis='Y', sides=10)
    for a in (0, 90, 180, 270):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        m.solid('GUN_fin%d' % a, [(c * r - s * t, y, s * r + c * t) for r, y in ((0.10, -0.52), (0.10, -0.95), (0.20, -0.70),
                                                                                (0.20, -0.95)) for t in (-0.012, 0.012)],
                'paint')
    m.box('GUN_guide', 0.24, 0.48, -0.92, -0.45, -0.12, 0.14, 'paint')
    m.box('GUN_guidelid', 0.26, 0.46, -0.90, -0.47, 0.14, 0.16, 'paint2')
    m.empty('FX.muzzle', (0.0, -1.96, 0.0))
    m.empty('FX.launch.1', (0.0, -1.96, 0.0))
    m.empty('FX.exhaust', (0.0, -0.18, 0.0), rot=(0, 0, 180))
    m.empty('FX.wire', (0.0, -0.20, 0.0))
    wear(m, ('MANT_plate', 'GUN_missile', 'GUN_guide'), 27)


def seeker(m):
    """The seeker missile launcher (arma_seeker-c01.png): two tubes side by side in a light grey band frame on a
    grey trunnion support, the seeker ball over them at the front, its dark eye forward."""
    plate(m, 'gunmetal')
    m.box('MANT_neck', -0.13, 0.13, -0.40, 0.0, -0.12, 0.12, 'grey')
    for sx in (1, -1):
        x = sx * 0.20
        m.lathe('GUN_tube.%d' % sx, [(-0.17, 0.11), (-0.26, 0.11), (-0.26, 0.10), (-1.26, 0.10), (-1.26, 0.115),
                                     (-1.38, 0.115), (-1.38, 0.08)], 'gunmetal', centre=(x, 0.03))
        m.cyl('GUN_bore.%d' % sx, (x, -1.385, 0.03), 0.08, 0.01, 'rubber', axis='Y', sides=10)
    m.box('GUN_band', -0.36, 0.36, -0.69, -0.29, -0.13, 0.19, 'grey')
    m.solid('GUN_support', [(x, y, z) for x in (-0.36, -0.30, 0.30, 0.36) for y, z in ((-0.30, -0.12), (-0.68, -0.12),
                                                                                       (-0.40, -0.32), (-0.60, -0.32))],
            'grey')
    m.cyl('GUN_trunnion', (0.0, -0.49, 0.03), 0.07, 0.80, 'gunmetal', axis='X', sides=8)
    m.box('GUN_strapball', -0.04, 0.04, -1.00, -0.88, 0.10, 0.16, 'grey')
    ball(m, 'GUN_ball', (0.0, -0.94, 0.24), 0.13, 'grey')
    m.cyl('GUN_eye', (0.0, -1.07, 0.24), 0.08, 0.03, 'glass', axis='Y', sides=10)
    m.empty('FX.muzzle', (0.20, -1.39, 0.03))
    m.empty('FX.launch.1', (0.20, -1.39, 0.03))
    m.empty('FX.launch.2', (-0.20, -1.39, 0.03))
    m.empty('FX.exhaust', (0.0, -0.17, 0.03), rot=(0, 0, 180))
    wear(m, ('MANT_plate',), 55, keys=('rust',), n=4, base='gunmetal')


def arc(m):
    """The electric arc (arma_arc-c01.png): a gunmetal generator with its box on the left, the big copper coil ring
    with four brass clamps, two rods above and below the axis to the claw electrodes. Two mouths, one at each
    electrode's tip: the arc jumps between them."""
    plate(m, 'gunmetal')
    m.box('MANT_neck', -0.15, 0.15, -0.18, 0.0, -0.15, 0.15, 'gunmetal')
    m.box('GUN_gen', -0.26, 0.26, -0.59, -0.18, -0.21, 0.19, 'gunmetal')
    m.box('GUN_genbox', 0.26, 0.51, -0.58, -0.20, -0.12, 0.14, 'gunmetal')
    m.box('GUN_genlid', 0.30, 0.47, -0.54, -0.24, 0.14, 0.16, 'steel')
    torus(m, 'GUN_coil', (0.0, -0.69, 0.0), 0.29, 0.085, 'rust', seg=16, sides=6)
    for a in (0, 90, 180, 270):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        m.box('GUN_clamp%d' % a, c * 0.29 - 0.06, c * 0.29 + 0.06, -0.80, -0.58, s * 0.29 - 0.06, s * 0.29 + 0.06, 'brass')
    m.lathe('GUN_core', [(-0.59, 0.15), (-0.80, 0.15)], 'gunmetal', sides=8)
    for sz in (1, -1):
        z = sz * 0.08
        m.lathe('GUN_rod.%d' % sz, [(-0.80, 0.05), (-1.64, 0.05)], 'gunmetal', centre=(0.0, z), sides=8)
        for y in (-0.82, -1.64):
            m.cyl('GUN_joint%d.%d' % (y < -1, sz), (0.0, y, z), 0.07, 0.07, 'steel', axis='Y', sides=8)
        # the claw: out, forward, and its tip turned in
        m.solid('GUN_claw.%d' % sz, [(x, y, sz * zz) for x in (-0.05, 0.05) for y, zz in ((-1.64, 0.05), (-1.64, 0.12),
                                                                                         (-1.74, 0.22), (-1.74, 0.15))],
                'gunmetal')
        m.box('GUN_jaw.%d' % sz, -0.05, 0.05, -1.88, -1.74, *sorted((sz * 0.15, sz * 0.22)), 'gunmetal')
        m.box('GUN_tip.%d' % sz, -0.035, 0.035, -1.91, -1.85, *sorted((sz * 0.09, sz * 0.15)), 'steel')
    m.empty('FX.muzzle', (0.0, -1.89, 0.10))
    m.empty('FX.muzzle.2', (0.0, -1.89, -0.10))
    wear(m, ('MANT_plate', 'GUN_gen', 'GUN_genbox'), 29, keys=('rust',), n=6, base='gunmetal')


def gas(m):
    """The gas cannon (arma_gas-c01.png): a rusty pressure tank with domed ends and a yellow band, two bolted armour
    wings bent back, the rusty barrel bound in canvas strips, its lip. Rust brown all over."""
    plate(m, 'rbrown')
    m.lathe('MANT_tank', [(-0.02, 0.12), (-0.06, 0.22), (-0.12, 0.28), (-0.52, 0.28), (-0.58, 0.22), (-0.63, 0.14)],
            'rbrown', sides=12)
    m.cyl('MANT_band', (0.0, -0.26, 0.0), 0.285, 0.16, 'ryel', axis='Y', sides=12)
    for sx in (1, -1):
        m.slab('GUN_wing.%d' % sx, (sx * 0.34, -0.74, 0.0), (0.36, 0.10, 0.78), 'rust', rz=sx * 18)
    m.lathe('GUN_barrel', [(-0.62, 0.17), (-0.80, 0.16), (-1.92, 0.15), (-1.92, 0.165), (-1.98, 0.165), (-1.98, 0.11)],
            'rbrown', sides=12)
    for i, y in enumerate((-1.02, -1.18, -1.48, -1.64, -1.80)):
        m.slab('GUN_wrap%d' % i, (0.0, y, 0.0), (0.34, 0.08, 0.34), 'canvas', rx=18 if i % 2 else -18)
    m.empty('FX.muzzle', (0.0, -1.98, 0.0))
    wear(m, ('MANT_plate', 'MANT_tank', 'GUN_barrel'), 30, keys=('rust',), base='rbrown')


def mina_posata(m):
    """The laid mine (mina_posata-c01.png): a low olive drum, its stepped lid and the hexagonal fuze. 0.5 m across to
    read in the pixel filter (three blocks). A prop on the ground, not a weapon on the mount: its origin at its foot."""
    m.lathe('MINE_body', [(0.0, 0.25), (0.09, 0.25), (0.09, 0.20), (0.12, 0.20), (0.12, 0.14), (0.145, 0.14),
                          (0.145, 0.0)], 'paint', sides=12)
    m.cyl('MINE_fuze', (0.0, 0.0, 0.0), 0.06, 0.05, 'paint2', sides=6)
    o = m.objs[0]
    o.rotation_euler = (math.radians(90), 0.0, 0.0)          # the lathe's axis from Y to up
    f = m.objs[1]; f.location = (0.0, 0.0, 0.165)
    wear(m, ('MINE_body',), 31, keys=('rust',), n=3, lo=(-0.3, -0.3, 0.0), hi=(0.3, 0.3, 0.2))


BUILD = {'c75': c75, 'ac25': ac25, 'c105': c105, 'gl': gl, 'rl': rl, 'flamer': flamer, 'railgun': railgun,
         'laser': laser, 'howitzer': howitzer, 'mlrs': mlrs, 'gat40': gat40, 'c120': c120, 'twin': twin, 'drum': drum,
         'hv': hv, 'mortar': mortar, 'minelayer': minelayer, 'atgm': atgm, 'seeker': seeker, 'arc': arc, 'gas': gas}
PROPS = {'mina_posata': mina_posata}

if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) + list(PROPS) if 'all' in args else [a for a in args if a in BUILD or a in PROPS]
    for i in ids:
        m = Model('ARMA_' + i)
        (BUILD.get(i) or PROPS[i])(m)
        print('ARMA', i, len([o for o in m.objs if o.type == 'MESH']), 'pezzi,', tris(m.objs), 'triangoli')
        if 'export' in args:
            if i in BUILD:
                export(m, os.path.join(os.environ.get('ARMI_OUT') or os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano'),
                                       'arma_%s.glb' % i))      # ARMI_OUT: a trial build elsewhere
            else:
                # a prop goes straight to the game, its palette colours as they are (the noi faction's)
                export(m, os.path.join(ROOT, 'assets', 'models', '%s.glb' % i))
