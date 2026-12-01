# PROTOTYPE - NOT FOR PRODUCTION
# The medic (Medico), references/concepts/medico/medico-v03.webp: a white steel helmet with a red cross, the olive shirt
# with the sleeves rolled, webbing with two pouches at the belt and the H harness, a pistol in a holster on the right
# hip, a large white pack held off the back with a red cross and an olive pouch under it.
from soldier_kit import spec, body, belt, suspenders, pockets, box, cyl, loft, drop, on, weapon, WEAPONS, WAIST

# the medic's sidearm: a pistol, the slide on top, the grip under it; the left hand takes the front of the grip
WEAPONS['medic_pistol'] = weapon([
    box('gun', [0, 0.065, 0.03], [0.036, 0.036, 0.2], 'gunmetal'),                       # slide
    box('gun', [0, -0.01, -0.01], [0.034, 0.1, 0.045], 'black'),                         # grip
    drop(cyl('gun', [0, 0.065, 0.13], [0, 0.065, 0.15], 0.011, 'black', n=5), 1),        # barrel
], [0.02, -0.03, 0.0], [0, 0.065, 0.15])


def pouches():  # the two magazine pouches on the belt, a little less forward than the rifleman's (the concept's side)
    return [drop(on(box('spine', [0.13, 1.07, 0.1], [0.165, 0.14, 0.065], 'webbing', mirror=True), WAIST), 2),
            drop(on(box('spine', [0.13, 1.14, 0.102], [0.172, 0.045, 0.072], 'webbing', mirror=True), WAIST), 1)]


def holster():  # the pistol's holster on the right hip (-x), hanging down the thigh
    return [drop(box('hips', [-0.225, 0.86, -0.01], [0.055, 0.2, 0.055], 'leather'), 2)]


def thigh_pockets():  # the cargo pockets on the trousers' thighs, both sides
    return [drop(box('thigh.L', [0.13, 0.7, 0.1], [0.085, 0.12, 0.02], 'uniform2', mirror=True), 1)]


def medic_pack():  # the white pack, held off the back: its back face 35 cm behind the chest's line, a lid and an olive pouch
    w, h, d, y0, zc = 0.36, 0.45, 0.16, 1.04, -0.2   # the front face touches the back (-0.12), the back face 28 cm behind
    top = y0 + h
    return [loft([((0, y0, zc + 0.015), w * 0.81, d * 0.6, 'chest'), ((0, y0 + 0.09, zc), w, d, 'chest'),
                  ((0, top - 0.09, zc), w, d, 'chest'), ((0, top, zc + 0.015), w * 0.89, d * 0.76, 'chest')], 'white', n=6, sq=0.5),
            drop(box('chest', [0, top - 0.04, zc], [w + 0.01, 0.05, d + 0.015], 'white'), 1),          # the lid
            drop(box('chest', [0, 1.23, zc - d / 2 - 0.004], [0.17, 0.05, 0.01], 'red'), 2),            # the red cross, back
            drop(box('chest', [0, 1.23, zc - d / 2 - 0.004], [0.05, 0.15, 0.01], 'red'), 2)]


def helmet_cross():  # the red cross on the helmet's front, in the shell's slope
    return [drop(box('head', [0, 1.72, 0.138], [0.075, 0.022, 0.012], 'red'), 2),
            drop(box('head', [0, 1.72, 0.138], [0.022, 0.075, 0.012], 'red'), 2)]


SPEC = spec('soldier_medic', 'Medico', 'soldier:medic', 'references/concepts/medico/medico-v03.webp', {
    'front': {'cx': 277, 'top': 40, 'sole': 676, 'x0': 40, 'x1': 512},
    'side': {'cx': 678, 'top': 40, 'sole': 686, 'x0': 545, 'x1': 735},
    'back': {'cx': 1150, 'top': 40, 'sole': 618, 'x0': 940, 'x1': 1362,
             'ignore': [[[840, 350], [1072, 350], [1072, 700], [840, 700]], [[1118, 598], [1200, 598], [1200, 700], [1118, 700]]]},
}, 'medic_pistol', body(helmet='white') + belt() + pouches() + suspenders() + pockets() + holster() + thigh_pockets()
   + medic_pack() + helmet_cross(), stance={'arm': 30, 'elbow': 8})
