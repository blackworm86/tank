# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/soldier-procedure.md): the raiders' shared pieces, measured on their concepts
# (references/concepts/predone*/, iteration 185). The body is soldier_kit.py's; these are what the raiders wear over it:
# the yellow mohawk, the red scarf over the face, scrap plates on the shoulders, the chest and the forearms, crossed
# bandoliers, patches on the trousers, a scrap pack with a jerrycan, and their weapons. Frames as in soldier_kit.py:
# metres, y up, the figure facing +z, his left on +x.
from soldier_kit import box, fbox, cyl, loft, mix, on, drop, weapon, WEAPONS, WAIST, pack

ARMX = 1.0  # body() k=1: the arms where the shared body hangs them


def _names(w): return [w] if isinstance(w, str) else list(w)


def mohawk(mat='yel', tip=1.84, braid=True):
    """The crest: a fan of spikes from the brow to the crown (the side view's), its tip at `tip` m, and the braid
    hanging down the back of the head (the back view's)."""
    P = [box('head', [0, (1.69 + tip) / 2, -0.01], [0.032, tip - 1.69, 0.25], mat)]
    if braid: P.append(drop(box('head', [0, 1.64, -0.105], [0.04, 0.13, 0.03], mat), 1))
    return P


def scarf(mat='rred'):
    """The red scarf over the mouth and the neck, its point hanging on the chest."""
    return [drop(loft([((0, 1.45, 0.0), 0.24, 0.22, mix(neck=0.6, chest=0.4)), ((0, 1.52, 0.02), 0.17, 0.19, mix(neck=0.5, head=0.5)),
                  ((0, 1.585, 0.04), 0.17, 0.2, 'head')], mat, n=8, sq=0.7, caps=(False, False)), 2),
            drop(fbox('chest', [0, 1.45, 0.1], [0, 1.3, 0.14], 0.2, 0.03, 0.03, 0.02, mat), 1)]


def pauldrons(mat='plate', band=None, armx=ARMX):
    """The scrap plates on the shoulders: a slab over each shoulder, falling over the upper arm; a painted band."""
    P = [drop(box('upperarm.L', [0.215 * armx, 1.385, 0.0], [0.17, 0.11, 0.2], mat, rot=[0, 0, -25], mirror=True), 2)]
    if band: P.append(drop(box('upperarm.L', [0.232 * armx, 1.27, 0.0], [0.15, 0.06, 0.155], band, mirror=True), 1))
    return P


def bracers(mat='plate', armx=ARMX):
    """A plate round each forearm."""
    return [drop(box('forearm.L', [0.236 * armx, 0.99, 0.0], [0.13, 0.17, 0.13], mat, mirror=True), 1)]


def chest_plate(mat='plate', w=0.32, h=0.26, y=1.24, z=0.14, far=False):
    """A plate over the chest (the rifleman's is small and scratched; the machine gunner's a big yellow one)."""
    p = box('chest', [0, y, z], [w, h, 0.035], mat)
    return [p if far else drop(p, 2)]


def bandolier(a, b, mat='brass'):
    """A cartridge belt across the chest, from a shoulder to the opposite hip."""
    return [drop(fbox('chest', a, b, 0.05, 0.03, 0.05, 0.03, mat), 1)]


def crossed_bandoliers():
    return bandolier([-0.2, 1.42, 0.16], [0.18, 1.0, 0.16]) + bandolier([0.2, 1.42, 0.16], [-0.18, 1.0, 0.16])


def raider_belt(mat='leather'):
    """The belt with two pouches in front and one on each hip."""
    return [drop(loft([((0, 1.0, 0.0), 0.4, 0.27, WAIST), ((0, 1.05, 0.0), 0.4, 0.27, WAIST)], mat, n=9, sq=0.8, caps=(False, False)), 1),
            drop(on(box('spine', [0.12, 0.99, 0.15], [0.12, 0.12, 0.06], mat, mirror=True), WAIST), 2),
            drop(on(box('hips', [0.21, 0.96, -0.02], [0.06, 0.14, 0.12], mat, mirror=True), mix(hips=0.6, spine=0.4)), 2)]


def patches(mat='rgrey', mat2=None):
    """Patches on the trousers: a thigh pocket and a knee patch on each leg."""
    return [drop(box('thigh.L', [0.2, 0.66, 0.0], [0.03, 0.16, 0.13], mat, mirror=True), 1),
            drop(box('shin.L', [0.1, 0.47, 0.1], [0.13, 0.13, 0.03], mat2 or mat, mirror=True), 1)]


