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


def spare(at, r, w, rot=(0, 0, 0), debris=None, disc='wheel'):
    """A spare tyre (or road wheel) hung somewhere: the running gear's own lathe-turned wheel, its axle on x before rot."""
    p = {'kit': 'Tyre', 'at': r3(at), 'rot': list(rot), 'r': r, 'w': w, 'mat': {'Disc': disc}}
    if debris: p['debris'] = debris
    return p


def lamp(at, r=0.09, mirror=True, body='dark'):
    """A headlight looking forward: its pot and the lens."""
    return [cyl(at, r, 0.12, body, ax='z', mirror=mirror), cyl([at[0], at[1], at[2] + 0.065], r * 0.8, 0.02, 'lens', ax='z', mirror=mirror)]


def figure(x, y, z, cloth='cloth', head='skin', hat='duffel', seated=True, arms=True, face=1):
    """A crewman of a 1.8 m man (seated: hips at y, about 0.9 m from the seat to the top of the helmet): pelvis, a torso
    narrowing to the waist with a chest rig, neck, head, a helmet with its brim, arms reaching forward to the hands,
    thighs and shins (seated) or legs (standing). face -1 looks to the rear."""
    f = face
    out = [slab([x, y + 0.08, z], [0.34, 0.24, 0.16], cloth, 0.03),
           shell([(0.12, 0.14, 0.17), (0.13, 0.56, 0.21), (-0.12, 0.56, 0.21), (-0.11, 0.14, 0.17)], cloth, [x, y, z], 0.035, rot=[0, 0, 0] if f > 0 else [0, 180, 0]),
           slab([x, y + 0.4, z + f * 0.11], [0.3, 0.06, 0.2], 'duffel', 0.015),
           cyl([x, y + 0.6, z], 0.05, 0.06, head, sides=6), cyl([x, y + 0.7, z + f * 0.01], 0.095, 0.17, head, sides=8),
           cyl([x, y + 0.79, z], 0.135, 0.035, hat, sides=10), cyl([x, y + 0.83, z], 0.115, 0.07, hat, sides=10), cyl([x, y + 0.87, z], 0.08, 0.03, hat, sides=8)]
    if seated:
        for s in (-1, 1):
            out += [beam([x + s * 0.1, y + 0.06, z], [x + s * 0.1, y + 0.08, z + f * 0.44], 0.14, cloth), beam([x + s * 0.1, y + 0.08, z + f * 0.44], [x + s * 0.1, y - 0.36, z + f * 0.5], 0.12, cloth),
                    slab([x + s * 0.1, y - 0.41, z + f * 0.55], [0.11, 0.24, 0.08], 'dark', 0.015)]
    else:
        for s in (-1, 1):
            out += [beam([x + s * 0.1, y + 0.02, z], [x + s * 0.1, y - 0.82, z], 0.14, cloth), slab([x + s * 0.1, y - 0.86, z + f * 0.05], [0.11, 0.26, 0.08], 'dark', 0.015)]
    if arms:
        for s in (-1, 1):
            out += [beam([x + s * 0.21, y + 0.52, z], [x + s * 0.2, y + 0.3, z + f * 0.16], 0.09, cloth), beam([x + s * 0.2, y + 0.3, z + f * 0.16], [x + s * 0.12, y + 0.36, z + f * 0.42], 0.08, cloth),
                    cyl([x + s * 0.12, y + 0.36, z + f * 0.46], 0.045, 0.08, head, ax='z', sides=6)]
    return out


def tracked(wheels, wr, gap, wy, tx, tw, spr, idl, wz=0.0, travel=0.14, sides=8, wheelMat=None, sprMat='paint2'):
    R = {'wheels': wheels, 'wheelR': wr, 'gap': gap, 'wheelY': wy, 'trackX': tx, 'trackW': tw, 'sprocket': spr, 'idler': idl, 'wz': wz,
         'travel': travel, 'shoe': 0.2, 'thick': 0.06, 'sides': sides, 'sprMat': sprMat}
    if wheelMat: R['wheelMat'] = wheelMat
    return R


def spec(sid, use, name, concept, family, budget, radius, running, parts, turret, notes, hull=None, antennas=None, fx=None, view=13, views=None):
    s = {'id': sid, 'family': family, 'status': 'abbozzo', 'use': [use], 'name': name, 'concept': concept, 'notes': notes,
         'budget': budget, 'collision': {'radius': radius}, 'view': view}
    if views: s['concept_views'] = views  # where the sheet's orthographic views sit (vehicle_measure.py)
    if hull: s['hull'] = hull
    s['running'] = running; s['parts'] = parts; s['turret'] = turret
    if antennas: s['antennas'] = antennas
    s['fx'] = fx or []
    return s



# ---- Shaped pieces (iteration 145: the units remade at the player hulls' level, sloped plates and chamfers) --------
def arch(zc, yc, r, ycut, n=8):
    """The points of a wheel-arch cut [(z, y), ...] for a prof() going round: from the rear foot at the panel's
    bottom ycut, over the tyre centred at (zc, yc) with clearance radius r, to the front foot."""
    import math
    a0 = math.asin(max(-1.0, min(1.0, (ycut - yc) / r)))
    out = []
    for k in range(n + 1):
        ang = math.pi - a0 - (math.pi - 2 * a0) * k / n
        out.append((round(zc + r * math.cos(ang), 3), round(yc + r * math.sin(ang), 3)))
    return out


def prof(pts, hw, mat='paint', at=None, bevel=0.02, rot=None, mirror=False):
    """A side profile [(z, y), ...] (going round) pushed hw to each side: a plate cut to a shape, chamfered."""
    p = loft([(z, y, hw) for z, y in pts], mat, at, mirror)
    if bevel: p['bevel'] = bevel
    if rot: p['rot'] = rot
    return p


def shell(pts, mat='paint', at=None, bevel=0.02, rot=None, mirror=False):
    """A loft [(z, y, half width), ...] with a chamfer on every edge: hulls, bonnets, casemates, cabs, tubs."""
    p = loft(pts, mat, at, mirror)
    if bevel: p['bevel'] = bevel
    if rot: p['rot'] = rot
    return p


def slab(at, size, mat='paint2', bevel=0.015, rot=None, mirror=False):
    """A chamfered block: size (x, length along z, height), like box, but its edges cut."""
    sx, sz, sy = size
    b = min(bevel, sx / 3, sz / 3, sy / 3)
    return prof([(sz / 2, -sy / 2), (sz / 2, sy / 2), (-sz / 2, sy / 2), (-sz / 2, -sy / 2)], sx / 2, mat, at, b, rot, mirror)


def side(pts, x, t=0.03, mat='paint', bevel=0.01):
    """A side panel cut to the profile [(z, y), ...], its outer face at x, mirrored to -x."""
    return prof(pts, t / 2, mat, [x - t / 2, 0, 0], bevel, mirror=True)


def bars(at, w, h, n, mat='dark', t=0.035, ax='x'):
    """n bars across w (ax 'x': horizontal bars, stacked over h) or down h (ax 'y': upright bars, spread over w)."""
    x, y, z = at
    if ax == 'x': return [box([x, y - h / 2 + h * (i + 0.5) / n, z], [w, t, t], mat) for i in range(n)]
    return [box([x - w / 2 + w * (i + 0.5) / n, y, z], [t, t, h], mat) for i in range(n)]


def rope(pts, mat='rope', t=0.025):
    return [beam(list(a), list(b), t, mat) for a, b in zip(pts, pts[1:])]


def headlamp(at, r=0.1, guard=True, mirror=True):
    """A round headlight looking forward in its bowl, a wire guard over it."""
    x, y, z = at
    out = [cyl([x, y, z], r, 0.14, 'dark', ax='z', sides=10, mirror=mirror), cyl([x, y, z + 0.075], r * 0.82, 0.02, 'lens', ax='z', sides=10, mirror=mirror)]
    if guard: out += [box([x, y, z + 0.1], [r * 2.1, 0.02, 0.02], 'dark', mirror=mirror), box([x, y, z + 0.1], [0.02, 0.02, r * 2.1], 'dark', mirror=mirror)]
    return out


def mg(at, l=1.15, shield=None, can='paint2'):
    """A heavy machine gun on a cradle (GUN parts, its trunnions at at): receiver, perforated jacket, barrel, flash
    hider, spade grips, the ammunition can on the left; shield [w, h] adds a bent gun shield."""
    x, y, z = at
    out = [slab([x, y, z + 0.18], [0.15, 0.62, 0.17], 'dark', 0.02), cyl([x, y + 0.02, z + 0.62], 0.05, 0.42, 'dark', ax='z', sides=8),
           cyl([x, y + 0.02, z + 0.62 + l / 2], 0.022, l, 'dark', ax='z', sides=6), cyl([x, y + 0.02, z + 0.55 + l], 0.035, 0.12, 'dark', ax='z', sides=6),
           box([x, y - 0.05, z - 0.18], [0.16, 0.06, 0.12], 'dark'), box([x + 0.06, y - 0.02, z - 0.2], [0.03, 0.03, 0.14], 'dark'), box([x - 0.06, y - 0.02, z - 0.2], [0.03, 0.03, 0.14], 'dark'),
           slab([x + 0.16, y - 0.02, z + 0.15], [0.12, 0.28, 0.2], can, 0.01), box([x - 0.02, y + 0.1, z + 0.05], [0.03, 0.04, 0.06], 'dark')]
    if shield:
        w, h = shield
        out += [plate([x, y + 0.02, z + 0.42], w * 0.5, h, 'paint2', rot=[90, 0, 0], t=0.02, bolts=0),
                plate([x + w * 0.37, y + 0.02, z + 0.36], w * 0.28, h, 'paint2', rot=[90, 0, 25], t=0.02, bolts=0),
                plate([x - w * 0.37, y + 0.02, z + 0.36], w * 0.28, h, 'paint2', rot=[90, 0, -25], t=0.02, bolts=0)]
    return out


def crate(at, size, mat='wood', strap=True):
    x, y, z = at
    out = [slab(at, size, mat, 0.015)]
    if strap: out.append(box([x, y, z], [size[0] + 0.01, 0.04, size[2] + 0.01], 'dark'))
    return out



def chain(a, b, sag=0.2, up=0.0, n=7, mirror=False, mat='rust'):
    """A chain from a to b sagging by sag (or arched up by up): links of alternating flat beams along the curve."""
    pts = []
    for i in range(n + 1):
        t = i / n
        p = [a[k] + (b[k] - a[k]) * t for k in range(3)]
        p[1] += -sag * 4 * t * (1 - t) + up * 4 * t * (1 - t)
        pts.append(p)
    return [beam(p, q, 0.04 if i % 2 else 0.025, mat, w=0.025 if i % 2 else 0.05, mirror=mirror) for i, (p, q) in enumerate(zip(pts, pts[1:]))]


def sandbag(at, l=0.5, w=0.3, rot=None, mat='canvas'):
    p = bundle(at, w, l, 0.14, mat, rot)
    return p


ALL = []

# ---- Cacciacarri (unit:td), tavola v01 (iteration 176: measured on the sheet; the side view is drawn mirrored) ----
# A tank destroyer 6.6 m long and 3.7 m wide over the fenders, measured on its sheet: a low hull over tracks 0.68 wide
# on six road wheels, the sprocket in front and the idler behind; a casemate leaning in on all sides up to a flat
# roof at 2.75 m, the long gun in a cast pig's-head mantlet right of centre, four round hatches on the roof, rusty
# plates welded on the casemate's flanks, paired headlights on the fenders, tow shackles, hazard stripes; the raised
# engine deck behind the casemate with spare road wheels, crates, jerrycans and sandbags roped down, stowage boxes
# along both fenders.
P = []
# the hull: the lower hull between the tracks, the upper hull over them, the raised engine deck, the nose
P += [shell([(-3.1, 0.45, 1.06), (-3.1, 1.3, 1.06), (3.0, 1.3, 1.06), (3.3, 1.0, 1.02), (2.95, 0.45, 0.98)], 'paint', bevel=0.05)]
P += [shell([(-3.2, 1.28, 1.85), (-3.2, 1.62, 1.85), (2.6, 1.62, 1.85), (3.28, 1.34, 1.8), (3.28, 1.28, 1.8)], 'paint', bevel=0.04)]
P += [shell([(-3.2, 1.6, 1.5), (-3.2, 1.94, 1.45), (-1.0, 1.94, 1.45), (-1.0, 1.6, 1.5)], 'paint', bevel=0.03)]
P += [prof([(3.3, 1.3), (-3.22, 1.3), (-3.22, 1.36), (3.25, 1.36)], 0.12, 'paint2', [1.8, 0, 0], 0.01, mirror=True)]  # fender lips
# the casemate
P.append(shell([(2.55, 1.6, 1.28), (1.85, 2.62, 1.02), (1.72, 2.75, 0.98), (-0.95, 2.75, 0.98), (-1.05, 1.6, 1.28)], 'paint', bevel=0.04))
for x, z in ((0.45, 0.85), (-0.45, 0.85), (0.45, -0.15), (-0.45, -0.15)):  # four round hatches with hinges
    P += [cyl([x, 2.77, z], 0.26, 0.05, 'paint2', sides=12), cyl([x, 2.8, z], 0.17, 0.02, 'paint', sides=10), box([x, 2.8, z - 0.26], [0.2, 0.05, 0.05], 'dark')]
P += [stripe([-0.45, 2.42, 2.08], 0.7, 0.12, 5, rot=[55, 0, 0]), stripe([1.3, 1.64, 2.9], 0.7, 0.12, 4, rot=[0, 0, 0], mirror=True)]
P += [plate([0.75, 2.1, 2.2], 0.5, 0.5, 'rust', rot=[55, 0, 8], t=0.02, bolts=0.4), plate([-0.95, 1.95, 2.35], 0.4, 0.4, 'steel', rot=[55, 0, -8], t=0.02, bolts=0.4)]
P += [plate([1.15, 2.2, 0.3], 1.0, 1.3, 'plate', rot=[0, 0, -78], t=0.025, mirror=True, bolts=0.6), plate([1.2, 2.0, 1.25], 0.7, 0.7, 'rust', rot=[0, 0, -78], t=0.025, bolts=0.6),
      plate([-1.2, 2.0, -0.6], 0.6, 0.6, 'steel', rot=[0, 0, 78], t=0.02, bolts=0.6), plate([-1.15, 2.25, 0.9], 0.7, 0.6, 'rust', rot=[0, 0, 78], t=0.02, bolts=0.6)]
