"""The Horde's heavy machine gun on its light vehicles (2026-12-22, the coordinator's note on the buggy and the
technical: «le armi dei mezzi si ricalcano come il resto, mai blocchi»), traced on the buggy's and the technical's
sheets (references/concepts/orda_buggy, orda_tecnica): the receiver with its top cover, the back plate with the two
spade grips; the thick barrel jacket pierced with holes, the barrel and its flash hider; the green ammunition box on
the left with its belt into the receiver; the cradle round the trunnion pin. Under it the mount, reaching the cradle
with no air between: a pintle post (the buggy) or a pedestal cone on a turntable (the technical, the truck). On the
technical and the truck the yellow shield, its outer corners cut, leaning back, in two halves either side of the gun.

The pieces go into the caller's forme.Model named TURRET_* (the mount: it turns) and GUN_* (it elevates round the
trunnion pin), as the callers' contracts parent them. The post's top stops 2.5 cm under the cradle, which is round
about the trunnion: the gap stays the same at every elevation (rule M3, check_moto.py).
    import orda_armi; orda_armi.gun(m, nm, P, MOUNT_R, FLOOR, TRUNNION, MUZZLE, mount='cone', shield=True)"""
import math

CRADLE_R = 0.05                  # the cradle round the trunnion pin
POST_R = 0.045                   # the post's radius
GAP = 0.025                      # the post's top under the cradle (rule M3)


def gun(m, nm, P, mount_r, floor, trunnion, muzzle, mount='post', shield=False, ammo='rolive', shield_key='rocra'):
    """The gun and its mount on `m`. `P(x, r, z)` the caller's point (r along the vehicle, forward); `nm(prefix)` a
    fresh name; `mount_r` where the mount stands, `floor` its foot's height, `trunnion` the elevation axis's height,
    `muzzle` the barrel's mouth ahead of the trunnion (where the caller's FX.muzzle is)."""
    G = lambda u, x=0.0, z=0.0: tuple(P(x, mount_r + u, trunnion + z))

    def box(prefix, x0, x1, u0, u1, z0, z1, key):
        m.solid(nm(prefix), [G(u, x, z) for x in (x0, x1) for u in (u0, u1) for z in (z0, z1)], key)

    def rod(prefix, u0, u1, r, key, sides=8):
        """A round piece along the barrel, from u0 to u1, `r` in radius."""
        m.cyl(nm(prefix), G((u0 + u1) / 2), r, u1 - u0, key, axis='Y', sides=sides)

    # ---- the mount (TURRET): its foot, then up to the cradle ----------------------------------------------------
    # the post stops under the receiver's lowest sweep (its belly at the collar's edge, raised to 35°), GAP under it
    top = trunnion - 0.09 - GAP
    if mount == 'cone':
        m.cyl(nm('TURRET_table'), tuple(P(0.0, mount_r, floor + 0.02)), 0.30, 0.04, 'gunmetal', sides=10)
        cone_top = trunnion - 0.32
        m.cyl(nm('TURRET_pedestal'), tuple(P(0.0, mount_r, (floor + 0.04 + cone_top) / 2)), 0.20, cone_top - floor - 0.04,
              'gunmetal', sides=8, r1=0.075)
        foot = cone_top
    else:
        m.cyl(nm('TURRET_socket'), tuple(P(0.0, mount_r, floor + 0.02)), 0.09, 0.04, 'gunmetal', sides=8)
        foot = floor + 0.04
    m.cyl(nm('TURRET_post'), tuple(P(0.0, mount_r, (foot + top - 0.04) / 2)), POST_R, top - 0.04 - foot, 'steel', sides=8)
    m.cyl(nm('TURRET_collar'), tuple(P(0.0, mount_r, top - 0.02)), 0.05, 0.04, 'gunmetal', sides=8)
    # the pintle's arm on the right: from the collar out and up to the cradle's pin (GAP from its end, the gun's side
    # free for the ammunition box), so the gun reads held, with no air between it and the post
    ax0, ax1 = -(0.22 / 2 + GAP), -(0.22 / 2 + GAP + 0.035)
    m.solid(nm('TURRET_arm'), [tuple(P(x, mount_r + u, z)) for x in (0.0, ax1) for u in (-0.03, 0.03)
                               for z in (top - 0.04, top)], 'gunmetal')
    m.solid(nm('TURRET_arm'), [tuple(P(x, mount_r + u, z)) for x in (ax0, ax1) for u in (-0.03, 0.03)
                               for z in (top - 0.04, trunnion + 0.035)], 'gunmetal')

    # ---- the gun (GUN): cradle, receiver and cover, back plate and grips ------------------------------------------
    m.cyl(nm('GUN_cradle'), G(0.0), CRADLE_R, 0.22, 'steel', axis='X', sides=8)
    box('GUN_receiver', -0.065, 0.065, -0.32, 0.14, -0.065, 0.075, 'gunmetal')
    box('GUN_cover', -0.055, 0.055, -0.30, 0.10, 0.075, 0.095, 'steel')
    box('GUN_back', -0.07, 0.07, -0.36, -0.32, -0.06, 0.07, 'gunmetal')
    for sx in (1, -1):
        box('GUN_grip', *sorted((sx * 0.03, sx * 0.055)), -0.40, -0.35, -0.035, 0.0, 'rbrown')
    box('GUN_sight', -0.012, 0.012, 0.06, 0.10, 0.095, 0.14, 'gunmetal')

    # ---- the jacket and its holes, the barrel, the flash hider ----------------------------------------------------
    rod('GUN_jacket', 0.14, 0.50, 0.048, 'gunmetal')
    for u in (0.20, 0.27, 0.34, 0.41):                                   # the holes, a dark ring each
        rod('GUN_hole', u, u + 0.035, 0.051, 'rubber', sides=6)
    rod('GUN_barrel', 0.50, muzzle - 0.08, 0.024, 'gunmetal', sides=6)
    rod('GUN_hider', muzzle - 0.08, muzzle, 0.036, 'gunmetal', sides=6)

    # ---- the ammunition box on the left, its lid and handle, the belt into the receiver ---------------------------
    box('GUN_ammo', 0.09, 0.205, -0.13, 0.06, -0.15, 0.02, ammo)
    box('GUN_lid', 0.087, 0.208, -0.133, 0.063, 0.02, 0.035, 'gunmetal')
    box('GUN_handle', 0.135, 0.16, -0.06, -0.01, 0.035, 0.05, 'gunmetal')
    box('GUN_belt', 0.06, 0.095, -0.09, -0.01, 0.0, 0.03, 'brass')

    # ---- the shield: two halves either side of the gun, corners cut, leaning back ---------------------------------
    if shield:
        lean = math.tan(math.radians(12))
        u0, t = 0.22, 0.025
        prof = ((0.11, -0.26), (0.40, -0.26), (0.46, -0.18), (0.46, 0.24), (0.38, 0.32), (0.11, 0.32))
        for sx in (1, -1):
            m.solid(nm('GUN_shield'), [G(u0 - z * lean + du, sx * x, z) for x, z in prof for du in (0.0, t)], shield_key)
            # its rim: a darker bar along the top, where the sheet's paint is worn
            box('GUN_shieldrim', *sorted((sx * 0.11, sx * 0.38)), u0 - 0.32 * lean - 0.005, u0 - 0.32 * lean + t + 0.005,
                0.30, 0.325, 'rbrown')


