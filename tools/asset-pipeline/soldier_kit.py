# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, Soldati; the procedure: design/soldier-procedure.md):
# the shared pieces the soldiers are built from. soldier_specs.py imports it with the soldiers (tools/asset-pipeline/
# soldiers/<id>.py) and writes their specs; soldier.py builds them in Blender.
#
# Frames: metres, y up, the figure facing +z, his left on +x, in the rest pose (standing, arms hanging). A weapon's
# parts are in its own frame: origin the middle of the pistol grip, +z to the muzzle, +y up; it goes in the right hand.
#
# Part kinds: loft (rings: centre, w, d, weights; n sides, sq squareness, jag the odd sides pushed out for a ragged
# edge, mats per segment, caps), box (at, size, rot), fbox (a tapered box from section a to section b), cyl, dome.
# weights: a bone name or {bone: share}. mirror: also on the other side. drop(part, level): left out of that LOD and
# above. cap2: a loft closed at LOD 2, where what it ran into is gone.


def box(bone, at, size, mat, rot=None, mirror=False): return dict(kind='box', bone=bone, at=at, size=size, mat=mat, rot=rot or [0, 0, 0], mirror=mirror)
def fbox(bone, a, b, wa, da, wb, db, mat, mirror=False): return dict(kind='fbox', bone=bone, a=a, b=b, wa=wa, da=da, wb=wb, db=db, mat=mat, mirror=mirror)
def cyl(bone, a, b, r, mat, n=6, r2=None, mirror=False): return dict(kind='cyl', bone=bone, a=a, b=b, r=r, r2=r if r2 is None else r2, n=n, mat=mat, mirror=mirror)


def loft(rings, mat, n=8, sq=0.6, mats=None, caps=(True, True), mirror=False, cap2=False, jag=0.0):
    """rings: (centre, w, d, weights) from one end to the other; weights a bone or {bone: w}."""
    p = dict(kind='loft', rings=[[list(c), w, d, wt] for c, w, d, wt in rings], mat=mat, n=n, sq=sq, mats=mats, caps=list(caps), mirror=mirror, cap2=cap2)
    if jag: p['jag'] = jag
    return p


def mix(**w): return {k.replace('_L', '.L').replace('_R', '.R'): v for k, v in w.items()}
def on(part, wt): part['wt'] = wt; return part
def drop(part, level): part['lod'] = level; return part        # left out of LOD level and above (soldier.py lod_parts)


WAIST = mix(hips=0.3, spine=0.7)


