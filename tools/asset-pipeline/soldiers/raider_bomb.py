# PROTOTYPE - NOT FOR PRODUCTION
# The raider kamikaze (Predone kamikaze), references/concepts/predone-kamikaze/predone-kamikaze-v01.webp: the raider
# rifleman (soldiers/raider.py) with the charges across the belly, a black detonator and wires looped up the chest and
# over the pack; the dead man's switch in his right hand in play.
from soldier_kit import spec, body
from raider_kit import baggy, mohawk, scarf, pauldrons, bracers, chest_plate, raider_belt, patches, scrap_pack, charges

SPEC = spec('soldier_raider_bomb', 'Predone kamikaze', 'soldier:raider_bomb', 'references/concepts/predone-kamikaze/predone-kamikaze-v01.webp', {
    'front': {'cx': 273, 'top': 32, 'sole': 681, 'x0': 37, 'x1': 518},
    'side': {'cx': 664, 'top': 36, 'sole': 683, 'x0': 529, 'x1': 757},
    'back': {'cx': 1150, 'top': 32, 'sole': 623, 'x0': 940, 'x1': 1367,
             'ignore': [[[1035, 62], [1062, 62], [1270, 352], [1240, 372]],                       # the slung rifle
                        [[870, 330], [1180, 330], [1180, 420], [1100, 430], [1100, 768], [870, 768]]]},  # the action pose
}, 'r_switch', baggy(body(sleeves='down', head='bare', shirt='uniform', trousers='uniform2')) + mohawk() + scarf() + pauldrons()
   + bracers() + chest_plate(y=1.33, h=0.14) + charges() + raider_belt() + patches() + scrap_pack(),
   height=1.84, stance={'arm': 28, 'elbow': 6, 'leg': 6, 'foot': -5})
