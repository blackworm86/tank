# PROTOTYPE - NOT FOR PRODUCTION
# The anti-tank man (Anticarro), references/concepts/anticarro/anticarro-v02.webp: an older man with the steel helmet and
# stubble, the sleeves rolled, the webbing with two pouches at the belt and two behind the hips, the H harness, the
# breast pockets, two rockets in their tubes on the back (each with a hazard band), and the launcher across the front.
# The concept's tube is fatter than soldier_kit's 'launcher', so it has its own (launcher_at).
from soldier_kit import spec, body, belt, mag_pouches, hip_pouches, suspenders, pockets, pack, cyl, box, fbox, drop, weapon, WEAPONS, loft, mix, headgear

WEAPONS['launcher_at'] = weapon([
    cyl('gun', [0, 0.14, -0.5], [0, 0.14, 0.62], 0.065, 'gunmetal', n=5),                          # the tube
    drop(cyl('gun', [0, 0.14, 0.62], [0, 0.14, 0.72], 0.072, 'black', n=6), 2),                    # muzzle ring
    drop(cyl('gun', [0, 0.14, -0.62], [0, 0.14, -0.5], 0.085, 'rust', n=6, r2=0.065), 1),          # the rear bell
    drop(cyl('gun', [0, 0.14, 0.1], [0, 0.14, 0.16], 0.07, 'rust', n=6), 1),                       # a rusted band
    drop(fbox('gun', [0, -0.07, -0.02], [0, 0.1, 0.0], 0.03, 0.045, 0.035, 0.06, 'black'), 2),      # pistol grip
    drop(fbox('gun', [0, -0.05, 0.27], [0, 0.1, 0.27], 0.03, 0.04, 0.035, 0.05, 'black'), 1),      # the front grip
], [0.02, -0.03, 0.27], [0, 0.14, 0.72])


def vest():
    """The webbing pack on the back; its shell is left out of LOD2 (the rockets carry the silhouette there)."""
    p = pack(w=0.33, h=0.42, d=0.16, y0=0.98)
    p[0] = drop(p[0], 2)
    return p


def rocket(x):
    """One rocket in its tube on the back: a flared tail, the tube, the hazard band, the nose."""
    z = -0.2
    # the concept's rocket: a fin base, a thin tail tube, the warhead widening to an ovoid, a cone tip; the hazard band
    # is one yellow segment of the loft (no extra triangles)
    rings = [((x, 0.82, z), 0.1, 0.1, 'chest'), ((x, 0.9, z), 0.065, 0.065, 'chest'),
             ((x, 1.36, z), 0.06, 0.06, 'chest'), ((x, 1.44, z), 0.11, 0.11, 'chest'), ((x, 1.55, z), 0.10, 0.10, 'chest'),
             ((x, 1.66, z), 0.03, 0.03, 'chest')]
    return [loft(rings, 'gunmetal', n=4, sq=0.5, mats=['rust', 'gunmetal', 'yel', 'gunmetal', 'gunmetal'], caps=(False, True))]