# ---- The body ---------------------------------------------------------------------------------------------------------
def body(k=1.0, sleeves='rolled', head='helmet', helmet='helmet', shirt='uniform', trousers='uniform2', mud='mud', face=True):
    """The man, measured on the rifleman's concept (fuciliere-v02): sections lofted along the bones, one skin, the
    weights blended across hips, waist, shoulders, elbows, wrists, knees and ankles. k widens the torso and thickens
    the arms (a broad machine gunner, k 1.1). sleeves 'rolled' (above the elbow, bare forearms) or 'down' (to the
    wrist). head: 'helmet' (steel, in the helmet colour), 'boonie', 'cap', 'hood' (the ghillie's) or 'bare'."""
    a = k  # the arms thicken a little less than the torso widens
    ka = 1 + (k - 1) * 0.8
    P = [
        # torso: crotch, the shirt's hem, belly, chest, shoulders, collar
        loft([((0, 0.83, -0.01), 0.3 * k, 0.2, 'hips'), ((0, 0.88, -0.02), 0.37 * k, 0.25, 'hips'), ((0, 0.885, -0.02), 0.395 * k, 0.27, 'hips'),
              ((0, 0.98, -0.01), 0.38 * k, 0.255 * a ** 0.5, mix(hips=0.75, spine=0.25)), ((0, 1.08, 0.0), 0.39 * k, 0.235 * a ** 0.5, mix(hips=0.25, spine=0.75)),
              ((0, 1.19, 0.0), 0.415 * k, 0.245 * a ** 0.5, mix(spine=0.5, chest=0.5)), ((0, 1.3, 0.0), 0.43 * k, 0.25 * a ** 0.5, 'chest'),
              ((0, 1.38, -0.005), 0.4 * k, 0.24 * a ** 0.5, 'chest'), ((0, 1.44, -0.01), 0.3 * k, 0.2, mix(chest=0.85, neck=0.15)),
              ((0, 1.49, 0.0), 0.2, 0.17, mix(chest=0.4, neck=0.6))],
             shirt, n=9, sq=0.8, mats=[trousers, trousers] + [shirt] * 7, caps=(True, False)),
    ]
    if face:
        P += [  # head: neck, jaw, cheeks, brow, the top (under the headgear); nose, ears
            loft([((0, 1.45, 0.0), 0.12, 0.12, 'neck'), ((0, 1.52, 0.01), 0.125, 0.13, mix(neck=0.5, head=0.5)),
                  ((0, 1.545, 0.035), 0.13, 0.165, 'head'), ((0, 1.6, 0.025), 0.155, 0.2, 'head'), ((0, 1.66, 0.01), 0.155, 0.2, 'head'),
                  ((0, 1.71, 0.0), 0.13, 0.16, 'head')], 'skin', n=8, sq=0.7, caps=(False, True)),
            drop(box('head', [0, 1.6, 0.125], [0.03, 0.045, 0.035], 'skin'), 2),
            drop(box('head', [0.078, 1.6, -0.005], [0.02, 0.05, 0.035], 'skin', mirror=True), 1),
        ]
    P += headgear(head, helmet)
    # arms (left; the right mirrored)
    sx = lambda c: (c[0] * (1 + (k - 1) * 0.6), c[1], c[2])  # a broad man's arms hang further out
    if sleeves == 'rolled':  # the sleeve, the roll above the elbow, the bare forearm
        arm = [((0.165, 1.42, -0.005), 0.11, 0.14, mix(chest=0.6, upperarm_L=0.4)), ((0.19, 1.38, 0.0), 0.112, 0.13, mix(chest=0.2, upperarm_L=0.8)),
               ((0.212, 1.28, 0.0), 0.135, 0.13, 'upperarm.L'), ((0.22, 1.19, 0.0), 0.13, 0.125, 'upperarm.L'),
               ((0.222, 1.178, 0.0), 0.145, 0.14, 'upperarm.L'), ((0.225, 1.135, 0.0), 0.142, 0.138, mix(upperarm_L=0.6, forearm_L=0.4)),
               ((0.226, 1.13, 0.0), 0.1, 0.1, mix(upperarm_L=0.5, forearm_L=0.5)), ((0.232, 1.04, 0.0), 0.098, 0.098, 'forearm.L'),
               ((0.242, 0.875, 0.0), 0.066, 0.07, mix(forearm_L=0.75, hand_L=0.25))]
        mats = [shirt] * 3 + [trousers, trousers, 'skin', 'skin', 'skin']
    else:  # down to the wrist, a cuff
        arm = [((0.165, 1.42, -0.005), 0.11, 0.14, mix(chest=0.6, upperarm_L=0.4)), ((0.19, 1.38, 0.0), 0.112, 0.13, mix(chest=0.2, upperarm_L=0.8)),
               ((0.212, 1.28, 0.0), 0.135, 0.13, 'upperarm.L'), ((0.222, 1.17, 0.0), 0.128, 0.125, mix(upperarm_L=0.7, forearm_L=0.3)),
               ((0.226, 1.12, 0.0), 0.118, 0.118, mix(upperarm_L=0.4, forearm_L=0.6)), ((0.233, 1.02, 0.0), 0.112, 0.11, 'forearm.L'),
               ((0.24, 0.9, 0.0), 0.095, 0.095, mix(forearm_L=0.85, hand_L=0.15)), ((0.241, 0.885, 0.0), 0.064, 0.068, mix(forearm_L=0.75, hand_L=0.25)),
               ((0.242, 0.875, 0.0), 0.066, 0.07, mix(forearm_L=0.75, hand_L=0.25))]
        mats = [shirt] * 6 + ['skin', 'skin']
    P += [
        loft([(sx(c), w * ka, d * ka, wt) for c, w, d, wt in arm], shirt, n=6, sq=0.85, mats=mats, caps=(False, False), mirror=True, cap2=True),
        drop(loft([(sx(c), w, d, wt) for c, w, d, wt in [((0.243, 0.875, 0.0), 0.05, 0.075, 'hand.L'), ((0.247, 0.82, 0.003), 0.045, 0.1, 'hand.L'),
              ((0.25, 0.765, 0.005), 0.04, 0.09, 'hand.L'), ((0.252, 0.725, 0.01), 0.03, 0.065, 'hand.L')]], 'skin', n=5, sq=0.75, caps=(False, True), mirror=True), 2),
        drop(box('hand.L', list(sx((0.236, 0.83, 0.05))), [0.025, 0.055, 0.025], 'skin', mirror=True), 1),
        # legs (left; the right mirrored): thigh, knee, shin, the trousers bloused and muddy over the boot
        loft([((0.095, 0.93, 0.0), 0.2 * k ** 0.5, 0.22, mix(hips=0.4, thigh_L=0.6)), ((0.1, 0.8, 0.0), 0.2 * k ** 0.5, 0.21, 'thigh.L'),
              ((0.1, 0.62, 0.0), 0.19, 0.195, 'thigh.L'), ((0.1, 0.535, 0.006), 0.17, 0.18, mix(thigh_L=0.7, shin_L=0.3)),
              ((0.1, 0.475, 0.012), 0.16, 0.18, mix(thigh_L=0.3, shin_L=0.7)), ((0.1, 0.33, -0.025), 0.175, 0.2, 'shin.L'),
              ((0.1, 0.26, -0.03), 0.165, 0.185, 'shin.L'), ((0.1, 0.245, -0.03), 0.115, 0.125, 'shin.L')],
             trousers, n=8, sq=0.8, mats=[trousers] * 4 + [mud] * 3, caps=(False, False), mirror=True, cap2=True),
        drop(box('thigh.L', [0.196, 0.68, 0.0], [0.03, 0.15, 0.12], trousers, mirror=True), 1),
        # boots: the shaft, then the foot from heel to toe
        loft([((0.1, 0.27, -0.03), 0.118, 0.135, 'shin.L'), ((0.1, 0.15, -0.035), 0.115, 0.14, mix(shin_L=0.6, foot_L=0.4)),
              ((0.1, 0.09, -0.03), 0.118, 0.16, mix(shin_L=0.2, foot_L=0.8))], 'boot', n=6, sq=0.7, caps=(False, True), mirror=True),
        loft([((0.1, 0.065, -0.115), 0.11, 0.13, 'foot.L'), ((0.1, 0.06, 0.0), 0.12, 0.12, 'foot.L'),
              ((0.1, 0.045, 0.1), 0.115, 0.09, 'foot.L'), ((0.1, 0.035, 0.155), 0.095, 0.06, 'foot.L')], 'boot', n=6, sq=0.7, mirror=True),
    ]
    return P


