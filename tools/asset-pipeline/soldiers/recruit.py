# PROTOTYPE - NOT FOR PRODUCTION
# The recruit (Recluta), references/concepts/recluta/recluta-v01.webp: a young soldier in a field cap, rolled olive
# shirt, a light webbing kit (belt, two chest pouches, hip pouches, a harness, the sling), no pack, and a black carbine
# with a carry handle. The body is soldier_kit.py's default, the cap is its headgear('cap').
from soldier_kit import spec, body, belt, mag_pouches, suspenders, sling, pockets, box, drop, on, mix


def wide_arms(parts, f=1.3):
    """The concept's arms hang further out than the shared body's: the arm and hand rings (x > 0.15 m, mirrored) move
    out by f. Local to this soldier; the shared body is not touched."""
    for p in parts:
        if p.get('kind') == 'loft' and p.get('mirror') and p['rings'][0][0][0] > 0.15:
            for r in p['rings']:
                # below the shoulder the arm hangs out; at the shoulder it sits closer to the torso (the concept's back)
                r[0][0] *= f if r[0][1] < 1.25 else 0.92
        elif p.get('kind') == 'box' and p.get('mirror') and p['bone'] == 'hand.L' and p['at'][0] > 0.15:  # not the thigh pocket
            p['at'][0] *= f
    return parts


def hip_pouches_back():  # the hip pouches set further back, as in the side view's depth
    return [drop(on(box('hips', [0.185, 0.97, -0.15], [0.08, 0.12, 0.12], 'webbing', mirror=True), mix(hips=0.6, spine=0.4)), 1)]


def back_pouch():  # the radio or ammo pouch high on the back, under the harness (the side view's bulk behind the chest)
    return [drop(box('spine', [0, 1.2, -0.16], [0.2, 0.24, 0.07], 'webbing'), 1)]


SPEC = spec('soldier_recruit', 'Recluta', 'soldier:recruit', 'references/concepts/recluta/recluta-v01.webp', {
    'front': {'cx': 277, 'top': 38, 'sole': 680, 'x0': 37, 'x1': 517,
              'ignore': [[[185, 200], [215, 198], [300, 265], [400, 320], [420, 350], [410, 365], [370, 335], [260, 275], [195, 235]]]},
    'side': {'cx': 668, 'top': 40, 'sole': 683, 'x0': 582, 'x1': 764,
             'ignore': [[[695, 200], [740, 205], [755, 330], [735, 340], [700, 260]]]},
    'back': {'cx': 1150, 'top': 36, 'sole': 616, 'x0': 940, 'x1': 1360,
             'ignore': [[[800, 345], [1062, 345], [1062, 760], [800, 760]], [[1062, 622], [1200, 622], [1200, 760], [1062, 760]],
                        [[1030, 250], [1090, 250], [1275, 350], [1268, 372], [1215, 350], [1110, 290], [1040, 292]]]},
}, 'carbine', wide_arms(body(head='cap', helmet='uniform', sleeves='rolled')) + belt() + mag_pouches() + hip_pouches_back() + back_pouch()
   + suspenders() + sling() + pockets())
