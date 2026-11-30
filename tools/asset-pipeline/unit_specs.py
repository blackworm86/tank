# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, phase 2): the units' specs, written by code.
#   python tools/asset-pipeline/unit_specs.py      writes <game>/assets/specs/unit_*.json and raider_*.json
# The allied and raider vehicles (iteration 140; concepts in the Studio asset, chosen tavole in references/concepts/)
# are drawn whole, without the command vehicle's upgrade levels (build.py build_unit). Their load, crews and
# scrap plates repeat a lot, so the specs are written here with a few helpers and kept readable as JSON for the
# build, the check and the board. Measures in metres read off each concept with the 1.8 m soldier as the rule;
# game frame: x to the vehicle's left, y up, z forward; Box sizes are (x, length along z, height).
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
SPECS = os.path.abspath(os.path.join(HERE, '..', '..', 'prototypes', 'rustline-commander', 'assets', 'specs'))


def r3(v): return [round(a, 3) for a in v]


def box(at, size, mat='paint2', rot=None, mirror=False, debris=None):
    p = {'kit': 'Box', 'at': r3(at), 'p': {'Size': r3(size)}, 'mat': mat}
    if rot: p['rot'] = rot
    if mirror: p['mirror'] = True
    if debris: p['debris'] = debris
    return p


def cyl(at, r, l, mat='dark', ax='y', sides=8, rot=None, mirror=False):
    p = {'kit': 'Cylinder', 'ax': ax, 'at': r3(at), 'p': {'Radius': r, 'Length': l, 'Sides': sides}, 'mat': mat}
    if rot: p['rot'] = rot
    if mirror: p['mirror'] = True
    return p


def plate(at, w, l, mat='plate', rot=None, t=0.04, mirror=False, bolts=1.0):
    p = {'kit': 'Plate', 'at': r3(at), 'p': {'Width': w, 'Length': l, 'Thick': t, 'Bolts': bolts}, 'mat': mat}
    if rot: p['rot'] = rot
    if mirror: p['mirror'] = True
    return p


def beam(a, b, t=0.04, mat='rust', w=None, mirror=False):
    p = {'kit': 'Beam', 'a': r3(a), 'b': r3(b), 't': t, 'mat': mat}
    if w: p['w'] = w
    if mirror: p['mirror'] = True
    return p


def loft(pts, mat='paint', at=None, mirror=False):
    p = {'kit': 'Loft', 'pts': [r3(q) for q in pts], 'mat': mat}
    if at: p['at'] = r3(at)
    if mirror: p['mirror'] = True
    return p


def stripe(at, w, l, n=4, rot=None, mirror=False):
    p = {'kit': 'Stripe', 'at': r3(at), 'p': {'Width': w, 'Length': l, 'Count': n}}
    if rot: p['rot'] = rot
    if mirror: p['mirror'] = True
    return p


def jerry(at, rot=(0, 90, 0), mat='duffel'):
    return {'kit': 'Jerrycan', 'at': r3(at), 'rot': list(rot), 'mat': mat}


def bundle(at, w, l, h, mat='canvas', rot=None):
    p = {'kit': 'Bundle', 'at': r3(at), 'p': {'Width': w, 'Length': l, 'Height': h}, 'mat': mat}
    if rot: p['rot'] = rot
    return p


def grille(at, w, l, n=5, rot=None, mirror=False):
    p = {'kit': 'Grille', 'at': r3(at), 'p': {'Width': w, 'Length': l, 'Slats': n}}
    if rot: p['rot'] = rot
    if mirror: p['mirror'] = True
    return p


def spare(at, r, w, rot=(0, 0, 0), debris=None):
    """A spare tyre (or road wheel) hung somewhere: a wheel of the kit, its axle on x before rot."""
    p = {'kit': 'RoadWheel', 'at': r3(at), 'rot': list(rot), 'p': {'Radius': r, 'Width': w, 'Sides': 10}, 'mat': {'Rubber': 'rubber', 'Disc': 'wheel', 'Hub': 'steel'}}
    if debris: p['debris'] = debris
    return p


def lamp(at, r=0.09, mirror=True, body='dark'):
    """A headlight looking forward: its pot and the lens."""
    return [cyl(at, r, 0.12, body, ax='z', mirror=mirror), cyl([at[0], at[1], at[2] + 0.065], r * 0.8, 0.02, 'lens', ax='z', mirror=mirror)]


def figure(x, y, z, cloth='cloth', head='skin', hat='duffel', seated=True, arms=True):
    """A crewman (seated: hips at y), as the concepts draw them: legs, torso, head, a helmet or cap, arms forward."""
    out = [box([x, y + 0.3, z], [0.4, 0.24, 0.5], cloth), cyl([x, y + 0.67, z], 0.1, 0.2, head, sides=6), cyl([x, y + 0.8, z], 0.135, 0.09, hat, sides=8)]
    if seated: out += [box([x + s * 0.11, y + 0.05, z + 0.22], [0.15, 0.48, 0.14], cloth) for s in (-1, 1)]
    else: out += [box([x + s * 0.11, y - 0.4, z], [0.15, 0.16, 0.8], cloth) for s in (-1, 1)]
    if arms: out += [beam([x + s * 0.22, y + 0.5, z], [x + s * 0.18, y + 0.35, z + 0.35], 0.09, cloth) for s in (-1, 1)]
    return out


def tracked(wheels, wr, gap, wy, tx, tw, spr, idl, wz=0.0, travel=0.14, sides=8, wheelMat=None, sprMat='paint2'):
    R = {'wheels': wheels, 'wheelR': wr, 'gap': gap, 'wheelY': wy, 'trackX': tx, 'trackW': tw, 'sprocket': spr, 'idler': idl, 'wz': wz,
         'travel': travel, 'shoe': 0.2, 'thick': 0.06, 'sides': sides, 'sprMat': sprMat}
    if wheelMat: R['wheelMat'] = wheelMat
    return R


def spec(sid, use, name, concept, family, budget, radius, running, parts, turret, notes, hull=None, antennas=None, fx=None, view=13):
    s = {'id': sid, 'family': family, 'status': 'abbozzo', 'use': [use], 'name': name, 'concept': concept, 'notes': notes,
         'budget': budget, 'collision': {'radius': radius}, 'view': view}
    if hull: s['hull'] = hull
    s['running'] = running; s['parts'] = parts; s['turret'] = turret
    if antennas: s['antennas'] = antennas
    s['fx'] = fx or []
    return s


ALL = []

# ---- Cacciacarri (unit:td), tavola v01 -----------------------------------------------------------------------
# A low hull on six road wheels, a casemate leaning in on all sides, the long gun in a ball mantlet set a little to
# the right of centre, four hatches on the roof, the load on the engine deck behind the casemate.
P = []
P.append(loft([(2.45, 1.28, 1.4), (1.05, 2.12, 1.06), (-1.15, 2.12, 1.06), (-1.45, 1.28, 1.4)], 'paint'))  # the casemate
for x, z in ((0.45, 0.45), (-0.45, 0.45), (0.45, -0.45), (-0.45, -0.45)):
    P.append(plate([x, 2.12, z], 0.48, 0.48, 'paint2', t=0.035))
