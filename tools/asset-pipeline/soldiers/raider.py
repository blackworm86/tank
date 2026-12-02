# PROTOTYPE - NOT FOR PRODUCTION
# The raider rifleman (Predone fuciliere), references/concepts/predone/predone-v01.webp: shaved head with a yellow
# mohawk, a red scarf over the face, an olive shirt with scrap plates on the shoulders, the chest and the forearms, two
# bandoliers crossed, camouflage trousers with patches, a scrap pack with a jerrycan, an old bolt rifle (slung in the
# turnaround, in the hand in play). The body is soldier_kit.py's, the raider pieces raider_kit.py's.
from soldier_kit import spec, body
from raider_kit import baggy, mohawk, scarf, pauldrons, bracers, chest_plate, crossed_bandoliers, raider_belt, patches, scrap_pack

BACK_IGNORE = [[[1030, 52], [1062, 46], [1272, 348], [1250, 372]],                                   # the slung rifle
               [[812, 318], [1078, 318], [1078, 428], [1222, 428], [1222, 468], [1078, 472], [1078, 768], [812, 768]]]  # the action pose


def raider_parts(**kw):
    return (baggy(body(sleeves='down', head='bare', shirt='uniform', trousers='uniform2', **kw)) + mohawk() + scarf()
            + pauldrons() + bracers() + chest_plate() + crossed_bandoliers() + raider_belt() + patches() + scrap_pack())


SPEC = spec('soldier_raider', 'Predone fuciliere', 'soldier:raider', 'references/concepts/predone/predone-v01.webp', {
    'front': {'cx': 273, 'top': 32, 'sole': 681, 'x0': 37, 'x1': 518,
              'ignore': [[[300, 40], [395, 40], [395, 160], [300, 160]]]},                          # the slung rifle
    'side': {'cx': 664, 'top': 36, 'sole': 683, 'x0': 529, 'x1': 744},
    'back': {'cx': 1150, 'top': 32, 'sole': 623, 'x0': 940, 'x1': 1367, 'ignore': BACK_IGNORE},
}, 'r_bolt', raider_parts(), height=1.84, stance={'arm': 28, 'elbow': 6, 'leg': 6, 'foot': -5})
