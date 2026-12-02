# PROTOTYPE - NOT FOR PRODUCTION
# The raider rocket man (Predone lanciarazzi), references/concepts/predone-lanciarazzi/predone-lanciarazzi-v01.webp: an
# older man in a leather aviator cap with goggles up on the brow, a red scrap plate on the chest, yellow shoulder plates
# with red under them, red forearm plates, red and yellow knee pads, a bandolier, a pack of cans and boxes, and the
# rocket launcher with its red warhead held across the body.
from soldier_kit import spec, body, box, loft, drop
from raider_kit import baggy, pauldrons, bracers, chest_plate, bandolier, raider_belt, patches, scrap_pack


def aviator_cap():
    """The leather cap close over the skull, the ear flaps, the goggles on the brow."""
    return [loft([((0, 1.6, -0.01), 0.18, 0.21, 'head'), ((0, 1.68, -0.005), 0.19, 0.225, 'head'), ((0, 1.75, -0.005), 0.17, 0.2, 'head'),
                  ((0, 1.79, -0.01), 0.1, 0.12, 'head'), ((0, 1.8, -0.01), 0.03, 0.04, 'head')], 'leather', n=8, sq=0.7),
            drop(box('head', [0.095, 1.57, -0.005], [0.03, 0.12, 0.09], 'leather', mirror=True), 1),
            drop(box('head', [0, 1.71, 0.1], [0.19, 0.05, 0.05], 'glass'), 2),
            drop(box('head', [0, 1.71, 0.075], [0.2, 0.025, 0.05], 'gunmetal'), 1)]


SPEC = spec('soldier_raider_rpg', 'Predone lanciarazzi', 'soldier:raider_rpg', 'references/concepts/predone-lanciarazzi/predone-lanciarazzi-v01.webp', {
    'front': {'cx': 274, 'top': 38, 'sole': 681, 'x0': 65, 'x1': 526,
              'ignore': [[[70, 248], [520, 248], [520, 392], [70, 392]]]},                           # the launcher and the hands
    'side': {'cx': 657, 'top': 39, 'sole': 686, 'x0': 507, 'x1': 828,
             'ignore': [[[645, 258], [830, 258], [830, 376], [645, 376]]]},
    'back': {'cx': 1142, 'top': 37, 'sole': 623, 'x0': 940, 'x1': 1327,
             'ignore': [[[940, 238], [1320, 238], [1320, 312], [940, 312]], [[905, 318], [1100, 318], [1100, 378], [1290, 378], [1290, 455], [1100, 455], [1100, 768], [905, 768]]]},  # the action pose
}, 'r_rpg', baggy(body(sleeves='down', head='bare', shirt='uniform', trousers='uniform2')) + aviator_cap()
   + pauldrons('ryel', band='rred') + bracers('rred') + chest_plate('rred', w=0.34, h=0.3, y=1.22, z=0.15)
   + bandolier([0.2, 1.43, 0.17], [-0.18, 1.0, 0.17]) + raider_belt() + patches('rred', 'ryel') + scrap_pack(mat='rbrown', can='rolive'),
   height=1.8, stance={'arm': 8, 'elbow': 0, 'leg': 8, 'foot': -5})