P += [stripe([0, 1.75, 1.84], 1.3, 0.14, 6, rot=[58, 0, 0]), stripe([0, 1.05, 3.02], 2.4, 0.14, 8, rot=[62, 0, 0])]
P += [plate([0.62, 1.62, 1.62], 0.5, 0.42, 'plate', rot=[58, 0, 0]), plate([-0.72, 1.48, 1.9], 0.42, 0.36, 'rust', rot=[58, 0, 12])]
P += lamp([0.95, 1.2, 2.9], 0.09)
P += [box([1.38, 1.08, 0.1], [0.32, 5.8, 0.04], 'paint2', mirror=True)]  # the fenders
P += [plate([1.29, 1.62, -0.1], 0.6, 1.0, 'plate', rot=[0, 0, -74], mirror=True), plate([1.3, 1.55, 0.9], 0.5, 0.6, 'rust', rot=[0, 0, -74])]
# the engine deck's load: grilles, a spare road wheel, crates, jerrycans, sandbags, a tyre stack
P += [grille([0.42, 1.3, -2.15], 0.7, 0.9, 6), grille([-0.42, 1.3, -2.15], 0.7, 0.9, 6)]
P += [spare([0.9, 1.5, -1.75], 0.33, 0.14, rot=[0, 0, 90], debris=1), spare([0.9, 1.68, -1.75], 0.33, 0.14, rot=[0, 0, 90])]
P += [box([-0.95, 1.5, -1.8], [0.5, 0.6, 0.42], 'wood'), box([-0.95, 1.86, -1.75], [0.44, 0.5, 0.3], 'red'), box([0.05, 1.45, -2.85], [1.6, 0.36, 0.3], 'wood')]
P += [jerry([1.32, 1.1, -0.95]), jerry([1.32, 1.1, -1.35]), jerry([-1.32, 1.1, -1.0], mat='red')]
P += [bundle([-0.2, 1.42, -2.95], 1.1, 0.5, 0.3, 'canvas2'), bundle([0.55, 1.62, -2.9], 0.7, 0.45, 0.3, 'canvas')]
P += [beam([1.1, 2.0, -1.2], [1.38, 1.1, -1.2], 0.03), beam([-1.1, 2.0, -1.2], [-1.38, 1.1, -1.2], 0.03)]
P += [box([0, 0.95, -3.14], [2.3, 0.06, 0.5], 'paint2'), box([0.7, 0.75, -3.18], [0.14, 0.1, 0.14], 'red', mirror=True)]
ALL.append(spec('unit_td', 'unit:td', 'Cacciacarri', 'references/concepts/cacciacarri/cacciacarri-v01.png', 'unit.tracked', 2000, 3.4,
    tracked(6, 0.35, 0.84, 0.37, 1.2, 0.52, [2.75, 0.68, 0.3], [-2.82, 0.6, 0.28], sides=7),
    P, {'at': [0.25, 1.72, 1.72], 'parts': [cyl([0, 0, 0.05], 0.34, 0.36, 'paint', ax='z', sides=10), cyl([0, 0, 0.26], 0.22, 0.12, 'paint2', ax='z', sides=10)],
        'gun': {'kit': 'Barrel', 'at': [0, 0, 0.3], 'p': {'Length': 4.4, 'Radius': 0.07, 'Sleeve': 0.15, 'SleeveLength': 0.7, 'Brake': 0.12, 'BrakeLength': 0.32, 'Sides': 8}, 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 4.5]}]}},
    'Tavola v01: hull 6.2 m on six road wheels, the casemate leaning in on every side up to 2.1 m, the long gun (4.4 m) in a ball mantlet right of centre; '
    'four roof hatches, the load on the engine deck behind the casemate. The gun turns in the mantlet: the game limits it.',
    hull={'kit': 'HullTracked', 'p': {'Length': 6.2, 'Width': 2.95, 'Roof': 1.3, 'Sponson': 1.04, 'Nose': 0.9, 'GlacisTop': 2.4, 'Belly': 0.42, 'LowWidth': 1.9, 'LowNose': 2.9, 'NoseRake': 0.2}},
    antennas=[{'name': 'ANT.1', 'at': [-0.85, 2.12, -0.9], 'len': 2.0, 'r': 0.02}], fx=[{'name': 'FX.exhaust', 'at': [0.6, 1.4, -3.1]}]))

# ---- Carro leggero alleato (unit:ltank), tavola v03 -----------------------------------------------------------
P = []
P += [box([1.18, 1.02, 0.0], [0.3, 4.9, 0.04], 'paint2', mirror=True), box([1.18, 0.93, 2.48], [0.3, 0.3, 0.04], 'paint2', rot=[30, 0, 0], mirror=True)]
P += lamp([0.78, 1.25, 2.3], 0.1) + [stripe([0, 1.12, 2.45], 1.6, 0.12, 6, rot=[60, 0, 0])]
P += [plate([0.5, 1.33, 1.95], 0.5, 0.4, 'plate', rot=[60, 0, 0]), plate([-0.4, 1.27, 2.05], 0.4, 0.35, 'rust', rot=[60, 0, 10])]
P += [grille([0, 1.505, -1.65], 1.2, 0.9, 7)]
P += [bundle([0.0, 1.5, -2.25], 1.6, 0.45, 0.34, 'canvas'), box([0.75, 1.55, -1.25], [0.42, 0.5, 0.34], 'wood'), box([-0.8, 1.55, -1.3], [0.4, 0.45, 0.3], 'wood')]
P += [spare([-1.1, 1.62, -2.0], 0.32, 0.16, rot=[0, 0, 80], debris=1), jerry([1.18, 1.05, -0.6]), jerry([1.18, 1.05, -1.0], mat='red')]
P += [cyl([-1.18, 1.18, 0.6], 0.12, 1.4, 'rust', ax='z'), beam([-1.1, 1.3, 0.25], [-1.3, 1.04, 0.25], 0.03), beam([-1.1, 1.3, 0.95], [-1.3, 1.04, 0.95], 0.03)]
P += [box([0, 0.95, -2.47], [1.9, 0.06, 0.45], 'paint2'), box([0.6, 0.78, -2.5], [0.14, 0.1, 0.12], 'red', mirror=True)]
ALL.append(spec('unit_ltank', 'unit:ltank', 'Carro leggero alleato', 'references/concepts/carro-leggero-alleato/carro-leggero-alleato-v03.png', 'unit.tracked', 2000, 2.9,
    tracked(4, 0.4, 1.02, 0.42, 1.04, 0.42, [-2.3, 0.66, 0.3], [2.3, 0.62, 0.28]),
    P, {'kit': 'TurretCast', 'at': [0, 1.5, 0.2], 'p': {'Ring': 0.74, 'Body': 0.84, 'Top': 0.7, 'Height': 0.55, 'Dome': 0.22, 'Sides': 10, 'Turn': 0.0},
        'parts': [box([0, 0.36, 0.8], [0.5, 0.3, 0.36], 'paint2'), cyl([-0.22, 0.86, -0.15], 0.24, 0.16, 'paint2', sides=10), cyl([-0.22, 0.95, -0.15], 0.19, 0.04, 'paint', sides=10),
                  cyl([0.3, 0.8, -0.25], 0.12, 0.08, 'dark', sides=8), bundle([0, 0.35, -0.95], 0.9, 0.35, 0.3, 'canvas2'), box([0.62, 0.45, -0.6], [0.2, 0.3, 0.25], 'wood')],
        'gun': {'kit': 'Barrel', 'at': [0, 0.36, 0.92], 'p': {'Length': 1.55, 'Radius': 0.055, 'Sleeve': 0.11, 'SleeveLength': 0.4, 'Brake': 0.07, 'BrakeLength': 0.06, 'Sides': 8}, 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 1.6]}]},
        'antennas': [{'name': 'ANT.1', 'at': [0.45, 0.75, -0.5], 'len': 1.6, 'r': 0.018}]},
    'Tavola v03: 4.9 m hull on four large road wheels (sprocket at the back), a faceted cast turret set slightly forward with a short gun and the commander\'s cupola, '
    'fenders over the tracks, the load on the engine deck and on the fenders.',
    hull={'kit': 'HullTracked', 'p': {'Length': 4.9, 'Width': 2.36, 'Roof': 1.5, 'Sponson': 1.0, 'Nose': 1.0, 'GlacisTop': 1.55, 'Belly': 0.42, 'LowWidth': 1.66, 'LowNose': 2.4, 'Taper': 0.1}},
    fx=[{'name': 'FX.exhaust', 'at': [0.5, 1.4, -2.5]}]))