P += [beam([1.0, 2.7, -0.4], [1.28, 1.65, -0.4], 0.03, 'rust'), beam([1.0, 2.7, 0.9], [1.28, 1.65, 0.9], 0.03, 'rust')]
P += headlamp([1.5, 1.75, 2.85], 0.1) + headlamp([1.72, 1.75, 2.82], 0.09)
P += [cyl([0.6, 0.95, 3.32], 0.08, 0.06, 'rust', ax='x', sides=8, mirror=True), slab([0.6, 0.98, 3.26], [0.12, 0.14, 0.16], 'dark', 0.01, mirror=True)]
P += [slab([0, 1.45, 3.29], [2.1, 0.06, 0.24], 'paint2', 0.01), stripe([0.7, 1.45, 3.33], 0.6, 0.18, 4, rot=[90, 0, 0], mirror=True)]
# stowage along the fenders
P += crate([1.6, 1.85, -0.3], [0.42, 0.7, 0.45], 'wood') + crate([1.6, 1.85, -1.2], [0.42, 0.8, 0.45], 'paint2') + crate([-1.6, 1.85, -0.5], [0.42, 0.9, 0.45], 'rbrown') + crate([-1.6, 1.85, -1.6], [0.42, 0.6, 0.4], 'wood')
P += [sandbag([1.62, 1.82, 0.7], 0.6, 0.36, rot=[0, 90, 0]), sandbag([-1.62, 1.82, 0.6], 0.6, 0.36, rot=[0, 90, 0], mat='canvas2'), jerry([1.62, 1.85, -2.2], rot=(0, 0, 0)), jerry([-1.62, 1.85, -2.5], rot=(0, 0, 0), mat='red')]
# the engine deck's load
P += [grille([0.5, 1.95, -2.6], 0.7, 0.9, 7), grille([-0.5, 1.95, -2.6], 0.7, 0.9, 7)]
P += [spare([0.75, 2.24, -1.4], 0.32, 0.28, rot=[0, 90, 0], debris=1), spare([0.75, 2.24, -1.75], 0.32, 0.28, rot=[0, 90, 0]), spare([0.3, 2.06, -2.2], 0.32, 0.28, rot=[0, 0, 90])]
P += crate([-0.7, 2.15, -1.35], [0.6, 0.62, 0.42]) + crate([-0.7, 2.5, -1.35], [0.5, 0.5, 0.3], 'red') + crate([0.05, 2.1, -2.95], [1.6, 0.36, 0.32], 'wood') + crate([-0.75, 2.12, -2.2], [0.5, 0.5, 0.36], 'paint2')
P += [jerry([0.0, 2.2, -1.5]), sandbag([0.7, 2.06, -2.75], 0.5, 0.3), sandbag([-0.4, 2.05, -2.6], 0.5, 0.3, mat='canvas2'), sandbag([1.1, 2.3, -1.0], 0.5, 0.3)]
P += rope([(1.45, 1.94, -1.9), (0.8, 2.5, -1.9), (-0.8, 2.7, -1.8), (-1.45, 1.94, -1.8)]) + rope([(1.45, 1.94, -1.25), (0.4, 2.45, -1.3), (-1.45, 1.94, -1.3)])
P += [slab([0, 1.55, -3.22], [2.6, 0.06, 0.5], 'paint2', 0.015), box([0.8, 1.45, -3.26], [0.16, 0.04, 0.1], 'red', mirror=True), cyl([0.5, 0.95, -3.14], 0.07, 0.06, 'rust', ax='x', sides=8, mirror=True)]
P += [cyl([0.65, 2.1, -3.05], 0.08, 0.4, 'dark', sides=8, mirror=True)]  # exhausts
ALL.append(spec('unit_td', 'unit:td', 'Cacciacarri', 'references/concepts/cacciacarri/cacciacarri-v01.png', 'unit.tracked', 12000, 3.6,
    tracked(6, 0.31, 0.8, 0.42, 1.47, 0.68, [2.9, 0.85, 0.38], [-2.68, 0.85, 0.36], wz=0.25, sides=10),
    P, {'at': [-0.25, 2.16, 2.25], 'parts': [shell([(0.0, -0.4, 0.44), (0.3, -0.34, 0.36), (0.5, -0.16, 0.26), (0.54, 0.14, 0.22), (0.42, 0.34, 0.26), (0.0, 0.42, 0.4)], 'paint', bevel=0.03),
                                            box([0.22, 0.4, 0.15], [0.12, 0.2, 0.03], 'dark'), stripe([0, 0.4, 0.25], 0.3, 0.1, 3, rot=[0, 0, 0])],
        'gun': {'kit': 'Barrel', 'at': [0, 0, 0.48], 'p': {'Length': 4.3, 'Radius': 0.08, 'Sleeve': 0.14, 'SleeveLength': 0.9, 'Brake': 0.14, 'BrakeLength': 0.38, 'Sides': 10},
                'parts': [box([0.15, 0, 4.15], [0.02, 0.2, 0.1], 'dark'), box([-0.15, 0, 4.15], [0.02, 0.2, 0.1], 'dark')], 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 4.85]}]}},
    'Tavola v01, misurata sulla tavola (iterazione 176): hull 6.6 m and 3.7 m over the fenders on six road wheels, tracks 0.68 wide; the casemate leaning in up to a flat roof at '
    '2.75 m, the long gun (4.3 m) in a cast mantlet right of centre; four round hatches, welded plates on the flanks, paired headlights on the fenders, stowage along the fenders, '
    'spare road wheels, crates, jerrycans and sandbags roped on the raised engine deck.',
    antennas=[{'name': 'ANT.1', 'at': [-0.75, 2.75, -0.8], 'len': 2.0, 'r': 0.02}], fx=[{'name': 'FX.exhaust', 'at': [0.65, 2.32, -3.05]}],
    views={'side': {'box': [417, 26, 1007, 266], 'ground': 265, 'flip': True, 'ignore': [[[772, 106], [1008, 106], [1008, 144], [772, 144]], [[561, 24], [576, 24], [576, 99], [561, 99]]]}, 'front': {'box': [138, 26, 379, 266], 'ground': 265, 'ignore': [[[192, 24], [204, 24], [204, 96], [192, 96]]]}, 'back': {'box': [1035, 26, 1275, 266], 'ground': 265, 'ignore': [[[1208, 24], [1222, 24], [1222, 96], [1208, 96]]]}, 'top': {'box': [350, 468, 777, 694], 'ignore': [[[349, 560], [418, 560], [418, 590], [349, 590]]]}}))

# ---- Carro leggero alleato (unit:ltank), tavola v03 (iteration 177: measured on the sheet; its top view drawn mirrored) ----
# 5.4 m hull, 2.9 m over the fenders, on four large road wheels (sprocket at the back), full-length fenders with headlights in guards at the
# front corners, tow shackles and hazard stripes, a faceted welded turret with bolted cheek plates, the cupola and a
# second hatch, the short gun in a boxed mantlet, the stowage bin on the turret's back; louvred engine deck, a
# spare tyre, crates, sandbags, a tarp roll and tools along the fenders.
P = []
# the hull in shells: the lower hull between the tracks, the upper hull over them with the glacis, the fender lips
P += [shell([(-2.5, 0.42, 0.92), (-2.5, 1.34, 0.92), (2.5, 1.34, 0.92), (2.75, 1.0, 0.9), (2.5, 0.42, 0.86)], 'paint', bevel=0.05)]
P += [shell([(-2.58, 1.3, 1.42), (-2.58, 1.62, 1.4), (0.95, 1.62, 1.4), (2.72, 1.38, 1.42), (2.72, 1.3, 1.42)], 'paint', bevel=0.04)]
P += [prof([(2.75, 1.3), (-2.6, 1.3), (-2.6, 1.36), (2.72, 1.36)], 0.08, 'paint2', [1.44, 0, 0], 0.01, mirror=True)]  # fender lips
P += headlamp([1.2, 1.5, 2.62], 0.13) + [beam([1.0, 1.36, 2.6], [1.0, 1.66, 2.68], 0.025, 'dark', mirror=True), beam([1.4, 1.36, 2.6], [1.4, 1.66, 2.68], 0.025, 'dark', mirror=True)]
P += [stripe([1.2, 1.3, 2.76], 0.5, 0.1, 4, rot=[90, 0, 0], mirror=True), stripe([1.2, 1.3, -2.62], 0.5, 0.1, 4, rot=[-90, 0, 0], mirror=True)]
P += [cyl([0.55, 0.85, 2.75], 0.08, 0.06, 'rust', ax='x', sides=8, mirror=True), slab([0.55, 0.88, 2.7], [0.1, 0.12, 0.14], 'dark', 0.01, mirror=True)]
P += [plate([0.1, 1.5, 1.9], 0.7, 0.5, 'plate', rot=[82, 0, 0], t=0.02, bolts=0.6), box([0.5, 1.55, 1.6], [0.4, 0.05, 0.05], 'dark')]  # glacis plate, driver's slit
P += [box([-0.5, 1.52, 2.0], [0.03, 0.4, 0.03], 'rust', rot=[82, 0, 0]), box([-0.5, 1.54, 1.95], [0.2, 0.03, 0.03], 'rust', rot=[82, 0, 0])]
P += [grille([0.45, 1.63, -1.6], 0.75, 1.0, 8), grille([-0.45, 1.63, -1.6], 0.75, 1.0, 8), slab([0, 1.64, -2.3], [1.7, 0.36, 0.05], 'paint2', 0.01)]
P += crate([0.6, 1.86, -2.2], [0.6, 0.45, 0.45]) + crate([0.0, 1.82, -2.25], [0.55, 0.4, 0.38], 'red') + crate([-0.65, 1.84, -2.2], [0.55, 0.45, 0.42], 'wood')
P += [spare([0.7, 1.82, -1.3], 0.34, 0.36, rot=[0, 0, 90], debris=1), sandbag([-0.6, 1.74, -1.3], 0.6, 0.34), sandbag([-0.6, 1.74, -0.85], 0.6, 0.34, mat='canvas2'), sandbag([0.0, 1.9, -1.5], 0.6, 0.34), bundle([0.0, 1.9, -2.5], 1.7, 0.34, 0.3, 'canvas2')]
P += rope([(1.1, 1.62, -2.0), (0.6, 2.1, -2.0), (-0.6, 2.1, -2.0), (-1.1, 1.62, -2.0)])
P += [cyl([-1.15, 1.75, 0.4], 0.13, 1.6, 'rust', ax='z', sides=8), cyl([-1.15, 1.75, -0.8], 0.09, 0.6, 'wood', ax='z', sides=8), beam([-1.2, 1.64, 0.0], [-1.2, 1.64, 1.3], 0.04, 'wood'), box([-1.2, 1.66, 1.4], [0.04, 0.22, 0.08], 'steel')]
P += [jerry([1.18, 1.85, -0.4], rot=(0, 0, 0)), jerry([1.18, 1.85, -0.8], rot=(0, 0, 0), mat='red'), cyl([1.15, 1.75, 0.5], 0.09, 1.4, 'dark', ax='z', sides=8), crate([1.18, 1.8, -1.7], [0.36, 0.6, 0.36], 'paint2')[0]]
P += [slab([0, 1.15, -2.55], [2.0, 0.06, 0.45], 'paint2', 0.015), box([0.7, 1.5, -2.6], [0.14, 0.04, 0.08], 'red', mirror=True), cyl([0.5, 0.8, -2.55], 0.07, 0.06, 'rust', ax='x', sides=8, mirror=True)]
P += [cyl([0.5, 1.5, -2.55], 0.08, 0.3, 'dark', ax='z', sides=8)]  # exhaust
TP = [slab([0, 0.5, 0.95], [0.66, 0.36, 0.44], 'paint2', 0.03), box([0.2, 0.5, 1.14], [0.06, 0.03, 0.1], 'dark')]  # mantlet, coax port
TP += [plate([0.95, 0.45, 0.1], 0.6, 0.8, 'plate', rot=[0, 0, -78], t=0.03, mirror=True, bolts=0.8)]  # bolted cheek plates
TP += [cyl([-0.28, 0.92, -0.15], 0.28, 0.16, 'paint2', sides=12), cyl([-0.28, 1.02, -0.15], 0.22, 0.04, 'paint', sides=10), box([-0.28, 0.96, 0.1], [0.26, 0.03, 0.05], 'dark')]  # cupola
TP += [cyl([0.32, 0.87, -0.3], 0.19, 0.04, 'paint2', sides=10), box([0.32, 0.9, -0.12], [0.14, 0.03, 0.04], 'dark')]  # loader's hatch
TP += crate([0, 0.45, -1.12], [1.3, 0.4, 0.45], 'paint2') + crate([0.55, 0.7, -1.1], [0.42, 0.36, 0.26], 'wood') + [spare([-0.65, 0.6, -0.95], 0.28, 0.24, rot=[0, 0, 90])]
ALL.append(spec('unit_ltank', 'unit:ltank', 'Carro leggero alleato', 'references/concepts/carro-leggero-alleato/carro-leggero-alleato-v03.png', 'unit.tracked', 12000, 2.9,
    tracked(4, 0.44, 1.0, 0.55, 1.19, 0.5, [-2.2, 0.8, 0.32], [2.45, 0.8, 0.32], wz=0.12, sides=12),
    P, {'kit': 'TurretWedge', 'at': [0, 1.62, 0.0], 'p': {'Ring': 0.85, 'Width': 1.9, 'Front': 0.95, 'Back': -0.92, 'Face': 1.0, 'Cheek': 1.1, 'Height': 0.86, 'Side': 0.2, 'Rake': 0.18, 'Undercut': 0.08},
        'parts': TP,
        'gun': {'kit': 'Barrel', 'at': [0, 0.5, 1.1], 'p': {'Length': 1.55, 'Radius': 0.06, 'Sleeve': 0.12, 'SleeveLength': 0.45, 'Brake': 0.08, 'BrakeLength': 0.1, 'Sides': 10}, 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 1.6]}]},
        'antennas': [{'name': 'ANT.1', 'at': [0.6, 0.86, -0.6], 'len': 1.6, 'r': 0.018}]},
    'Tavola v03, misurata sulla tavola (iterazione 177): 5.4 m hull, 2.9 m over the fenders, on four large road wheels (sprocket at the back), full fenders with guarded headlights, a faceted welded turret '
    'with bolted cheek plates, the cupola, a short gun in a boxed mantlet, the stowage bin on its back; louvred deck, crates, sandbags, a spare tyre, tools on the fenders.',
    fx=[{'name': 'FX.exhaust', 'at': [0.5, 1.5, -2.72]}],
    views={'side': {'box': [436, 42, 890, 262], 'ground': 261, 'ignore': [[[514, 74], [580, 74], [580, 103], [514, 103]]]}, 'front': {'box': [98, 42, 345, 262], 'ground': 261, 'ignore': [[[150, 238], [294, 238], [294, 263], [150, 263]]]}, 'back': {'box': [1003, 42, 1256, 262], 'ground': 261, 'ignore': [[[1060, 238], [1200, 238], [1200, 263], [1060, 263]]]}, 'top': {'box': [440, 312, 840, 523], 'flip': True, 'ignore': [[[700, 400], [772, 400], [772, 428], [700, 428]]]}}))

# ---- Carro predoni (raider:tank), tavola v01 (iteration 168: measured on the sheet, vehicle_measure.py) ---------
# An old medium tank rebuilt by raiders, measured on its sheet's four views (scaled to 6.3 m long): a sponson hull
# 3.3 m wide with sides leaning in, a roof at 1.97 m, the glacis from the roof at z +1.5 down to the nose at 1.15 m; the
# lower hull between the tracks; tracks 0.62 wide on six road wheels in three bogies, the big toothed sprocket high in
# front, the idler at the back; a large round cast turret (2.1 m across, the cupola at 2.95 m) with a boxed mantlet
# and a short gun on the axis (its muzzle at z +2.9); fenders with stowage along both sides, scrap plates hanging over the tracks, chains, caged
# headlights on the glacis, a bumper bar; crates, tyres, jerrycans and sandbags on the engine deck and the turret.
RT = {'Paint': 'rgrey', 'Paint2': 'rust'}
P = []
# the hull: the upper hull over the tracks (sides leaning in), the lower hull between them, the cast nose, the fenders
P += [shell([(-3.0, 1.1, 1.66), (-3.0, 1.66, 1.6), (-1.05, 1.8, 1.57), (-0.9, 1.97, 1.55), (1.5, 1.97, 1.55), (2.95, 1.22, 1.62), (3.0, 1.1, 1.66)], 'rgrey', bevel=0.04)]
P += [shell([(-2.92, 0.5, 1.17), (-2.92, 1.12, 1.17), (3.0, 1.12, 1.17), (3.05, 0.85, 1.12), (2.8, 0.5, 1.05)], 'rgrey', bevel=0.05)]
P += [shell([(2.78, 0.48, 0.95), (3.12, 0.62, 0.9), (3.14, 0.95, 0.9), (3.0, 1.0, 0.95)], 'rgrey', bevel=0.06)]
P += [prof([(3.12, 1.06), (-3.0, 1.06), (-3.0, 1.12), (2.95, 1.12), (3.2, 0.98), (3.18, 0.93)], 0.38, 'rgrey', [1.48, 0, 0], 0.01, mirror=True)]
P += [slab([1.48, 1.0, 3.12], [0.66, 0.06, 0.2], 'rust', 0.01, rot=[30, 0, 0], mirror=True)]
# the glacis: welded plates of every kind, the caged headlights, a spare road wheel, tow shackles, the bumper bar
P += [plate([0.55, 1.6, 2.2], 0.75, 0.62, 'plate', rot=[62, 0, 0], t=0.03, bolts=0.8), plate([-0.5, 1.45, 2.45], 0.7, 0.5, 'rred', rot=[62, 0, 6], t=0.03, bolts=0.8),
      plate([0.0, 1.78, 1.88], 0.6, 0.35, 'rust', rot=[62, 0, -5], t=0.03, bolts=0.5), plate([-1.05, 1.62, 2.12], 0.42, 0.45, 'rgrey', rot=[62, 0, 0], t=0.03, bolts=0.6)]