def scrap_pack(w=0.32, h=0.42, d=0.2, y0=0.98, mat='rgrey', can='steel'):
    """The pack on the back with a jerrycan strapped to its left side (the side view's)."""
    p = pack(w=w, h=h, d=d, y0=y0, mat=mat)
    zc = -0.115 - d / 2
    p.append(drop(box('chest', [w / 2 + 0.06, y0 + 0.17, zc + 0.01], [0.1, 0.26, 0.17], can), 2))
    return p


def charges(y=1.17, z=0.155, wires=True, far=True):
    """The kamikaze's charges across the belly: red sticks bundled each side of a black detonator, wires looping up."""
    P = [box('chest', [0, y + 0.01, z + 0.02], [0.12, 0.08, 0.04], 'black'),
         drop(box('chest', [0, y + 0.015, z + 0.043], [0.08, 0.03, 0.005], 'red'), 1)]
    P.append(box('chest', [0.1, y, z], [0.06, 0.17, 0.06], 'red', mirror=True))
    P.append(drop(box('chest', [0.17, y, z], [0.06, 0.17, 0.06], 'red', mirror=True), 2))
    if not far: P = [drop(p, min(p.get('lod', 9), 2)) for p in P]
    if not wires: return P
    P += [drop(fbox('chest', [-0.06, y + 0.05, z + 0.03], [-0.14, 1.42, 0.12], 0.015, 0.015, 0.015, 0.015, 'yel'), 1),
          drop(fbox('chest', [0.06, y + 0.05, z + 0.03], [0.15, 1.4, 0.12], 0.015, 0.015, 0.015, 0.015, 'rblue'), 1),
          drop(fbox('chest', [-0.2, y - 0.02, z], [0.2, y - 0.02, z], 0.012, 0.012, 0.012, 0.012, 'red'), 1)]
    return P


def baggy(parts, f=1.12, y_max=0.95, gather=0.3):
    """The raiders' baggy trousers: the thigh and shin rings above `gather` m grow in width and depth by f."""
    for p in parts:
        if p.get('kind') == 'loft' and p.get('mirror') and p['rings'][0][0][0] < 0.15 \
                and any(n.startswith(('thigh', 'shin')) for r in p['rings'] for n in _names(r[3])):
            for r in p['rings']:
                if gather <= r[0][1] < y_max: r[1] *= f; r[2] *= f
    return parts


def fit_broad(parts):
    """A broad man (the machine gunner's): the torso deeper front to back and the legs fuller (soldiers/mg.py's fit)."""
    for p in parts:
        if p.get('kind') != 'loft':
            continue
        if p['n'] == 9 and p['rings'][0][0][1] < 0.9:  # the torso
            for r in p['rings']:
                if r[0][1] >= 0.9:
                    r[2] *= 1.4; r[0][2] += 0.02
        elif p.get('mirror') and p['rings'][0][0][0] < 0.15 and any(n.startswith('thigh') for r in p['rings'] for n in _names(r[3])):
            for r in p['rings']:
                if r[0][1] < 0.95:
                    r[1] *= 1.12; r[2] *= 1.12
    return parts


# ---- The raiders' weapons -------------------------------------------------------------------------------------------
# the old bolt rifle: a long wooden stock and forend, the bolt, a thin barrel
WEAPONS['r_bolt'] = weapon([
    box('gun', [0, 0.06, 0.1], [0.04, 0.06, 0.24], 'gunmetal'),                                       # receiver
    fbox('gun', [0, 0.04, -0.02], [0, 0.02, -0.4], 0.04, 0.08, 0.045, 0.14, 'stock'),                  # stock and wrist
    box('gun', [0, 0.04, 0.42], [0.045, 0.055, 0.42], 'stock'),                                        # forend
    drop(cyl('gun', [0, 0.07, 0.62], [0, 0.07, 0.86], 0.012, 'gunmetal', n=5), 2),                    # barrel
    drop(box('gun', [0.04, 0.09, 0.06], [0.04, 0.015, 0.015], 'gunmetal'), 1),                         # bolt handle
], [0.03, -0.035, 0.4], [0, 0.07, 0.86])

