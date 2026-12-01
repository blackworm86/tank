# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, Contratti: Soldati): writes the soldiers' specs.
#   python tools/asset-pipeline/soldier_specs.py
# A soldier is the shared skeleton (tools/asset-pipeline/soldier.py, the bone names of the contract) dressed in a skin
# lofted from sections measured on the concept (loft: rings with weights blended across the joints) and in rigid kit
# parts, each bound whole to one bone or to a blend of bones (wt). The spec lists
# the parts in the game's frame (metres, y up, the figure facing +z, his left on +x), in the rest pose: standing,
# arms hanging. The weapon's parts are in the gun's own frame (origin in the middle of the pistol grip, +z to the
# muzzle, +y up) and go on hand.R: soldier.py puts the gun in the hand.
#
# Part kinds: loft (rings: centre, w, d, weights; n sides, sq squareness, mats per segment, caps), box (at, size, rot), fbox (a tapered box from section a to section b: wa x da at a, wb x db at b),
# cyl (a to b, radius r, r2 at b, n sides), dome (a helmet: base at, radius r, height h, n sides).
# mirror: also on the other side (x and the bone's .L/.R swapped).
import os, json

HERE = os.path.dirname(os.path.abspath(__file__))
SPECS = os.path.abspath(os.path.join(HERE, '..', '..', 'prototypes', 'rustline-commander', 'assets', 'specs'))


def box(bone, at, size, mat, rot=None, mirror=False): return dict(kind='box', bone=bone, at=at, size=size, mat=mat, rot=rot or [0, 0, 0], mirror=mirror)
def fbox(bone, a, b, wa, da, wb, db, mat, mirror=False): return dict(kind='fbox', bone=bone, a=a, b=b, wa=wa, da=da, wb=wb, db=db, mat=mat, mirror=mirror)
def cyl(bone, a, b, r, mat, n=6, r2=None, mirror=False): return dict(kind='cyl', bone=bone, a=a, b=b, r=r, r2=r if r2 is None else r2, n=n, mat=mat, mirror=mirror)
def dome(bone, at, r, h, mat, n=8): return dict(kind='dome', bone=bone, at=at, r=r, h=h, n=n, mat=mat)


def loft(rings, mat, n=8, sq=0.6, mats=None, caps=(True, True), mirror=False, cap2=False):
    """rings: (centre, w, d, weights) from one end to the other; weights a bone or {bone: w}."""
    return dict(kind='loft', rings=[[list(c), w, d, wt] for c, w, d, wt in rings], mat=mat, n=n, sq=sq, mats=mats, caps=list(caps), mirror=mirror, cap2=cap2)


def mix(**w): return {k.replace('_L', '.L').replace('_R', '.R'): v for k, v in w.items()}


def on(part, wt): part['wt'] = wt; return part


def drop(part, level): part['lod'] = level; return part        # left out of LOD level and above (soldier.py lod_parts)


