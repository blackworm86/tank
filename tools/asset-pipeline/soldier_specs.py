# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, Contratti: Soldati): writes the soldiers' specs.
#   python tools/asset-pipeline/soldier_specs.py
# A soldier is the shared skeleton (tools/asset-pipeline/soldier.py, the bone names of the contract) dressed in rigid
# parts, each part bound whole to one bone: the low-poly figure of the concepts, no weight painting. The spec lists
# the parts in the game's frame (metres, y up, the figure facing +z, his left on +x), in the rest pose: standing,
# arms hanging. The weapon's parts are in the gun's own frame (origin in the middle of the pistol grip, +z to the
# muzzle, +y up) and go on hand.R: soldier.py puts the gun in the hand.
#
# Part kinds: box (at, size, rot), fbox (a tapered box from section a to section b: wa x da at a, wb x db at b),
# cyl (a to b, radius r, r2 at b, n sides), dome (a helmet: base at, radius r, height h, n sides).
# mirror: also on the other side (x and the bone's .L/.R swapped).
import os, json

HERE = os.path.dirname(os.path.abspath(__file__))
SPECS = os.path.abspath(os.path.join(HERE, '..', '..', 'prototypes', 'rustline-commander', 'assets', 'specs'))


def box(bone, at, size, mat, rot=None, mirror=False): return dict(kind='box', bone=bone, at=at, size=size, mat=mat, rot=rot or [0, 0, 0], mirror=mirror)
def fbox(bone, a, b, wa, da, wb, db, mat, mirror=False): return dict(kind='fbox', bone=bone, a=a, b=b, wa=wa, da=da, wb=wb, db=db, mat=mat, mirror=mirror)
def cyl(bone, a, b, r, mat, n=6, r2=None, mirror=False): return dict(kind='cyl', bone=bone, a=a, b=b, r=r, r2=r if r2 is None else r2, n=n, mat=mat, mirror=mirror)
def dome(bone, at, r, h, mat, n=8): return dict(kind='dome', bone=bone, at=at, r=r, h=h, n=n, mat=mat)


# The body (concept fuciliere-v02: olive shirt with the sleeves rolled, webbing with four pouches at the belt, a
# pack, trousers bloused into muddy boots, a steel helmet, the AK with a wooden stock).
BODY = [
    # hips: the seat of the trousers, the belt, a canteen on the right hip
    fbox('hips', [0, 0.84, 0], [0, 1.0, 0], 0.33, 0.21, 0.32, 0.2, 'uniform2'),
    box('hips', [0, 0.985, 0.0], [0.35, 0.06, 0.225], 'webbing'),
    box('hips', [-0.19, 0.93, -0.06], [0.06, 0.13, 0.09], 'webbing'),
    # spine: the belly, two double pouches on the belt in front
    fbox('spine', [0, 1.0, 0], [0, 1.22, 0], 0.31, 0.19, 0.35, 0.21, 'uniform'),
    box('spine', [0.1, 1.07, 0.115], [0.13, 0.1, 0.06], 'webbing', mirror=True),
    # chest: the shirt, the suspenders, the pack on the back with its flap
    fbox('chest', [0, 1.2, 0], [0, 1.45, 0], 0.36, 0.21, 0.42, 0.22, 'uniform'),
    box('chest', [0.105, 1.32, 0.105], [0.04, 0.26, 0.02], 'webbing', mirror=True),
    box('chest', [0, 1.27, -0.19], [0.3, 0.32, 0.15], 'uniform2'),
    box('chest', [0, 1.39, -0.2], [0.31, 0.09, 0.165], 'webbing'),
    # neck and head: a narrower jaw, the nose, the steel helmet with its brim
    box('neck', [0, 1.505, 0], [0.11, 0.11, 0.11], 'skin'),
    fbox('head', [0, 1.555, 0.005], [0, 1.74, 0.0], 0.13, 0.16, 0.165, 0.2, 'skin'),
    box('head', [0, 1.635, 0.1], [0.03, 0.045, 0.03], 'skin'),
    dome('head', [0, 1.68, -0.005], 0.14, 0.115, 'helmet'),
    cyl('head', [0, 1.675, -0.005], [0, 1.695, -0.005], 0.152, 'helmet', n=8),
    # arms (left; the right one mirrored): the sleeve, the roll at the elbow, the bare forearm, the hand
    fbox('upperarm.L', [0.2, 1.44, 0], [0.225, 1.13, 0], 0.11, 0.11, 0.09, 0.09, 'uniform', mirror=True),
    fbox('forearm.L', [0.225, 1.14, 0], [0.228, 1.08, 0], 0.1, 0.1, 0.095, 0.095, 'uniform2', mirror=True),
    fbox('forearm.L', [0.228, 1.09, 0], [0.245, 0.855, 0], 0.075, 0.08, 0.055, 0.06, 'skin', mirror=True),
    fbox('hand.L', [0.245, 0.865, 0], [0.25, 0.77, 0.0], 0.045, 0.085, 0.035, 0.08, 'skin', mirror=True),
    # legs: the thigh with its cargo pocket, the shin, the trousers bloused and muddy, the boot
    fbox('thigh.L', [0.1, 0.93, 0], [0.1, 0.5, 0.01], 0.17, 0.19, 0.13, 0.14, 'uniform2', mirror=True),
    box('thigh.L', [0.18, 0.68, 0.0], [0.04, 0.14, 0.12], 'uniform', mirror=True),
    fbox('shin.L', [0.1, 0.51, 0.01], [0.1, 0.22, -0.01], 0.13, 0.14, 0.11, 0.12, 'uniform2', mirror=True),
    fbox('shin.L', [0.1, 0.26, -0.01], [0.1, 0.16, -0.01], 0.125, 0.135, 0.12, 0.13, 'mud', mirror=True),
    fbox('foot.L', [0.1, 0.19, -0.01], [0.1, 0.09, 0.0], 0.11, 0.125, 0.115, 0.13, 'boot', mirror=True),
    box('foot.L', [0.1, 0.05, 0.05], [0.115, 0.1, 0.28], 'boot', mirror=True),
]