# ---- Carro predoni (raider:tank), tavola v01 ------------------------------------------------------------------
RT = {'Paint': 'rgrey', 'Paint2': 'rust'}
P = []
P += [plate([0.45, 1.5, 2.25], 0.7, 0.55, 'plate', rot=[55, 0, 0]), plate([-0.4, 1.38, 2.45], 0.6, 0.5, 'rred', rot=[55, 0, 8]), plate([0.0, 1.62, 2.02], 0.5, 0.3, 'rust', rot=[55, 0, -6])]
P += [box([0.0, 1.0, 2.95], [2.5, 0.12, 0.3], 'rust')] + lamp([0.85, 1.3, 2.6], 0.1)
P += [stripe([0.85, 1.75, 1.6], 0.5, 0.12, 4, rot=[55, 0, 0]), box([-0.9, 1.6, 1.85], [0.4, 0.04, 0.12], 'ryel', rot=[-55, 0, 0])]
for i, (z, m) in enumerate(((1.9, 'plate'), (0.9, 'rust'), (-0.1, 'rred'), (-1.1, 'plate'), (-2.1, 'rust'))):  # the scrap skirt, plates of every kind
    P.append(plate([1.43, 0.66, z], 0.62 + 0.05 * (i % 2), 0.95, m, rot=[0, 0, -88 + (i % 3) * 3], t=0.03, mirror=True))
P += [box([1.38, 1.06, 0.0], [0.24, 5.6, 0.04], 'rust', mirror=True)]
for z0, z1 in ((2.4, 0.8), (0.6, -1.0), (-1.2, -2.6)):  # chains sagging along the sides
    zm = (z0 + z1) / 2
    P += [beam([1.42, 1.0, z0], [1.46, 0.82, zm], 0.035, 'rust', mirror=True), beam([1.46, 0.82, zm], [1.42, 1.0, z1], 0.035, 'rust', mirror=True)]
P += [box([1.36, 1.4, 0.4], [0.04, 0.9, 0.3], 'rred', mirror=True), box([1.36, 1.55, -0.9], [0.04, 0.5, 0.18], 'ryel', mirror=True)]
P += [grille([0.0, 1.855, -1.85], 1.3, 0.9, 7), spare([0.85, 2.05, -2.2], 0.36, 0.22, rot=[0, 0, 90], debris=1), spare([-0.9, 2.05, -2.3], 0.36, 0.22, rot=[0, 0, 90])]
P += [box([0.0, 2.05, -2.75], [1.4, 0.35, 0.35], 'wood'), jerry([1.3, 1.1, -1.6], mat='red'), jerry([-1.3, 1.1, -1.7]), bundle([-0.6, 2.0, -1.55], 0.6, 0.5, 0.3, 'canvas2')]
P += [box([0, 1.2, -2.92], [2.3, 0.06, 0.6], 'rust')]
ALL.append(spec('raider_tank', 'raider:tank', 'Carro predoni', 'references/concepts/carro-predoni/carro-predoni-v01.png', 'unit.tracked', 2500, 3.2,
    tracked(6, 0.33, 0.8, 0.36, 1.14, 0.5, [2.72, 0.8, 0.32], [-2.75, 0.56, 0.28], wheelMat={'Disc': 'rust'}, sprMat='rust'),
    P, {'kit': 'TurretCast', 'at': [0, 1.85, 0.15], 'p': {'Ring': 0.85, 'Body': 0.98, 'Top': 0.82, 'Height': 0.6, 'Dome': 0.32, 'Sides': 12, 'Turn': 0.0}, 'mat': RT,
        'parts': [box([0, 0.42, 0.95], [0.6, 0.35, 0.4], 'rust'), cyl([-0.3, 0.98, -0.15], 0.25, 0.18, 'rgrey', sides=10), cyl([0.35, 0.95, -0.3], 0.2, 0.14, 'rust', sides=8),
                  plate([0.72, 0.45, 0.2], 0.45, 0.55, 'rred', rot=[0, 0, -80], t=0.03), box([-0.88, 0.4, -0.2], [0.04, 0.6, 0.18], 'ryel'),
                  spare([0.0, 0.62, -1.05], 0.34, 0.2, rot=[0, 0, 90]), beam([-0.8, 0.7, 0.4], [-0.9, 0.3, -0.4], 0.035, 'rust'), beam([0.8, 0.7, -0.4], [0.9, 0.3, 0.4], 0.035, 'rust')],
        'gun': {'kit': 'Barrel', 'at': [0, 0.42, 1.12], 'p': {'Length': 2.5, 'Radius': 0.065, 'Sleeve': 0.13, 'SleeveLength': 0.5, 'Brake': 0.095, 'BrakeLength': 0.24, 'Sides': 8}, 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 2.6]}]}},
    'Tavola v01: an old medium tank rebuilt by raiders, 5.8 m on six road wheels; mismatched plates on the glacis and turret, a skirt of scrap plates, chains sagging along '
    'the sides, red and ochre hand paint over grey and rust, tyres and crates on the back deck.',
    hull={'kit': 'HullTracked', 'p': {'Length': 5.8, 'Width': 2.62, 'Roof': 1.85, 'Sponson': 1.05, 'Nose': 1.0, 'GlacisTop': 1.35, 'Belly': 0.45, 'LowWidth': 1.84, 'LowNose': 2.75, 'NoseRake': 0.25, 'Taper': 0.15}, 'mat': RT},
    antennas=[{'name': 'ANT.1', 'at': [-0.9, 1.85, -1.2], 'len': 2.2, 'r': 0.02}], fx=[{'name': 'FX.exhaust', 'at': [0.6, 1.9, -2.9]}]))

# ---- Semovente predoni (raider:spg), tavola v01 ---------------------------------------------------------------
P = []
P += [box([0, 0.75, 3.15], [2.8, 0.1, 0.62], 'rust', rot=[-25, 0, 0]), stripe([0, 0.9, 3.12], 2.6, 0.18, 8, rot=[65, 0, 0]), box([1.0, 0.7, 2.9], [0.12, 0.5, 0.12], 'dark', mirror=True)]
P += lamp([0.8, 1.3, 2.55], 0.1)
P += [plate([1.4, 0.7, z], 0.6, 0.9, m, rot=[0, 0, -88], t=0.03, mirror=True) for z, m in ((1.6, 'plate'), (0.5, 'rust'), (-0.6, 'plate'), (-1.7, 'rust'))]
P += [box([1.38, 1.06, 0.0], [0.24, 5.6, 0.04], 'rust', mirror=True)]
P += [spare([0.6, 1.95, -2.3], 0.36, 0.22, rot=[0, 0, 90], debris=1), spare([-0.6, 1.95, -2.3], 0.36, 0.22, rot=[0, 0, 90]), box([0, 2.0, -2.78], [1.6, 0.3, 0.3], 'wood')]
P += [jerry([1.3, 1.1, -1.3], mat='red'), jerry([-1.3, 1.1, -1.4]), box([-1.25, 1.25, 0.3], [0.3, 0.6, 0.35], 'wood')]
P += [box([0, 1.2, -2.92], [2.3, 0.06, 0.6], 'rust')]
SHIELD = [plate([0, 0.5, 0.95], 1.9, 1.05, 'plate', rot=[80, 0, 0], t=0.04), plate([0.98, 0.55, -0.1], 1.1, 2.2, 'rust', rot=[0, 0, -86], t=0.04, mirror=True),
          plate([0.5, 1.15, 0.9], 0.7, 0.4, 'rgrey', rot=[70, 0, 0], t=0.03), plate([-0.55, 1.12, 0.95], 0.6, 0.35, 'rust', rot=[75, 0, 10], t=0.03),
          box([0, 0.08, -0.1], [1.9, 2.1, 0.1], 'rgrey'), box([0.6, 0.3, -0.8], [0.4, 0.5, 0.4], 'wood'), stripe([0, 0.8, 1.0], 1.6, 0.14, 6, rot=[80, 0, 0])]