P += headlamp([1.22, 1.55, 2.62], 0.13) + [box([1.22, 1.55, 2.66], [0.34, 0.3, 0.12], 'dark', mirror=True)]
P += [beam([1.05, 1.36, 2.6], [1.05, 1.74, 2.6], 0.02, 'dark', mirror=True), beam([1.39, 1.36, 2.6], [1.39, 1.74, 2.6], 0.02, 'dark', mirror=True)]
P += [spare([-0.45, 1.62, 2.28], 0.26, 0.14, rot=[0, 0, 90]), stripe([0.5, 1.4, 2.6], 0.5, 0.14, 4, rot=[62, 0, 0])]
P += [cyl([0.55, 0.62, 3.12], 0.08, 0.05, 'rust', ax='x', sides=6, mirror=True)]
P += [cyl([0, 0.9, 3.13], 0.07, 2.7, 'rust', ax='x', sides=8), beam([1.1, 0.9, 2.98], [1.1, 0.9, 3.13], 0.06, 'rust', mirror=True)]
P += chain([0.95, 1.95, 1.5], [1.1, 1.0, 2.95], 0.12, n=5, mirror=True)
# the sides: scrap plates hanging over the tracks, the stripes, the chains sagging along
for i, (z, m, hgt) in enumerate(((1.65, 'rgrey', 0.95), (0.65, 'rust', 0.85), (-0.35, 'rred', 0.9), (-1.35, 'plate', 0.8))):
    P.append(plate([1.84, 1.02, z], hgt, 0.98, m, rot=[0, 0, -90 + (i % 3) * 2], t=0.03, mirror=True, bolts=0.7))
P += [box([1.87, 0.95, 1.45], [0.02, 0.6, 0.08], 'ryel', mirror=True), box([1.87, 0.95, 1.3], [0.02, 0.6, 0.08], 'ryel'), box([1.87, 1.0, -0.6], [0.02, 0.5, 0.25], 'rred', mirror=True)]
for z0, z1 in ((2.6, 0.4), (0.4, -1.9)):
    P += chain([1.88, 1.4, z0], [1.88, 1.4, z1], 0.32, n=6, mirror=True)
# the bogies: a housing over each pair of road wheels, a return roller on it
for z in (1.735, 0.235, -1.265):
    P += [slab([1.48, 0.66, z], [0.3, 0.42, 0.36], 'rust', 0.03, mirror=True), cyl([1.48, 0.98, z - 0.05], 0.09, 0.5, 'rust', ax='x', sides=8, mirror=True)]
# the stowage along the fenders and the sponsons (sandbags, crates, jerrycans, a tyre), as the top view lays it out
P += [sandbag([1.62, 1.28, 1.45], 0.75, 0.32, mat='canvas'), sandbag([-1.62, 1.28, 1.55], 0.7, 0.32, mat='canvas2'), sandbag([1.62, 1.28, -2.35], 0.7, 0.32, mat='canvas2'), sandbag([-1.62, 1.28, -2.3], 0.75, 0.34)]
P += crate([1.62, 1.33, 0.55], [0.32, 0.5, 0.36], 'wood') + crate([-1.62, 1.33, 0.45], [0.32, 0.45, 0.34], 'rbrown') + crate([1.62, 1.3, -1.5], [0.3, 0.5, 0.32], 'wood') + crate([-1.62, 1.3, -1.6], [0.3, 0.45, 0.3], 'wood')
P += [jerry([1.6, 1.35, 1.0], rot=(0, 0, 0), mat='red'), jerry([-1.6, 1.35, 0.95], rot=(0, 0, 0), mat='red'), jerry([-1.6, 1.35, -0.15], rot=(0, 0, 0)), jerry([1.6, 1.35, -0.1], rot=(0, 0, 0))]
P += [sandbag([1.62, 1.28, -0.75], 0.6, 0.34, mat='canvas2'), sandbag([-1.62, 1.28, -0.8], 0.6, 0.34)]
# the engine deck: the grilles, crates, a tyre, sandbags; the rear stowage box and the exhausts
P += [grille([0.45, 1.81, -1.65], 0.62, 0.9, 7, mirror=True)]
P += crate([0.0, 2.02, -1.3], [1.1, 0.4, 0.42], 'wood') + crate([0.15, 2.4, -1.35], [0.8, 0.36, 0.36], 'rbrown') + crate([0.55, 2.05, -2.0], [0.55, 0.45, 0.48], 'rbrown') + crate([-0.5, 2.0, -2.05], [0.6, 0.5, 0.38], 'wood')
P += [spare([0.1, 2.38, -2.15], 0.36, 0.22, rot=[0, 0, 90], debris=1), sandbag([0.6, 1.92, -2.7], 0.55, 0.32, mat='canvas2'), sandbag([-0.55, 1.92, -2.72], 0.55, 0.32), sandbag([0.0, 2.06, -2.7], 0.5, 0.3)]
P += [slab([0, 1.5, -3.06], [2.6, 0.14, 0.7], 'rust', 0.02), grille([0, 0.95, -2.94], 1.7, 0.36, 9, rot=[-90, 0, 0]), cyl([0.75, 1.1, -3.0], 0.08, 0.14, 'dark', ax='z', sides=6, mirror=True)]
P += [box([0, 1.88, -3.1], [2.2, 0.06, 0.04], 'ryel')]
P += chain([1.3, 2.0, -1.0], [1.3, 1.95, -2.9], 0.12, n=5, mirror=True)
# the turret: big, round, cast. TurretCast's body stands H/2 above its ring (the kit's cone sits on its base in
# Blender 5), so the turret is set 0.42 lower: the ring inside the hull, the body on the roof at 2.05, its top at 2.85.
# The boxed mantlet, the cupola and the loader's hatch, plates welded on the sides,
# a jerrycan, crates on the bustle, chains
TP = [slab([0, 0.86, 1.12], [0.95, 0.4, 0.5], 'rgrey', 0.06), cyl([0, 0.86, 1.34], 0.16, 0.12, 'rust', ax='z', sides=10)]
TP += [cyl([-0.4, 1.3, -0.2], 0.3, 0.14, 'rgrey', sides=12), cyl([-0.4, 1.39, -0.2], 0.25, 0.05, 'rust', sides=10), box([-0.4, 1.42, -0.2], [0.32, 0.04, 0.04], 'dark'),
       cyl([0.42, 1.3, -0.15], 0.24, 0.06, 'rust', sides=10), box([0.42, 1.34, 0.0], [0.12, 0.04, 0.06], 'dark'), cyl([-0.55, 1.2, 0.4], 0.07, 0.1, 'dark', sides=6)]
TP += [plate([1.05, 0.82, 0.3], 0.42, 0.6, 'rred', rot=[0, 0, -82], t=0.03, bolts=0.8), plate([-1.06, 0.8, 0.2], 0.4, 0.55, 'rgrey', rot=[0, 0, 82], t=0.03, bolts=0.8),
       plate([0.5, 1.14, 0.45], 0.42, 0.36, 'rust', rot=[-8, 0, 0], t=0.02, bolts=0.6), plate([0.0, 0.74, -1.1], 0.8, 0.42, 'rust', rot=[90, 0, 0], t=0.03, bolts=0.6)]
TP += [jerry([1.05, 0.84, -0.45], rot=(0, 0, 0), mat='red'), box([-1.07, 0.82, -0.35], [0.04, 0.5, 0.16], 'ryel')]
TP += crate([0.45, 0.87, -1.28], [0.45, 0.36, 0.4], 'wood') + crate([-0.4, 0.84, -1.3], [0.5, 0.38, 0.34], 'rbrown')
TP += chain([1.0, 1.04, 0.75], [1.0, 1.04, -0.85], 0.2, n=6) + chain([-1.0, 1.04, 0.75], [-1.0, 1.04, -0.85], 0.2, n=6) + [beam([0.62, 1.12, -0.75], [0.62, 1.42, -0.82], 0.035, 'dark')]
ALL.append(spec('raider_tank', 'raider:tank', 'Carro predoni', 'references/concepts/carro-predoni/carro-predoni-v01.png', 'unit.tracked', 12000, 3.2,
    tracked(6, 0.3, 0.75, 0.33, 1.48, 0.62, [2.69, 0.82, 0.38], [-2.45, 0.76, 0.31], wz=0.235, sides=8, wheelMat={'Disc': 'rust'}, sprMat='rust'),
    P, {'kit': 'TurretCast', 'at': [0, 1.55, 0.05], 'p': {'Ring': 1.0, 'Body': 1.13, 'Top': 0.95, 'Height': 0.8, 'Dome': 0.25, 'Sides': 12, 'Turn': 0.2618}, 'mat': RT,
        'parts': TP,
        'gun': {'kit': 'Barrel', 'at': [0, 0.86, 1.36], 'p': {'Length': 1.65, 'Radius': 0.08, 'Sleeve': 0.12, 'SleeveLength': 0.3, 'Brake': 0.092, 'BrakeLength': 0.1, 'Sides': 10},
                'parts': [box([0, 0.12, 0.7], [0.16, 0.06, 0.02], 'rred')], 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 1.7]}]}},
    'Tavola v01, misurata (iterazione 168): an old medium tank rebuilt by raiders, 6.3 m long and 3.7 m across the fenders; a sponson hull leaning in, the '
    'glacis with welded plates and caged headlights, tracks on six road wheels in three bogies with the big sprocket high in front, a large round cast '
    'turret with a boxed mantlet, scrap plates hanging over the tracks, chains, stowage along the fenders and on the engine deck.',
    antennas=[{'name': 'ANT.1', 'at': [-0.95, 1.97, -0.9], 'len': 1.2, 'r': 0.02}], fx=[{'name': 'FX.exhaust', 'at': [0.75, 1.1, -3.08]}],
    views={'side': {'box': [444, 40, 945, 300], 'ground': 278, 'ignore': [[[484, 90], [603, 90], [603, 112], [484, 112]]]},
           'front': {'box': [33, 40, 379, 300], 'ground': 280, 'ignore': [[[144, 262], [298, 262], [298, 290], [144, 290]], [[33, 266], [84, 266], [84, 290], [33, 290]], [[360, 266], [379, 266], [379, 290], [360, 290]]]},
           'back': {'box': [987, 40, 1307, 300], 'ground': 281, 'ignore': [[[1078, 262], [1232, 262], [1232, 290], [1078, 290]], [[987, 266], [1019, 266], [1019, 290], [987, 290]], [[1292, 266], [1307, 266], [1307, 290], [1292, 290]]]},
           'top': {'box': [200, 355, 725, 690], 'ignore': [[[216, 494], [378, 494], [378, 521], [216, 521]]]}}))

# ---- Semovente predoni (raider:spg), tavola v01 (iteration 171: measured on the sheet, vehicle_measure.py) --------
# A howitzer in an open box of scrap plates on an old medium tank's chassis, measured on its sheet's four views (the
# sheet's views disagree: the box starts at z +1.1 on the side and +0.3 from above, the blade at +3.0 and +2.6: the
# mean of the two). The hull 5.6 m with its rounded cast nose, the roof at 1.6 m; tracks 0.6 wide on six road wheels
# in three bogies, the toothed sprocket in front at 0.62 m, the idler behind; a dozer blade 1.7 m wide on push arms in
# front and a recoil spade hinged at the back; the box on the roof (its top 2.9 m, walls flaring out to 1.47 m) with
# riveted plates of every colour, open at the back; the fat barrel with its muzzle brake at 2.45 m and two recoil
# cylinders; tools, crates and jerrycans along the fenders, tyres, a crate and sandbags on the engine deck.
P = []
# the hull: the upper hull over the tracks (the nose rounded down to the fenders), the lower hull between them, fenders
P += [shell([(-2.66, 1.04, 1.32), (-2.66, 1.48, 1.27), (-2.52, 1.6, 1.22), (2.15, 1.6, 1.16), (2.55, 1.46, 1.18), (2.82, 1.27, 1.24), (2.95, 1.04, 1.3)], 'rolive', bevel=0.05)]
P += [shell([(-2.62, 0.45, 0.83), (-2.62, 1.06, 0.83), (2.94, 1.06, 0.83), (3.0, 0.8, 0.8), (2.76, 0.45, 0.78)], 'rolive', bevel=0.05)]
P += [prof([(2.98, 1.0), (-2.68, 1.0), (-2.68, 1.07), (2.98, 1.07)], 0.31, 'rust', [1.15, 0, 0], 0.01, mirror=True)]  # fenders over the tracks, out to 1.46
# the glacis: caged headlights, the driver's hatch and periscope, welded plates, the tow shackles
P += headlamp([0.9, 1.5, 2.52], 0.11) + [box([0.9, 1.5, 2.58], [0.3, 0.28, 0.1], 'dark', mirror=True)]
P += [cyl([-0.5, 1.6, 2.1], 0.22, 0.06, 'rolive', sides=10), cyl([-0.5, 1.66, 2.1], 0.08, 0.1, 'dark', sides=6), box([0.45, 1.62, 2.0], [0.5, 0.05, 0.35], 'plate')]
P += [plate([0.3, 1.52, 2.42], 0.5, 0.4, 'plate', rot=[62, 0, 0], t=0.02, bolts=0.7), plate([-0.35, 1.38, 2.62], 0.5, 0.36, 'rust', rot=[62, 0, 5], t=0.02, bolts=0.7)]
P += [cyl([0.45, 0.58, 2.92], 0.08, 0.05, 'rust', ax='x', sides=6, mirror=True), slab([0.45, 0.62, 2.86], [0.1, 0.12, 0.14], 'dark', 0.01, mirror=True)]
# the dozer blade on its push arms and rams, hazard stripes on its face
P += [prof([(0, -0.36), (0.15, -0.32), (0.19, 0.38), (0.05, 0.42), (0, 0.38)], 0.86, 'rust', [0, 0.8, 3.08], 0.02)]
P += [stripe([0.43, 0.8, 3.27], 0.8, 0.6, 5, rot=[82, 0, 0], mirror=True)]
P += [beam([0.72, 0.62, 3.06], [0.92, 0.72, 2.6], 0.08, 'rust', mirror=True), cyl([0.6, 0.95, 2.9], 0.05, 0.5, 'steel', ax='z', sides=8, rot=[-25, 0, 0], mirror=True)]
# the recoil spade hinged at the back, its arms, the tow bar, stripes
P += [prof([(-2.56, 1.02), (-2.68, 1.02), (-3.22, 0.18), (-3.12, 0.15), (-2.8, 0.52)], 0.86, 'rust', None, 0.015)]
P += [beam([0.8, 0.98, -2.62], [0.8, 0.42, -2.98], 0.07, 'rust', mirror=True), slab([0, 0.66, -2.72], [0.1, 0.08, 0.72], 'rust', 0.01), stripe([0.43, 0.42, -3.02], 0.8, 0.3, 5, rot=[-58, 0, 0], mirror=True)]
# the bogies: a spring housing over each pair of road wheels, a return roller above
for z in (1.71, 0.31, -1.09):
    P += [slab([1.15, 0.6, z], [0.3, 0.4, 0.36], 'rust', 0.03, mirror=True), cyl([1.15, 0.95, z], 0.08, 0.5, 'rust', ax='x', sides=8, mirror=True)]
