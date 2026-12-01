# PROTOTYPE - NOT FOR PRODUCTION
# The machine gunner (Mitragliere), references/concepts/mitragliere/mitragliere-v02.webp: a broad man in the olive shirt
# with the sleeves rolled, the steel helmet, two cartridge belts crossed over the chest, a big pack with a bedroll on
# top, the belt-fed machine gun held low at the hip with its ammo box hanging under the receiver.
from soldier_kit import spec, body, belt, hip_pouches, suspenders, pockets, pack, WEAPONS, weapon, box, fbox, cyl, drop

# the gun of the concept: a dark receiver with a carry handle on top, the barrel jacket, the bipod folded, and the
# rust-brown ammo box under the receiver (yellow stripe on its side)
WEAPONS['mg_heavy'] = weapon([
    box('gun', [0, 0.06, 0.12], [0.07, 0.1, 0.44], 'gunmetal'),                                    # receiver
    drop(box('gun', [0, 0.14, 0.14], [0.022, 0.04, 0.18], 'black'), 1),                            # carry handle
    drop(fbox('gun', [0, -0.07, -0.03], [0, 0.03, 0.0], 0.032, 0.045, 0.034, 0.05, 'black'), 2),   # pistol grip
    drop(fbox('gun', [0, 0.06, -0.1], [0, 0.02, -0.42], 0.05, 0.085, 0.055, 0.13, 'black'), 2),    # butt
    cyl('gun', [0, 0.06, 0.34], [0, 0.06, 0.56], 0.036, 'gunmetal', n=6),                          # barrel jacket
    drop(cyl('gun', [0, 0.06, 0.56], [0, 0.06, 0.86], 0.015, 'black', n=5), 2),                    # barrel
    drop(box('gun', [0, -0.1, 0.03], [0.08, 0.12, 0.13], 'rust'), 2),                              # ammo box
    drop(box('gun', [0, -0.1, 0.1], [0.082, 0.03, 0.012], 'yel'), 1),                              # its stripe
    drop(fbox('gun', [0.02, 0.0, 0.62], [0.02, -0.05, 0.44], 0.012, 0.012, 0.012, 0.012, 'black'), 1),  # bipod, folded
    drop(fbox('gun', [-0.02, 0.0, 0.62], [-0.02, -0.05, 0.44], 0.012, 0.012, 0.012, 0.012, 'black'), 1),
], [0.0, -0.02, 0.4], [0, 0.06, 0.86])


def fit(parts):
    """The concept's broad man: the torso deeper front to back (the belly, the chest, the pack's bulk) and the legs
    fuller in the baggy trousers. Changes the body's rings only; no triangles added."""
    for p in parts:
        if p.get('kind') != 'loft':
            continue
        if p['n'] == 9:  # the torso
            for r in p['rings']:
                if r[0][1] >= 0.9:
                    r[2] *= 1.5; r[0][2] += 0.02
        elif p['mat'] == 'uniform2' and p['n'] == 8:  # the trousers
            for r in p['rings']:
                if r[0][1] < 0.95:
                    r[1] *= 1.12; r[2] *= 1.12
    return parts


def ammo_belt(a, b, mat='brass'):
    """A cartridge belt across the chest: a flat band of brass from a shoulder to the opposite hip."""
    return [drop(fbox('chest', a, b, 0.05, 0.03, 0.05, 0.03, mat), 2)]


def shift_z(parts, dz):
    """Moves a list of parts along z (a part's rings, or its at / a / b points)."""
    for p in parts:
        if p.get('kind') == 'loft':
            for r in p['rings']:
                r[0][2] += dz
        if 'at' in p:
            p['at'][2] += dz
        for key in ('a', 'b'):
            if key in p:
                p[key][2] += dz
    return parts


def bedroll(z, mat='canvas'):  # the rolled blanket on top of the pack, its axis across the back, over the pack's top
    return [drop(cyl('chest', [-0.15, 1.47, z], [0.15, 1.47, z], 0.07, mat, n=8), 2)]


# the pack touches the back (the torso's back at about -0.17 m); its roll sits on the top, over the pack's axis
PACK_Z = -0.325
PACK = shift_z(pack(w=0.4, h=0.44, d=0.3, y0=0.98, mat='canvas'), -0.06) + bedroll(PACK_Z)

SPEC = spec('soldier_mg', 'Mitragliere', 'soldier:mg', 'references/concepts/mitragliere/mitragliere-v02.webp', {
    # front: the gun held across the body; its barrel tip beyond the chest is ignored, the ammo box stays
    'front': {'cx': 277, 'top': 34, 'sole': 541, 'x0': 150, 'x1': 510,
              'ignore': [[[388, 200], [510, 200], [510, 312], [388, 312]]]},
    # side: the gun and its box forward of the body; the side figure is shorter in pixels than the front (the boots
    # end at 408 here, 541 in the front), so the side is measured as drawn
    'side': {'cx': 688, 'top': 35, 'sole': 408, 'x0': 576, 'x1': 860,
             'ignore': [[[740, 150], [860, 150], [860, 262], [740, 262]]]},
    # back: the gun's butt and receiver off the left arm
    'back': {'cx': 1117, 'top': 34, 'sole': 541, 'x0': 906, 'x1': 1244,
             'ignore': [[[905, 225], [1050, 225], [1050, 278], [905, 278]]]},
}, 'mg_heavy', fit(body(k=1.1)) + belt(1.1) + [drop(p, 2) for p in hip_pouches(1.1)] + suspenders(1.1) + pockets(1.1)
    + ammo_belt([-0.2, 1.44, 0.23], [0.18, 0.99, 0.23]) + ammo_belt([0.2, 1.44, 0.23], [-0.18, 0.99, 0.23])
    + PACK, budget=1500, stance=dict(arm=22, elbow=35, leg=8, foot=-5))