ALL.append(spec('raider_spg', 'raider:spg', 'Semovente predoni', 'references/concepts/semovente-predoni/semovente-predoni-v01.png', 'unit.tracked', 2500, 3.2,
    tracked(5, 0.36, 0.96, 0.38, 1.14, 0.5, [2.72, 0.8, 0.32], [-2.75, 0.56, 0.28], wheelMat={'Disc': 'rust'}, sprMat='rust'),
    P, {'at': [0, 1.85, 0.3], 'parts': SHIELD,
        'gun': {'kit': 'Barrel', 'at': [0, 0.7, 0.4], 'p': {'Length': 2.1, 'Radius': 0.13, 'Sleeve': 0.22, 'SleeveLength': 0.9, 'Brake': 0.17, 'BrakeLength': 0.3, 'Sides': 10}, 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 2.2]}]}},
    'Tavola v01: a howitzer on an old tracked chassis (5.8 m, five road wheels), an open-topped box of scrap plates round the gun, a big short barrel, a dozer blade with '
    'hazard stripes in front, tyres and crates on the back.',
    hull={'kit': 'HullTracked', 'p': {'Length': 5.8, 'Width': 2.62, 'Roof': 1.85, 'Sponson': 1.05, 'Nose': 1.0, 'GlacisTop': 1.35, 'Belly': 0.45, 'LowWidth': 1.84, 'LowNose': 2.75, 'NoseRake': 0.25, 'Taper': 0.12}, 'mat': {'Paint': 'rbrown', 'Paint2': 'rust'}},
    fx=[{'name': 'FX.exhaust', 'at': [0.6, 1.9, -2.9]}]))

# ---- Jeep (unit:jeep), tavola v02 -----------------------------------------------------------------------------
P = []
P.append(loft([(1.72, 0.55, 0.6), (1.72, 0.98, 0.6), (0.55, 1.06, 0.62), (0.55, 0.55, 0.62)], 'paint'))  # the bonnet
P.append(grille([0, 0.78, 1.735], 1.0, 0.42, 6, rot=[90, 0, 0]))
P += lamp([0.5, 0.86, 1.74], 0.085, body='paint2')
P += [box([0, 0.48, 1.86], [1.5, 0.12, 0.14], 'paint2'), stripe([0, 0.555, 1.93], 1.4, 0.12, 6, rot=[90, 0, 0])]
P += [box([0.7, 0.85, 1.12], [0.34, 0.9, 0.05], 'paint2', rot=[-6, 0, 0], mirror=True), box([0.7, 0.85, -1.08], [0.34, 0.8, 0.05], 'paint2', mirror=True)]  # the guards
P += [box([0.7, 0.75, -0.0], [0.05, 1.3, 0.45], 'paint', mirror=True), box([0, 0.55, -0.5], [1.4, 2.1, 0.06], 'paint2'), box([0, 0.78, -1.62], [1.4, 0.05, 0.5], 'paint')]  # the tub
P += [box([0.7, 0.9, 1.44], [0.08, 0.38, 0.08], 'paint2', mirror=True)]
P += [box([0, 1.3, 0.52], [1.3, 0.04, 0.04], 'dark'), box([0.64, 1.08, 0.52], [0.04, 0.04, 0.45], 'dark', mirror=True), box([0, 1.1, 0.53], [1.2, 0.02, 0.36], 'glass', rot=[-10, 0, 0])]
P += [box([0.33, 0.75, 0.05], [0.42, 0.42, 0.14], 'canvas2', mirror=True), box([0.33, 0.98, -0.12], [0.42, 0.1, 0.4], 'canvas2', mirror=True)]
P += [box([0.3, 0.8, -1.05], [0.5, 0.45, 0.35], 'wood'), box([-0.35, 0.8, -1.2], [0.4, 0.4, 0.3], 'duffel'), jerry([0.72, 0.62, -1.4]), jerry([-0.72, 0.62, -1.4], mat='red')]
P += [spare([0, 0.95, -1.82], 0.34, 0.22, rot=[0, 90, 0], debris=1), bundle([0, 1.06, 1.0], 0.8, 0.5, 0.18, 'canvas')]
ALL.append(spec('unit_jeep', 'unit:jeep', 'Jeep', 'references/concepts/jeep/jeep-v02.png', 'unit.wheeled', 1500, 2.2,
    {'travel': 0.12, 'tyres': [{'x': 0.68, 'y': 0.36, 'z': 1.12, 'r': 0.36, 'w': 0.24, 'steer': True}, {'x': 0.68, 'y': 0.36, 'z': -1.08, 'r': 0.36, 'w': 0.24}]},
    P, {'at': [0, 0.6, -0.72], 'parts': [cyl([0, 0.45, 0], 0.045, 0.9, 'dark', sides=6)] + figure(0, 0.28, -0.6, 'duffel', 'skin', 'paint2'),
        'gun': {'at': [0, 0.98, 0.05], 'parts': [box([0, 0, 0.15], [0.14, 0.55, 0.16], 'dark'), cyl([0, 0.02, 0.75], 0.03, 0.75, 'dark', ax='z', sides=6), plate([0, 0.05, 0.42], 0.42, 0.3, 'paint2', rot=[90, 0, 0], t=0.02, bolts=0), box([0.14, -0.08, 0.15], [0.12, 0.2, 0.14], 'duffel')],
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.13]}]}},
    'Tavola v02: an open 4x4, 3.6 m, a flat grille of horizontal bars between round headlights, a folding windscreen, two seats, the heavy machine gun on a post at the '
    'back with its gunner, the spare tyre on the rear panel, crates and jerrycans in the back. Front wheels steer.',
    antennas=[{'name': 'ANT.1', 'at': [-0.68, 0.9, -1.55], 'len': 1.9, 'r': 0.015}], fx=[{'name': 'FX.exhaust', 'at': [-0.5, 0.45, -1.7]}], view=8))