# the flanks: the tool rack (shovel and pick) on the left, crates and jerrycans on the fender shelves, as the side and top views lay them
P += [box([-1.27, 1.38, 1.45], [0.04, 0.06, 0.9], 'wood'), box([-1.27, 1.38, 1.98], [0.05, 0.22, 0.18], 'steel'), box([-1.27, 1.3, 1.2], [0.04, 0.05, 0.75], 'wood'), box([-1.27, 1.3, 0.8], [0.05, 0.2, 0.06], 'steel')]
P += [box([1.27, 1.4, 1.5], [0.04, 0.06, 0.85], 'wood'), box([1.27, 1.4, 2.0], [0.05, 0.22, 0.16], 'steel')]
P += crate([1.4, 1.3, 0.4], [0.26, 0.7, 0.42], 'wood') + crate([-1.4, 1.3, 0.35], [0.26, 0.6, 0.42], 'rbrown')
P += [jerry([1.42, 1.32, z], rot=(0, 0, 0), mat=m) for z, m in ((-0.5, 'red'), (-0.92, 'duffel'))] + [jerry([-1.42, 1.32, -0.6], rot=(0, 0, 0)), jerry([-1.42, 1.32, -1.0], rot=(0, 0, 0), mat='red')]
P += crate([1.4, 1.36, -1.62], [0.26, 0.62, 0.5], 'wood') + crate([1.4, 1.33, -2.3], [0.26, 0.6, 0.45], 'rbrown') + crate([-1.4, 1.34, -1.7], [0.26, 0.7, 0.46], 'wood') + crate([-1.4, 1.3, -2.35], [0.26, 0.5, 0.4], 'wood')
# the engine deck: the grilles, a crate, two tyres lying flat, sandbags; the rear plate, its stripes, the exhausts
P += [grille([0, 1.61, -1.95], 1.3, 0.7, 8)]
P += crate([0.6, 1.79, -1.35], [0.6, 0.62, 0.38], 'wood') + crate([0.55, 2.08, -1.4], [0.45, 0.5, 0.22], 'rbrown') + crate([-0.55, 1.77, -1.35], [0.5, 0.5, 0.34], 'rbrown')
P += [spare([-0.4, 1.78, -2.15], 0.38, 0.2, rot=[0, 0, 65], debris=1), spare([0.42, 1.78, -2.05], 0.38, 0.2, rot=[0, 0, 115])]
P += [sandbag([0.95, 1.7, -2.4], 0.5, 0.3, mat='canvas2'), sandbag([0.95, 1.84, -2.35], 0.45, 0.28), sandbag([-0.98, 1.7, -2.45], 0.5, 0.3)]
P += [slab([0, 1.28, -2.69], [2.5, 0.05, 0.42], 'rust', 0.015), stripe([0.95, 1.3, -2.72], 0.4, 0.3, 4, rot=[-90, 0, 0]), box([0.6, 1.0, -2.67], [0.14, 0.04, 0.08], 'red', mirror=True)]
P += [cyl([0.55, 1.75, -2.6], 0.07, 0.35, 'dark', sides=8, mirror=True)]  # exhausts
# the fighting box (on the TURRET, at the roof: the game turns it a little with the gun): side walls cut to the sheet's
# profile, the front shield in two leaning halves with the low plate between them under the gun, riveted plates of
# every colour, plates hung on the walls leaning out, the floor, the breech and its cradle, crates; open at the back
SH = [side([(1.12, 0), (0.66, 1.3), (0.2, 1.28), (-0.15, 1.08), (-0.6, 1.02), (-0.8, 0.86), (-1.0, 0.5), (-1.35, 0.42), (-1.35, 0)], 1.3, 0.05, 'rgrey', 0.012)]
SH += [prof([(1.12, 0), (1.17, 0.02), (0.71, 1.3), (0.66, 1.29)], 0.52, 'plate', [0.78, 0, 0], 0.015, mirror=True)]
SH += [prof([(1.12, 0), (1.17, 0.02), (0.97, 0.55), (0.92, 0.54)], 0.27, 'rgrey', [0, 0, 0], 0.015)]
SH += [plate([0.62, 0.42, 1.02], 0.44, 0.55, 'rgrey', rot=[70, 0, 0], t=0.025, bolts=0.9), plate([-0.6, 0.48, 1.0], 0.46, 0.6, 'rust', rot=[70, 0, 3], t=0.025, bolts=0.9),
       plate([0.76, 1.0, 0.82], 0.42, 0.45, 'rust', rot=[70, 0, -4], t=0.025, bolts=0.8), plate([-0.72, 0.98, 0.83], 0.48, 0.5, 'plate', rot=[70, 0, 0], t=0.025, bolts=0.8)]
SH += [plate([1.37, 0.78, z], 0.55, 0.62, m, rot=[0, 0, -80], t=0.025, mirror=True, bolts=0.8) for z, m in ((0.3, 'plate'), (-0.38, 'rust'))]
SH += [plate([1.34, 0.4, -1.0], 0.42, 0.5, 'rgrey', rot=[0, 0, -90], t=0.02, bolts=0.6, mirror=True)]
SH += [slab([0, 0.05, -0.2], [2.5, 2.2, 0.08], 'rgrey', 0.02), slab([0, 0.2, -1.33], [2.6, 0.05, 0.38], 'rgrey', 0.01)]
SH += [slab([0, 0.5, 0.1], [0.5, 0.9, 0.55], 'dark', 0.03), cyl([0, 0.85, -0.4], 0.15, 0.7, 'dark', ax='z', sides=10), box([0.36, 0.55, 0.0], [0.04, 0.45, 0.04], 'dark')]
SH += crate([0.75, 0.3, -0.95], [0.42, 0.42, 0.42], 'wood') + crate([-0.72, 0.28, -0.95], [0.4, 0.4, 0.36], 'paint2') + [jerry([-0.35, 0.3, -1.0], rot=(0, 0, 0), mat='red')]
ALL.append(spec('raider_spg', 'raider:spg', 'Semovente predoni', 'references/concepts/semovente-predoni/semovente-predoni-v01.png', 'unit.tracked', 12000, 3.2,
    tracked(6, 0.27, 0.7, 0.3, 1.15, 0.6, [2.66, 0.62, 0.31], [-2.2, 0.69, 0.3], wz=0.31, sides=8, wheelMat={'Disc': 'rust'}, sprMat='rust'),
    P, {'at': [0, 1.6, 0.0], 'mat': {'Paint': 'rgrey', 'Paint2': 'rust'}, 'parts': SH,
        'gun': {'kit': 'Barrel', 'at': [0, 0.85, 0.8], 'p': {'Length': 0.85, 'Radius': 0.13, 'Sleeve': 0.17, 'SleeveLength': 0.5, 'Brake': 0.21, 'BrakeLength': 0.3, 'Sides': 12},
                'parts': [cyl([0, -0.31, 0.45], 0.1, 0.9, 'steel', ax='z', sides=8), cyl([0, 0.22, 0.25], 0.06, 0.5, 'steel', ax='z', sides=8)], 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 0.9]}]}},
    'Tavola v01, misurata (iterazione 171): a howitzer in an open box of scrap plates on an old tracked chassis, 6.4 m with the blade and the spade; the hull 5.6 m, '
    'tracks on six road wheels in three bogies with the sprocket in front, the box 2.9 m high with riveted plates, the fat barrel with a muzzle brake, a dozer '
    'blade and a recoil spade, tools, crates and jerrycans on the fenders, tyres and sandbags on the engine deck.',
    fx=[{'name': 'FX.exhaust', 'at': [0.55, 1.95, -2.6]}],
    views={'side': {'box': [426, 37, 947, 282], 'ground': 266, 'ignore': [[[556, 55], [628, 55], [605, 118], [556, 118]]]},
           'front': {'box': [74, 35, 367, 280], 'ground': 270, 'ignore': [[[158, 240], [284, 240], [284, 275], [158, 275]], [[74, 255], [109, 255], [109, 280], [74, 280]], [[333, 255], [367, 255], [367, 280], [333, 280]]]},
           'back': {'box': [1009, 34, 1317, 280], 'ground': 270, 'ignore': [[[1088, 256], [1218, 256], [1218, 275], [1088, 275]], [[1009, 255], [1043, 255], [1043, 280], [1009, 280]], [[1262, 255], [1317, 255], [1317, 280], [1262, 280]]]},
           'top': {'box': [406, 329, 882, 585], 'ignore': [[[548, 433], [612, 433], [612, 466], [548, 466]]]}}))

# ---- Carro del capo (raider:boss), tavola v01 (iteration 187: measured on the sheet, a metre grid over its views) ---
# The warlord's heavy tank, 7.6 m from the blade's edge to the back (the game's size; the sheet's soldier would make it
# 9.3 m): a sponson hull 4 m across the tracks, the roof at 1.9 m, a long glacis with a painted skull; tracks 0.8 wide
# on five big road wheels, the toothed sprocket in front and the idler behind, both high; a curved dozer blade 4.25 m
# wide and 1.45 m high on push arms; a big octagonal cast turret (its top at 2.85 m) with a rear bustle loaded with
# crates, jerrycans and a tyre, hazard stripes on its cheeks, a cupola and a machine gun on the roof; the long gun with
# a sleeve and a slotted muzzle brake (its muzzle at z +5.35, 2.38 m up); two exhaust stacks with perforated guards up
# the back to 2.95 m; stowage, sandbags and scrap plates along the flanks. Dark red paint (rred), rust, yellow and black.
def blade_strip(pts, hw, t, mat, at):
    """A bent plate as strips: each pair of points along its front face [(z, y), ...] a quad t thick going back."""
    return [prof([(a[0], a[1]), (b[0], b[1]), (b[0] - t, b[1]), (a[0] - t, a[1])], hw, mat, at, 0.01) for a, b in zip(pts, pts[1:])]


P = []
# the hull: the sponsons over the tracks (the glacis down to the nose), the lower hull between them
P += [shell([(-3.38, 1.05, 2.02), (-3.38, 1.82, 1.96), (-3.12, 1.9, 1.93), (1.75, 1.9, 1.93), (2.75, 1.38, 1.98), (3.1, 1.12, 2.02), (3.1, 1.05, 2.02)], 'rred', bevel=0.05)]
P += [shell([(-3.3, 0.42, 1.18), (-3.3, 1.07, 1.18), (3.12, 1.07, 1.18), (3.22, 0.8, 1.12), (2.96, 0.42, 1.08)], 'rred2', bevel=0.05)]
# the glacis: the painted skull, caged headlights, sandbags, a stripe on each front corner
P += [plate([0, 1.65, 2.3], 1.15, 0.78, 'ryel', rot=[27, 0, 0], t=0.02, bolts=0),
      plate([0.27, 1.69, 2.38], 0.28, 0.24, 'black', rot=[27, 0, 0], t=0.025, bolts=0, mirror=True),
      plate([0, 1.66, 2.2], 0.13, 0.12, 'black', rot=[27, 0, 0], t=0.025, bolts=0),
      plate([0, 1.6, 2.03], 0.62, 0.1, 'black', rot=[27, 0, 0], t=0.025, bolts=0)]
P += headlamp([1.3, 1.6, 2.36], 0.12) + [box([1.3, 1.6, 2.32], [0.32, 0.12, 0.3], 'dark', mirror=True)]
P += [stripe([1.75, 1.5, 2.55], 0.4, 0.45, 4, rot=[27, 0, 0], mirror=True)]
P += [sandbag([0.95, 1.98, 1.55], 0.7, 0.32), sandbag([1.35, 2.0, 1.3], 0.6, 0.3, mat='canvas2'), sandbag([0.6, 2.1, 1.45], 0.55, 0.3)]
P += [cyl([0.85, 0.6, 3.2], 0.09, 0.05, 'rust', ax='x', sides=6, mirror=True)]
# the dozer blade: a curved moldboard in strips, three ribs behind it, the push arms and their rams
P += blade_strip([(4.2, 0.02), (3.92, 0.2), (3.72, 0.55), (3.66, 0.95), (3.72, 1.25), (3.86, 1.45)], 2.12, 0.1, 'rust', [0, 0, 0])
P += [slab([x, 0.75, 3.58], [0.08, 0.12, 1.2], 'rust', 0.01) for x in (-1.3, 0.0, 1.3)]
P += [beam([1.55, 0.5, 3.6], [1.55, 0.8, 2.9], 0.14, 'rust', mirror=True), cyl([1.2, 1.15, 3.2], 0.06, 0.7, 'steel', ax='z', sides=8, rot=[-20, 0, 0], mirror=True)]
# the flanks: scrap plates on the sponsons, a stripe, return rollers over the wheels
for i, (z, m) in enumerate(((1.95, 'rred2'), (0.55, 'plate'), (-0.85, 'rust'), (-2.25, 'rred2'))):
    P.append(plate([2.03, 1.45, z], 0.7, 0.95, m, rot=[0, 0, -90 + (i % 3) * 2], t=0.03, mirror=True, bolts=0.7))
P += [box([2.06, 1.45, 0.3], [0.02, 0.4, 0.45], 'white')]
P += [cyl([1.62, 1.02, z], 0.08, 0.6, 'rust', ax='x', sides=8, mirror=True) for z in (1.22, -0.74, -2.2)]
# stowage on the sponsons' roof, as the side and top views lay it out
P += [sandbag([1.6, 2.0, 0.9], 0.7, 0.32, mat='canvas2'), jerry([1.7, 2.06, -0.5], rot=(0, 0, 0), mat='red'), jerry([1.7, 2.06, -0.85], rot=(0, 0, 0))]
P += crate([1.62, 2.08, -1.9], [0.42, 0.55, 0.36], 'wood') + crate([1.6, 2.06, -2.65], [0.45, 0.5, 0.32], 'rbrown')
P += [sandbag([-1.6, 2.0, -0.3], 0.8, 0.34), jerry([-1.7, 2.06, -1.9], rot=(0, 0, 0), mat='red'), jerry([-1.7, 2.06, -2.25], rot=(0, 0, 0), mat='red'), sandbag([-1.6, 2.0, -2.85], 0.7, 0.32, mat='canvas2')]
P += crate([-1.65, 2.06, -1.15], [0.45, 0.5, 0.34], 'wood') + crate([-1.6, 2.06, 1.6], [0.42, 0.45, 0.32], 'rbrown')
# the engine deck: grilles, a tyre, a bundle tied with rope; the rear: shackles, tail lights, the two exhaust stacks
P += [grille([0, 1.92, -2.45], 1.3, 0.7, 8), spare([0.25, 2.06, -2.85], 0.36, 0.22, rot=[0, 0, 90], debris=1), bundle([-0.6, 2.06, -2.7], 0.6, 0.6, 0.3, 'canvas')]
P += [cyl([0.9, 0.72, -3.34], 0.09, 0.05, 'rust', ax='x', sides=6, mirror=True), box([1.45, 1.6, -3.4], [0.16, 0.04, 0.1], 'red', mirror=True)]
P += [cyl([0.62, 1.95, -3.5], 0.12, 2.0, 'dark', sides=8, mirror=True), cyl([0.62, 2.15, -3.5], 0.18, 1.3, 'rust', sides=6, mirror=True),
      cyl([0.62, 2.97, -3.42], 0.12, 0.25, 'dark', ax='z', sides=8, mirror=True), beam([0.62, 1.4, -3.38], [0.62, 1.4, -3.5], 0.06, 'dark', mirror=True)]
# the turret (TurretCast, octagonal, its body from 1.95 to 2.85 m): the mantlet, hazard stripes on the cheeks, the
# cupola with its machine gun, a hatch, the bustle behind with its load, ropes over the roof
BT = [slab([0, 0.88, 1.62], [1.0, 0.45, 0.62], 'rred2', 0.04), cyl([0, 0.88, 1.86], 0.2, 0.1, 'rust', ax='z', sides=10)]
BT += [stripe([1.17, 0.9, 0.45], 0.7, 1.0, 5, rot=[0, 0, -78], mirror=True)]
BT += [cyl([-0.1, 1.42, -0.25], 0.36, 0.14, 'rred', sides=8), cyl([-0.1, 1.52, -0.25], 0.3, 0.06, 'rust', sides=8)] + mg([-0.1, 1.64, -0.05], l=0.9)
BT += [cyl([0.6, 1.38, 0.5], 0.28, 0.05, 'rust', sides=10)]
BT += [slab([0, 0.85, -1.7], [2.1, 0.75, 0.75], 'rred', 0.04)]
BT += crate([0.5, 1.4, -1.35], [0.5, 0.45, 0.3], 'wood') + crate([-0.45, 1.38, -1.45], [0.55, 0.42, 0.28], 'rbrown') + crate([0.0, 0.95, -2.2], [1.2, 0.3, 0.5], 'wood')
BT += [spare([1.25, 0.9, -1.25], 0.34, 0.22), jerry([1.25, 0.8, -0.45], rot=(0, 0, 0), mat='red'), jerry([-1.25, 0.8, -0.6], rot=(0, 0, 0), mat='duffel'),
       sandbag([-0.9, 1.4, -0.9], 0.6, 0.3, mat='canvas2'), sandbag([1.05, 1.35, -0.2], 0.55, 0.3)]