# The body, measured on the concept (fuciliere-v02, concept_measure.py's profiles): sections lofted along the bones,
# one skin, the weights blended across hips, waist, shoulders, elbows, wrists, knees and ankles. Olive shirt with the
# sleeves rolled above the elbow and the hem over the hips, trousers bloused into muddy boots, the steel helmet.
WAIST = mix(hips=0.3, spine=0.7)
BODY = [
    # torso: crotch, the shirt's hem, belly, chest, shoulders, collar
    loft([((0, 0.83, -0.01), 0.3, 0.2, 'hips'), ((0, 0.88, -0.02), 0.37, 0.25, 'hips'), ((0, 0.885, -0.02), 0.395, 0.27, 'hips'),
          ((0, 0.98, -0.01), 0.38, 0.255, mix(hips=0.75, spine=0.25)), ((0, 1.08, 0.0), 0.39, 0.235, mix(hips=0.25, spine=0.75)),
          ((0, 1.19, 0.0), 0.415, 0.245, mix(spine=0.5, chest=0.5)), ((0, 1.3, 0.0), 0.43, 0.25, 'chest'),
          ((0, 1.38, -0.005), 0.4, 0.24, 'chest'), ((0, 1.44, -0.01), 0.3, 0.2, mix(chest=0.85, neck=0.15)),
          ((0, 1.49, 0.0), 0.2, 0.17, mix(chest=0.4, neck=0.6))],
         'uniform', n=9, sq=0.8, mats=['uniform2', 'uniform2'] + ['uniform'] * 7, caps=(True, False)),
    # head: neck, jaw, cheeks, brow (the helmet covers the top), nose, ears
    loft([((0, 1.45, 0.0), 0.12, 0.12, 'neck'), ((0, 1.52, 0.01), 0.125, 0.13, mix(neck=0.5, head=0.5)),
          ((0, 1.545, 0.035), 0.13, 0.165, 'head'), ((0, 1.6, 0.025), 0.155, 0.2, 'head'), ((0, 1.66, 0.01), 0.155, 0.2, 'head'),
          ((0, 1.71, 0.0), 0.13, 0.16, 'head')], 'skin', n=8, sq=0.7, caps=(False, True)),
    drop(box('head', [0, 1.6, 0.125], [0.03, 0.045, 0.035], 'skin'), 2),
    drop(box('head', [0.078, 1.6, -0.005], [0.02, 0.05, 0.035], 'skin', mirror=True), 1),
    # the steel helmet: the flared rim, the dome; the chin straps
    loft([((0, 1.595, 0.005), 0.275, 0.295, 'head'), ((0, 1.62, 0.005), 0.25, 0.275, 'head'),
          ((0, 1.69, 0.005), 0.25, 0.275, 'head'), ((0, 1.75, 0.005), 0.21, 0.235, 'head'), ((0, 1.785, 0.005), 0.13, 0.15, 'head'),
          ((0, 1.8, 0.005), 0.04, 0.045, 'head')], 'helmet', n=10, sq=0.85),
    drop(fbox('head', [0.118, 1.62, 0.0], [0.062, 1.53, 0.05], 0.012, 0.02, 0.012, 0.02, 'webbing', mirror=True), 1),
    # arms (left; the right mirrored): the sleeve, the roll above the elbow, the bare forearm; the hand and thumb
    loft([((0.165, 1.42, -0.005), 0.11, 0.14, mix(chest=0.6, upperarm_L=0.4)), ((0.19, 1.38, 0.0), 0.112, 0.13, mix(chest=0.2, upperarm_L=0.8)),
          ((0.212, 1.28, 0.0), 0.135, 0.13, 'upperarm.L'), ((0.22, 1.19, 0.0), 0.13, 0.125, 'upperarm.L'),
          ((0.222, 1.178, 0.0), 0.145, 0.14, 'upperarm.L'), ((0.225, 1.135, 0.0), 0.142, 0.138, mix(upperarm_L=0.6, forearm_L=0.4)),
          ((0.226, 1.13, 0.0), 0.1, 0.1, mix(upperarm_L=0.5, forearm_L=0.5)), ((0.232, 1.04, 0.0), 0.098, 0.098, 'forearm.L'),
          ((0.242, 0.875, 0.0), 0.066, 0.07, mix(forearm_L=0.75, hand_L=0.25))],
         'uniform', n=6, sq=0.85, mats=['uniform'] * 3 + ['uniform2', 'uniform2', 'skin', 'skin', 'skin'], caps=(False, False), mirror=True, cap2=True),
    drop(loft([((0.243, 0.875, 0.0), 0.05, 0.075, 'hand.L'), ((0.247, 0.82, 0.003), 0.045, 0.1, 'hand.L'),
          ((0.25, 0.765, 0.005), 0.04, 0.09, 'hand.L'), ((0.252, 0.725, 0.01), 0.03, 0.065, 'hand.L')], 'skin', n=5, sq=0.75, caps=(False, True), mirror=True), 2),
    drop(box('hand.L', [0.236, 0.83, 0.05], [0.025, 0.055, 0.025], 'skin', mirror=True), 1),
    # legs (left; the right mirrored): thigh, knee, shin, the trousers bloused and muddy over the boot
    loft([((0.095, 0.93, 0.0), 0.2, 0.22, mix(hips=0.4, thigh_L=0.6)), ((0.1, 0.8, 0.0), 0.2, 0.21, 'thigh.L'),
          ((0.1, 0.62, 0.0), 0.19, 0.195, 'thigh.L'), ((0.1, 0.535, 0.006), 0.17, 0.18, mix(thigh_L=0.7, shin_L=0.3)),
          ((0.1, 0.475, 0.012), 0.16, 0.18, mix(thigh_L=0.3, shin_L=0.7)), ((0.1, 0.33, -0.025), 0.175, 0.2, 'shin.L'),
          ((0.1, 0.26, -0.03), 0.165, 0.185, 'shin.L'), ((0.1, 0.245, -0.03), 0.115, 0.125, 'shin.L')],
         'uniform2', n=8, sq=0.8, mats=['uniform2'] * 4 + ['mud'] * 3, caps=(False, False), mirror=True, cap2=True),
    drop(box('thigh.L', [0.196, 0.68, 0.0], [0.03, 0.15, 0.12], 'uniform2', mirror=True), 1),
    # boots: the shaft, then the foot from heel to toe
    loft([((0.1, 0.27, -0.03), 0.118, 0.135, 'shin.L'), ((0.1, 0.15, -0.035), 0.115, 0.14, mix(shin_L=0.6, foot_L=0.4)),
          ((0.1, 0.09, -0.03), 0.118, 0.16, mix(shin_L=0.2, foot_L=0.8))], 'boot', n=6, sq=0.7, caps=(False, True), mirror=True),
    loft([((0.1, 0.065, -0.115), 0.11, 0.13, 'foot.L'), ((0.1, 0.06, 0.0), 0.12, 0.12, 'foot.L'),
          ((0.1, 0.045, 0.1), 0.115, 0.09, 'foot.L'), ((0.1, 0.035, 0.155), 0.095, 0.06, 'foot.L')], 'boot', n=6, sq=0.7, mirror=True),
]

