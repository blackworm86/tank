# PROTOTYPE - NOT FOR PRODUCTION
# The raider mortarman (Predone mortaista), references/concepts/predone-mortaista/predone-mortaista-v03.webp
# (iteration 190): a stocky man in a welded steel bucket helmet with a visor slit, the red scarf under it, a jacket, a
# long leather apron from the chest to the knees, two bandoliers crossed over it, a belt of pouches, baggy trousers,
# boots, a sack of mortar bombs on the back. The concept carries the light mortar on the back; here it is in the hands
# (the game's mortarman fires it), carried like the rocket launcher: the tube on the shoulder, the base plate behind.
# In the Horde's colours (iteration 187): the jacket and the trousers its reds, the apron its dark leather.
from soldier_kit import spec, body, box, cyl, fbox, loft, drop, mix, on, weapon
from raider_kit import fit_broad, scarf, bandolier, raider_belt, patches, WEAPONS

# the light mortar: the tube over a carrying grip, the square base plate at its foot, a strap at the front grip
WEAPONS['r_mortar'] = weapon([
    cyl('gun', [0, 0.13, -0.3], [0, 0.13, 0.48], 0.045, 'steel', n=6),                                  # the tube
    drop(cyl('gun', [0, 0.13, 0.44], [0, 0.13, 0.5], 0.055, 'rust', n=6), 1),                           # the muzzle ring
    box('gun', [0, 0.13, -0.33], [0.22, 0.22, 0.03], 'rust'),                                           # the base plate
    drop(fbox('gun', [0, -0.07, -0.02], [0, 0.09, 0.0], 0.03, 0.045, 0.035, 0.06, 'black'), 2),          # the grip
    drop(box('gun', [0, 0.08, 0.22], [0.035, 0.1, 0.04], 'leather'), 1),                                # the front grip's strap
], [0.02, -0.03, 0.22], [0, 0.13, 0.5])


def bucket_helmet():
    """The welded bucket over the whole head: straight sides, a rounded crown, the visor slit, a riveted band."""
    return [loft([((0, 1.47, 0.01), 0.26, 0.28, 'head'), ((0, 1.6, 0.01), 0.28, 0.3, 'head'), ((0, 1.72, 0.0), 0.28, 0.3, 'head'),
                  ((0, 1.79, 0.0), 0.23, 0.25, 'head'), ((0, 1.82, 0.0), 0.12, 0.13, 'head')], 'helmet', n=8, sq=0.85),
            box('head', [0, 1.665, 0.155], [0.2, 0.035, 0.01], 'black'),
            drop(box('head', [0, 1.7, 0.0], [0.286, 0.02, 0.306], 'steel'), 1)]


def apron():
    """The leather apron: the bib on the chest, the skirt over the thighs to the knees, its hem squared."""
    return [drop(box('chest', [0, 1.24, 0.16], [0.32, 0.3, 0.025], 'hleather'), 2),
            on(fbox('hips', [0, 1.06, 0.17], [0, 0.5, 0.19], 0.42, 0.03, 0.46, 0.03, 'hleather'), mix(hips=0.8, spine=0.2))]


def bomb_sack():
    """The sack on the back, round and slumped, tied with rope; the bombs' heads at its mouth."""
    zc = -0.24
    return [loft([((0, 0.92, zc + 0.04), 0.3, 0.2, 'chest'), ((0, 1.05, zc), 0.42, 0.3, 'chest'), ((0, 1.28, zc), 0.42, 0.3, 'chest'),
                  ((0, 1.43, zc + 0.02), 0.3, 0.22, 'chest')], 'canvas', n=7, sq=0.6),
            drop(box('chest', [0, 1.46, zc + 0.02], [0.22, 0.06, 0.14], 'gunmetal'), 2),
            drop(fbox('chest', [-0.15, 1.38, zc - 0.15], [0.15, 1.0, zc - 0.15], 0.025, 0.02, 0.025, 0.02, 'rope'), 1),
            drop(fbox('chest', [0.15, 1.38, zc - 0.15], [-0.15, 1.0, zc - 0.15], 0.025, 0.02, 0.025, 0.02, 'rope'), 1)]


SPEC = spec('soldier_raider_mortar', 'Predone mortaista', 'soldier:raider_mortar',
            'references/concepts/predone-mortaista/predone-mortaista-v03.webp', {
    'front': {'cx': 262, 'top': 83, 'sole': 683, 'x0': 50, 'x1': 474,
              'ignore': [[[305, 80], [392, 80], [392, 190], [305, 190]]]},                                # the mortar on the back
    'side': {'cx': 645, 'top': 84, 'sole': 683, 'x0': 486, 'x1': 725,
             'ignore': [[[518, 84], [600, 84], [600, 172], [518, 172]]]},
    'back': {'cx': 1100, 'top': 57, 'sole': 580, 'x0': 915, 'x1': 1280,
             'ignore': [[[983, 55], [1062, 55], [1062, 140], [983, 140]],                                # the mortar on the back
                        [[825, 370], [1085, 370], [1085, 745], [825, 745]]]},                           # the action pose
}, 'r_mortar', fit_broad(body(k=1.1, sleeves='down', head='bare', face=False, shirt='hshirt', trousers='hpants'))
   + bucket_helmet() + scarf() + apron() + bandolier([-0.2, 1.43, 0.19], [0.18, 1.02, 0.19]) + bandolier([0.2, 1.43, 0.19], [-0.18, 1.02, 0.19]) + raider_belt() + patches('rgrey') + bomb_sack(),
   height=1.82, stance={'arm': 24, 'elbow': 6, 'leg': 8, 'foot': -5})