# The AK of the concept, in the gun's frame (origin: the middle of the pistol grip; +z the muzzle, +y up).
GUN = [
    box('gun', [0, 0.065, 0.11], [0.045, 0.075, 0.32], 'gunmetal'),                         # receiver
    fbox('gun', [0, -0.065, -0.03], [0, 0.03, 0.0], 0.03, 0.045, 0.032, 0.05, 'stock'),      # pistol grip
    fbox('gun', [0, 0.06, -0.04], [0, 0.0, -0.37], 0.04, 0.06, 0.045, 0.13, 'stock'),        # the wooden stock
    box('gun', [0, 0.05, 0.37], [0.05, 0.06, 0.2], 'stock'),                                  # lower handguard
    box('gun', [0, 0.095, 0.34], [0.038, 0.03, 0.15], 'stock'),                               # upper handguard
    cyl('gun', [0, 0.07, 0.46], [0, 0.07, 0.68], 0.012, 'gunmetal', n=5),                    # barrel
    box('gun', [0, 0.1, 0.6], [0.015, 0.045, 0.02], 'gunmetal'),                              # front sight
    fbox('gun', [0, 0.03, 0.17], [0, -0.08, 0.19], 0.028, 0.065, 0.028, 0.07, 'rust'),       # magazine, curved in two
    fbox('gun', [0, -0.075, 0.19], [0, -0.17, 0.245], 0.028, 0.07, 0.028, 0.065, 'rust'),
    cyl('gun', [0, 0.07, 0.68], [0, 0.07, 0.72], 0.017, 'gunmetal', n=5),                    # muzzle brake
]

SPEC = {
    'id': 'soldier_rifle',
    'family': 'soldier',
    'status': 'abbozzo',
    'use': ['soldier:rifle'],
    'name': 'Fuciliere',
    'budget': 600,
    'height': 1.8,
    'concept': 'references/concepts/fuciliere/fuciliere-v02.png',
    'weapon': 'ak',
    'parts': BODY + GUN,
}

if __name__ == '__main__':
    p = os.path.join(SPECS, SPEC['id'] + '.json')
    json.dump(SPEC, open(p, 'w', encoding='utf-8'), indent=1)
    print('wrote', p, len(SPEC['parts']), 'parts')
