# PROTOTYPE - NOT FOR PRODUCTION
# The raider bike rider (Predone motociclista), references/concepts/predone-motociclista/predone-motociclista-v04.webp
# (iteration 186): the yellow mohawk, goggles pushed up on the forehead, the red scarf over the face, a dark leather
# jacket with spiked scrap plates on the shoulders, one bandolier of incendiary bottles from the right shoulder to the
# left hip, rust-brown trousers, a holster on the right thigh. He is built to sit the raider bike (raider_bike: the
# seat, the grips and the pegs below in its frame) and his clips are the rider's (soldier.py rider_anims): ride, and
# throw_l, the bottle thrown forward with his LEFT hand while the right keeps the throttle. No weapon in the hand.
from soldier_kit import spec, body, box, cyl, fbox, drop, weapon, WEAPONS
from raider_kit import baggy, mohawk, scarf, pauldrons, bracers, raider_belt

WEAPONS['r_none'] = weapon([], [0.0, 0.0, 0.03], [0.0, 0.0, 0.05])  # empty hands: the right one on the throttle


def goggles():
    """The goggles pushed up on the forehead: two round lenses over a dark strap round the head."""
    return [drop(box('head', [0, 1.69, 0.0], [0.175, 0.03, 0.2], 'black'), 2),
            drop(cyl('head', [0.045, 1.695, 0.085], [0.045, 1.695, 0.125], 0.03, 'glass', n=6, mirror=True), 1)]


def bottle_bandolier():
    """The leather strap from the right shoulder to the left hip, with three bottles of fuel on the chest, rags in
    their necks."""
    P = [drop(fbox('chest', [-0.19, 1.43, 0.12], [0.19, 1.02, 0.15], 0.06, 0.025, 0.06, 0.025, 'leather'), 2)]
    for i, (x, y) in enumerate(((-0.07, 1.33), (0.0, 1.26), (0.07, 1.19))):
        P.append(cyl('chest', [x, y - 0.06, 0.17], [x, y + 0.04, 0.17], 0.028, 'ryel', n=5) if i == 1 else
                 drop(cyl('chest', [x, y - 0.06, 0.17], [x, y + 0.04, 0.17], 0.028, 'ryel', n=5), 2))
        P.append(drop(box('chest', [x, y + 0.07, 0.17], [0.03, 0.04, 0.03], 'rred'), 1))
    return P


def spikes():
    """A spike on each shoulder plate."""
    return [drop(cyl('upperarm.L', [0.22, 1.44, 0.0], [0.24, 1.53, 0.0], 0.03, 'plate', n=4, r2=0.0, mirror=True), 1)]


def holster():
    """The holster on the right thigh, a pistol's grip out of it."""
    return [drop(box('thigh.R', [-0.19, 0.78, 0.03], [0.05, 0.2, 0.1], 'leather'), 2),
            drop(box('thigh.R', [-0.19, 0.91, 0.03], [0.03, 0.07, 0.04], 'gunmetal'), 1)]


SPEC = spec('soldier_raider_rider', 'Predone motociclista', 'soldier:raider_rider',
            'references/concepts/predone-motociclista/predone-motociclista-v04.webp', {
    # the top row, the rider on the grey posing stand (not at our bike's scale: judge the fit by eye); cx is the pegs'
    # column (z 0) in the side view and the middle in the front and back; the stand is left out
    'side': {'cx': 252, 'top': 37, 'sole': 359, 'x0': 105, 'x1': 339,
             'ignore': [[[106, 242], [226, 242], [226, 362], [106, 362]],                        # the seat's box
                        [[270, 196], [300, 196], [336, 362], [300, 362]],                        # the bar
                        [[214, 322], [300, 322], [300, 340], [214, 340]]]},                      # the pegs' rod
    'front': {'cx': 550, 'top': 35, 'sole': 359, 'x0': 446, 'x1': 656,
              'ignore': [[[524, 236], [577, 236], [577, 362], [524, 362]],                       # the seat and the column
                         [[446, 314], [656, 314], [656, 362], [446, 362]]]},                     # the pegs' rod and base
    'back': {'cx': 867, 'top': 36, 'sole': 358, 'x0': 764, 'x1': 973,
             'ignore': [[[833, 242], [904, 242], [904, 362], [833, 362]],
                        [[764, 318], [973, 318], [973, 362], [764, 362]]]},
}, 'r_none', baggy(body(sleeves='down', head='bare', shirt='hleather', trousers='hpants')) + mohawk() + goggles() + scarf()
   + pauldrons() + spikes() + bracers(mat='leather') + bottle_bandolier() + raider_belt() + holster(),
   height=1.84, stance={'arm': 28, 'elbow': 6, 'leg': 6, 'foot': -5})

# the raider bike's places (soldier_raider_bike, its frame: metres, y up, +z forward): the rider is built and animated
# in that frame, so the game hangs him on the bike's hull as he is
SPEC['rider'] = {'seat': [0.0, 0.85, -0.3], 'grip_l': [0.46, 1.17, 0.56], 'grip_r': [-0.46, 1.17, 0.56],
                 'peg_l': [0.25, 0.28, 0.0], 'peg_r': [-0.25, 0.28, 0.0], 'release': 0.45}