# The kit: the belt high on the waist with the buckle, two double magazine pouches in front, a pouch on each hip
# behind, the suspenders, the rifle's sling across the chest, the shirt's pockets, the pack high on the back.
KIT = [
    drop(loft([((0, 1.06, 0.0), 0.39, 0.255, WAIST), ((0, 1.115, 0.0), 0.39, 0.255, WAIST)], 'webbing', n=9, sq=0.8, caps=(False, False)), 1),
    drop(on(box('spine', [0, 1.087, 0.132], [0.05, 0.045, 0.02], 'gunmetal'), WAIST), 1),
    drop(on(box('spine', [0.13, 1.07, 0.142], [0.165, 0.14, 0.065], 'webbing', mirror=True), WAIST), 2),
    drop(on(box('spine', [0.13, 1.14, 0.144], [0.172, 0.045, 0.072], 'webbing', mirror=True), WAIST), 1),
    drop(on(box('hips', [0.185, 0.97, -0.11], [0.08, 0.12, 0.12], 'webbing', mirror=True), mix(hips=0.6, spine=0.4)), 1),
    drop(fbox('chest', [0.105, 1.115, 0.125], [0.12, 1.445, 0.085], 0.045, 0.014, 0.045, 0.014, 'webbing', mirror=True), 2),
    drop(fbox('chest', [0.12, 1.445, 0.085], [0.12, 1.45, -0.095], 0.045, 0.014, 0.045, 0.014, 'webbing', mirror=True), 1),
    drop(fbox('chest', [-0.15, 1.09, 0.138], [0.13, 1.445, 0.096], 0.03, 0.012, 0.03, 0.012, 'webbing'), 1),
    drop(box('chest', [0.1, 1.31, 0.127], [0.1, 0.11, 0.012], 'uniform2', mirror=True), 1),
    loft([((0, 1.04, -0.185), 0.22, 0.1, 'chest'), ((0, 1.13, -0.2), 0.27, 0.17, 'chest'),
          ((0, 1.38, -0.2), 0.27, 0.17, 'chest'), ((0, 1.47, -0.185), 0.24, 0.13, 'chest')], 'webbing', n=6, sq=0.5),
    drop(box('chest', [0, 1.425, -0.2], [0.28, 0.06, 0.185], 'webbing'), 1),
    drop(box('chest', [0, 1.08, -0.26], [0.2, 0.1, 0.05], 'webbing'), 1),
]