def headgear(kind, mat='helmet'):
    """What he wears on his head, over the head loft (which tops out at 1.71 m)."""
    if kind == 'helmet':  # the steel helmet: the flared rim, the dome; the chin straps
        return [loft([((0, 1.595, 0.005), 0.275, 0.295, 'head'), ((0, 1.62, 0.005), 0.25, 0.275, 'head'),
                      ((0, 1.69, 0.005), 0.25, 0.275, 'head'), ((0, 1.75, 0.005), 0.21, 0.235, 'head'), ((0, 1.785, 0.005), 0.13, 0.15, 'head'),
                      ((0, 1.8, 0.005), 0.04, 0.045, 'head')], mat, n=10, sq=0.85),
                drop(fbox('head', [0.118, 1.62, 0.0], [0.062, 1.53, 0.05], 0.012, 0.02, 0.012, 0.02, 'webbing', mirror=True), 1)]
    if kind == 'boonie':  # a soft hat: the wide drooping brim, the crown, the band
        return [loft([((0, 1.6, 0.01), 0.36, 0.38, 'head'), ((0, 1.64, 0.01), 0.3, 0.32, 'head'), ((0, 1.65, 0.01), 0.19, 0.215, 'head'),
                      ((0, 1.74, 0.005), 0.185, 0.205, 'head'), ((0, 1.785, 0.0), 0.16, 0.18, 'head'), ((0, 1.79, 0.0), 0.05, 0.05, 'head')],
                     mat, n=10, sq=0.85),
                drop(loft([((0, 1.665, 0.01), 0.195, 0.22, 'head'), ((0, 1.69, 0.01), 0.195, 0.22, 'head')], 'uniform2', n=10, sq=0.85, caps=(False, False)), 1)]
    if kind == 'cap':  # the field cap: a flat-topped crown, the stiff visor
        return [loft([((0, 1.64, 0.0), 0.175, 0.205, 'head'), ((0, 1.72, -0.005), 0.18, 0.21, 'head'), ((0, 1.775, -0.01), 0.17, 0.195, 'head'),
                      ((0, 1.785, -0.01), 0.1, 0.12, 'head')], mat, n=10, sq=0.7),
                fbox('head', [0, 1.655, 0.09], [0, 1.64, 0.17], 0.15, 0.015, 0.13, 0.012, mat)]
    if kind == 'hood':  # the ghillie's hood: a ragged cowl round the face, the strands hanging over the shoulders
        return [loft([((0, 1.4, -0.02), 0.34, 0.3, mix(neck=0.6, chest=0.4)), ((0, 1.5, -0.03), 0.27, 0.27, mix(neck=0.5, head=0.5)),
                      ((0, 1.62, -0.02), 0.23, 0.25, 'head'), ((0, 1.72, -0.02), 0.22, 0.24, 'head'), ((0, 1.79, -0.03), 0.15, 0.17, 'head'),
                      ((0, 1.81, -0.03), 0.04, 0.05, 'head')], mat, n=10, sq=0.8, jag=0.22, caps=(False, True))]
    return []