# ---- Semicingolato (unit:htrack), tavola v02 ------------------------------------------------------------------
P = []
P.append(loft([(2.85, 0.68, 0.66), (2.85, 1.3, 0.66), (1.25, 1.42, 0.78), (1.25, 0.68, 0.78)], 'paint'))  # the armoured bonnet
P.append(grille([0, 1.0, 2.86], 1.1, 0.55, 6, rot=[90, 0, 0]))
P += [cyl([0, 0.72, 3.15], 0.18, 1.9, 'steel', ax='x', sides=8), box([0.55, 0.72, 3.0], [0.08, 0.3, 0.08], 'dark', mirror=True)] + lamp([0.78, 1.15, 2.6], 0.09)
P += [loft([(2.4, 0.95, 0.12), (2.4, 1.05, 0.14), (1.55, 1.08, 0.14), (1.4, 0.95, 0.12)], 'paint2', at=[0.95, 0, 0], mirror=True)]  # the front guards
P.append(loft([(1.25, 0.68, 1.05), (1.25, 2.0, 0.98), (0.45, 2.0, 1.0), (0.45, 0.68, 1.05)], 'paint'))  # the cab
P += [box([0.45, 1.86, 1.22], [0.55, 0.04, 0.12], 'dark', rot=[-20, 0, 0], mirror=True), box([1.03, 1.55, 0.85], [0.04, 0.4, 0.1], 'dark', mirror=True)]
P += [stripe([0, 0.78, 1.25], 1.9, 0.14, 8, rot=[90, 0, 0])]
P += [box([1.03, 1.35, -1.0], [0.06, 2.9, 1.3], 'paint', mirror=True), box([0, 1.35, -2.42], [2.1, 0.06, 1.3], 'paint'), box([0, 0.72, -1.0], [2.0, 2.9, 0.08], 'paint2')]  # the bed
P += [box([0.7, 0.98, -1.2], [0.45, 2.0, 0.45], 'canvas2', mirror=True)]  # the benches
P += [jerry([1.12, 1.2, z]) for z in (-0.2, -0.55, -0.9)] + [jerry([-1.12, 1.2, -0.4], mat='red'), box([1.12, 1.25, -1.8], [0.14, 0.7, 0.5], 'wood', mirror=True)]
P += [spare([1.12, 1.55, -2.1], 0.38, 0.2, rot=[0, 0, 0], debris=1), bundle([0.4, 1.95, -2.1], 0.8, 0.45, 0.3, 'canvas'), box([-0.5, 2.05, -2.05], [0.5, 0.4, 0.35], 'wood')]
P += [stripe([0.7, 0.95, -2.46], 0.5, 0.12, 4, rot=[-90, 0, 0], mirror=True), box([0.62, 0.7, -2.5], [0.14, 0.12, 0.12], 'red', mirror=True)]
P += [box([0.95, 0.88, -1.15], [0.36, 2.6, 0.05], 'paint2', mirror=True)]  # the track guards
ALL.append(spec('unit_htrack', 'unit:htrack', 'Semicingolato', 'references/concepts/semicingolato/semicingolato-v02.png', 'unit.halftrack', 2000, 3.1,
    dict(tracked(4, 0.27, 0.52, 0.3, 0.88, 0.34, [0.05, 0.5, 0.28], [-2.2, 0.44, 0.26], wz=-1.08, travel=0.12, sides=8),
         tyres=[{'x': 0.88, 'y': 0.46, 'z': 1.95, 'r': 0.46, 'w': 0.3, 'steer': True}]),
    P, {'at': [0, 2.0, 0.85], 'parts': [cyl([0, 0.04, 0], 0.42, 0.08, 'paint2', sides=12), cyl([0, 0.3, 0], 0.04, 0.5, 'dark', sides=6)],
        'gun': {'at': [0, 0.58, 0.05], 'parts': [box([0, 0, 0.15], [0.15, 0.6, 0.17], 'dark'), cyl([0, 0.02, 0.8], 0.035, 0.8, 'dark', ax='z', sides=6), plate([0, 0.06, 0.45], 0.5, 0.36, 'paint2', rot=[90, 0, 0], t=0.025, bolts=0)],
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.2]}]}},
    'Tavola v02: 5.8 m, steering wheels in front under round guards, an armoured bonnet with a louvred grille and a roller bumper, the cab with vision slits, an open armoured '
    'bed with two benches for six; the track behind on four bogie wheels, the drive sprocket at its front; the heavy machine gun on a ring over the cab.',
    antennas=[{'name': 'ANT.1', 'at': [-0.95, 2.0, -2.3], 'len': 2.0, 'r': 0.015}], fx=[{'name': 'FX.exhaust', 'at': [0.75, 0.6, 1.4]}], view=11))

# ---- Buggy predoni (raider:buggy), tavola v01 -----------------------------------------------------------------
P = []
P.append(loft([(1.85, 0.62, 0.55), (1.85, 0.82, 0.55), (0.75, 1.02, 0.7), (0.75, 0.58, 0.7)], 'rbrown'))  # the nose
P.append(box([0, 0.55, -0.3], [1.4, 2.4, 0.1], 'rust'))
P += [plate([0.35, 0.95, 1.3], 0.5, 0.5, 'plate', rot=[15, 0, 0], t=0.03), plate([-0.3, 0.93, 1.25], 0.45, 0.45, 'rust', rot=[15, 0, 8], t=0.03)]
P += [box([0, 0.55, 1.98], [1.6, 0.12, 0.14], 'rust'), stripe([0, 0.62, 2.05], 1.5, 0.12, 6, rot=[90, 0, 0])] + lamp([0.45, 0.95, 1.9], 0.1) + lamp([0.18, 1.0, 1.92], 0.07)
CAGE = [([0.72, 0.6, 0.8], [0.6, 1.75, 0.15]), ([0.6, 1.75, 0.15], [0.6, 1.75, -0.9]), ([0.6, 1.75, -0.9], [0.72, 0.6, -1.4]), ([0.6, 1.75, 0.15], [0.72, 0.6, 0.05]),
        ([0.72, 0.6, 0.8], [0.8, 0.6, 1.6]), ([0.6, 1.75, -0.9], [0.55, 1.05, -1.9])]
for a, b in CAGE: P.append(beam(a, b, 0.06, 'rust', mirror=True))
P += [beam([0.6, 1.75, 0.15], [-0.6, 1.75, 0.15], 0.06, 'rust'), beam([0.6, 1.75, -0.9], [-0.6, 1.75, -0.9], 0.06, 'rust'), beam([0.55, 1.05, -1.9], [-0.55, 1.05, -1.9], 0.05, 'rust')]
P += [box([0, 0.95, -1.35], [1.0, 0.7, 0.6], 'dark'), cyl([0.35, 1.25, -1.55], 0.06, 0.4, 'steel', sides=6)]  # the engine behind the seats
P += [box([0.3, 0.75, -0.25], [0.4, 0.4, 0.12], 'leather', mirror=True), box([0.3, 0.98, -0.45], [0.4, 0.1, 0.45], 'leather', mirror=True)]
P += [spare([0, 1.25, -1.95], 0.45, 0.3, rot=[0, 90, 0], debris=1), box([0.5, 1.15, -1.0], [0.35, 0.4, 0.3], 'wood'), jerry([-0.6, 0.62, -0.95], mat='red'), bundle([-0.3, 1.2, -1.05], 0.5, 0.4, 0.25, 'canvas2')]
P += figure(0.3, 0.75, -0.3, 'leather', 'skin', 'rbrown')
ALL.append(spec('raider_buggy', 'raider:buggy', 'Buggy predoni', 'references/concepts/buggy-predoni/buggy-predoni-v01.png', 'unit.wheeled', 1500, 2.2,
    {'travel': 0.2, 'tyres': [{'x': 0.82, 'y': 0.47, 'z': 1.2, 'r': 0.47, 'w': 0.36, 'steer': True, 'disc': 'rust'}, {'x': 0.84, 'y': 0.5, 'z': -1.2, 'r': 0.5, 'w': 0.4, 'disc': 'rust'}]},
    P, {'at': [0, 1.8, -0.4], 'parts': [cyl([0, 0.12, 0], 0.035, 0.25, 'dark', sides=6)],
        'gun': {'at': [0, 0.3, 0.0], 'parts': [box([0, 0, 0.12], [0.14, 0.55, 0.16], 'dark'), cyl([0, 0.02, 0.7], 0.03, 0.7, 'dark', ax='z', sides=6), box([0, 0.1, 0.2], [0.12, 0.2, 0.12], 'rust')],
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.05]}]}},
    'Tavola v01: an open dune buggy, 4 m, a roll cage of pipes, a machine gun on the cage, oversized tyres, the engine behind the seats, plates welded on the nose, '
    'a spare tyre and the load on the back. Front wheels steer; long-travel springs.',
    fx=[{'name': 'FX.exhaust', 'at': [0.35, 1.45, -1.55]}], view=8))