# The AK of the concept, in the gun's frame (origin: the middle of the pistol grip; +z the muzzle, +y up).
GUN = [
    box('gun', [0, 0.065, 0.11], [0.045, 0.075, 0.32], 'gunmetal'),                         # receiver
    drop(fbox('gun', [0, -0.065, -0.03], [0, 0.03, 0.0], 0.03, 0.045, 0.032, 0.05, 'stock'), 2),      # pistol grip
    fbox('gun', [0, 0.06, -0.04], [0, 0.0, -0.37], 0.04, 0.06, 0.045, 0.13, 'stock'),        # the wooden stock
    drop(box('gun', [0, 0.05, 0.37], [0.05, 0.06, 0.2], 'stock'), 2),                                  # lower handguard
    drop(box('gun', [0, 0.095, 0.34], [0.038, 0.03, 0.15], 'stock'), 1),                               # upper handguard
    drop(cyl('gun', [0, 0.07, 0.46], [0, 0.07, 0.68], 0.012, 'gunmetal', n=5), 2),                    # barrel
    drop(box('gun', [0, 0.1, 0.6], [0.015, 0.045, 0.02], 'gunmetal'), 1),                              # front sight
    drop(fbox('gun', [0, 0.03, 0.17], [0, -0.08, 0.19], 0.028, 0.065, 0.028, 0.07, 'rust'), 2),       # magazine, curved in two
    drop(fbox('gun', [0, -0.075, 0.19], [0, -0.17, 0.245], 0.028, 0.07, 0.028, 0.065, 'rust'), 1),
    drop(cyl('gun', [0, 0.07, 0.68], [0, 0.07, 0.72], 0.017, 'gunmetal', n=5), 1),                    # muzzle brake
]

SPEC = {
    'id': 'soldier_rifle',
    'family': 'soldier',
    'status': 'abbozzo',
    'use': ['soldier:rifle'],
    'name': 'Fuciliere',
    'budget': 1500,
    'height': 1.8,
    'concept': 'references/concepts/fuciliere/fuciliere-v02.png',
    'weapon': 'ak',
    # where the turnaround's views sit in the concept (pixels; concept_measure.py): the centre column, the helmet's
    # top, the sole, the columns of the view, and what to leave out of the comparison (the rifle, held or slung)
    'concept_views': {
        'front': {'cx': 209, 'top': 105, 'sole': 662, 'x0': 30, 'x1': 372,
                  'ignore': [[[100, 330], [146, 330], [142, 420], [98, 548], [56, 548], [60, 500]], [[343, 200], [372, 200], [372, 335], [343, 335]]]},
        'side': {'cx': 455, 'top': 107, 'sole': 662, 'x0': 366, 'x1': 520},
        'back': {'cx': 676, 'top': 107, 'sole': 664, 'x0': 520, 'x1': 860,
                 'ignore': [[[585, 195], [632, 188], [852, 522], [814, 548]], [[770, 590], [860, 590], [860, 700], [770, 700]], [[646, 596], [713, 596], [713, 668], [646, 668]]]},
    },
    'parts': BODY + KIT + GUN,
}

if __name__ == '__main__':
    p = os.path.join(SPECS, SPEC['id'] + '.json')
    json.dump(SPEC, open(p, 'w', encoding='utf-8'), indent=1)
    print('wrote', p, len(SPEC['parts']), 'parts')