BT += rope([(-1.2, 1.2, 0.6), (-0.4, 1.4, 0.2), (0.5, 1.42, -0.6), (1.2, 1.1, -1.0)]) + rope([(-1.2, 1.1, -1.3), (-0.2, 1.43, -0.9), (0.9, 1.4, 0.3)])
ALL.append(spec('raider_boss', 'raider:boss', 'Carro del capo', 'references/concepts/carro-boss/carro-boss-v01.webp', 'unit.tracked', 12000, 3.8,
    tracked(5, 0.42, 0.98, 0.48, 1.62, 0.8, [2.75, 0.78, 0.36], [-2.85, 0.76, 0.34], wz=-0.25, sides=8, wheelMat={'Disc': 'rgrey'}, sprMat='rbrown'),
    P, {'kit': 'TurretCast', 'at': [0, 1.5, 0.15], 'p': {'Ring': 1.2, 'Body': 1.5, 'Top': 1.05, 'Height': 0.9, 'Dome': 0.1, 'Sides': 8, 'Turn': 0.3927}, 'mat': {'Paint': 'rred', 'Paint2': 'rust'},
        'parts': BT,
        'gun': {'kit': 'Barrel', 'at': [0, 0.88, 1.9], 'mat': {'Paint2': 'rbrown', 'Steel': 'rgrey', 'Dark': 'dark'}, 'p': {'Length': 3.3, 'Radius': 0.12, 'Sleeve': 0.19, 'SleeveLength': 1.15, 'Brake': 0.18, 'BrakeLength': 0.75, 'Sides': 10},
                'parts': [], 'fx': [{'name': 'FX.muzzle', 'at': [0, 0, 3.35]}]}},
    'Tavola v01, misurata (iterazione 187): the warlord\'s heavy tank, 7.6 m from the blade to the back; a sponson hull with a painted skull on the glacis, '
    'tracks on five big road wheels, a curved dozer blade, a big octagonal turret with hazard stripes, a cupola machine gun and a loaded bustle, the long '
    'gun with a slotted muzzle brake, two exhaust stacks up the back, stowage, sandbags and scrap plates along the flanks; dark red, rust, yellow and black.',
    fx=[{'name': 'FX.exhaust', 'at': [0.62, 2.97, -3.3]}],
    views={'side': {'box': [670, 44, 1274, 266], 'ground': 259, 'ignore': [[[668, 82], [938, 82], [938, 118], [668, 118]]]},
           'front': {'box': [189, 40, 488, 267], 'ground': 260},
           'back': {'box': [193, 272, 483, 479], 'ground': 474, 'ignore': [[[262, 436], [416, 436], [416, 478], [262, 478]]]},  # the blade under the hull, which the sheet leaves out
           'top': {'box': [650, 372, 1298, 670], 'ignore': [[[650, 484], [940, 484], [940, 525], [650, 525]], [[1252, 430], [1300, 430], [1300, 575], [1252, 575]]]}}))

# ---- Jeep (unit:jeep), tavola v02 (iteration 179: measured on the sheet) ---------------------------------------
# 3.4 x 1.6 m (a 1.8 m man to the bonnet's top at his hips). Flat bonnet with welded patches, a grille of horizontal
# bars between round headlights in wire guards, flat front wings, a tub with the door cut-outs, the folding
# windscreen, two seats, the steering wheel on the left, the heavy machine gun on its post at the back with the
# seat-back of canvas, the spare tyre on the tail, crates, jerrycans and sandbags roped in the back, bumpers with tow hooks.
P = []
P += [slab([0.38, 0.46, 0.05], [0.08, 3.62, 0.12], 'dark', mirror=True), slab([0, 0.46, 1.0], [0.84, 0.08, 0.1], 'dark'), slab([0, 0.46, -1.0], [0.84, 0.08, 0.1], 'dark')]  # chassis rails, out to the bumpers
P.append(shell([(0.56, 0.6, 0.62), (1.72, 0.6, 0.62), (1.74, 0.98, 0.58), (1.66, 1.08, 0.54), (0.62, 1.16, 0.54), (0.56, 1.13, 0.6)], 'paint', bevel=0.025))  # bonnet
P += [plate([0.22, 1.16, 1.2], 0.36, 0.42, 'steel', rot=[0, 8, 0], t=0.015, bolts=0.3), plate([-0.2, 1.16, 0.95], 0.4, 0.34, 'rust', rot=[0, -6, 0], t=0.015, bolts=0.3), plate([-0.15, 1.15, 1.38], 0.3, 0.26, 'rust', t=0.012, bolts=0)]
P += [slab([0, 0.86, 1.73], [0.66, 0.035, 0.4], 'dark', 0.01)] + bars([0, 0.86, 1.755], 0.62, 0.36, 5, 'paint2', 0.03)  # the grille
P += headlamp([0.5, 0.88, 1.72], 0.11)
P += [prof([(0.62, 0.58), (0.85, 0.95), (1.78, 0.95), (1.82, 0.89), (0.9, 0.89), (0.68, 0.53)], 0.19, 'paint', [0.7, 0, 0], 0.012, mirror=True)]  # flat front wings over the big tyres
P += [slab([0.6, 0.66, 0.42], [0.1, 0.06, 0.34], 'paint2', 0.01, mirror=True), slab([0.6, 0.47, 0.0], [0.14, 0.7, 0.04], 'dark', 0.008, mirror=True)]  # the wings' braces to the tub, the step
P += [side([(-1.62, 0.56), (-1.42, 0.56), (-1.3, 0.9), (-0.68, 0.9), (-0.54, 0.5), (0.58, 0.5), (0.58, 1.16), (0.4, 1.16), (0.28, 0.72), (-0.2, 0.72), (-0.34, 1.1), (-1.62, 1.1)], 0.8, 0.03, 'paint')]  # the tub sides: door cut-outs, the rear wheel arches
P += [slab([0, 0.54, -0.5], [0.92, 2.24, 0.05], 'paint2', 0.01), slab([0.62, 1.04, -1.0], [0.26, 0.96, 0.05], 'paint2', 0.01, mirror=True), slab([0.5, 0.82, -1.0], [0.04, 0.96, 0.4], 'paint2', 0.008, mirror=True), slab([0, 0.82, -1.62], [1.6, 0.05, 0.6], 'paint', 0.015), shell([(0.66, 0.6, 0.78), (0.66, 1.16, 0.76), (0.46, 1.16, 0.78), (0.41, 0.6, 0.8)], 'paint', bevel=0.015)]  # floor, tail, scuttle
P += [prof([(-0.55, 0.9), (-0.55, 0.96), (-1.43, 0.96), (-1.43, 0.9)], 0.11, 'paint2', [0.86, 0, 0], 0.01, mirror=True)]  # the rear arches' lips
P += [slab([0, 0.55, 1.88], [1.66, 0.12, 0.16], 'paint2', 0.015), slab([0, 0.48, -1.72], [1.5, 0.1, 0.14], 'paint2', 0.015)]  # bumpers, on the rails' ends
P += [stripe([0.55, 0.5, 1.905], 0.42, 0.12, 4, rot=[90, 0, 0], mirror=True)]
P += [cyl([0.3, 0.5, 1.95], 0.05, 0.05, 'rust', ax='x', sides=8, mirror=True), cyl([0.55, 0.47, -1.81], 0.05, 0.05, 'rust', ax='x', sides=8, mirror=True)]  # tow hooks
P += [cyl([0, 0.66, 1.84], 0.08, 0.4, 'dark', ax='x', sides=10), cyl([0, 0.66, 1.84], 0.09, 0.16, 'rope', ax='x', sides=10), slab([0, 0.6, 1.76], [0.5, 0.12, 0.06], 'dark', 0.01)]  # the winch on the bumper
# the windscreen frame (folding hinges at the scuttle), its two panes
P += [beam([0.7, 1.16, 0.52], [0.7, 1.64, 0.36], 0.045, 'paint2', mirror=True), beam([0.7, 1.64, 0.36], [-0.7, 1.64, 0.36], 0.045, 'paint2'), beam([0, 1.16, 0.52], [0, 1.64, 0.36], 0.03, 'paint2'),
      beam([0.7, 1.19, 0.56], [-0.7, 1.19, 0.56], 0.035, 'paint2'), beam([0.12, 1.63, 0.37], [0.4, 1.48, 0.42], 0.012, 'dark', mirror=True)]  # panes and wipers
P += [box([0.88, 1.28, 0.5], [0.03, 0.12, 0.16], 'dark', mirror=True), beam([0.74, 1.16, 0.52], [0.88, 1.24, 0.5], 0.015, 'dark', mirror=True)]  # mirrors
# the seats and the wheel
for x in (0.32, -0.32):
    P += [slab([x, 0.7, 0.02], [0.44, 0.42, 0.1], 'canvas2', 0.03), slab([x, 0.9, -0.2], [0.44, 0.1, 0.36], 'canvas2', 0.03, rot=[-8, 0, 0])]
P += [cyl([0.32, 1.12, 0.38], 0.16, 0.03, 'dark', ax='z', sides=10, rot=[-35, 0, 0]), beam([0.32, 0.85, 0.55], [0.32, 1.1, 0.4], 0.03, 'dark')]
# the back: the gun post's seat, crates, jerrycans, sandbags, ropes; the spare on the tail
P += crate([0.38, 0.88, -1.2], [0.42, 0.5, 0.4]) + crate([0.38, 1.22, -1.25], [0.36, 0.4, 0.28], 'paint2') + crate([-0.4, 0.88, -1.15], [0.42, 0.55, 0.4])
P += [jerry([0.6, 0.86, -0.55], rot=(0, 0, 0)), jerry([-0.6, 0.86, -0.55], rot=(0, 0, 0), mat='red'), jerry([-0.86, 0.8, 0.15], rot=(0, 0, 0))]
P += [sandbag([-0.36, 1.18, -1.42], 0.55, 0.34), sandbag([0.0, 1.2, -1.5], 0.55, 0.34, mat='canvas2'), sandbag([-0.36, 1.18, -1.0], 0.55, 0.32, mat='canvas2'), sandbag([0.4, 1.3, -1.5], 0.5, 0.3)]
P += rope([(0.66, 1.1, -1.05), (0.4, 1.4, -1.05), (-0.4, 1.34, -1.05), (-0.66, 1.1, -1.05)]) + rope([(0.66, 1.1, -1.45), (0.0, 1.36, -1.45), (-0.66, 1.1, -1.45)])
P += [spare([0, 1.0, -1.74], 0.36, 0.56, rot=[0, 90, 0], debris=1), slab([0.45, 0.95, -1.7], [0.3, 0.16, 0.5], 'paint2', 0.01, mirror=True), box([0, 1.0, -1.66], [0.05, 0.08, 0.05], 'dark')]
P += [box([0.66, 0.74, -1.66], [0.1, 0.02, 0.07], 'red', mirror=True), box([0.83, 0.92, -0.25], [0.02, 0.9, 0.06], 'wood'), box([0.83, 0.92, 0.22], [0.02, 0.22, 0.08], 'steel')]  # tail lights, the shovel
ALL.append(spec('unit_jeep', 'unit:jeep', 'Jeep', 'references/concepts/jeep/jeep-v02.png', 'unit.wheeled', 8500, 2.0,
    {'travel': 0.12, 'tyres': [{'x': 0.69, 'y': 0.35, 'z': 1.25, 'r': 0.35, 'w': 0.72, 'steer': True, 'sides': 14}, {'x': 0.69, 'y': 0.35, 'z': -0.99, 'r': 0.35, 'w': 0.72, 'sides': 14}]},
    P, {'at': [0, 0.6, -0.62], 'parts': [cyl([0, 0.62, 0], 0.055, 1.24, 'dark', sides=8), cyl([0, 1.0, 0], 0.075, 0.12, 'dark', sides=8), slab([0.17, 1.02, 0.06], [0.14, 0.3, 0.22], 'paint2', 0.01), box([0.17, 1.16, 0.06], [0.05, 0.12, 0.03], 'dark'), cyl([0, 0.06, 0], 0.12, 0.08, 'dark', sides=8), slab([0, 0.4, -0.5], [0.4, 0.34, 0.08], 'canvas2', 0.02)]
        + [slab([0, 0.62, -0.62], [0.4, 0.08, 0.36], 'canvas2', 0.02)],
        'gun': {'at': [0, 1.3, 0.05], 'parts': mg([0, 0, 0], 0.9),
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.62]}]}},
    'Tavola v02, misurata sulla tavola (iterazione 179): 3.9 x 1.75 m, the wheelbase 2.24 m. Bonnet with welded patches, horizontal-bar grille between round headlights in guards, flat '
    'wings, tub with the door cut-outs, folding windscreen, two seats, the heavy machine gun on a tall post, the spare on the tail, '
    'crates, jerrycans and sandbags roped in the back, bumpers with tow hooks and a winch. Front wheels steer.',
    antennas=[{'name': 'ANT.1', 'at': [-0.68, 0.98, -1.55], 'len': 1.9, 'r': 0.015}], fx=[{'name': 'FX.exhaust', 'at': [-0.5, 0.42, -1.72]}], view=7,
    views={'side': {'box': [470, 38, 918, 267], 'ground': 266, 'ignore': [[[470, 257], [523, 257], [523, 269], [470, 269]], [[598, 257], [779, 257], [779, 269], [598, 269]], [[852, 257], [918, 257], [918, 269], [852, 269]], [[680, 38], [766, 38], [766, 57], [680, 57]]]}, 'front': {'box': [140, 38, 356, 267], 'ground': 266, 'ignore': [[[188, 254], [308, 254], [308, 269], [188, 269]], [[140, 254], [148, 254], [148, 269], [140, 269]], [[348, 254], [356, 254], [356, 269], [348, 269]]]}, 'back': {'box': [1040, 38, 1256, 267], 'ground': 266, 'ignore': [[[1087, 254], [1208, 254], [1208, 269], [1087, 269]], [[1040, 254], [1048, 254], [1048, 269], [1040, 269]], [[1246, 254], [1256, 254], [1256, 269], [1246, 269]]]}, 'top': {'box': [115, 312, 540, 490]}}))

# ---- Semicingolato (unit:htrack), tavola v02 (iteration 178: measured on the sheet) -----------------------------
# 6.3 m with the roller, 2.5 m wide over the body. Armoured bonnet with the louvred radiator armour, curved front
# wings with the arches cut over big tyres and two headlights each in guards, the unditching roller on its
# brackets, the cab with folded vision flaps, the open armoured body up to 2.15 m with two benches, jerrycan racks
# and roped crates and sandbags along the sides and on top, hazard stripes on the tail, the track behind with its
# sprocket high in front, the heavy machine gun on its ring over the back of the cab.
P = []
P += [slab([0.45, 0.66, 0.6], [0.1, 4.6, 0.14], 'dark', mirror=True)]  # chassis rails
P.append(shell([(1.25, 0.76, 0.8), (2.8, 0.76, 0.76), (2.88, 1.36, 0.68), (2.72, 1.56, 0.64), (1.25, 1.64, 0.7)], 'paint', bevel=0.03))  # armoured bonnet
P += [slab([0, 1.1, 2.88], [1.2, 0.05, 0.6], 'paint2', 0.015)] + bars([0, 1.1, 2.92], 1.08, 0.5, 7, 'dark', 0.035)  # the radiator armour
P += [plate([0.3, 1.6, 2.1], 0.42, 0.55, 'steel', t=0.015, bolts=0.5), plate([-0.22, 1.62, 1.6], 0.45, 0.45, 'rust', t=0.015, bolts=0.5), plate([0.68, 1.3, 1.9], 0.34, 0.66, 'plate', rot=[0, 0, -82], t=0.015, mirror=True)]
P += [prof([(2.95, 0.8), (2.86, 1.2), (2.2, 1.3), (1.45, 1.27), (1.3, 0.8)] + arch(2.12, 0.52, 0.62, 0.8), 0.18, 'paint', [0.92, 0, 0], 0.012, mirror=True)]  # front wings
P += headlamp([0.88, 1.4, 2.7], 0.11) + headlamp([1.1, 1.38, 2.6], 0.1)
P += [slab([0, 0.76, 3.0], [1.9, 0.14, 0.16], 'paint2', 0.02), slab([0.62, 0.76, 2.95], [0.08, 0.36, 0.1], 'dark', mirror=True), cyl([0, 0.7, 3.2], 0.2, 1.4, 'steel', ax='x', sides=10), cyl([0.72, 0.7, 3.2], 0.07, 0.12, 'dark', ax='x', sides=8, mirror=True)]
P += [beam([0.6, 0.76, 2.95], [0.6, 0.7, 3.2], 0.05, 'dark', mirror=True), cyl([0.55, 0.7, 3.05], 0.05, 0.06, 'rust', ax='x', sides=8, mirror=True)]
# the cab: an armoured box leaning in, the windscreen armour with folded vision flaps, side doors
P.append(shell([(0.3, 0.76, 1.12), (1.3, 0.76, 1.1), (1.3, 1.64, 1.08), (1.12, 2.2, 1.02), (0.3, 2.2, 1.02)], 'paint', bevel=0.025))
P += [plate([0.48, 2.02, 1.22], 0.5, 0.24, 'paint2', rot=[-70, 0, 0], t=0.02, mirror=True, bolts=0), box([0.48, 1.96, 1.2], [0.4, 0.03, 0.05], 'dark', mirror=True)]  # vision flaps and slits
P += [plate([1.06, 1.5, 0.82], 0.66, 0.6, 'paint2', rot=[0, 0, -90], t=0.02, mirror=True, bolts=0.4), box([1.09, 1.72, 0.55], [0.04, 0.12, 0.04], 'dark', mirror=True)]  # doors
# the body: armoured sides and tail, benches, the floor; the stowage rail along the sides
P += [side([(-2.85, 0.76), (0.32, 0.76), (0.32, 2.15), (-2.85, 2.15)], 1.12, 0.04, 'paint', 0.012), slab([0, 1.45, -2.83], [2.4, 0.05, 1.4], 'paint', 0.015), slab([0, 0.8, -1.25], [2.3, 3.2, 0.06], 'paint2', 0.01)]
for x in (0.68, -0.68):
    P += [slab([x, 1.02, -1.3], [0.48, 2.4, 0.44], 'paint2', 0.03), slab([x + (0.2 if x > 0 else -0.2), 1.36, -1.3], [0.08, 2.4, 0.46], 'canvas2', 0.02)]