# ---- Camion predoni (raider:truck), tavola v01 ----------------------------------------------------------------
P = []
P.append(loft([(3.65, 0.8, 0.78), (3.65, 1.62, 0.78), (2.3, 1.72, 0.86), (2.3, 0.8, 0.86)], 'rgrey'))  # the bonnet
P.append(grille([0, 1.2, 3.66], 1.3, 0.7, 7, rot=[90, 0, 0]))
P += [box([0, 0.7, 3.85], [2.4, 0.18, 0.24], 'rust'), stripe([0, 0.78, 3.97], 2.2, 0.16, 8, rot=[90, 0, 0])] + lamp([0.95, 1.35, 3.6], 0.1)
P += [loft([(3.4, 1.1, 0.16), (3.3, 1.2, 0.18), (2.0, 1.22, 0.18), (1.9, 1.1, 0.16)], 'rgrey', at=[1.0, 0, 0], mirror=True)]
P.append(loft([(2.3, 0.85, 1.15), (2.3, 2.7, 1.08), (1.05, 2.75, 1.08), (1.05, 0.85, 1.15)], 'rgrey'))  # the cab
P += [grille([0, 2.25, 2.31], 1.6, 0.6, 6, rot=[90, 0, 0]), grille([1.14, 2.2, 1.7], 0.8, 0.5, 5, rot=[0, 0, 90], mirror=True)]
P += [plate([1.17, 1.4, 1.7], 0.9, 0.8, 'rust', rot=[0, 0, -90], t=0.03, mirror=True), plate([0.5, 2.76, 1.7], 0.6, 0.7, 'plate', t=0.03)]
P += [cyl([1.25, 2.1, 1.0], 0.08, 2.2, 'dark', sides=6), cyl([1.1, 0.85, 1.6], 0.28, 0.9, 'steel', ax='z', sides=10)]
P += [box([0, 0.95, -1.35], [2.4, 4.9, 0.12], 'rust'), box([1.18, 1.7, -1.35], [0.06, 4.9, 1.4], 'rgrey', mirror=True), box([0, 1.7, -3.78], [2.4, 0.06, 1.4], 'rgrey')]  # the bed
for z in (0.2, -0.9, -2.0, -3.1):
    P += [box([1.22, 1.9, z], [0.03, 0.45, 0.12], 'dark', mirror=True)]  # the firing slots
P += [plate([1.23, 1.45, -0.5], 0.7, 1.0, 'plate', rot=[0, 0, -90], t=0.03), plate([-1.23, 1.4, -2.4], 0.75, 1.1, 'rust', rot=[0, 0, 90], t=0.03), plate([0.5, 1.6, -3.83], 0.8, 0.7, 'rred', rot=[-90, 0, 0], t=0.03)]
P += [spare([0.6, 2.55, -3.0], 0.5, 0.3, rot=[0, 0, 90], debris=1), box([-0.5, 2.5, -2.6], [0.6, 0.6, 0.5], 'wood'), box([0.5, 2.4, -0.4], [0.6, 0.7, 0.4], 'wood'), bundle([-0.4, 2.45, -0.6], 0.8, 0.55, 0.35, 'canvas2')]
P += [jerry([-0.8, 1.05, 0.5], mat='red'), jerry([-0.4, 1.05, 0.5]), box([0.7, 0.6, -3.85], [0.14, 0.12, 0.12], 'red', mirror=True)]
ALL.append(spec('raider_truck', 'raider:truck', 'Camion predoni', 'references/concepts/camion-predoni/camion-predoni-v01.png', 'unit.wheeled', 2000, 3.6,
    {'travel': 0.14, 'tyres': [{'x': 1.0, 'y': 0.56, 'z': 2.6, 'r': 0.56, 'w': 0.4, 'steer': True, 'disc': 'rust'},
                               {'x': 1.0, 'y': 0.56, 'z': -1.6, 'r': 0.56, 'w': 0.42, 'disc': 'rust'}, {'x': 1.0, 'y': 0.56, 'z': -2.8, 'r': 0.56, 'w': 0.42, 'disc': 'rust'}]},
    P, {'at': [-0.45, 2.75, 1.5], 'parts': [cyl([0, 0.04, 0], 0.35, 0.08, 'rust', sides=10), cyl([0, 0.25, 0], 0.04, 0.4, 'dark', sides=6)],
        'gun': {'at': [0, 0.48, 0.05], 'parts': [box([0, 0, 0.15], [0.15, 0.6, 0.17], 'dark'), cyl([0, 0.02, 0.75], 0.035, 0.75, 'dark', ax='z', sides=6), plate([0, 0.06, 0.42], 0.48, 0.34, 'rust', rot=[90, 0, 0], t=0.025, bolts=0)],
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.15]}]}},
    'Tavola v01: a big old cargo truck, 7.7 m, armoured with scrap plates, grilles over the windscreen and the side windows, an exhaust stack by the cab, a troop bed with '
    'sheet-metal walls and firing slots, spare tyre and crates on top. Front wheels steer, a tandem axle behind; a machine gun on the cab roof.',
    fx=[{'name': 'FX.exhaust', 'at': [1.25, 3.25, 1.0]}], view=13))

# ---- Tecnica predoni (raider:technical), tavola v01 -----------------------------------------------------------
P = []
P.append(loft([(2.5, 0.6, 0.8), (2.5, 1.12, 0.8), (1.1, 1.22, 0.86), (1.1, 0.6, 0.86)], 'rblue'))  # the bonnet
P.append(loft([(1.1, 0.6, 0.9), (1.05, 1.25, 0.9), (0.6, 1.82, 0.78), (-0.3, 1.82, 0.78), (-0.35, 1.25, 0.9), (-0.35, 0.6, 0.9)], 'rblue'))  # the cab
P += [box([0, 1.53, 0.84], [1.4, 0.03, 0.45], 'glass', rot=[-50, 0, 0]), box([0, 1.6, 0.82], [1.3, 0.03, 0.08], 'dark', rot=[-50, 0, 0])]
P += [plate([0.91, 1.0, 0.4], 0.5, 1.1, 'rust', rot=[0, 0, -90], t=0.03, mirror=True), plate([0.92, 1.05, -0.15], 0.45, 0.5, 'rred', rot=[0, 0, -90], t=0.03), plate([0.5, 1.83, 0.2], 0.6, 0.7, 'plate', t=0.03)]
P.append(grille([0, 0.88, 2.51], 1.2, 0.45, 5, rot=[90, 0, 0]))
P += [box([0, 0.55, 2.62], [1.9, 0.22, 0.2], 'rust')] + lamp([0.6, 0.98, 2.5], 0.09)
for x in (-0.75, -0.38, 0.0, 0.38, 0.75):  # the spikes on the bumper
    P.append(box([x, 0.55, 2.9], [0.05, 0.4, 0.05], 'bare', rot=[0, 0, 45]))
