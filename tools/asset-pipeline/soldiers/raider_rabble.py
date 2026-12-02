# PROTOTYPE - NOT FOR PRODUCTION
# The raider rabble (Predone straccione), references/concepts/predone-straccione/predone-straccione-v01.webp
# (iteration 190): a thin man, shaggy hair, bare arms, a sleeveless tunic of sacking torn to a ragged hem over the
# thighs, two straps crossed on the chest with pouches, a red rag tied round the left arm, a belt with a holster,
# patched baggy trousers with knee patches, boots, and an old revolver in the right hand. In the Horde's colours
# (iteration 187): the tunic and the trousers its reds.
from soldier_kit import spec, body, box, cyl, loft, drop, mix, weapon
from raider_kit import baggy, bandolier, raider_belt, patches, WEAPONS

# the old revolver: the barrel, the cylinder, the frame, the curved grip
WEAPONS['r_revolver'] = weapon([
    box('gun', [0, 0.06, 0.04], [0.03, 0.05, 0.12], 'gunmetal'),                                       # frame
    drop(cyl('gun', [0, 0.06, 0.0], [0, 0.06, 0.06], 0.03, 'gunmetal', n=6), 2),                       # the cylinder
    cyl('gun', [0, 0.075, 0.08], [0, 0.075, 0.22], 0.012, 'gunmetal', n=4),                            # barrel
    box('gun', [0, -0.01, -0.03], [0.03, 0.1, 0.045], 'stock'),                                        # grip
], [0.02, -0.03, 0.0], [0, 0.075, 0.22])


def bare_arms(parts, shirt):
    """The tunic has no sleeves: the arm loft's segments below the shoulder turn to skin."""
    for p in parts:
        if p.get('kind') == 'loft' and p.get('mirror') and p.get('mats') and 'skin' in p['mats'] \
                and p['rings'][0][0][1] > 1.3:
            p['mats'] = [shirt] + ['skin'] * (len(p['mats']) - 1)
    return parts


def hair():
    """The shaggy mop: a ragged cap over the skull falling to the neck at the back and over the brow."""
    return [loft([((0, 1.56, -0.03), 0.2, 0.2, 'head'), ((0, 1.64, -0.01), 0.19, 0.23, 'head'),
                  ((0, 1.72, 0.0), 0.17, 0.215, 'head'), ((0, 1.77, -0.005), 0.12, 0.15, 'head'), ((0, 1.79, -0.01), 0.04, 0.05, 'head')],
                 'rbrown', n=9, sq=0.7, jag=0.3, caps=(False, True))]


# the tunic: close over the shirt from the collar down, its hem torn just below the crotch
TUNIC = [loft([((0, 0.76, -0.01), 0.4, 0.27, 'hips'), ((0, 0.88, -0.01), 0.39, 0.27, 'hips'),
               ((0, 1.02, -0.005), 0.37, 0.25, mix(hips=0.5, spine=0.5)), ((0, 1.2, 0.0), 0.405, 0.255, mix(spine=0.5, chest=0.5)),
               ((0, 1.36, -0.005), 0.4, 0.255, 'chest'), ((0, 1.45, -0.01), 0.3, 0.2, mix(chest=0.85, neck=0.15))],
              'hshirt', n=9, sq=0.8, jag=0.5, caps=(True, False))]


def armband():
    """The red rag tied round the left upper arm, its knot's ends hanging."""
    return [drop(box('upperarm.L', [0.215, 1.27, 0.0], [0.16, 0.06, 0.15], 'rred'), 1),
            drop(box('upperarm.L', [0.29, 1.25, 0.03], [0.05, 0.1, 0.03], 'rred'), 2)]


def holster():
    """The holster on the left hip, the gun's twin in it."""
    return [drop(box('hips', [0.225, 0.88, 0.0], [0.05, 0.2, 0.06], 'leather'), 2)]


SPEC = spec('soldier_raider_rabble', 'Predone straccione', 'soldier:raider_rabble',
            'references/concepts/predone-straccione/predone-straccione-v01.webp', {
    'front': {'cx': 267, 'top': 52, 'sole': 683, 'x0': 52, 'x1': 484},
    'side': {'cx': 655, 'top': 55, 'sole': 683, 'x0': 574, 'x1': 718,
             'ignore': [[[636, 395], [705, 395], [705, 518], [636, 518]]]},                             # the revolver in the hand
    'back': {'cx': 1112, 'top': 47, 'sole': 578, 'x0': 935, 'x1': 1295,
             'ignore': [[[775, 345], [1048, 345], [1048, 500], [1078, 500], [1078, 600], [1160, 600], [1160, 745], [775, 745]]]},  # the action pose
}, 'r_revolver', bare_arms(baggy(body(k=0.94, sleeves='down', head='bare', shirt='hshirt', trousers='hpants')), 'hshirt')
   + hair() + TUNIC + bandolier([-0.2, 1.43, 0.15], [0.18, 1.0, 0.15], 'leather') + bandolier([0.2, 1.43, 0.15], [-0.18, 1.0, 0.15], 'leather')
   + armband() + raider_belt() + holster() + patches('rgrey', 'rgrey'),
   height=1.8, stance={'arm': 26, 'elbow': 8, 'leg': 6, 'foot': -5})