def body_at(k=1.0, armx=1.22, sleeves='rolled', head='helmet', helmet='steel', shirt='uniform', trousers='uniform2', mud='mud', face=True):
    """body() from soldier_kit.py, copied here: the arms hang further out (armx on their x, the concept's elbows and hands
    sit about 0.1 m wider than the shared body's), the rest the same."""
    a = k
    ka = 1 + (k - 1) * 0.8
    P = [
        loft([((0, 0.83, -0.01), 0.3 * k, 0.2, 'hips'), ((0, 0.88, -0.02), 0.37 * k, 0.25, 'hips'), ((0, 0.885, -0.02), 0.395 * k, 0.27, 'hips'),
              ((0, 0.98, -0.01), 0.38 * k, 0.255 * a ** 0.5, mix(hips=0.75, spine=0.25)), ((0, 1.08, 0.0), 0.39 * k, 0.235 * a ** 0.5, mix(hips=0.25, spine=0.75)),
              ((0, 1.19, 0.0), 0.415 * k, 0.245 * a ** 0.5, mix(spine=0.5, chest=0.5)), ((0, 1.3, 0.0), 0.43 * k, 0.25 * a ** 0.5, 'chest'),
              ((0, 1.38, -0.005), 0.4 * k, 0.24 * a ** 0.5, 'chest'), ((0, 1.44, -0.01), 0.3 * k, 0.2, mix(chest=0.85, neck=0.15)),
              ((0, 1.49, 0.0), 0.2, 0.17, mix(chest=0.4, neck=0.6))],
             shirt, n=9, sq=0.8, mats=[trousers, trousers] + [shirt] * 7, caps=(True, False)),
    ]
    if face:
        P += [
            loft([((0, 1.45, 0.0), 0.12, 0.12, 'neck'), ((0, 1.52, 0.01), 0.125, 0.13, mix(neck=0.5, head=0.5)),
                  ((0, 1.545, 0.035), 0.13, 0.165, 'head'), ((0, 1.6, 0.025), 0.155, 0.2, 'head'), ((0, 1.66, 0.01), 0.155, 0.2, 'head'),
                  ((0, 1.71, 0.0), 0.13, 0.16, 'head')], 'skin', n=8, sq=0.7, caps=(False, True)),
            drop(box('head', [0, 1.6, 0.125], [0.03, 0.045, 0.035], 'skin'), 2),
            drop(box('head', [0.078, 1.6, -0.005], [0.02, 0.05, 0.035], 'skin', mirror=True), 1),
        ]
    P += headgear(head, helmet)
    sx = lambda c: (c[0] * armx, c[1], c[2])
    if sleeves == 'rolled':
        arm = [((0.165, 1.42, -0.005), 0.11, 0.14, mix(chest=0.6, upperarm_L=0.4)), ((0.19, 1.38, 0.0), 0.112, 0.13, mix(chest=0.2, upperarm_L=0.8)),
               ((0.212, 1.28, 0.0), 0.135, 0.13, 'upperarm.L'), ((0.22, 1.19, 0.0), 0.13, 0.125, 'upperarm.L'),
               ((0.222, 1.178, 0.0), 0.145, 0.14, 'upperarm.L'), ((0.225, 1.135, 0.0), 0.142, 0.138, mix(upperarm_L=0.6, forearm_L=0.4)),
               ((0.226, 1.13, 0.0), 0.1, 0.1, mix(upperarm_L=0.5, forearm_L=0.5)), ((0.232, 1.04, 0.0), 0.098, 0.098, 'forearm.L'),
               ((0.242, 0.875, 0.0), 0.066, 0.07, mix(forearm_L=0.75, hand_L=0.25))]
        mats = [shirt] * 3 + [trousers, trousers, 'skin', 'skin', 'skin']
    else:
        arm = [((0.165, 1.42, -0.005), 0.11, 0.14, mix(chest=0.6, upperarm_L=0.4)), ((0.19, 1.38, 0.0), 0.112, 0.13, mix(chest=0.2, upperarm_L=0.8)),
               ((0.212, 1.28, 0.0), 0.135, 0.13, 'upperarm.L'), ((0.222, 1.17, 0.0), 0.128, 0.125, mix(upperarm_L=0.7, forearm_L=0.3)),
               ((0.226, 1.12, 0.0), 0.118, 0.118, mix(upperarm_L=0.4, forearm_L=0.6)), ((0.233, 1.02, 0.0), 0.112, 0.11, 'forearm.L'),
               ((0.24, 0.9, 0.0), 0.095, 0.095, mix(forearm_L=0.85, hand_L=0.15)), ((0.241, 0.885, 0.0), 0.064, 0.068, mix(forearm_L=0.75, hand_L=0.25)),
               ((0.242, 0.875, 0.0), 0.066, 0.07, mix(forearm_L=0.75, hand_L=0.25))]
        mats = [shirt] * 6 + ['skin', 'skin']
    P += [
        loft([(sx(c), w * ka, d * ka, wt) for c, w, d, wt in arm], shirt, n=6, sq=0.85, mats=mats, caps=(False, False), mirror=True, cap2=True),
        drop(loft([(sx(c), w, d, wt) for c, w, d, wt in [((0.243, 0.875, 0.0), 0.05, 0.075, 'hand.L'), ((0.247, 0.82, 0.003), 0.045, 0.1, 'hand.L'),
              ((0.25, 0.765, 0.005), 0.04, 0.09, 'hand.L'), ((0.252, 0.725, 0.01), 0.03, 0.065, 'hand.L')]], 'skin', n=5, sq=0.75, caps=(False, True), mirror=True), 2),
        drop(box('hand.L', list(sx((0.236, 0.83, 0.05))), [0.025, 0.055, 0.025], 'skin', mirror=True), 1),
        loft([((0.095, 0.93, 0.0), 0.2 * k ** 0.5, 0.22, mix(hips=0.4, thigh_L=0.6)), ((0.1, 0.8, 0.0), 0.2 * k ** 0.5, 0.21, 'thigh.L'),
              ((0.1, 0.62, 0.0), 0.19, 0.195, 'thigh.L'), ((0.1, 0.535, 0.006), 0.17, 0.18, mix(thigh_L=0.7, shin_L=0.3)),
              ((0.1, 0.475, 0.012), 0.16, 0.18, mix(thigh_L=0.3, shin_L=0.7)), ((0.1, 0.33, -0.025), 0.175, 0.2, 'shin.L'),
              ((0.1, 0.26, -0.03), 0.165, 0.185, 'shin.L'), ((0.1, 0.245, -0.03), 0.115, 0.125, 'shin.L')],
             trousers, n=8, sq=0.8, mats=[trousers] * 4 + [mud] * 3, caps=(False, False), mirror=True, cap2=True),
        loft([((0.1, 0.27, -0.03), 0.118, 0.135, 'shin.L'), ((0.1, 0.15, -0.035), 0.115, 0.14, mix(shin_L=0.6, foot_L=0.4)),
              ((0.1, 0.09, -0.03), 0.118, 0.16, mix(shin_L=0.2, foot_L=0.8))], 'boot', n=6, sq=0.7, caps=(False, True), mirror=True),
        loft([((0.1, 0.065, -0.115), 0.11, 0.13, 'foot.L'), ((0.1, 0.06, 0.0), 0.12, 0.12, 'foot.L'),
              ((0.1, 0.045, 0.1), 0.115, 0.09, 'foot.L'), ((0.1, 0.035, 0.155), 0.095, 0.06, 'foot.L')], 'boot', n=6, sq=0.7, mirror=True),
    ]
    return P


SPEC = spec('soldier_at', 'Anticarro', 'soldier:at', 'references/concepts/anticarro/anticarro-v02.webp', {
    'front': {'cx': 276, 'top': 40, 'sole': 676, 'x0': 44, 'x1': 512,
              'ignore': [[[104, 430], [146, 384], [384, 92], [420, 138]]]},
    'side': {'cx': 674, 'top': 42, 'sole': 682, 'x0': 540, 'x1': 735},
    'back': {'cx': 1150, 'top': 42, 'sole': 620, 'x0': 940, 'x1': 1365,
             'ignore': [[[818, 340], [1066, 340], [1066, 760], [818, 760]]]},
}, 'launcher_at', body_at(armx=1.0, sleeves='rolled', helmet='steel') + belt() + mag_pouches()
    + suspenders() + hip_pouches() + vest() + rocket(0.13) + rocket(-0.13),
    stance={'arm': 40, 'elbow': 12})