P += [beam([1.16, 1.75, 0.2], [1.16, 1.75, -2.75], 0.03, 'dark', mirror=True), beam([1.16, 1.3, 0.2], [1.16, 1.3, -2.75], 0.03, 'dark', mirror=True)]
P += [jerry([1.2, 1.55, z], rot=(0, 0, 0)) for z in (-0.3, -0.68, -1.06)] + [jerry([1.2, 1.55, -1.44], rot=(0, 0, 0), mat='red'), jerry([-1.2, 1.55, -0.35], rot=(0, 0, 0)), jerry([-1.2, 1.55, -0.75], rot=(0, 0, 0))]
P += crate([1.2, 1.58, -2.1], [0.18, 0.7, 0.55]) + crate([-1.2, 1.58, -1.3], [0.18, 0.8, 0.55], 'paint2')
P += rope([(1.2, 1.92, 0.1), (1.22, 1.78, -0.8), (1.2, 1.92, -1.7), (1.22, 1.76, -2.6)])
P += crate([0.55, 2.4, -1.75], [0.55, 0.65, 0.4]) + crate([-0.45, 2.35, -2.4], [0.55, 0.45, 0.3], 'paint2') + crate([-0.1, 2.36, -1.2], [0.6, 0.5, 0.32], 'wood')
P += [sandbag([0.9, 2.3, -2.45], 0.55, 0.32, mat='canvas2'), sandbag([0.9, 2.3, -1.15], 0.55, 0.32), sandbag([0.2, 2.3, -2.55], 0.55, 0.32, mat='canvas2'),
      sandbag([-0.9, 2.3, -1.9], 0.55, 0.32), spare([-0.6, 1.3, -2.25], 0.44, 0.44, rot=[0, 0, 90], debris=1)]
P += rope([(1.12, 2.15, -1.8), (0.5, 2.6, -1.8), (-0.2, 2.5, -1.8), (-1.12, 2.15, -1.8)])
P += [stripe([0.85, 1.25, -2.87], 0.55, 0.14, 4, rot=[-90, 0, 0], mirror=True), stripe([0.68, 1.2, 2.9], 0.45, 0.12, 4, rot=[90, 0, 0], mirror=True)]
P += [slab([0, 0.74, -2.92], [2.2, 0.1, 0.14], 'paint2', 0.015), cyl([0.6, 0.68, -3.0], 0.06, 0.06, 'rust', ax='x', sides=8, mirror=True), box([0.95, 2.0, -2.88], [0.14, 0.03, 0.08], 'red', mirror=True)]
P += [prof([(-0.1, 1.24), (-2.85, 1.24), (-2.85, 1.3), (-0.1, 1.3)], 0.22, 'paint2', [0.94, 0, 0], 0.01, mirror=True)]  # track guards
P += [slab([1.145, 1.42, -1.25], [0.03, 3.2, 0.06], 'paint2', 0.008, mirror=True), slab([1.145, 1.05, -1.25], [0.03, 3.2, 0.05], 'paint2', 0.008, mirror=True)]  # the body's ribs
P += [plate([1.15, 1.85, z], 0.36, 0.55, m, rot=[0, 0, -90], t=0.015, bolts=0.8, mirror=True) for z, m in ((0.0, 'plate'), (-2.5, 'rust'))]  # patched plates, riveted
P += [plate([1.15, 1.2, z], 0.24, 0.46, m, rot=[0, 0, -90], t=0.012, bolts=0.6, mirror=True) for z, m in ((-0.5, 'rust'), (-1.8, 'plate'))]
P += [box([1.16, 1.4, z], [0.04, 0.05, 0.36], 'dark', mirror=True) for z in (-0.3, -0.68, -1.06, -1.44)]  # the jerrycans' straps on the rack
P += [box([0, 1.45, -2.87], [0.03, 0.04, 1.3], 'dark'), box([0.4, 1.7, -2.86], [0.08, 0.05, 0.05], 'dark'), box([0.4, 1.2, -2.86], [0.08, 0.05, 0.05], 'dark')]  # the rear doors: the split and hinges
ALL.append(spec('unit_htrack', 'unit:htrack', 'Semicingolato', 'references/concepts/semicingolato/semicingolato-v02.png', 'unit.halftrack', 10000, 3.2,
    dict(tracked(4, 0.27, 0.5, 0.3, 0.86, 0.4, [-0.3, 0.95, 0.27], [-2.4, 0.95, 0.27], wz=-1.35, travel=0.12, sides=10),
         tyres=[{'x': 0.88, 'y': 0.52, 'z': 2.12, 'r': 0.52, 'w': 0.9, 'steer': True, 'sides': 16}]),
    P, {'at': [-0.15, 2.2, 0.1], 'parts': [cyl([0, 0.06, 0], 0.52, 0.06, 'paint2', sides=16), cyl([0, 0.22, 0], 0.48, 0.05, 'dark', sides=16)] + [beam([0.42 * s, 0.03, 0.26 * t], [0.42 * s, 0.22, 0.26 * t], 0.04, 'dark') for s in (-1, 1) for t in (-1, 1)]
        + [cyl([0, 0.4, 0], 0.05, 0.4, 'dark', sides=8)],
        'gun': {'at': [0, 0.5, 0.05], 'parts': mg([0, 0, 0], 0.95, shield=[0.5, 0.3]),
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.67]}]}},
    'Tavola v02, misurata sulla tavola (iterazione 178): 6.3 m with the roller, 2.5 m over the body. Armoured bonnet with the louvred radiator armour, curved wings '
    'with the arches cut over big tyres and paired headlights, the unditching roller, the cab with vision flaps, the open body up to 2.15 m with two benches, jerrycan '
    'racks, roped crates and sandbags, hazard stripes, the track behind with its sprocket high in front, the heavy machine gun on its ring over the back of the cab.',
    antennas=[{'name': 'ANT.1', 'at': [-1.05, 2.15, -2.6], 'len': 2.0, 'r': 0.015}], fx=[{'name': 'FX.exhaust', 'at': [0.8, 0.62, 1.4]}], view=10,
    views={'side': {'box': [383, 48, 960, 298], 'ground': 297, 'ignore': [[[383, 288], [446, 288], [446, 300], [383, 300]], [[546, 288], [690, 288], [690, 300], [546, 300]], [[945, 288], [960, 288], [960, 300], [945, 300]], [[606, 54], [690, 54], [690, 72], [606, 72]]]}, 'front': {'box': [100, 46, 322, 298], 'ground': 297, 'ignore': [[[146, 285], [277, 285], [277, 300], [146, 300]]]}, 'back': {'box': [1040, 46, 1302, 298], 'ground': 297, 'ignore': [[[1106, 285], [1234, 285], [1234, 300], [1106, 300]]]}, 'top': {'box': [84, 362, 602, 578]}}))

# ---- Buggy predoni (raider:buggy), tavola v01 (iteration 174: measured on the sheet) ----------------------------
# An open dune buggy, 4.4 x 2.0 m on a 2.8 m wheelbase: a sloped nose armoured with welded plates, a striped bumper
# with tow hooks, four round lamps (two caged), a tub of riveted side panels up to 1.15 m, a long roll cage of pipes
# with the machine gun on its top, two bucket seats, coil-over shocks at each wheel on long arms, the engine behind
# the seats with its pipes, jerrycans, crates, sandbags and two spares roped on the back; oversized knobbly tyres.
P = []
P.append(shell([(0.6, 0.5, 0.78), (2.0, 0.5, 0.6), (2.08, 0.75, 0.56), (1.95, 0.95, 0.56), (0.7, 1.16, 0.8)], 'rgrey', bevel=0.025))  # the nose
P += [plate([0.32, 1.06, 1.25], 0.45, 0.55, 'plate', rot=[10, 0, 0], t=0.02, bolts=0.8), plate([-0.28, 1.05, 1.2], 0.42, 0.5, 'rust', rot=[10, 0, 8], t=0.02, bolts=0.8), plate([0.0, 0.98, 1.8], 0.7, 0.28, 'rgrey', rot=[22, 0, 0], t=0.02, bolts=0.5)]
P += [beam([0.4, 0.48, 1.7], [0.4, 0.48, 2.1], 0.06, 'dark', mirror=True), slab([0, 0.5, 2.1], [1.8, 0.12, 0.16], 'rust', 0.015), stripe([0, 0.55, 2.17], 1.7, 0.12, 6, rot=[90, 0, 0]), cyl([0.55, 0.46, 2.24], 0.05, 0.05, 'rred', ax='x', sides=8, mirror=True)]
P += headlamp([0.62, 0.98, 2.0], 0.13) + headlamp([0.3, 0.9, 2.08], 0.09, guard=False)
P += [side([(-1.95, 0.45), (0.65, 0.45), (0.65, 1.15), (0.2, 1.1), (-0.5, 1.02), (-1.95, 1.08)], 0.86, 0.04, 'rgrey', 0.01), slab([0, 0.47, -0.65], [1.66, 2.6, 0.06], 'rgrey', 0.01)]
P += [plate([0.88, 0.78, -0.7], 0.4, 0.7, 'rgrey', rot=[0, 0, -90], t=0.015, bolts=0.8), plate([-0.88, 0.75, 0.1], 0.38, 0.6, 'plate', rot=[0, 0, 90], t=0.015, bolts=0.8)]
P += [beam([0.88, 0.55, 0.6], [0.88, 0.55, -1.9], 0.05, 'rust', mirror=True)]  # the sill pipes
CAGE = [([0.78, 1.1, 0.8], [0.52, 1.72, 0.38]), ([0.52, 1.72, 0.38], [0.52, 1.72, -0.7]), ([0.52, 1.72, -0.7], [0.7, 1.05, -2.1]), ([0.52, 1.72, 0.38], [0.8, 1.0, 0.0]),
        ([0.78, 1.1, 0.8], [0.6, 0.62, 1.8]), ([0.52, 1.72, -0.7], [0.8, 1.05, -0.9]), ([0.7, 1.05, -2.1], [0.62, 0.6, -2.15]), ([0.7, 1.32, -1.5], [0.8, 1.05, -1.2])]
for a, b in CAGE: P.append(beam(a, b, 0.06, 'steel', mirror=True))
P += [beam([0.52, 1.72, 0.38], [-0.52, 1.72, 0.38], 0.06, 'steel'), beam([0.52, 1.72, -0.7], [-0.52, 1.72, -0.7], 0.06, 'steel'), beam([0.7, 1.05, -2.1], [-0.7, 1.05, -2.1], 0.06, 'steel'),
      beam([0.52, 1.72, 0.38], [-0.52, 1.72, -0.7], 0.045, 'steel'), beam([0.62, 0.6, -2.15], [-0.62, 0.6, -2.15], 0.07, 'rust')]
for z, zz in ((1.55, 1.05), (-1.48, -1.0)):  # long arms and coil-over shocks at each wheel
    P += [beam([0.4, 0.46, zz], [0.85, 0.46, z], 0.05, 'dark', mirror=True), cyl([0.68, 0.82, z * 0.9], 0.08, 0.46, 'ryel', sides=8, rot=[0, 0, -20], mirror=True), cyl([0.68, 0.82, z * 0.9], 0.04, 0.66, 'steel', sides=6, rot=[0, 0, -20], mirror=True)]
P += [slab([0, 0.92, -1.55], [1.0, 0.7, 0.62], 'dark', 0.04), cyl([0.28, 1.28, -1.58], 0.1, 0.08, 'steel', sides=8), cyl([-0.22, 1.28, -1.48], 0.13, 0.1, 'rust', sides=10)]  # the engine
P += [beam([0.42, 0.82, -1.75], [0.66, 0.78, -2.08], 0.06, 'dark', mirror=True), cyl([0.66, 0.78, -2.12], 0.07, 0.12, 'dark', ax='z', sides=8, mirror=True)]  # exhausts
for x in (0.32, -0.32):
    P += [slab([x, 0.64, -0.3], [0.44, 0.44, 0.12], 'leather', 0.03), slab([x, 1.1, -0.55], [0.44, 0.1, 0.8], 'leather', 0.03, rot=[-10, 0, 0])]
P += [cyl([0.32, 1.06, 0.3], 0.16, 0.03, 'dark', ax='z', sides=10, rot=[-30, 0, 0]), beam([0.32, 0.8, 0.6], [0.32, 1.02, 0.36], 0.03, 'dark')]
P += [slab([0, 1.05, -1.95], [1.2, 0.4, 0.04], 'rust', 0.01), spare([0.3, 1.3, -1.72], 0.42, 0.6, rot=[0, 0, 70], debris=1), spare([-0.35, 1.26, -1.8], 0.4, 0.56, rot=[0, 0, 60])]  # the rear rack, two spares leaning back
P += crate([0.5, 1.28, -1.1], [0.38, 0.44, 0.34]) + crate([-0.5, 1.25, -1.15], [0.36, 0.4, 0.32], 'paint2')
P += [jerry([0.86, 0.95, -0.55], rot=(0, 0, 0), mat='red'), jerry([0.86, 0.95, -0.95], rot=(0, 0, 0)), jerry([-0.86, 0.95, -0.75], rot=(0, 0, 0), mat='red'), jerry([-0.86, 0.95, -1.15], rot=(0, 0, 0)),
      jerry([0.15, 1.3, -1.3], rot=(0, 0, 0), mat='duffel'), jerry([-0.15, 1.3, -1.3], rot=(0, 0, 0))]
P += [sandbag([0.0, 1.52, -1.2], 0.6, 0.32), sandbag([-0.35, 1.1, 1.3], 0.5, 0.3, rot=[0, 20, 0]), sandbag([0.55, 1.5, -1.55], 0.5, 0.3, mat='canvas2')]
P += rope([(0.8, 1.05, -1.3), (0.2, 1.62, -1.3), (-0.8, 1.05, -1.3)])
ALL.append(spec('raider_buggy', 'raider:buggy', 'Buggy predoni', 'references/concepts/buggy-predoni/buggy-predoni-v01.png', 'unit.wheeled', 8500, 2.3,
    {'travel': 0.2, 'tyres': [{'x': 0.95, 'y': 0.46, 'z': 1.55, 'r': 0.46, 'w': 0.8, 'steer': True, 'disc': 'rust', 'sides': 14}, {'x': 0.95, 'y': 0.48, 'z': -1.48, 'r': 0.48, 'w': 0.84, 'disc': 'rust', 'sides': 14}]},
    P, {'at': [0, 1.74, -0.1], 'parts': [cyl([0, 0.1, 0], 0.04, 0.22, 'dark', sides=8), slab([0, 0.02, 0], [0.3, 0.3, 0.05], 'rust', 0.01)],
        'gun': {'at': [0, 0.3, 0.0], 'parts': mg([0, 0, 0], 0.75),
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.42]}]}},
    'Tavola v01, misurata sulla tavola (iterazione 174): an open dune buggy, 4.4 m on a 2.8 m wheelbase; a sloped nose armoured with plates, a striped bumper, four round '
    'lamps, a riveted tub, the long roll cage of pipes with the machine gun on top, coil-over shocks on long arms, the engine and its pipes behind the seats, jerrycans, '
    'crates, sandbags and two spares roped on the back.',
    fx=[{'name': 'FX.exhaust', 'at': [0.66, 0.78, -2.28]}], view=8,
    views={'side': {'box': [428, 52, 968, 314], 'ground': 313, 'ignore': [[[428, 300], [462, 300], [462, 316], [428, 316]], [[552, 300], [822, 300], [822, 316], [552, 316]], [[908, 300], [968, 300], [968, 316], [908, 316]], [[600, 52], [690, 52], [690, 74], [600, 74]]]}, 'front': {'box': [70, 52, 356, 314], 'ground': 313, 'ignore': [[[136, 296], [291, 296], [291, 316], [136, 316]]]}, 'back': {'box': [1035, 52, 1310, 314], 'ground': 313, 'ignore': [[[1096, 297], [1251, 297], [1251, 316], [1096, 316]]]}}))

