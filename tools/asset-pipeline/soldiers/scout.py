# PROTOTYPE - NOT FOR PRODUCTION
# The scout (Esploratore), references/concepts/esploratore/esploratore-v01.webp: a boonie hat, a sleeveless olive shirt
# with the arms bare and held out from the body (A-pose), a tactical vest over it with two pouches on the front, a small
# rucksack high on the back, a light belt, and a black carbine with a tan handguard. The body is soldier_kit.py's, with
# the arms local to this file (bare, splayed out from the shared bones).
from soldier_kit import spec, body, belt, weapon, WEAPONS, box, loft, drop, on, mix


def _names(w): return [w] if isinstance(w, str) else list(w)


def wide_legs(parts, f=1.18, y_max=0.95, gather=0.4):
    """The concept's cargo trousers are baggy at the thigh and gathered at the boot: the thigh and shin rings above
    `gather` m grow in width and depth by f, the ones below stay as body() makes them. Centres stay on the bones.
    Local to this soldier."""
    for p in parts:
        if p.get('kind') == 'loft' and p.get('mirror') and p['rings'][0][0][0] < 0.15 \
                and any(n.startswith(('thigh', 'shin', 'foot')) for r in p['rings'] for n in _names(r[3])):
            for r in p['rings']:
                if gather <= r[0][1] < y_max: r[1] *= f; r[2] *= f
    return parts


def bare_arms(parts, shirt='uniform'):
    """The arms of the shared body, bare (no sleeve): the arm and hand lofts become skin. Their geometry stays on the
    bones as body() makes it; the A-pose is the spec's stance. Local to this soldier."""
    for p in parts:
        if p.get('kind') == 'loft' and p.get('mirror') and p['rings'][0][0][0] > 0.15 \
                and any(n.startswith(('upperarm', 'forearm', 'hand')) for r in p['rings'] for n in _names(r[3])):
            if p['mat'] == shirt: p['mat'] = 'skin'; p['mats'] = None
    return parts


# the scout's carbine: the shared one with a tan handguard (the concept's furniture is wood)
_c = WEAPONS['carbine']
_parts = [dict(p) for p in _c['parts']]
assert _parts[4]['kind'] == 'cyl' and _parts[4]['mat'] == 'gunmetal'
_parts[4]['mat'] = 'stock'
WEAPONS['carbine_scout'] = weapon(_parts, _c['grip_l'], _c['muzzle'])


def vest(k=0.95, mat='khaki'):
    """The tactical vest over the sleeveless shirt: a rig from the hem at 0.84 m to the shoulders at 1.44 m."""
    return [loft([((0, 0.84, 0.0), 0.4 * k, 0.26, 'hips'), ((0, 0.98, 0.0), 0.43 * k, 0.29, mix(hips=0.4, spine=0.6)),
                  ((0, 1.32, 0.0), 0.43 * k, 0.27, 'chest'),
                  ((0, 1.44, 0.0), 0.38 * k, 0.24, mix(chest=0.7, neck=0.3))], mat, n=8, sq=0.8, caps=(False, False))]


def vest_pouches(mat='webbing'):
    """Two pouches on the vest's front, on each side of the centre (the concept's lower pockets)."""
    return [drop(on(box('hips', [0.18, 1.03, 0.155], [0.14, 0.19, 0.06], mat, mirror=True), mix(hips=0.6, spine=0.4)), 2)]


def scout_pack(mat='canvas2'):
    """A small rucksack high on the back, from 0.96 to 1.45 m, 26 wide, 18 deep and 7 cm off the back, with its flap."""
    zc, y0, top, w, d = -0.21, 0.96, 1.45, 0.26, 0.18  # front face on the back (z -0.12), not floating
    return [drop(loft([((0, y0, zc + 0.015), w * 0.81, d * 0.6, 'chest'), ((0, y0 + 0.09, zc), w, d, 'chest'),
                       ((0, top - 0.09, zc), w, d, 'chest'), ((0, top, zc + 0.015), w * 0.89, d * 0.76, 'chest')], mat, n=6, sq=0.5), 2),
            drop(box('chest', [0, top - 0.045, zc], [w + 0.01, 0.06, d + 0.015], mat), 1)]


SPEC = spec('soldier_scout', 'Esploratore', 'soldier:scout', 'references/concepts/esploratore/esploratore-v01.webp', {
    'front': {'cx': 270, 'top': 45, 'sole': 541, 'x0': 130, 'x1': 410,
              'ignore': [[[330, 285], [372, 285], [372, 357], [330, 357]],
                         [[120, 430], [192, 430], [192, 541], [120, 541]],
                         [[352, 425], [420, 425], [420, 541], [352, 541]]]},
    'side': {'cx': 612, 'top': 45, 'sole': 541, 'x0': 500, 'x1': 682,
             'ignore': [[[495, 438], [568, 438], [568, 541], [495, 541]]]},
    'back': {'cx': 1165, 'top': 45, 'sole': 541, 'x0': 1030, 'x1': 1300,
             'ignore': [[[1080, 165], [1100, 160], [1262, 288], [1262, 312], [1240, 316], [1095, 205], [1082, 192]],
                        [[1020, 440], [1074, 440], [1074, 541], [1020, 541]],
                        [[1252, 440], [1300, 440], [1300, 541], [1252, 541]]]},
}, 'carbine_scout', stance={'arm': 12, 'elbow': 14, 'leg': 8, 'foot': -8}, parts=wide_legs(bare_arms(body(k=0.95, sleeves='rolled', head='boonie', helmet='khaki', shirt='canvas', trousers='canvas2')))
   + vest() + vest_pouches() + belt(0.95) + scout_pack())