# ---- the paint: irregular slanting patches over the body (the coordinator's note on the technical: «Usa i tagli obliqui
# irregolari di brucia.py, con meno rumore, per rosso, giallo e lamiera nuda»; «rosso e giallo più vivi») -----------------
def BODY(n1, n2):
    """The Horde's red body: vivid red, patches of vivid yellow, bare plate, a little grey rust."""
    return 'rocra' if n1 > 0.67 else 'plate' if n1 < 0.26 else 'rgrey' if n2 > 0.79 else 'rvivo'


def YELLOW(n1, n2):
    """The yellow panels: vivid yellow, red showing through, bare plate."""
    return 'rvivo' if n1 < 0.38 else 'plate' if n2 > 0.66 else 'rocra'


def patches(o, seed, reach=4.0, extra=None, cells=(1.0, 0.6), spacing=(0.45, 0.95), area=0.02, body=BODY):
    """Paint the joined body `o` in patches: its `rred2` faces as BODY, its `ryel` faces as YELLOW (and `extra`, a map of
    material name to chooser), cut by brucia's slanting planes, spaced wide (less noise than a wreck's); a small
    vehicle passes smaller `cells` and `spacing`, so a panel holds more than one patch."""
    import brucia
    paint = {'VC.rred2': body, 'VC.ryel': YELLOW}
    paint.update(extra or {})
    brucia.burn(o, paint, seed=seed, spacing=spacing, area=area, reach=reach, cells=cells)