# ---- Camion predoni (raider:truck), tavola v01 (iteration 173: measured on the sheet) ---------------------------
# A big old cargo truck, 7.9 m, 2.7 m over the bed, on tall tyres: a long bonnet with welded plates and roped
# sandbags, flat wings with the arches cut over the front wheels, a barred grille between caged headlights, a striped
# bumper with tow hooks; the cab armoured with riveted plates, mesh grilles over the windscreen and side windows,
# mirror frames, roof hatches; the exhaust stack with its heat shield behind the cab, the fuel tank under it; the
# troop bed with riveted walls 2.9 m high and firing slots, rear doors, crates, jerrycans, sandbags and the spare
# piled over the walls. Two axles, the front wheels steer; a machine gun on the cab.
P = []
P += [slab([0.55, 0.98, -0.1], [0.16, 7.7, 0.22], 'dark', 0.02, mirror=True), slab([0, 0.98, 3.0], [1.1, 0.14, 0.16], 'dark', 0.015), slab([0, 0.98, -2.4], [1.1, 0.14, 0.16], 'dark', 0.015)]  # chassis
P.append(shell([(1.95, 1.0, 0.98), (3.5, 1.0, 0.95), (3.6, 1.55, 0.92), (3.56, 2.12, 0.86), (3.3, 2.25, 0.82), (1.95, 2.3, 0.9)], 'rgrey', bevel=0.03))  # the bonnet
P += [plate([0.35, 2.3, 3.0], 0.6, 0.7, 'plate', rot=[3, 0, 0], t=0.02, bolts=0.6), plate([-0.35, 2.28, 2.6], 0.5, 0.6, 'rust', rot=[3, 0, 6], t=0.02, bolts=0.6), sandbag([0.0, 2.38, 2.3], 0.7, 0.4, rot=[0, 90, 0])]
P += [sandbag([0.95, 1.95, 2.2], 0.7, 0.4), sandbag([-0.95, 1.95, 2.3], 0.7, 0.4, mat='canvas2')] + rope([(0.9, 2.15, 2.9), (0.2, 2.42, 2.9), (-0.9, 2.15, 2.9)])
P += [slab([0, 1.6, 3.6], [1.5, 0.05, 1.0], 'dark', 0.01)] + bars([0, 1.6, 3.63], 1.4, 0.92, 8, 'rust', 0.04)
P += [prof([(3.72, 1.05), (3.68, 1.78), (1.75, 1.8), (1.72, 1.05)] + arch(2.63, 0.7, 0.8, 1.05), 0.3, 'rgrey', [1.15, 0, 0], 0.014, mirror=True)]  # wings
P += headlamp([0.85, 1.7, 3.64], 0.14) + [slab([0.85, 1.7, 3.72], [0.36, 0.03, 0.36], 'dark', 0.005, mirror=True), box([1.3, 0.95, 1.85], [0.36, 0.36, 0.05], 'dark', mirror=True)]
P += [slab([0, 1.08, 3.8], [3.0, 0.24, 0.3], 'rust', 0.02), stripe([0, 1.08, 3.93], 2.8, 0.22, 10, rot=[90, 0, 0]), cyl([0.8, 0.95, 3.95], 0.07, 0.08, 'rred', ax='x', sides=8, mirror=True)]
# the cab
P.append(shell([(0.25, 0.9, 1.15), (2.0, 0.9, 1.15), (2.0, 2.25, 1.12), (1.88, 3.04, 1.06), (0.3, 3.12, 1.06), (0.25, 2.25, 1.12)], 'rgrey', bevel=0.03))
P += [slab([0, 2.65, 1.97], [1.9, 0.04, 0.55], 'dark', 0.01)] + bars([0, 2.65, 2.0], 1.8, 0.52, 7, 'rust', 0.03) + bars([0, 2.65, 2.01], 1.8, 0.52, 10, 'rust', 0.025, ax='y')
P += [slab([1.14, 2.65, 1.3], [0.04, 0.9, 0.5], 'dark', 0.01, mirror=True), plate([1.17, 1.65, 1.2], 1.1, 1.0, 'rust', rot=[0, 0, -90], t=0.025, mirror=True, bolts=0.9)]
P += [plate([0.45, 3.13, 1.4], 0.6, 0.55, 'plate', t=0.02, bolts=0.6), plate([-0.4, 3.13, 0.8], 0.6, 0.55, 'rgrey', t=0.02, bolts=0.6), box([1.2, 2.65, 1.92], [0.04, 0.3, 0.2], 'dark', mirror=True)]
P += [beam([1.12, 2.62, 1.85], [1.58, 2.62, 1.85], 0.04, 'dark', mirror=True), beam([1.58, 2.1, 1.85], [1.58, 2.66, 1.85], 0.04, 'dark', mirror=True), slab([1.58, 2.38, 1.85], [0.05, 0.08, 0.4], 'dark', 0.005, mirror=True)]  # mirrors
P += [cyl([1.28, 2.3, 0.36], 0.09, 2.6, 'dark', sides=8), slab([1.38, 2.3, 0.36], [0.03, 0.3, 1.2], 'steel', 0.01), cyl([1.28, 3.62, 0.36], 0.08, 0.14, 'dark', sides=8, rot=[0, 0, 30])]  # exhaust stack
P += [cyl([1.05, 0.98, -0.32], 0.27, 1.1, 'steel', ax='z', sides=12), box([1.05, 0.98, -0.32], [0.62, 0.06, 0.04], 'dark')]  # fuel tank
P += [box([1.2, 0.98, 1.1], [0.3, 0.5, 0.06], 'dark', mirror=True), jerry([1.2, 1.0, 1.55], rot=(0, 0, 0), mat='duffel')]
# the bed: riveted walls with firing slots, the floor, rear doors
P += [side([(-3.94, 1.45), (0.15, 1.45), (0.15, 2.94), (-3.94, 2.94)], 1.42, 0.06, 'rgrey', 0.015), slab([0, 1.48, -1.9], [2.84, 4.1, 0.12], 'rust', 0.015)]
P += [slab([0, 2.2, 0.12], [2.9, 0.06, 1.5], 'rgrey', 0.015), slab([0.7, 2.2, -3.92], [1.4, 0.06, 1.48], 'rgrey', 0.015, mirror=True), box([0, 2.2, -3.97], [0.04, 0.04, 1.44], 'dark')]
for z in (-0.4, -1.4, -2.4, -3.4):
    P += [box([1.46, 2.6, z], [0.02, 0.5, 0.12], 'dark', mirror=True), box([1.45, 2.2, z + 0.5], [0.03, 0.06, 1.4], 'dark', mirror=True)]
P += [beam([1.45, 1.9, 0.15], [1.45, 1.9, -3.94], 0.04, 'dark', mirror=True), beam([1.45, 2.92, 0.15], [1.45, 2.92, -3.94], 0.05, 'rust', mirror=True)]
P += [plate([1.46, 2.2, -1.0], 0.8, 1.2, 'plate', rot=[0, 0, -90], t=0.025, bolts=0.9), plate([-1.46, 2.15, -2.6], 0.85, 1.2, 'rust', rot=[0, 0, 90], t=0.025, bolts=0.9),
      plate([0.6, 2.3, -3.97], 0.9, 0.8, 'rred', rot=[-90, 0, 0], t=0.025, bolts=0.9), stripe([1.0, 1.75, -3.98], 0.5, 0.2, 4, rot=[-90, 0, 0], mirror=True)]
P += [box([1.0, 1.75, -3.99], [0.16, 0.02, 0.16], 'red', mirror=True), slab([0, 1.1, -3.92], [2.6, 0.14, 0.2], 'rust', 0.015), box([0.9, 1.25, -3.95], [0.3, 0.06, 0.3], 'dark', mirror=True)]
P += [slab([0, 1.24, -1.95], [2.4, 4.0, 0.42], 'dark', 0.015), box([1.25, 1.2, -1.2], [0.3, 0.9, 0.36], 'rgrey', mirror=True)]  # the bed's sub-frame and tool boxes
# the load piled over the walls, roped down
P += crate([0.6, 3.1, -0.4], [0.7, 0.6, 0.4], 'wood') + crate([-0.55, 3.08, -0.3], [0.6, 0.5, 0.36], 'paint2') + crate([0.4, 3.12, -1.6], [0.8, 0.6, 0.42], 'rbrown') + crate([-0.6, 3.1, -1.4], [0.6, 0.6, 0.4], 'wood')
P += crate([0.6, 3.1, -2.3], [0.6, 0.5, 0.4], 'paint2') + crate([-0.5, 3.12, -3.6], [0.6, 0.6, 0.42], 'wood')
P += [spare([0.2, 3.02, -3.0], 0.62, 0.36, rot=[0, 0, 90]), jerry([-0.75, 3.02, -2.2], rot=(0, 0, 0), mat='red'), jerry([-0.45, 3.02, -2.2], rot=(0, 0, 0)), jerry([0.9, 3.02, -1.0], rot=(0, 0, 0), mat='red')]
P += [sandbag([-0.3, 3.32, -0.8], 0.7, 0.4, mat='canvas2'), sandbag([0.6, 3.34, -1.9], 0.7, 0.4), bundle([0.0, 3.05, -1.2], 1.0, 0.55, 0.35, 'canvas'), sandbag([1.25, 3.0, -3.4], 0.7, 0.4), sandbag([-1.25, 3.0, -0.9], 0.7, 0.4, mat='canvas2')]
P += rope([(1.45, 2.94, -0.5), (0.6, 3.45, -0.6), (-0.5, 3.4, -0.6), (-1.45, 2.94, -0.5)]) + rope([(1.45, 2.94, -2.4), (0.3, 3.4, -2.3), (-0.6, 3.42, -2.6), (-1.45, 2.94, -2.7)])
ALL.append(spec('raider_truck', 'raider:truck', 'Camion predoni', 'references/concepts/camion-predoni/camion-predoni-v01.png', 'unit.wheeled', 9500, 3.8,
    {'travel': 0.14, 'tyres': [{'x': 1.2, 'y': 0.7, 'z': 2.63, 'r': 0.7, 'w': 1.2, 'steer': True, 'disc': 'rust', 'sides': 16},
                               {'x': 1.2, 'y': 0.7, 'z': -2.38, 'r': 0.7, 'w': 1.2, 'disc': 'rust', 'sides': 16}]},
    P, {'at': [-0.45, 3.12, 1.1], 'parts': [cyl([0, 0.04, 0], 0.36, 0.08, 'rust', sides=12), cyl([0, 0.2, 0], 0.045, 0.3, 'dark', sides=8)],
        'gun': {'at': [0, 0.4, 0.05], 'parts': mg([0, 0, 0], 0.8, shield=[0.5, 0.32], can='rust'),
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.52]}]}},
    'Tavola v01, misurata sulla tavola (iterazione 173): a big old cargo truck, 7.9 m, two axles on tall tyres; long bonnet with plates and roped sandbags, flat wings '
    'with the arches cut, barred grille between caged headlights, the cab armoured with riveted plates and mesh over the windows, mirror frames, the exhaust stack with '
    'its heat shield, the fuel tank, a troop bed with riveted walls 2.9 m high, firing slots, rear doors, crates, jerrycans, sandbags and the spare piled over the walls. '
    'Two axles, the front wheels steer; a machine gun on the cab roof.',
    fx=[{'name': 'FX.exhaust', 'at': [1.28, 3.68, 0.36]}], view=13,
    views={'side': {'box': [416, 60, 968, 314], 'ground': 312, 'ignore': [[[416, 299], [468, 299], [468, 316], [416, 316]], [[555, 299], [816, 299], [816, 316], [555, 316]], [[901, 299], [968, 299], [968, 316], [901, 316]]]}, 'front': {'box': [97, 64, 318, 314], 'ground': 312, 'ignore': [[[150, 296], [265, 296], [265, 316], [150, 316]]]}, 'back': {'box': [1072, 64, 1298, 314], 'ground': 312, 'ignore': [[[1127, 297], [1243, 297], [1243, 316], [1127, 316]]]}, 'top': {'box': [156, 436, 720, 662]}}))

# ---- Tecnica predoni (raider:technical), tavola v01 (iteration 172: measured on the sheet) ----------------------
# A rusted civilian pickup turned gun truck, 6 m with the ram, 2.5 m wide over the flared arches, lifted on big
# tyres: blue paint over rust with red daubs, a long bonnet, the cab armoured with riveted plates and slit windows,
# a bull bar with square caged lamps and a spiked ram blade, side steps; in the bed the heavy machine gun on a tall
# post behind two shield plates, jerrycans, sandbags, crates and the spare tyres.
P = []
P += [slab([0.45, 0.66, -0.1], [0.12, 5.0, 0.16], 'dark', 0.015, mirror=True)]  # chassis
P.append(shell([(1.0, 0.84, 0.9), (2.5, 0.84, 0.88), (2.62, 1.1, 0.86), (2.56, 1.58, 0.82), (1.0, 1.84, 0.88)], 'rblue', bevel=0.03))  # bonnet
P += [plate([0.32, 1.8, 1.85], 0.5, 0.55, 'rust', rot=[5, 0, 0], t=0.015, bolts=0.4), plate([-0.28, 1.8, 1.6], 0.42, 0.5, 'plate', rot=[5, 0, -6], t=0.015, bolts=0.4), box([0.2, 1.84, 1.3], [0.34, 0.04, 0.02], 'rred', rot=[0, 30, 0])]
P += [prof([(2.62, 0.84), (2.58, 1.56), (1.0, 1.6), (0.98, 0.84), (1.196, 0.84), (1.297, 0.973), (1.43, 1.074), (1.584, 1.138), (1.75, 1.16), (1.916, 1.138), (2.07, 1.074), (2.203, 0.973), (2.304, 0.84)], 0.22, 'rblue', [1.06, 0, 0], 0.014, mirror=True)]  # front wings over the arches
P += [prof([(-0.38, 0.86), (-0.38, 1.62), (-2.8, 1.62), (-2.8, 0.86), (-2.002, 0.86), (-1.9, 0.985), (-1.77, 1.08), (-1.62, 1.14), (-1.46, 1.16), (-1.3, 1.14), (-1.15, 1.08), (-1.02, 0.985), (-0.918, 0.86)], 0.2, 'rust', [1.1, 0, 0], 0.014, mirror=True)]  # bed sides with the rear arches
P += [slab([0, 1.02, 2.62], [1.6, 0.06, 0.62], 'dark', 0.01)] + bars([0, 1.05, 2.66], 1.5, 0.56, 5, 'steel', 0.03)  # grille
P += [beam([0.88, 0.62, 2.74], [0.88, 1.5, 2.68], 0.08, 'rust', mirror=True), beam([0.88, 1.5, 2.68], [-0.88, 1.5, 2.68], 0.08, 'rust'), beam([0.88, 1.0, 2.76], [-0.88, 1.0, 2.76], 0.07, 'rust')]  # bull bar
P += [slab([0.8, 1.27, 2.74], [0.3, 0.2, 0.3], 'dark', 0.01, mirror=True), slab([0.8, 1.27, 2.82], [0.24, 0.24, 0.02], 'lens', 0.004, mirror=True)] + bars([0.8, 1.27, 2.85], 0.26, 0.26, 3, 'dark', 0.015, ax='y')
P += [prof([(0, -0.36), (0.2, -0.3), (0.24, 0.34), (0, 0.34)], 1.22, 'rust', [0, 0.64, 2.74], 0.015)]  # the ram blade
for i in range(7):  # its spikes
    x = -1.02 + i * 0.34
    P.append(cyl([x, 0.5 + (i % 2) * 0.26, 3.0], 0.06, 0.44, 'rust', ax='z', sides=4))
