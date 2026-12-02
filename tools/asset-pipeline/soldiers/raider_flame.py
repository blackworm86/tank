# PROTOTYPE - NOT FOR PRODUCTION
# The raider flamethrower (Predone lanciafiamme), references/concepts/predone-lanciafiamme/predone-lanciafiamme-v01.webp:
# the mohawk over a gas mask, the red scarf at the neck, the scrap plates, the charges' rig on the chest, two red fuel
# tanks on the back with their valves, and the rusted flamethrower held across the body at the hip.
from soldier_kit import spec, body, box, cyl, drop
from raider_kit import baggy, mohawk, scarf, pauldrons, bracers, raider_belt, patches, charges


def gas_mask():
    """The mask over the face: the grey face piece, the lenses, the filter canister under the chin."""
    return [drop(box('head', [0, 1.6, 0.085], [0.17, 0.17, 0.08], 'grey'), 2),
            drop(box('head', [0, 1.635, 0.127], [0.13, 0.045, 0.01], 'glass'), 1),
            drop(cyl('head', [0, 1.55, 0.12], [0, 1.53, 0.2], 0.04, 'gunmetal', n=5), 2)]


def tanks():
    """Two red fuel tanks on the back, their valves on top, a brace between them."""
    return [cyl('chest', [0.1, 0.98, -0.27], [0.1, 1.48, -0.27], 0.11, 'rred', n=5, mirror=True),
            drop(cyl('chest', [0.1, 1.48, -0.27], [0.1, 1.55, -0.27], 0.03, 'steel', n=5, mirror=True), 1),
            drop(box('chest', [0, 1.1, -0.2], [0.24, 0.06, 0.08], 'gunmetal'), 1)]


SPEC = spec('soldier_raider_flame', 'Predone lanciafiamme', 'soldier:raider_flame', 'references/concepts/predone-lanciafiamme/predone-lanciafiamme-v01.webp', {
    'front': {'cx': 273, 'top': 32, 'sole': 681, 'x0': 119, 'x1': 503,
              'ignore': [[[160, 268], [500, 268], [500, 410], [160, 410]]]},                         # the gun and the hands
    'side': {'cx': 667, 'top': 35, 'sole': 683, 'x0': 507, 'x1': 835,
             'ignore': [[[715, 262], [835, 262], [835, 412], [715, 412]]]},
    'back': {'cx': 1148, 'top': 32, 'sole': 623, 'x0': 975, 'x1': 1290,
             'ignore': [[[870, 330], [1170, 330], [1170, 470], [1260, 470], [1260, 590], [1120, 590], [1120, 768], [870, 768]],  # the action pose
                        [[975, 240], [1030, 240], [1030, 300], [975, 300]]]},                       # the nozzle off his right
}, 'r_flamer', baggy(body(sleeves='down', head='bare', shirt='uniform', trousers='uniform2')) + mohawk(braid=False) + gas_mask() + scarf()
   + pauldrons() + bracers() + charges(wires=False, far=False) + raider_belt() + patches() + tanks(),
   height=1.84, stance={'arm': 8, 'elbow': 0, 'leg': 6, 'foot': -5})
