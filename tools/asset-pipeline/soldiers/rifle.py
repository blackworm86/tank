# PROTOTYPE - NOT FOR PRODUCTION
# The rifleman (Fuciliere), concept references/concepts/fuciliere/fuciliere-v02.png: olive shirt with the sleeves rolled,
# the steel helmet, webbing with four pouches at the belt, the H harness, the sling across the chest, a pack high on
# the back, the AK with a wooden stock. The body and the kit are soldier_kit.py's defaults: they were measured on him.
from soldier_kit import spec, body, kit_rifleman

SPEC = spec('soldier_rifle', 'Fuciliere', 'soldier:rifle', 'references/concepts/fuciliere/fuciliere-v02.png', {
    'front': {'cx': 209, 'top': 105, 'sole': 662, 'x0': 30, 'x1': 372,
              'ignore': [[[100, 330], [146, 330], [142, 420], [98, 548], [56, 548], [60, 500]], [[343, 200], [372, 200], [372, 335], [343, 335]]]},
    'side': {'cx': 455, 'top': 107, 'sole': 662, 'x0': 366, 'x1': 520},
    'back': {'cx': 676, 'top': 107, 'sole': 664, 'x0': 520, 'x1': 860,
             'ignore': [[[585, 195], [632, 188], [852, 522], [814, 548]], [[770, 590], [860, 590], [860, 700], [770, 700]], [[646, 596], [713, 596], [713, 668], [646, 668]]]},
}, 'ak', body() + kit_rifleman())