# ---- Kit pieces (each a list of parts) ----------------------------------------------------------------------------------
def belt(k=1.0, mat='webbing'):
    return [drop(loft([((0, 1.06, 0.0), 0.39 * k, 0.255, WAIST), ((0, 1.115, 0.0), 0.39 * k, 0.255, WAIST)], mat, n=9, sq=0.8, caps=(False, False)), 1),
            drop(on(box('spine', [0, 1.087, 0.132], [0.05, 0.045, 0.02], 'gunmetal'), WAIST), 1)]


def mag_pouches(k=1.0, mat='webbing'):  # two double magazine pouches on the belt in front, with their flaps
    x = 0.13 * k
    return [drop(on(box('spine', [x, 1.07, 0.142], [0.165, 0.14, 0.065], mat, mirror=True), WAIST), 2),
            drop(on(box('spine', [x, 1.14, 0.144], [0.172, 0.045, 0.072], mat, mirror=True), WAIST), 1)]


def hip_pouches(k=1.0, mat='webbing'):  # a pouch (a canteen) on each hip behind
    return [drop(on(box('hips', [0.185 * k, 0.97, -0.11], [0.08, 0.12, 0.12], mat, mirror=True), mix(hips=0.6, spine=0.4)), 1)]


def suspenders(k=1.0, mat='webbing'):  # the H harness: up the chest, over the shoulders
    return [drop(fbox('chest', [0.105 * k, 1.115, 0.125], [0.12 * k, 1.445, 0.085], 0.045, 0.014, 0.045, 0.014, mat, mirror=True), 2),
            drop(fbox('chest', [0.12 * k, 1.445, 0.085], [0.12 * k, 1.45, -0.095], 0.045, 0.014, 0.045, 0.014, mat, mirror=True), 1)]


def sling(mat='webbing'):  # the rifle's sling across the chest, the left shoulder to the right hip
    return [drop(fbox('chest', [-0.15, 1.09, 0.138], [0.13, 1.445, 0.096], 0.03, 0.012, 0.03, 0.012, mat), 1)]


def pockets(k=1.0, mat='uniform2'):  # the shirt's breast pockets
    return [drop(box('chest', [0.1 * k, 1.31, 0.127], [0.1, 0.11, 0.012], mat, mirror=True), 1)]


def pack(w=0.27, h=0.43, d=0.17, y0=1.04, mat='webbing', flap=True, pocket=True):
    """A pack high on the back (the rifleman's: 27 cm wide, from 1.04 to 1.47 m, 17 deep), its flap and a pocket."""
    zc = -0.115 - d / 2; top = y0 + h
    P = [loft([((0, y0, zc + 0.015), w * 0.81, d * 0.6, 'chest'), ((0, y0 + 0.09, zc), w, d, 'chest'),
               ((0, top - 0.09, zc), w, d, 'chest'), ((0, top, zc + 0.015), w * 0.89, d * 0.76, 'chest')], mat, n=6, sq=0.5)]
    if flap: P.append(drop(box('chest', [0, top - 0.045, zc], [w + 0.01, 0.06, d + 0.015], mat), 1))
    if pocket: P.append(drop(box('chest', [0, y0 + 0.04, zc - d / 2 + 0.025], [w * 0.74, 0.1, 0.05], mat), 1))
    return P


def kit_rifleman(k=1.0):
    return belt(k) + mag_pouches(k) + hip_pouches(k) + suspenders(k) + sling() + pockets(k) + pack()


