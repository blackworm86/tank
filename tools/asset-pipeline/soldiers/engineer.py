# PROTOTYPE - NOT FOR PRODUCTION
# The engineer (Geniere), concept references/concepts/geniere/geniere-v03.webp: a yellow steel helmet, rolled shirt
# sleeves, a box-shaped pack high on the back with a rope lashing, a carbine across the chest, a belt with a gas
# bottle and a cutting torch on the right hip. The body and the kit are soldier_kit.py's defaults.
from soldier_kit import spec, body, belt, hip_pouches, suspenders, sling, pockets, pack, drop, box, cyl, mix, on, WAIST

PACK_D = 0.24  # the box pack's depth (the concept's pack is deep: it reads in the side view)


def widen(parts):
    """The concept's man is broader than body(): a deeper chest and thicker arms. The torso's rings (the 9-sided loft)
    and the arms' (the mirrored lofts out past x 0.15) are scaled about their centres; the weights stay."""
    out = []
    for p in parts:
        if p['kind'] == 'loft' and p.get('n') == 9:                     # the torso
            q = dict(p); q['rings'] = [[c, w * 1.05, d * 1.18, wt] for c, w, d, wt in p['rings']]; out.append(q)
        elif p['kind'] == 'loft' and p.get('mirror') and any(abs(c[0]) > 0.15 for c, _, _, _ in p['rings']):
            # the concept's arms hang further out than body()'s: the rings move 5 cm outward (the mirror does the other side)
            q = dict(p); q['rings'] = [[[c[0] + (0.05 if c[0] > 0 else -0.05), c[1], c[2]], w * 1.12, d * 1.12, wt]
                                       for c, w, d, wt in p['rings']]; out.append(q)
        elif p['kind'] == 'box' and str(p.get('bone', '')).startswith('hand') and p.get('mirror') and p['at'][0] > 0.15:
            q = dict(p); q['at'] = [p['at'][0] + 0.05, p['at'][1], p['at'][2]]; out.append(q)   # the thumb moves with the hand
        else:
            out.append(p)
    return out


# the carbine with a four-sided handguard (the shared one has six: its 24 triangles are the LOD2 budget's edge)
from soldier_kit import WEAPONS, weapon
WEAPONS['carbine_eng'] = weapon([dict(p, n=4) if p['kind'] == 'cyl' and p['mat'] == 'gunmetal' and p['n'] == 6 else p
                                 for p in WEAPONS['carbine']['parts']],
                                WEAPONS['carbine']['grip_l'], WEAPONS['carbine']['muzzle'])


def box_pack():
    """The rifleman's pack with a four-sided loft: square-cornered, the concept's box, and fewer triangles at LOD2."""
    P = pack(w=0.3, h=0.36, d=PACK_D, y0=1.0)
    P[0]['n'] = 4; P[0]['sq'] = 0.5
    return P


# the rope lashing on the back of the box pack, two straps over the flap (the back face sits at -0.115 - PACK_D)
BACK = -0.115 - PACK_D - 0.01
LASHING = [drop(box('chest', [0, 1.27, BACK], [0.31, 0.012, 0.012], 'rope'), 2),
           drop(box('chest', [0, 1.13, BACK], [0.31, 0.012, 0.012], 'rope'), 2)]

# the gas bottle in a webbing holder on the right hip, behind the belt: the holder is bound to the hips, the bottle stands
# in it. One shape, no loose handle (the torch's hose and head read as sticks at this size)
TORCH = [drop(on(box('hips', [-0.215, 0.95, -0.035], [0.075, 0.16, 0.085], 'webbing'), mix(hips=0.6, spine=0.4)), 1),
         drop(on(cyl('hips', [-0.215, 0.9, -0.035], [-0.215, 1.0, -0.035], 0.03, 'gunmetal', n=6), mix(hips=0.6, spine=0.4)), 2)]

SPEC = spec('soldier_engineer', 'Geniere', 'soldier:engineer', 'references/concepts/geniere/geniere-v03.webp', {
    'front': {'cx': 276, 'top': 38, 'sole': 681, 'x0': 37, 'x1': 517,
              'ignore': [[[160, 250], [425, 250], [425, 350], [160, 350]]]},
    'side': {'cx': 676, 'top': 40, 'sole': 683, 'x0': 532, 'x1': 816,
             'ignore': [[[700, 280], [812, 280], [812, 412], [700, 412]], [[598, 400], [630, 400], [630, 530], [598, 530]]]},
    'back': {'cx': 1150, 'top': 39, 'sole': 620, 'x0': 940, 'x1': 1368,
             'ignore': [[[1020, 180], [1260, 180], [1260, 340], [1020, 340]], [[830, 350], [1078, 350], [1078, 760], [830, 760]]]},
}, 'carbine_eng', widen(body(k=1.1, helmet='helmet_y', sleeves='rolled', head='helmet', shirt='uniform', trousers='uniform2'))
   + belt() + hip_pouches() + suspenders() + sling() + pockets() + box_pack() + LASHING + TORCH)