P += [box([0, 0.82, -1.35], [1.75, 2.0, 0.08], 'rust'), box([0.86, 1.05, -1.35], [0.06, 2.0, 0.42], 'rblue', mirror=True), box([0, 1.05, -2.35], [1.75, 0.06, 0.42], 'rred')]  # the bed
P += [box([0.86, 0.95, 1.85], [0.12, 0.9, 0.05], 'rblue', mirror=True), box([0.86, 0.95, -1.75], [0.12, 0.8, 0.05], 'rust', mirror=True)]
P += [spare([0.45, 1.15, -1.9], 0.4, 0.26, rot=[0, 0, 90], debris=1), box([-0.5, 1.1, -1.95], [0.5, 0.4, 0.35], 'wood'), bundle([0.5, 1.05, -0.85], 0.6, 0.45, 0.3, 'canvas2'), jerry([-0.65, 0.88, -0.6], mat='red')]
P += [box([0.55, 0.7, -2.42], [0.12, 0.1, 0.1], 'red', mirror=True), box([0.9, 1.45, 0.3], [0.03, 0.35, 0.14], 'ryel')]
ALL.append(spec('raider_technical', 'raider:technical', 'Tecnica predoni', 'references/concepts/tecnica-predoni/tecnica-predoni-v01.png', 'unit.wheeled', 1500, 2.8,
    {'travel': 0.15, 'tyres': [{'x': 0.84, 'y': 0.42, 'z': 1.65, 'r': 0.42, 'w': 0.3, 'steer': True, 'disc': 'rust'}, {'x': 0.84, 'y': 0.42, 'z': -1.5, 'r': 0.42, 'w': 0.3, 'disc': 'rust'}]},
    P, {'at': [0, 0.86, -1.1], 'parts': [cyl([0, 0.4, 0], 0.05, 0.8, 'dark', sides=6)] + figure(0, 0.35, -0.65, 'rred', 'skin', 'leather'),
        'gun': {'at': [0, 0.9, 0.05], 'parts': [box([0, 0, 0.15], [0.16, 0.65, 0.18], 'dark'), cyl([0, 0.02, 0.8], 0.04, 0.8, 'dark', ax='z', sides=6), plate([0, 0.1, 0.42], 0.6, 0.45, 'rust', rot=[90, 0, 0], t=0.03)],
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.2]}]}},
    'Tavola v01: a rusted civilian pickup turned gun truck, 5.2 m, blue and red paint over rust, plates welded on the doors, a spiked bumper, a heavy machine gun with a '
    'shield in the bed (a gunner standing behind it), a spare tyre and crates. Front wheels steer.',
    fx=[{'name': 'FX.exhaust', 'at': [-0.6, 0.45, -2.3]}], view=10))

# ---- Moto predoni (raider:bike), tavola v01 -------------------------------------------------------------------
P = []
P += [beam([0, 0.78, 0.7], [0, 0.32, -0.65], 0.07, 'dark'), beam([0, 0.6, -0.1], [0, 0.32, -0.75], 0.06, 'dark')]  # the frame
P += [loft([(0.62, 0.82, 0.14), (0.62, 1.0, 0.13), (-0.1, 1.0, 0.15), (-0.15, 0.8, 0.14)], 'rgrey')]  # the tank
P += [box([0, 0.55, 0.0], [0.3, 0.5, 0.35], 'dark'), cyl([0.14, 0.38, -0.5], 0.05, 0.9, 'steel', ax='z', sides=6), box([0, 0.94, -0.45], [0.26, 0.55, 0.1], 'leather')]
P += [beam([0.08, 1.15, 0.82], [0.08, 0.33, 0.85], 0.04, 'steel', mirror=True), beam([0.35, 1.2, 0.7], [-0.35, 1.2, 0.7], 0.03, 'dark')]
P += lamp([0, 1.05, 0.95], 0.1, mirror=False) + [plate([0, 0.92, 0.78], 0.28, 0.3, 'rred', rot=[70, 0, 0], t=0.02, bolts=0)]
P += [box([0.24, 0.72, -0.62], [0.16, 0.45, 0.35], 'leather', mirror=True), bundle([0, 1.06, -0.82], 0.4, 0.3, 0.2, 'canvas2')]
P += [box([0.12, 0.62, 0.15], [0.12, 0.45, 0.14], 'leather', rot=[30, 0, 0], mirror=True), box([0.12, 0.36, 0.3], [0.12, 0.14, 0.4], 'leather', mirror=True)]  # the rider's legs
ALL.append(spec('raider_bike', 'raider:bike', 'Moto predoni', 'references/concepts/moto-predoni/moto-predoni-v01.png', 'unit.bike', 1000, 1.4,
    {'travel': 0.1, 'tyres': [{'x': 0, 'y': 0.34, 'z': 0.85, 'r': 0.34, 'w': 0.13, 'steer': True, 'disc': 'dark'}, {'x': 0, 'y': 0.35, 'z': -0.75, 'r': 0.35, 'w': 0.17, 'disc': 'dark'}]},
    P, {'at': [0, 1.0, -0.25], 'parts': [box([0, 0.32, 0.05], [0.4, 0.26, 0.55], 'leather', rot=[18, 0, 0]), cyl([0, 0.72, 0.18], 0.1, 0.2, 'skin', sides=6), cyl([0, 0.82, 0.18], 0.14, 0.14, 'rbrown', sides=8),
                                         beam([0.2, 0.5, 0.15], [0.3, 0.2, 0.85], 0.08, 'leather', mirror=True)],
        'gun': {'at': [0.25, 0.5, 0.1], 'parts': [cyl([0, 0, 0.1], 0.04, 0.16, 'glass', ax='z', sides=6), cyl([0, 0, 0.2], 0.02, 0.06, 'cloth', ax='z', sides=5)], 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 0.25]}]}},
    'Tavola v01: a stripped motorcycle, 2.3 m, scrap plates on the headlight and the tank, sidebags and a bedroll, a rider in leather with a helmet and goggles; '
    'the rider\'s upper body turns to throw (the turret), the front wheel steers, the bike leans into turns.',
    fx=[{'name': 'FX.exhaust', 'at': [0.14, 0.38, -0.95]}], view=5))


# ---- The command hulls' levels of Maniglie (tanks) and Vano truppe (the APC), iteration 140 -------------------
# Concepts: references/concepts/maniglie/maniglie-v02.png, references/concepts/vano-truppe/vano-truppe-v02.png.
# The game's system 'bay' shows HANDLES on a tank (riders outside) and BAY on the APC (js/modules.js). Each level
# adds to the one before. The parts sit where the hulls' own load and the other systems' levels leave room (the
# build's level audit checks it): on the APC the firing ports between the side load, the hatches beside the roof
# load, the ramp over the rear door; on the tanks the rails on the turret sides and the deck edges behind the
# turret's sweep, the seats and the shielded platforms where the fenders are free.
import math