# the kamikaze's dead man's switch: a black box with a red button in the right hand
WEAPONS['r_switch'] = weapon([
    drop(box('gun', [0, 0.0, 0.03], [0.04, 0.09, 0.05], 'black'), 2),
    drop(box('gun', [0, 0.05, 0.03], [0.02, 0.015, 0.02], 'red'), 1),
], [0.0, 0.0, 0.03], [0, 0.05, 0.05])

# the flamethrower: a rusted drum under a long gun body, the nozzle, two grips, the hose
WEAPONS['r_flamer'] = weapon([
    drop(cyl('gun', [0, 0.02, -0.1], [0, 0.02, 0.22], 0.065, 'rust', n=6), 2),                                   # the drum
    drop(box('gun', [0, 0.1, 0.15], [0.05, 0.06, 0.5], 'gunmetal'), 2),                                          # the body
    cyl('gun', [0, 0.1, 0.4], [0, 0.1, 0.62], 0.025, 'gunmetal', n=6),                                  # the barrel
    drop(cyl('gun', [0, 0.1, 0.62], [0, 0.1, 0.7], 0.035, 'rust', n=6), 1),                             # the nozzle
    drop(fbox('gun', [0, -0.07, -0.02], [0, 0.03, 0.0], 0.03, 0.045, 0.032, 0.05, 'black'), 2),        # pistol grip
    drop(fbox('gun', [0, -0.06, 0.32], [0, 0.07, 0.32], 0.03, 0.04, 0.032, 0.045, 'black'), 1),        # front grip
    drop(fbox('gun', [0, -0.04, -0.1], [0, -0.25, -0.2], 0.03, 0.03, 0.03, 0.03, 'rubber'), 1),        # the hose
], [0.02, -0.03, 0.32], [0, 0.1, 0.7])

# the heavy machine gun: a scrap receiver with a carry handle, the jacket, the box under it
WEAPONS['r_mg'] = weapon([
    box('gun', [0, 0.06, 0.12], [0.07, 0.11, 0.44], 'gunmetal'),                                        # receiver
    drop(box('gun', [0, 0.15, 0.14], [0.022, 0.04, 0.18], 'black'), 1),                                 # carry handle
    drop(fbox('gun', [0, -0.07, -0.03], [0, 0.03, 0.0], 0.032, 0.045, 0.034, 0.05, 'black'), 2),        # pistol grip
    drop(fbox('gun', [0, 0.06, -0.1], [0, 0.02, -0.36], 0.05, 0.085, 0.055, 0.13, 'rust'), 2),          # butt
    cyl('gun', [0, 0.06, 0.34], [0, 0.06, 0.6], 0.04, 'rust', n=6),                                     # perforated jacket
    drop(cyl('gun', [0, 0.06, 0.6], [0, 0.06, 0.8], 0.016, 'black', n=5), 2),                           # barrel
    drop(box('gun', [0, -0.1, 0.06], [0.09, 0.13, 0.14], 'rgrey'), 2),                                  # the box
], [0.0, -0.02, 0.4], [0, 0.06, 0.8])

# the rocket launcher: a brown tube, the flared bell behind, the red warhead, two grips and the sight
WEAPONS['r_rpg'] = weapon([
    cyl('gun', [0, 0.12, -0.45], [0, 0.12, 0.42], 0.035, 'rbrown', n=6),                                # the tube
    drop(cyl('gun', [0, 0.12, -0.62], [0, 0.12, -0.45], 0.075, 'gunmetal', n=6, r2=0.04), 1),          # the bell
    drop(cyl('gun', [0, 0.12, 0.42], [0, 0.12, 0.56], 0.04, 'red', n=6, r2=0.075), 2),                           # the warhead
    cyl('gun', [0, 0.12, 0.56], [0, 0.12, 0.76], 0.075, 'red', n=6, r2=0.008),                          # its cone
    drop(fbox('gun', [0, -0.07, -0.02], [0, 0.1, 0.0], 0.03, 0.045, 0.035, 0.06, 'black'), 2),          # pistol grip
    drop(fbox('gun', [0, -0.05, 0.2], [0, 0.1, 0.2], 0.03, 0.04, 0.035, 0.05, 'stock'), 1),            # the front grip
    drop(box('gun', [-0.05, 0.19, 0.05], [0.02, 0.06, 0.06], 'black'), 1),                             # sight
], [0.02, -0.03, 0.2], [0, 0.12, 0.76])