# ---- Weapons: parts in the gun's frame, where the left hand holds it, the muzzle ---------------------------------------
def weapon(parts, grip_l, muzzle): return {'parts': parts, 'grip_l': grip_l, 'muzzle': muzzle}


WEAPONS = {
    # the AK of the rifleman's concept: wooden stock and handguards, the curved magazine
    'ak': weapon([
        box('gun', [0, 0.065, 0.11], [0.045, 0.075, 0.32], 'gunmetal'),                                   # receiver
        drop(fbox('gun', [0, -0.065, -0.03], [0, 0.03, 0.0], 0.03, 0.045, 0.032, 0.05, 'stock'), 2),        # pistol grip
        fbox('gun', [0, 0.06, -0.04], [0, 0.0, -0.37], 0.04, 0.06, 0.045, 0.13, 'stock'),                   # the wooden stock
        drop(box('gun', [0, 0.05, 0.37], [0.05, 0.06, 0.2], 'stock'), 2),                                   # lower handguard
        drop(box('gun', [0, 0.095, 0.34], [0.038, 0.03, 0.15], 'stock'), 1),                                # upper handguard
        drop(cyl('gun', [0, 0.07, 0.46], [0, 0.07, 0.68], 0.012, 'gunmetal', n=5), 2),                      # barrel
        drop(box('gun', [0, 0.1, 0.6], [0.015, 0.045, 0.02], 'gunmetal'), 1),                               # front sight
        drop(fbox('gun', [0, 0.03, 0.17], [0, -0.08, 0.19], 0.028, 0.065, 0.028, 0.07, 'rust'), 2),         # magazine, curved in two
        drop(fbox('gun', [0, -0.075, 0.19], [0, -0.17, 0.245], 0.028, 0.07, 0.028, 0.065, 'rust'), 1),
        drop(cyl('gun', [0, 0.07, 0.68], [0, 0.07, 0.72], 0.017, 'gunmetal', n=5), 1),                      # muzzle brake
    ], [0.035, -0.035, 0.2], [0, 0.07, 0.72]),
    # a short black carbine (the scout's, the engineer's, the recruit's): carry handle, round handguard, straight magazine
    'carbine': weapon([
        box('gun', [0, 0.06, 0.1], [0.042, 0.07, 0.28], 'black'),                                          # receiver
        drop(fbox('gun', [0, -0.065, -0.03], [0, 0.03, 0.0], 0.028, 0.042, 0.03, 0.048, 'black'), 2),      # pistol grip
        fbox('gun', [0, 0.065, -0.04], [0, 0.03, -0.3], 0.038, 0.055, 0.042, 0.11, 'black'),               # stock
        drop(box('gun', [0, 0.115, 0.06], [0.02, 0.035, 0.13], 'black'), 1),                               # carry handle
        cyl('gun', [0, 0.065, 0.24], [0, 0.065, 0.44], 0.03, 'gunmetal', n=6),                             # handguard
        drop(cyl('gun', [0, 0.065, 0.44], [0, 0.065, 0.6], 0.01, 'black', n=5), 2),                       # barrel
        drop(box('gun', [0, 0.105, 0.42], [0.012, 0.05, 0.02], 'black'), 1),                               # front sight
        drop(fbox('gun', [0, 0.02, 0.15], [0, -0.13, 0.17], 0.026, 0.06, 0.026, 0.06, 'gunmetal'), 2),     # magazine
    ], [0.035, -0.03, 0.27], [0, 0.065, 0.6]),
    # the sniper's long bolt rifle: wooden stock and forend, a scope on top, the long barrel
    'sniper': weapon([
        box('gun', [0, 0.065, 0.12], [0.04, 0.06, 0.26], 'gunmetal'),                                     # receiver
        fbox('gun', [0, 0.04, 0.0], [0, 0.02, -0.4], 0.04, 0.08, 0.045, 0.14, 'stock'),                    # stock and grip
        drop(fbox('gun', [0, -0.06, -0.02], [0, 0.03, 0.02], 0.03, 0.04, 0.035, 0.06, 'stock'), 2),        # the grip's wrist
        box('gun', [0, 0.04, 0.42], [0.045, 0.05, 0.36], 'stock'),                                        # forend
        cyl('gun', [0, 0.07, 0.25], [0, 0.07, 1.0], 0.012, 'gunmetal', n=5),                             # barrel
        cyl('gun', [0, 0.14, -0.03], [0, 0.14, 0.27], 0.022, 'black', n=6),                               # scope
        drop(cyl('gun', [0, 0.14, 0.2], [0, 0.14, 0.29], 0.03, 'black', n=6), 1),                         # its bell
        drop(box('gun', [0, 0.1, 0.12], [0.02, 0.05, 0.12], 'black'), 1),                                 # its mount
    ], [0.03, -0.035, 0.36], [0, 0.07, 1.0]),
    # the machine gun: a long receiver, the butt, the barrel with its bipod folded, the belt box on the left
    'mg': weapon([
        box('gun', [0, 0.06, 0.12], [0.06, 0.09, 0.42], 'gunmetal'),                                      # receiver
        drop(fbox('gun', [0, -0.07, -0.03], [0, 0.03, 0.0], 0.032, 0.045, 0.034, 0.05, 'black'), 2),      # pistol grip
        fbox('gun', [0, 0.06, -0.08], [0, 0.02, -0.4], 0.045, 0.08, 0.05, 0.13, 'black'),                 # butt
        cyl('gun', [0, 0.06, 0.33], [0, 0.06, 0.52], 0.032, 'gunmetal', n=6),                            # barrel jacket
        drop(cyl('gun', [0, 0.06, 0.52], [0, 0.06, 0.82], 0.014, 'black', n=5), 2),                      # barrel
        drop(box('gun', [0, 0.13, 0.16], [0.02, 0.04, 0.16], 'black'), 1),                               # carry handle
        drop(fbox('gun', [0.02, 0.03, 0.62], [0.02, -0.03, 0.4], 0.012, 0.012, 0.012, 0.012, 'black', mirror=False), 1),   # bipod legs, folded
        drop(fbox('gun', [-0.02, 0.03, 0.62], [-0.02, -0.03, 0.4], 0.012, 0.012, 0.012, 0.012, 'black'), 1),
        box('gun', [0.075, 0.0, 0.15], [0.09, 0.11, 0.15], 'uniform2'),                                   # the belt box
        drop(fbox('gun', [0.04, 0.05, 0.12], [0.0, 0.06, 0.12], 0.06, 0.02, 0.06, 0.02, 'brass'), 1),     # the belt going in
    ], [0.03, -0.04, 0.3], [0, 0.06, 0.82]),
    # the anti-tank launcher: a long tube over the grip, flared at the muzzle, the venturi behind, a sight on the left
    'launcher': weapon([
        cyl('gun', [0, 0.14, -0.5], [0, 0.14, 0.62], 0.05, 'uniform2', n=8),                             # the tube
        cyl('gun', [0, 0.14, 0.62], [0, 0.14, 0.72], 0.056, 'gunmetal', n=8),                            # muzzle ring
        drop(cyl('gun', [0, 0.14, -0.62], [0, 0.14, -0.5], 0.07, 'gunmetal', n=8, r2=0.052), 1),        # the venturi, flared
        fbox('gun', [0, -0.07, -0.02], [0, 0.1, 0.0], 0.03, 0.045, 0.035, 0.06, 'black'),                # pistol grip
        drop(fbox('gun', [0, -0.05, 0.27], [0, 0.1, 0.27], 0.03, 0.04, 0.035, 0.05, 'black'), 1),       # the front grip
        drop(box('gun', [-0.07, 0.17, 0.05], [0.03, 0.06, 0.1], 'black'), 1),                           # sight
        drop(box('gun', [0, 0.14, 0.15], [0.11, 0.11, 0.04], 'yel'), 1),                                # a yellow band
    ], [0.02, -0.03, 0.27], [0, 0.14, 0.72]),
}


def spec(sid, name, use, concept, views, weapon_name, parts, budget=1500, height=1.8, stance=None):
    """A soldier's spec: soldier.py builds it, concept_measure.py compares it with views (pixel places of the
    concept's orthographic views: cx, top, sole, x0, x1, ignore polygons). stance: the concept's pose for the
    silhouettes, in degrees, {arm, elbow, leg, foot} (the rifleman's 18, 12, 5, -5 when absent)."""
    W = WEAPONS[weapon_name]
    extra = {'stance': stance} if stance else {}
    return {**extra, 'id': sid, 'family': 'soldier', 'status': 'abbozzo', 'use': [use], 'name': name, 'budget': budget,
            'height': height, 'concept': concept, 'weapon': weapon_name, 'grip_l': W['grip_l'], 'muzzle': W['muzzle'],
            'concept_views': views, 'parts': parts + W['parts']}