def rail(pts, y, t=0.035, mat='steel', on=None, mirror=True, down=None):
    """A grab rail through pts [(x, z), ...] at height y, with a standoff post down to `down` (a height) or in to
    the wall at each end and in the middle."""
    out = []
    for (x0, z0), (x1, z1) in zip(pts, pts[1:]):
        out.append(beam([x0, y, z0], [x1, y, z1], t, mat, mirror=mirror))
    for x, z in (pts[0], pts[len(pts) // 2], pts[-1]):
        if down is not None: out.append(beam([x, y, z], [x, down, z], t, mat, mirror=mirror))
    if on:
        for p in out: p['on'] = on
    return out


def seat(x, y, z, face=1, mat='canvas2'):
    """A folding seat on a fender (pan, back against the hull at x - face * 0.16, two legs) and its footrest hanging
    off the fender's outer edge."""
    xb = x - face * 0.16
    return [box([x, y + 0.03, z], [0.28, 0.3, 0.05], mat), box([xb, y + 0.22, z], [0.04, 0.3, 0.34], mat),
            box([x + face * 0.1, y - 0.1, z], [0.03, 0.03, 0.22], 'steel'), box([x - face * 0.06, y - 0.1, z], [0.03, 0.03, 0.22], 'steel')]


def ring_pts(r, a0, a1, n):
    return [(round(r * math.sin(math.radians(a0 + (a1 - a0) * i / (n - 1))), 3), round(r * math.cos(math.radians(a0 + (a1 - a0) * i / (n - 1))), 3)) for i in range(n)]


def rider(x, y, z, cloth='paint2', face=1):
    """A rider sitting on a pad (hips at y), legs folded forward on the pad so nothing hangs into the hull, low enough
    to stay under the gun's sweep: torso, head, helmet, legs, arms on the knees. face -1 looks to the rear."""
    f = face
    return [box([x, y + 0.27, z], [0.32, 0.22, 0.42], cloth), cyl([x, y + 0.6, z], 0.09, 0.18, 'skin', sides=6), cyl([x, y + 0.71, z], 0.12, 0.08, 'duffel', sides=6),
            box([x, y + 0.07, z + f * 0.2], [0.3, 0.36, 0.14], cloth), beam([x + 0.15, y + 0.42, z], [x + 0.12, y + 0.18, z + f * 0.28], 0.07, cloth),
            beam([x - 0.15, y + 0.42, z], [x - 0.12, y + 0.18, z + f * 0.28], 0.07, cloth)]


LEVELS = {}
# APC (apc_cmd): side faces at x 1.45, roof at 2.5, rear door at z -3.18 (door handle to -3.275)
L1 = []
for z in (-0.52, -1.3):  # two firing ports a side, between the jerrycan and the canvas rolls, above the armour panels' reach
    L1 += [box([1.474, 2.1, z], [0.05, 0.3, 0.24], 'paint2', mirror=True), box([1.502, 2.1, z], [0.012, 0.18, 0.05], 'dark', mirror=True),
           box([1.49, 2.235, z], [0.035, 0.34, 0.03], 'steel', mirror=True)]
L2 = []
for x, w in ((1.0, 0.5), (-1.21, 0.36)):  # two rows of roof hatches over the troop compartment, behind the turret's reach
    for z in (-1.65, -2.2):
        L2 += [plate([x, 2.5, z], w, 0.5, 'paint2', t=0.04), cyl([x, 2.545, z + 0.27], 0.025, w - 0.06, 'steel', ax='x', sides=6),
               box([x, 2.545, z - 0.12], [0.12, 0.03, 0.03], 'dark')]
L3 = [box([0, 0.8, -0.04], [1.0, 0.08, 1.6], 'paint2'), box([0, 1.6, -0.04], [0.98, 0.1, 0.06], 'steel')]
for y in (0.25, 0.55, 0.85, 1.15, 1.45):  # the ramp's cleats, its outer face
    L3.append(box([0, y, -0.09], [0.8, 0.03, 0.03], 'dark'))
L3 += [cyl([0.42, 0.8, -0.1], 0.04, 1.2, 'steel', sides=6, mirror=True), cyl([0.42, 1.2, -0.1], 0.055, 0.5, 'dark', sides=6, mirror=True)]  # the rams on its face
for p in L3: p['pivot'] = 'RAMP'; p['pivot_at'] = [0, 0.5, -3.28]
LEVELS['apc_cmd'] = {'BAY': [L1, L2, L3]}

# Tanks: the gun sweeps the whole deck (free zone), so nobody rides above the barrel's line: riders sit on the light
# tank's front fenders (sponson top 1.0, under the 1.97 m line) and on a footboard behind the MBT (under 2.2 m).
def turret_rail(r0, r1, y, a0, a1):
    pts = ring_pts(r1, a0, a1, 3)
    out = [beam([pts[i][0], y, pts[i][1]], [pts[i + 1][0], y, pts[i + 1][1]], 0.03, 'steel', mirror=True) for i in range(2)]
    out += [beam([x, y, z], [x * r0 / r1, y, z * r0 / r1], 0.03, 'steel', mirror=True) for x, z in pts]
    for p in out: p['on'] = 'turret'
    return out


# light tank (light_cmd): front fenders x 1.15..1.44 at y 1.0, ahead of the side armour (z < 1.7)
T1 = rail([(0.88, -1.2), (0.88, -1.75), (0.88, -2.3)], 1.9, t=0.03, down=1.82)  # deck edge rails behind the turret, under the gun's line
H1 = [beam([1.2, 1.5, 1.8], [1.2, 1.5, 2.25], 0.03, 'steel', mirror=True), beam([1.2, 1.5, 1.8], [1.15, 1.5, 1.8], 0.03, 'steel', mirror=True),
      beam([1.2, 1.5, 2.25], [1.15, 1.5, 2.25], 0.03, 'steel', mirror=True)]
H2 = []
for z in (1.85, 2.2):  # folding pads on the fenders
    H2 += [box([1.3, 1.03, z], [0.26, 0.05, 0.3], 'canvas2', mirror=True)]
H3 = [box([1.43, 1.25, 2.02], [0.03, 0.42, 0.7], 'plate', mirror=True)]  # a low splinter board on the fender's edge
for z in (1.85, 2.2):
    H3 += [dict(p, mirror=True) for p in rider(1.29, 1.06, z)]
LEVELS['light_cmd'] = {'HANDLES': [T1 + H1, H2, H3]}

# MBT (mbt_cmd): rear plate at z -3.905; muffler x 1.08..1.63, turbo x 0.55, cooler x -0.55 low on it; FX.exhaust at 0
M1 = [beam([1.35, 0.97, -1.35], [1.35, 0.97, -0.25], 0.035, 'steel', mirror=True)]  # grab rails along the turret roof's edges
M1 += [beam([1.35, 0.97, z], [1.35, 0.84, z], 0.035, 'steel', mirror=True) for z in (-1.35, -0.8, -0.25)]
for p in M1: p['on'] = 'turret'
M2 = [box([0.62, 1.25, -4.25], [0.72, 0.06, 0.66], 'plate', mirror=True), beam([0.35, 1.22, -4.55], [0.35, 1.22, -3.92], 0.05, 'steel', mirror=True),
      beam([0.9, 1.22, -4.55], [0.9, 1.22, -3.92], 0.05, 'steel', mirror=True), beam([0.62, 1.22, -4.55], [0.62, 1.4, -3.95], 0.04, 'steel', mirror=True)]
M3 = [box([0.62, 1.47, -4.6], [0.7, 0.38, 0.03], 'plate', mirror=True)]  # a low back board
for p in rider(0.62, 1.28, -4.32, face=1): M3.append(dict(p, mirror=True))
LEVELS['mbt_cmd'] = {'HANDLES': [M1, M2, M3]}


def write_levels():
    """Puts each hull's 'levels' into its hand-written spec as one line at the end (the rest of the file untouched)."""
    for hid, lv in LEVELS.items():
        p = os.path.join(SPECS, hid + '.json'); s = open(p, encoding='utf-8').read()
        nl = '\r\n' if '\r\n' in s else '\n'
        lines = [l for l in s.rstrip().split(nl) if not l.lstrip().startswith('"levels"')]
        body = nl.join(lines).rstrip()
        assert body.endswith('}'), hid
        body = body[:-1].rstrip()
        if body.endswith(','): body = body[:-1]
        body += ',' + nl + '  "levels": ' + json.dumps(lv, separators=(', ', ': ')) + nl + '}' + nl
        json.loads(body)
        open(p, 'w', encoding='utf-8', newline='').write(body)
        print('levels', hid, {k: [len(x) for x in v] for k, v in lv.items()})


def main():
    write_levels()
    for s in ALL:
        p = os.path.join(SPECS, s['id'] + '.json')
        with open(p, 'w', encoding='utf-8', newline='\n') as f: json.dump(s, f, indent=1, ensure_ascii=False); f.write('\n')
        print('spec', s['id'], len(s['parts']), 'parts')


if __name__ == '__main__':
    main()
