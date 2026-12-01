# PROTOTYPE - NOT FOR PRODUCTION
# The sniper (Cecchino), references/concepts/cecchino/cecchino-v03.webp: a pale straw ghillie over olive trousers and
# muddy boots, the hood with a ragged cowl, a belt with pouches, the long scoped bolt rifle carried diagonally across
# the back (stock at the right hip, barrel over the left shoulder). The ghillie is 'canvas' (pale straw) with 'khaki'
# patches alternating along the smock and sleeves; the hem, the sleeve ends and the hood's lower ring are torn (jag).
from soldier_kit import spec, body, belt, mag_pouches, hip_pouches, loft, drop, mix, cyl, box, weapon, WEAPONS

# the sniper's rifle, with the scope's body left out of LOD 2 (its bell and mount already out of LOD 1)
WEAPONS['sniper_ghillie'] = weapon([
    box('gun', [0, 0.065, 0.12], [0.04, 0.06, 0.26], 'gunmetal'),
    WEAPONS['sniper']['parts'][1],
    WEAPONS['sniper']['parts'][2],
    WEAPONS['sniper']['parts'][3],
    WEAPONS['sniper']['parts'][4],
    drop(cyl('gun', [0, 0.14, -0.03], [0, 0.14, 0.27], 0.022, 'black', n=6), 2),
    WEAPONS['sniper']['parts'][6],
    WEAPONS['sniper']['parts'][7],
], WEAPONS['sniper']['grip_l'], WEAPONS['sniper']['muzzle'])

# the hood: a torn cowl over the shoulders, its lower ring jagged, the face opening at the front
HOOD = [
    loft([((0, 1.4, -0.02), 0.37, 0.33, mix(neck=0.6, chest=0.4)), ((0, 1.55, -0.03), 0.27, 0.27, mix(neck=0.5, head=0.5)),
          ((0, 1.7, -0.02), 0.22, 0.24, 'head'), ((0, 1.8, -0.03), 0.12, 0.14, 'head')],
         'canvas', n=10, sq=0.8, jag=0.4, caps=(False, True), mats=['canvas', 'khaki', 'canvas']),
]

# the smock: a wide flared hem (the bottom ring a little wider than the one above), torn (jag 0.4), two tones
SMOCK = [
    loft([((0, 0.46, -0.03), 0.48, 0.38, 'hips'), ((0, 0.68, -0.03), 0.44, 0.36, 'hips'),
          ((0, 0.95, -0.04), 0.5, 0.37, mix(hips=0.4, spine=0.6)), ((0, 1.4, -0.02), 0.46, 0.33, 'chest')],
         'canvas', n=9, sq=0.7, jag=0.4, caps=(True, False), mats=['canvas', 'khaki', 'canvas']),
]

# ghillie sleeves over the arms: the body's arm path (shoulder to wrist), wider, torn at the wrist end
SLEEVES = [
    drop(loft([((0.17, 1.42, -0.005), 0.13, 0.15, mix(chest=0.6, upperarm_L=0.4)),
               ((0.212, 1.28, 0.0), 0.15, 0.15, 'upperarm.L'), ((0.225, 1.12, 0.0), 0.14, 0.14, mix(upperarm_L=0.5, forearm_L=0.5)),
               ((0.24, 0.92, 0.0), 0.11, 0.11, mix(forearm_L=0.85, hand_L=0.15))],
              'canvas', n=9, sq=0.6, jag=0.4, caps=(True, False), mirror=True, cap2=True, mats=['canvas', 'khaki', 'canvas']), 2),
]

SPEC = spec('soldier_sniper', 'Cecchino', 'soldier:sniper', 'references/concepts/cecchino/cecchino-v03.webp', {
    'front': {'cx': 280, 'top': 38, 'sole': 552, 'x0': 75, 'x1': 485,
              'ignore': [[[185, 300], [215, 250], [345, 110], [428, 32], [425, 50], [355, 130], [250, 270], [220, 330], [190, 325]]]},
    'side': {'cx': 700, 'top': 38, 'sole': 436, 'x0': 615, 'x1': 850,
             'ignore': [[[624, 85], [650, 85], [650, 290], [624, 290]], [[745, 150], [800, 160], [845, 268], [832, 275], [742, 190]]]},
    'back': {'cx': 1140, 'top': 40, 'sole': 552, 'x0': 950, 'x1': 1345,
             'ignore': [[[990, 45], [1010, 40], [1150, 140], [1255, 300], [1255, 335], [1225, 325], [1090, 200], [1000, 65]]]},
}, 'sniper_ghillie', body(k=1.12, head='bare', helmet='canvas', shirt='canvas', trousers='uniform2', sleeves='down') + HOOD + SMOCK + SLEEVES + belt() + mag_pouches() + hip_pouches(), stance={'arm': 32, 'elbow': 12, 'leg': 5, 'foot': -5})