# the cab: armoured, slit windows, roof hatch, doors with plates
P.append(shell([(-0.36, 0.8, 1.1), (1.02, 0.8, 1.1), (1.02, 1.84, 1.02), (0.6, 2.27, 0.88), (-0.3, 2.29, 0.88), (-0.38, 1.84, 1.02)], 'rblue', bevel=0.03))
P += [plate([0.38, 2.0, 0.84], 0.72, 0.6, 'rust', rot=[38, 0, 0], t=0.025, mirror=True, bolts=0.8), box([0.38, 2.02, 0.82], [0.46, 0.06, 0.04], 'dark', rot=[38, 0, 0], mirror=True)]
P += [plate([0.9, 1.92, 0.15], 0.8, 0.48, 'rust', rot=[0, 0, -84], t=0.02, mirror=True, bolts=0.8), box([0.92, 1.98, 0.15], [0.02, 0.5, 0.05], 'dark', mirror=True)]
P += [plate([0.95, 1.25, 0.3], 1.2, 0.6, 'plate', rot=[0, 0, -90], t=0.02, mirror=True, bolts=0.8), box([0.98, 1.3, 0.3], [0.02, 0.34, 0.1], 'ryel')]
P += [box([1.02, 0.7, -0.05], [0.26, 1.9, 0.2], 'dark', mirror=True), slab([0.1, 2.3, -0.05], [0.56, 0.56, 0.08], 'rust', 0.01), box([0.94, 1.85, 0.98], [0.05, 0.14, 0.12], 'dark', mirror=True)]
# the bed
P += [slab([0, 0.9, -1.55], [1.9, 2.3, 0.08], 'rust', 0.01), slab([0, 1.25, -2.74], [2.0, 0.06, 0.72], 'rblue', 0.012), slab([0, 1.6, -0.4], [2.0, 0.06, 0.06], 'rust', 0.01)]
P += [box([0.55, 1.4, -2.78], [0.36, 0.02, 0.24], 'rred'), box([0.92, 1.25, -2.78], [0.12, 0.02, 0.22], 'red', mirror=True)]
P += crate([0, 1.3, -0.68], [1.7, 0.6, 0.5], mat='rust')
P += [jerry([x, 1.8, -0.55], rot=(0, 90, 0), mat=m) for x, m in ((0.75, 'red'), (0.45, 'red'), (-0.65, 'duffel'))]
P += [sandbag([0.4, 1.0, -1.3], 0.7, 0.36), sandbag([0.4, 1.16, -1.3], 0.7, 0.36, mat='canvas2'), sandbag([-0.45, 1.0, -1.45], 0.7, 0.36), sandbag([-0.45, 1.16, -1.45], 0.6, 0.34, mat='canvas2'),
      sandbag([0.45, 1.75, -1.5], 0.6, 0.34), sandbag([-0.35, 1.72, -1.4], 0.6, 0.34, mat='canvas2'), sandbag([-0.4, 1.7, -2.3], 0.7, 0.36), sandbag([-0.4, 1.88, -2.25], 0.6, 0.34, mat='canvas2'), sandbag([0.0, 1.86, -1.5], 0.6, 0.34)]
P += [spare([0.5, 1.58, -2.15], 0.46, 0.26), spare([-0.45, 1.05, -2.2], 0.42, 0.24, rot=[0, 0, 90])]
P += crate([-0.5, 1.35, -1.9], [0.5, 0.45, 0.5]) + crate([0.6, 1.66, -0.95], [0.5, 0.4, 0.4]) + rope([(1.04, 1.62, -1.7), (0.2, 1.95, -1.7), (-1.04, 1.62, -1.7)])
P += [slab([0, 0.74, -2.84], [2.0, 0.14, 0.28], 'rust', 0.015), cyl([0, 0.66, -2.94], 0.05, 0.06, 'rust', ax='x', sides=8)]
ALL.append(spec('raider_technical', 'raider:technical', 'Tecnica predoni', 'references/concepts/tecnica-predoni/tecnica-predoni-v01.png', 'unit.wheeled', 9000, 3.1,
    {'travel': 0.15, 'tyres': [{'x': 1.12, 'y': 0.52, 'z': 1.75, 'r': 0.52, 'w': 1.1, 'steer': True, 'disc': 'rust', 'sides': 16}, {'x': 1.12, 'y': 0.52, 'z': -1.46, 'r': 0.52, 'w': 1.1, 'disc': 'rust', 'sides': 16}]},
    P, {'at': [0, 0.94, -1.15], 'parts': [cyl([0, 0.7, 0], 0.07, 1.4, 'dark', sides=8), cyl([0, 0.04, 0], 0.24, 0.08, 'dark', sides=8), cyl([0, 1.4, 0], 0.09, 0.12, 'dark', sides=8)],
        'gun': {'at': [0, 1.62, 0.0], 'parts': mg([0, 0, 0], 0.7, can='rust') + [slab([0, -0.05, -0.55], [0.3, 0.5, 0.35], 'rgrey', 0.01), plate([0.32, -0.08, 0.05], 0.56, 0.8, 'rust', rot=[62, 0, 6], t=0.03, bolts=0.8), plate([-0.32, -0.08, 0.05], 0.56, 0.8, 'rgrey', rot=[62, 0, -6], t=0.03, bolts=0.8)],
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.02, 1.37]}]}},
    'Tavola v01, misurata sulla tavola (iterazione 172): a rusted civilian pickup turned gun truck, 6 m with the ram and 2.5 m over the flared arches, lifted on '
    'big tyres; blue paint over rust, the cab armoured with riveted plates and slit windows, a bull bar with caged lamps and a spiked ram blade; the heavy '
    'machine gun on a tall post behind two shield plates, jerrycans, sandbags, crates and the spares in the bed. Front wheels steer.',
    fx=[{'name': 'FX.exhaust', 'at': [-0.7, 0.55, -2.8]}], view=10,
    views={'side': {'box': [407, 15, 925, 281], 'ground': 271, 'ignore': [[[407, 256], [492, 256], [492, 282], [407, 282]], [[570, 256], [760, 256], [760, 282], [570, 282]], [[840, 256], [925, 256], [925, 282], [840, 282]], [[588, 15], [655, 15], [655, 44], [588, 44]]]},
           'front': {'box': [88, 34, 361, 280], 'ground': 272, 'ignore': [[[163, 246], [274, 246], [274, 282], [163, 282]], [[88, 258], [108, 258], [108, 282], [88, 282]], [[334, 258], [361, 258], [361, 282], [334, 282]]]},
           'back': {'box': [1019, 34, 1309, 280], 'ground': 271, 'ignore': [[[1099, 246], [1209, 246], [1209, 282], [1099, 282]], [[1019, 258], [1043, 258], [1043, 282], [1019, 282]], [[1265, 258], [1309, 258], [1309, 282], [1265, 282]]]},
           'top': {'box': [406, 328, 885, 588]}}))

# ---- Moto predoni (raider:bike), tavola v01 (iteration 175: measured on the sheet, the rider left out) ---------
# A stripped motorcycle, 2.2 m: telescopic fork with a scrap-plate front mudguard, a round caged headlight, high bars,
# the teardrop tank patched with red and ochre, a V-twin with its crankcase and the pipes sweeping back, swingarm
# and two shocks, the seat, a rear rack with leather saddlebags and a roped bedroll, the tail light. No rider (crews
# come later as figures); the turret is an empty throwing mount.
P = []
P += [beam([0, 0.98, 0.62], [0, 0.42, -0.1], 0.06, 'dark'), beam([0, 0.98, 0.62], [0, 0.95, -0.45], 0.05, 'dark'), beam([0, 0.42, -0.1], [0, 0.4, 0.45], 0.05, 'dark')]  # the frame
P += [beam([0.09, 1.12, 0.66], [0.09, 0.36, 0.86], 0.045, 'steel', mirror=True), cyl([0.09, 0.95, 0.7], 0.035, 0.32, 'dark', sides=8, rot=[-15, 0, 0], mirror=True)]  # fork
P += [prof([(0.62, 0.62), (0.85, 0.74), (1.12, 0.66), (1.15, 0.6), (0.85, 0.68), (0.62, 0.57)], 0.1, 'rgrey', [0, 0, 0], 0.01), plate([0.0, 0.36, 0.98], 0.26, 0.32, 'rust', rot=[90, 0, 0], t=0.015, bolts=0.6), box([0, 0.7, 0.98], [0.17, 0.04, 0.06], 'rred', rot=[20, 0, 0])]  # mudguard
P += headlamp([0, 0.97, 0.66], 0.12, mirror=False) + [beam([0.46, 1.17, 0.56], [-0.46, 1.17, 0.56], 0.03, 'dark'), beam([0.1, 1.12, 0.66], [0.2, 1.17, 0.6], 0.03, 'dark', mirror=True),
                                                        cyl([0.46, 1.17, 0.56], 0.028, 0.12, 'leather', ax='x', sides=6, mirror=True), beam([0.46, 1.17, 0.56], [0.5, 1.2, 0.5], 0.02, 'dark', mirror=True)]
P += [shell([(0.4, 0.74, 0.16), (0.44, 0.9, 0.2), (0.3, 0.99, 0.22), (0.0, 0.97, 0.2), (-0.06, 0.78, 0.16)], 'rgrey', bevel=0.02)]  # the tank
P += [plate([0.17, 0.92, 0.25], 0.1, 0.25, 'rred', rot=[0, 0, -60], t=0.01, mirror=True, bolts=0), box([0.2, 0.88, 0.05], [0.02, 0.2, 0.05], 'ryel', rot=[0, 0, -60])]
P += [slab([0, 0.48, 0.1], [0.3, 0.5, 0.36], 'dark', 0.03), cyl([0.03, 0.62, 0.24], 0.1, 0.3, 'steel', sides=8, rot=[30, 0, 0]), cyl([-0.03, 0.62, -0.04], 0.1, 0.3, 'steel', sides=8, rot=[-30, 0, 0]), slab([0, 0.66, 0.1], [0.36, 0.06, 0.06], 'dark', 0.01)]  # V-twin
P += [cyl([0.17, 0.4, 0.15], 0.12, 0.06, 'steel', ax='x', sides=10), slab([0, 0.72, 0.5], [0.22, 0.18, 0.44], 'rgrey', 0.02), plate([0.0, 0.74, 0.6], 0.2, 0.3, 'rust', rot=[90, 0, 0], t=0.012, bolts=0.6)]  # the crankcase cover
P += [beam([-0.08, 0.72, 0.38], [-0.15, 0.36, 0.3], 0.045, 'rust'), beam([-0.15, 0.36, 0.3], [-0.18, 0.33, -0.3], 0.05, 'rust'), cyl([-0.19, 0.3, -0.5], 0.07, 0.7, 'steel', ax='z', sides=8, rot=[-6, 0, 0]), cyl([0.0, 0.28, 0.0], 0.04, 0.5, 'dark', ax='x', sides=6)]  # pipes
P += [beam([0.1, 0.42, -0.1], [0.1, 0.36, -0.78], 0.04, 'dark', mirror=True), cyl([0.12, 0.65, -0.58], 0.035, 0.42, 'ryel', sides=6, rot=[-25, 0, 0], mirror=True)]  # swingarm, shocks
P += [slab([0, 0.8, -0.3], [0.3, 0.5, 0.1], 'leather', 0.025), prof([(-0.5, 0.74), (-0.6, 0.78), (-1.05, 0.62), (-1.0, 0.58)], 0.09, 'rgrey', None, 0.01)]  # seat, rear mudguard
P += [beam([0.13, 0.82, -0.5], [0.13, 0.82, -1.12], 0.03, 'dark', mirror=True), beam([0.13, 0.82, -1.12], [-0.13, 0.82, -1.12], 0.03, 'dark'), slab([0.3, 0.67, -0.72], [0.18, 0.46, 0.34], 'leather', 0.03, mirror=True), slab([0.39, 0.7, -0.72], [0.02, 0.3, 0.2], 'rbrown', 0.005, mirror=True)]
P += [cyl([0, 0.95, -0.82], 0.12, 0.62, 'canvas2', ax='x', sides=8), slab([0, 0.92, -0.62], [0.36, 0.2, 0.16], 'paint2', 0.02), slab([0, 0.9, -1.0], [0.3, 0.2, 0.16], 'dark', 0.02)] + rope([(0.3, 0.85, -0.85), (0.0, 1.08, -0.85), (-0.3, 0.85, -0.85)])
P += [box([0, 0.78, -1.1], [0.1, 0.03, 0.06], 'red'), box([0, 0.66, -1.08], [0.16, 0.02, 0.12], 'steel')]
ALL.append(spec('raider_bike', 'raider:bike', 'Moto predoni', 'references/concepts/moto-predoni/moto-predoni-v01.png', 'unit.bike', 4000, 1.4,
    {'travel': 0.1, 'tyres': [{'x': 0, 'y': 0.335, 'z': 0.86, 'r': 0.335, 'w': 0.42, 'steer': True, 'disc': 'dark', 'sides': 14}, {'x': 0, 'y': 0.335, 'z': -0.78, 'r': 0.335, 'w': 0.44, 'disc': 'dark', 'sides': 14}]},
    P, {'at': [0, 0.86, -0.6], 'parts': [slab([0, 0.0, 0.0], [0.24, 0.3, 0.06], 'leather', 0.02), beam([0.13, 0.0, -0.14], [0.13, 0.12, -0.14], 0.02, 'steel', mirror=True),
                                         beam([0.13, 0.12, -0.14], [-0.13, 0.12, -0.14], 0.02, 'steel')],  # the pillion pad and its grab rail (the thrower sits here, added later)
        'gun': {'at': [0.24, -0.12, 0.05], 'parts': [slab([0, 0, 0], [0.12, 0.24, 0.16], 'wood', 0.01)] + [cyl([0, 0.1, z], 0.025, 0.1, 'glass', sides=6) for z in (-0.07, 0.0, 0.07)]
                + [cyl([0, 0.17, z], 0.008, 0.05, 'cloth', sides=4) for z in (-0.07, 0.0, 0.07)],  # a box of fire bottles, rags in their necks
                'fx': [{'name': 'FX.muzzle', 'at': [0, 0.2, 0.0]}]}},
    'Tavola v01, misurata sulla tavola (iterazione 175): a stripped motorcycle, 2.2 m; telescopic fork, scrap-plate mudguard, caged round headlight, the patched teardrop tank, a V-twin with '
    'its pipes, swingarm and shocks, saddlebags and a roped bedroll on the rack; no rider (added later as a figure). '
    'The front wheel steers, the bike leans into turns.',
    fx=[{'name': 'FX.exhaust', 'at': [-0.19, 0.3, -0.88]}], view=5,
    views={'side': {'box': [433, 18, 900, 343], 'ground': 342, 'ignore': [[[598, 16], [760, 16], [765, 175], [755, 205], [745, 290], [685, 290], [680, 215], [640, 195], [640, 140], [598, 135]], [[433, 334], [455, 334], [455, 345], [433, 345]], [[545, 334], [780, 334], [780, 345], [545, 345]], [[872, 334], [900, 334], [900, 345], [872, 345]]]}, 'front': {'box': [150, 18, 325, 346], 'ground': 345, 'ignore': [[[148, 16], [327, 16], [327, 132], [148, 132]], [[155, 132], [206, 132], [206, 282], [155, 282]], [[268, 132], [320, 132], [320, 282], [268, 282]], [[150, 322], [213, 322], [213, 348], [150, 348]], [[262, 322], [325, 322], [325, 348], [262, 348]]]}, 'back': {'box': [1052, 18, 1222, 346], 'ground': 345, 'ignore': [[[1050, 16], [1224, 16], [1224, 135], [1050, 135]], [[1062, 240], [1092, 240], [1092, 284], [1062, 284]], [[1052, 325], [1118, 325], [1118, 348], [1052, 348]], [[1162, 325], [1222, 325], [1222, 348], [1162, 348]]]}}))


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
    H3 += [slab([1.29, 1.3, z - 0.12], [0.3, 0.06, 0.42], 'canvas2', 0.02, mirror=True), beam([1.41, 1.55, z - 0.2], [1.41, 1.55, z + 0.15], 0.03, 'steel', mirror=True)]  # backrests and grab bars (riders come later, as figures)
LEVELS['light_cmd'] = {'HANDLES': [T1 + H1, H2, H3]}

# MBT (mbt_cmd): rear plate at z -3.905; muffler x 1.08..1.63, turbo x 0.55, cooler x -0.55 low on it; FX.exhaust at 0
M1 = [beam([1.35, 0.97, -1.35], [1.35, 0.97, -0.25], 0.035, 'steel', mirror=True)]  # grab rails along the turret roof's edges
M1 += [beam([1.35, 0.97, z], [1.35, 0.84, z], 0.035, 'steel', mirror=True) for z in (-1.35, -0.8, -0.25)]
for p in M1: p['on'] = 'turret'
M2 = [box([0.62, 1.25, -4.25], [0.72, 0.06, 0.66], 'plate', mirror=True), beam([0.35, 1.22, -4.55], [0.35, 1.22, -3.92], 0.05, 'steel', mirror=True),
      beam([0.9, 1.22, -4.55], [0.9, 1.22, -3.92], 0.05, 'steel', mirror=True), beam([0.62, 1.22, -4.55], [0.62, 1.4, -3.95], 0.04, 'steel', mirror=True)]
M3 = [box([0.62, 1.47, -4.6], [0.7, 0.38, 0.03], 'plate', mirror=True)]  # a low back board
M3 += [slab([0.62, 1.5, -4.5], [0.6, 0.06, 0.36], 'canvas2', 0.02, mirror=True), beam([0.95, 1.6, -4.55], [0.95, 1.6, -4.0], 0.03, 'steel', mirror=True)]  # backrests and grab bars (riders come later, as figures)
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
