# PROTOTYPE - NOT FOR PRODUCTION
# The raider sniper (Predone cecchino), references/concepts/predone-cecchino/predone-cecchino-v02.webp (iteration 190):
# a ragged hooded cloak of stitched sacking over the shoulders and down to the thighs, torn at the hem and the cape's
# edge, the red scarf over the face, the sleeves rolled, a belt of pouches, baggy trousers, boots, and the long scoped
# bolt rifle with a bipod (slung across the back in the turnaround, in the hand in play). In the Horde's colours
# (iteration 187): the cloak dark red leather-brown with brown patches, the shirt and the trousers the Horde's reds.
from soldier_kit import spec, body, box, cyl, fbox, loft, drop, mix, weapon
from raider_kit import baggy, scarf, raider_belt, patches, WEAPONS

# the scoped bolt rifle: the old raider rifle's wood and bolt, a scope on top, a folded bipod under the forend
WEAPONS['r_scoped'] = weapon([
    box('gun', [0, 0.06, 0.1], [0.04, 0.06, 0.24], 'gunmetal'),                                       # receiver
    fbox('gun', [0, 0.04, -0.02], [0, 0.02, -0.4], 0.04, 0.08, 0.045, 0.14, 'stock'),                  # stock and wrist
    drop(box('gun', [0, 0.04, 0.42], [0.045, 0.055, 0.42], 'stock'), 2),                               # forend (the barrel carries it at LOD 2)
    cyl('gun', [0, 0.07, 0.62], [0, 0.07, 0.98], 0.012, 'gunmetal', n=4),                              # the long barrel
    drop(cyl('gun', [0, 0.14, -0.03], [0, 0.14, 0.27], 0.022, 'black', n=6), 2),                      # scope
    drop(cyl('gun', [0, 0.14, 0.2], [0, 0.14, 0.29], 0.03, 'black', n=6), 1),                         # its bell
    drop(box('gun', [0, 0.1, 0.12], [0.02, 0.05, 0.12], 'black'), 1),                                 # its mount
    drop(fbox('gun', [0.02, 0.02, 0.6], [0.02, -0.02, 0.4], 0.012, 0.012, 0.012, 0.012, 'gunmetal'), 1),   # bipod legs, folded
    drop(fbox('gun', [-0.02, 0.02, 0.6], [-0.02, -0.02, 0.4], 0.012, 0.012, 0.012, 0.012, 'gunmetal'), 1),
], [0.03, -0.035, 0.4], [0, 0.07, 0.98])

CLOTH = ['hleather', 'rbrown', 'hleather']

# the hood: a cowl round the face, peaked at the top, its lower ring over the shoulders torn
HOOD = [loft([((0, 1.42, -0.06), 0.38, 0.3, mix(neck=0.6, chest=0.4)), ((0, 1.56, -0.055), 0.27, 0.27, mix(neck=0.5, head=0.5)),
              ((0, 1.7, -0.045), 0.24, 0.25, 'head'), ((0, 1.79, -0.065), 0.15, 0.16, 'head'), ((0, 1.83, -0.09), 0.03, 0.04, 'head')],
             'hleather', n=8, sq=0.8, jag=0.3, caps=(False, True), mats=['hleather', 'hleather', 'rbrown', 'hleather'])]

# the cloak: from the shoulders down to mid-thigh, over the back and the sides; its front edge stays behind the chest,
# so the shirt, the belt and the scarf show in front as in the concept (open down the front); the hem torn
CLOAK = [loft([((0, 0.6, -0.1), 0.5, 0.24, 'hips'), ((0, 0.8, -0.095), 0.48, 0.25, 'hips'),
               ((0, 1.03, -0.09), 0.48, 0.25, mix(hips=0.4, spine=0.6)), ((0, 1.26, -0.08), 0.5, 0.27, 'chest'),
               ((0, 1.42, -0.06), 0.44, 0.27, 'chest')],
              'hleather', n=7, sq=0.7, jag=0.45, caps=(True, False), mats=['hleather', 'rbrown', 'hleather', 'hleather'])]

# the cape over the upper arms: short, torn at the edge above the elbow
CAPE = [drop(loft([((0.16, 1.43, -0.005), 0.14, 0.16, mix(chest=0.6, upperarm_L=0.4)),
                   ((0.205, 1.3, 0.0), 0.17, 0.17, 'upperarm.L'), ((0.22, 1.2, 0.0), 0.17, 0.16, 'upperarm.L')],
                  'hleather', n=8, sq=0.6, jag=0.45, caps=(True, False), mirror=True, mats=['hleather', 'rbrown']), 2)]


def sling_strap():
    """The rifle's sling across the chest, the right shoulder to the left hip (the turnaround's)."""
    return [drop(fbox('chest', [-0.16, 1.43, 0.12], [0.18, 1.02, 0.15], 0.04, 0.015, 0.04, 0.015, 'leather'), 1)]


SPEC = spec('soldier_raider_sniper', 'Predone cecchino', 'soldier:raider_sniper',
            'references/concepts/predone-cecchino/predone-cecchino-v02.webp', {
    'front': {'cx': 272, 'top': 45, 'sole': 527, 'x0': 92, 'x1': 460,
              'ignore': [[[160, 300], [200, 250], [330, 130], [385, 40], [405, 45], [395, 75], [330, 160], [215, 300], [190, 328]]]},  # the slung rifle
    'side': {'cx': 655, 'top': 43, 'sole': 505, 'x0': 585, 'x1': 722,
             'ignore': [[[585, 110], [612, 110], [612, 290], [585, 290]],                                # the rifle's butt on the back
                        [[690, 190], [760, 200], [855, 340], [855, 390], [750, 390], [690, 300]]]},       # the rifle and the hands
    'back': {'cx': 1112, 'top': 45, 'sole': 527, 'x0': 935, 'x1': 1290,
             'ignore': [[[978, 48], [1000, 42], [1130, 170], [1228, 300], [1218, 342], [1180, 322], [1100, 210], [985, 70]]]},
}, 'r_scoped', baggy(body(sleeves='rolled', head='bare', shirt='hshirt', trousers='hpants')) + HOOD + scarf() + CLOAK + CAPE
   + sling_strap() + raider_belt() + patches('rbrown'),
   height=1.82, stance={'arm': 32, 'elbow': 8, 'leg': 6, 'foot': -5})
