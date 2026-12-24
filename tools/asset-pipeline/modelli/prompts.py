# Rustline Commander, models pipeline (design/pipeline-modelli.md, sections 9 and 13): the fixed prompts and the Studio
# data of the group "Modelli · rifacimento". The one source of the STILE-M block, of the six sheets (m-*), of the Meshy
# settings and of the director's steps; tools/asset-pipeline/studio/seed.py imports it, as it imports the portraits'.
#   python tools/asset-pipeline/modelli/prompts.py          prints the pilot's prompts, to read them
import os, sys, tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
GROUP = 'Modelli · rifacimento'
STYLE_V = 1
# The mannequin sheet (manichino.py), uploaded to the Studio: attached to every m-personaggio prompt.
MANNEQUIN = {'asset': '061610ad5df8c5a62ffb8e264c96b3df', 'label': 'Manichino', 'file': 'manichino-a.png'}
# The director's approved light hull sheet (references/concepts/scafo_leggero/scafo_leggero-c01.png), as uploaded to the
# Studio: attached to the m-arma prompts, whose weapons copy its gun, mantlet and scale.
HULL_SHEET = {'asset': '4760a28b4862792d6f2d447730119466', 'label': 'Carro leggero approvato', 'file': 'scafo_leggero-c01.png'}

# STILE-M: the old STYLE (stile-v08: wear, rust, palette) plus the shape rules the pixel filter asks for (section 2).
STYLE_M = (
    "Style, the same for every model of this game: a chunky, clean low-poly 3D game model lit by the sun - flat-shaded "
    "faces with small bevels, no black outlines, no ink lines, no cel shading, no cartoon or toy look, realistic "
    "proportions. The game shows it from a high camera through a pixel-art filter in which one pixel is about 18 cm, so: "
    "big simple masses and a strong, clear silhouette; a few large areas of flat colour; no fine detail at all - no bolts, "
    "rivets, straps, pouches, small hatches, writing or thin cables; every part that must be seen is thick and chunky, "
    "barrels, tubes, poles and weapons drawn about twice their real thickness; weathering only as a few large patches of "
    "rust and faded paint, never fine scratches. Everything is decades old, patched with mismatched scrap plates and kept "
    "running by hand. Our side: faded olive drab with dark gunmetal steel and some rust; no sand colour, no camouflage "
    "pattern. The raiders of the Horde: blood red and yellow hand paint over bare scrap metal.")

_VIEWS_NOTE = ("Plain light grey background, soft even light, no cast shadows, no text, no numbers, no labels, no logos.")

# The construction sheet (section 9.1, from 2026-12-18): vehicles and weapons go from Gemini straight to Blender (MCP),
# no Meshy, so the sheet is the modelling reference itself: true orthographic views laid out as a blueprint, aligned,
# one scale, a scale bar, the moving parts apart.
_ATTACH_STYLE = (
    "The attached image is the approved concept of another vehicle of the same army: copy its style, its colours, its "
    "wear, its level of detail and the size of its parts (track width, road wheel size, gun thickness, mantlet size). "
    "Do not copy the vehicle itself: draw the one described below.")


def _blueprint(side, top, front, back, bar_m, what):
    """The layout of a construction sheet: four strict orthographic views aligned as a blueprint, a scale bar of
    `bar_m` metres, a small three-quarter view apart."""
    return (
        "Layout, on a plain light grey background with a faint square grid: the %s in the middle of the sheet; the %s "
        "directly above it, exactly as long and lined up with it end to end; the %s to the right of the side view and "
        "the %s to the left of it, both exactly as tall as the side view and standing on the same ground line. These "
        "four views are strict orthographic projections: no perspective, no foreshortening, no tilt, the same scale in "
        "all four, every part in the same place in every view, so they can be used as the reference images to build "
        "the 3D model. Under the side view, a thin horizontal scale bar from 0 to %d metres with a tick at every metre: "
        "the only numbers on the sheet. In a corner, well apart from the four views and smaller, one three-quarter "
        "view of %s from the front left and above, only as an overall reference. Soft even light, no cast shadows, no "
        "labels, no logos, no human figure." % (side, top, front, back, bar_m, what))


_SEAMS = ("The moving parts must read as separate pieces, with a clear gap or a dark seam all round each: %s.")

# The standard mount (section 4): every main weapon bolts to every hull's turret the same way, metres.
MOUNT = {'plate_w': 0.8, 'plate_h': 0.6, 'plate_d': 0.35, 'breech': 0.6, 'width': 1.2}

TEMPLATES_M = {
    'm-scafo': {'name': 'Modelli · scafo del giocatore', 'v': 2,
        'attach': "Allega la tavola approvata del carro leggero: Gemini ne copia stile, colori e misure delle parti. Se ricopia il carro leggero invece del mezzo chiesto, rigenera.",
        'text': (
            "Construction sheet (a blueprint-style concept) for one original armoured vehicle of a post-apocalyptic "
            "real-time tactics video game, to be modelled in 3D by hand over its views. " + _ATTACH_STYLE + " "
            + _blueprint('orthographic left side view', 'orthographic top view', 'orthographic front view',
                         'orthographic rear view', 8, 'the vehicle') + " "
            "In every view the turret faces forward and the main gun points straight ahead, level. Draw only the bare "
            "vehicle: hull, turret, running gear and its main gun mounted in the turret. No add-on armour, no extra "
            "equipment, no aerial masts, no crew, no cargo piled on top; at most a few flat stowage boxes on the track "
            "guards. The main gun is the most visible part: a thick barrel in dark gunmetal steel, clearly darker than the "
            "hull, in a big blocky mantlet. " + (_SEAMS % "the turret on the hull, the mantlet on the turret, every road "
            "wheel, the drive sprocket, the idler and every hatch") + "\n\nThe vehicle: {SUBJECT}. An original design, "
            "not a copy of any real vehicle or brand.\n\n" + STYLE_M)},
    'm-arma': {'name': 'Modelli · arma principale', 'v': 4,
        'attach': "Allega la tavola approvata del carro leggero: Gemini ne copia stile, colori e spessore della canna. Se disegna un carro intero o copia il cannone da 75, rigenera.",
        'text': (
            "Construction sheet (a blueprint-style concept) for one original main weapon of an armoured vehicle in a "
            "post-apocalyptic real-time tactics video game, to be modelled in 3D by hand over its views. The attached "
            "image is the approved concept of a tank of the same army: copy its style, its colours, its wear and the "
            "thickness of its gun; draw the weapon described below, taken out of any turret, alone. "
            + _blueprint('orthographic left side view (muzzle to the right)', 'orthographic top view',
                         'orthographic front view looking into the muzzle', 'orthographic rear view of the mounting '
                         'plate', 5, 'the weapon') + " "
            "Every main weapon of this army sits on the same standard mount, so that it fits every tank: at the back of "
            "the weapon a plain flat rectangular mounting plate %.1f m wide, %.1f m tall and %.2f m deep, the face of "
            "the mantlet that bolts to the turret; the elevation axis runs across through the middle of that plate and "
            "everything in front of it tilts up and down about that axis. Nothing sticks out more than %.1f m behind "
            "the plate (the breech stays inside the turret), and nothing is wider than %.1f m. "
            % (MOUNT['plate_w'], MOUNT['plate_h'], MOUNT['plate_d'], MOUNT['breech'], MOUNT['width'])
            + (_SEAMS % "between the fixed mounting plate and the part that tilts (barrel, cradle, pod)")
            + "\n\nThe weapon: {SUBJECT}. Real military hardware made from salvaged parts; an original design, not a "
            "copy of any real weapon.\n\n" + STYLE_M)},
    'm-arma-v3': {'name': 'Modelli · arma principale (con Meshy, superata)', 'v': 3,
        'attach': "Superata dalla v4 il 2026-12-18 (tavola di costruzione, senza Meshy). Resta per il cannone da 75 già fatto.",
        'text': (
            "Concept sheet for one original main weapon of an armoured vehicle in a post-apocalyptic real-time tactics "
            "video game, made to be turned into a 3D model. The attached image is the approved concept of the tank this "
            "weapon is mounted on: keep its style, its colours, its scale and the size and place of the mantlet you see "
            "on it. Draw the weapon alone, taken out of the turret: only what turns up and down with the barrel - the "
            "mantlet (the armoured block in front of the turret), the barrel and the muzzle device. No turret, no shield, "
            "no round plate, no disc behind the mantlet. Four separate views of the same weapon at the same scale with "
            "wide empty space between them, nothing overlapping: orthographic left side view, orthographic top view, "
            "orthographic front view looking into the muzzle, and one three-quarter perspective view from the front left "
            "and above. The barrel points to the right in the side and top views. The proportions of the attached tank: "
            "the barrel long and straight: from the mantlet's face to the muzzle about three times as long as the mantlet "
            "is wide, longer than the human figure is tall; the mantlet a compact block, smaller than the figure's torso. " + _VIEWS_NOTE + " A plain grey 1.8 m human figure stands apart at "
            "the far right, at the same scale as the weapon.\n\nThe weapon: {SUBJECT}. Real military hardware made from "
            "salvaged parts; an original design, not a copy of any real weapon.\n\n" + STYLE_M)},
    # v2 (2026-12-21): vehicles go from Gemini straight to Blender, no Meshy (section 9.1), so the sheet is a
    # construction sheet like the hulls'; the scale bar runs the vehicle's length, given in the subject
    # v3 (2026-12-21): our allied vehicles too: the images after the first are a raider (the Horde's colours) or our
    # approved APC and main tank (ours), so the sheet no longer forbids olive; each subject says its own paint
    'm-mezzo': {'name': 'Modelli · mezzo (alleati e Orda)', 'v': 3,
        'attach': "Allega la tavola approvata del carro leggero (stile e misura delle parti); per l'Orda anche la tavola del predone fuciliere (colori), per i nostri le tavole dell'APC e del carro principale (colori e costruzione). Se Gemini ricopia uno scafo allegato, dipinge d'oliva un mezzo dell'Orda o di rosso un mezzo nostro, rigenera.",
        'text': (
            "Construction sheet (a blueprint-style concept) for one original vehicle of a post-apocalyptic real-time "
            "tactics video game, to be modelled in 3D by hand over its views. The first attached image is the approved "
            "concept of a tank from the same game: copy its drawing style, its level of detail, its wear and the size "
            "of its parts (wheel and road wheel size, track width, gun thickness). Do not copy that tank: draw the "
            "vehicle described below, painted as described. Any further attached image is from the same game too: a "
            "raider of the Horde gives the Horde's blood red, yellow and rusted scrap metal; another of our armoured "
            "vehicles gives our faded olive drab, grey and dark gunmetal, and how our vehicles are built. "
            "Layout, on a plain light grey background with a faint square grid: the orthographic left side view in "
            "the middle of the sheet; the orthographic top view directly above it, exactly as long and lined up with "
            "it end to end; the orthographic front view to the right of the side view and the orthographic rear view "
            "to the left of it, both exactly as tall as the side view and standing on the same ground line. These four "
            "views are strict orthographic projections: no perspective, no foreshortening, no tilt, the same scale in "
            "all four, every part in the same place in every view, so they can be used as the reference images to "
            "build the 3D model. Under the side view, a thin horizontal scale bar in metres, as long as the vehicle, "
            "with a tick at every metre: the only numbers on the sheet. In a corner, well apart from the four views "
            "and smaller, one three-quarter view of the vehicle from the front left and above, only as an overall "
            "reference. Soft even light, no cast shadows, no labels, no logos. Any turret or weapon mount faces "
            "forward, the weapon level. No crew, no driver, no passengers, no human figure. "
            + (_SEAMS % "every wheel or road wheel, any turret on the hull and any gun on its mount, every door and "
               "hatch") + "\n\nThe vehicle: {SUBJECT}. An original design, not a copy of any real vehicle or brand."
            "\n\n" + STYLE_M)},
    'm-personaggio': {'name': 'Modelli · personaggio', 'v': 2,
        'attach': "Allega il manichino: Gemini veste il nostro corpo, così il modello si lega allo scheletro del gioco.",
        'text': (
            "Character concept sheet for one original figure of a post-apocalyptic real-time tactics video game, made to "
            "be turned into a 3D model and rigged. The attached image is the game's body mannequin, shown from the front, "
            "the left side, the back and three-quarters: copy its body proportions, its height and its A-pose exactly and "
            "dress it; do not change the body. Four separate full-body views of the same figure at the same scale, side by "
            "side with wide empty space between them, in the same order and the same pose as the mannequin: orthographic "
            "front view, orthographic left side view, orthographic back view, and one three-quarter view from the front "
            "left and above - arms straight down and out at about 20 degrees, legs slightly apart, looking straight ahead. "
            "Empty hands: no weapon in the hands or anywhere on the body, the weapons are made separately. Plain clothes "
            "in solid colours: no camouflage blotches, no pattern. No pouches, no straps, no buckles, no badges, no "
            "pockets with flaps: a chest rig is one flat plain plate, a pack is one simple box. Chunky proportions for a "
            "game seen from high above: the headgear about 15 percent bigger than real, the pack and the role's equipment "
            "big and simple. " + _VIEWS_NOTE + "\n\nThe figure: {SUBJECT}.\n\n" + STYLE_M)},
    # the Rats' powered armour (director 2026-12-23: «più simile all'esoscheletro del film Aliens, ma militare»): on the
    # m-personaggio sheet Gemini dressed our mannequin and the machine came out as a thin suit; here the mannequin is only
    # the pilot, and the machine has its own size and limbs. The film is never named: the design is ours
    'm-esoscheletro': {'name': 'Modelli · esoscheletro con pilota', 'v': 1,
        'attach': "Allega il manichino (solo il corpo del pilota) e la tavola del tecnico dei Ratti (tuta e colori). Se la macchina esce sottile, aderente al corpo o grande come il pilota, rigenera.",
        'text': (
            "Character concept sheet for one original walking combat machine worn by a soldier, for a post-apocalyptic "
            "real-time tactics video game, made to be turned into a 3D model and rigged. It is a heavy walk-in military "
            "exoskeleton: a big open steel machine with its own massive arms and legs, and a pilot standing inside it. The "
            "first attached image is the game's body mannequin: it gives ONLY the body of the pilot, 1.8 m tall. It does "
            "not give the size, the outline or the proportions of the machine, which is much taller, much broader and much "
            "heavier than the pilot. Not a suit, not a brace, not thin struts strapped to a body: a machine the pilot "
            "climbs into. Four separate full-body views of the same machine with its pilot at the same scale, side by side "
            "with wide empty space between them: orthographic front view, orthographic left side view, orthographic back "
            "view, and one three-quarter view from the front left and above. The machine stands upright in an A-pose: its "
            "arms straight down and out at about 20 degrees, clear of the body, its legs slightly apart, facing straight "
            "ahead; the pilot's arms and legs lie along the machine's arms and legs, in the same pose. Its joints sit in "
            "the same order as a man's (shoulder, elbow, wrist, hip, knee, ankle), so it can walk and run like one. The "
            "grippers are open and empty: no weapon anywhere, the weapon is made separately. Plain solid colours: no "
            "camouflage blotches, no pattern, no lettering. Chunky proportions for a game seen from high above: few big "
            "simple parts, every limb thick, at most two or three thick hoses, no thin rods, no loose cables, no small "
            "bolts. " + _VIEWS_NOTE + "\n\nThe machine and its pilot: {SUBJECT}.\n\n" + STYLE_M)},
    # the Horde's dog (2026-12-20): four legs, so no mannequin; the approved rifleman gives the style and the scale
    'm-animale': {'name': 'Modelli · animale', 'v': 1,
        'attach': "Allega il fuciliere approvato: Gemini ne copia stile e scala, senza disegnare l'uomo.",
        'text': (
            "Character concept sheet for one original animal of a post-apocalyptic real-time tactics video game, made to "
            "be turned into a 3D model and rigged with a four-legged skeleton. The attached image is an approved figure "
            "of the same game, a man 1.79 m tall: copy its drawing style, its level of detail and its scale, but do not "
            "draw the man. Four separate full-body views of the same animal at the same scale, side by side with wide "
            "empty space between them: orthographic front view, orthographic left side view, orthographic back view, and "
            "one three-quarter view from the front left and above. The animal stands still on all four legs, legs "
            "straight and a little apart so that in the side view no leg hides another, head forward, mouth closed, tail "
            "straight out behind. Chunky proportions for a game seen from high above: the head and the collar about 15 "
            "percent bigger than real, big simple shapes, fur drawn as a few flat colour areas, no fine hair. "
            + _VIEWS_NOTE + "\n\nThe animal: {SUBJECT}.\n\n" + STYLE_M)},
    'm-armifanti': {'name': 'Modelli · armi dei soldati', 'v': 2,
        'attach': "Nessun allegato.",
        'text': (
            "Concept sheet of the hand weapons of the soldiers of a post-apocalyptic real-time tactics video game, made to "
            "be turned into 3D models. Each weapon alone, in a column from top to bottom: every weapon in an orthographic "
            "left side view, muzzle to the right, with its orthographic top view below it and a clear empty gap between "
            "the two views; a wider empty gap before the next weapon. All at the same scale, a plain grey 1.8 m human "
            "figure on the far left for scale. Chunky proportions for a game seen from high above: every weapon about 1.3 "
            "times its real length and twice its real thickness - stock, body, magazine and barrel all thick - simple "
            "blocky shapes, no small parts, no thin rails, no slings. " + _VIEWS_NOTE + "\n\nThe weapons, in this order: "
            "{SUBJECT}. Old, worn, repaired by hand. Original designs: do not draw an AK-47, an RPG-7, an M1911 or any "
            "other real weapon you could recognise.\n\n" + STYLE_M)},
    # v1 (2026-12-22): the Horde's structures, polygons destroyed whole (director «Sì, le strutture»), from Gemini
    # straight to Blender like the vehicles: one piece per sheet, its size in the subject, its destroyed (or open)
    # state drawn apart, every pole and bar thick enough for the pixel filter (L1: 18 cm)
    'm-struttura': {'name': "Modelli · struttura dell'Orda", 'v': 1,
        'attach': "Allega la tavola approvata del carro leggero (stile e misura delle parti), quella del predone fuciliere (i colori dell'Orda) e quella del camion dei predoni (come l'Orda costruisce con il rottame). Se Gemini disegna fili sottili, persone vere, la prospettiva nelle viste o dimentica lo stato distrutto, rigenera.",
        'text': (
            "Construction sheet (a blueprint-style concept) for one original structure of the Horde's camps in a "
            "post-apocalyptic real-time tactics video game, to be modelled in 3D by hand over its views. The first "
            "attached image is the approved concept of a tank from the same game: copy its drawing style, its level of "
            "detail, its wear and the size of its parts. The second is a raider of the Horde: copy his blood red, his "
            "yellow and his rusted scrap metal. The third is a Horde truck: copy how the Horde builds, with mismatched "
            "scrap plates, welded pipes and hand paint. Do not copy any of them: draw the structure described below. "
            "Layout, on a plain light grey background with a faint square grid: the orthographic front view in the "
            "middle of the sheet; the orthographic top view directly above it, exactly as wide and lined up with it; "
            "the orthographic side view to the right of the front view and the orthographic back view to the left of "
            "it, all standing on the same ground line, at the same scale. These four views are strict orthographic "
            "projections: no perspective, no foreshortening, no tilt, every part in the same place in every view, so "
            "they can be used as the reference images to build the 3D model. Under the front view, a thin horizontal "
            "scale bar in metres with a tick at every metre: the only numbers on the sheet; beside the front view, a "
            "plain grey featureless human figure 1.8 m tall standing on the ground line, only for scale. In a strip "
            "along the bottom of the sheet, well apart from the four views and at the same scale, the structure once "
            "more in the second state the description gives (destroyed, fallen or open), in one orthographic front or "
            "side view; in a corner, smaller, one three-quarter view of the intact structure from the front left and "
            "above, only as an overall reference. Every pole, bar, mast, lattice member, rail and rope at least 18 cm "
            "thick, drawn about twice its real thickness; a lattice made of few chunky members, never a fine grid; no "
            "thin wires or cables. Soft even light, no cast shadows, no labels, no logos, nobody but the grey scale "
            "figure.\n\nThe structure: {SUBJECT}. An original design.\n\n" + STYLE_M)},
    'm-scenografie': {'name': 'Modelli · scenografie', 'v': 1,
        'attach': "Nessun allegato.",
        'text': (
            "Concept sheet of a kit of props for the battlefields of a post-apocalyptic real-time tactics video game, made "
            "to be turned into 3D models. Each object alone in its own row, with wide empty space between rows: an "
            "orthographic front view, an orthographic side view, an orthographic top view and one three-quarter view from "
            "above, all at the same scale, a plain grey 1.8 m human figure on the far left for scale. Big simple shapes "
            "that read from high above. " + _VIEWS_NOTE + "\n\nThe objects, in this order: {SUBJECT}. Old, worn, "
            "abandoned.\n\n" + STYLE_M)},
}
# v1 (2026-12-22): the other factions' structures and objects (coordinator: the flag of every faction, then the
# Free Peoples, Deserters, Cult and Rats, design/fazioni.md 6.2): the same construction sheet as the Horde's, but its
# colours and its way of building come from the subject, not from the Horde's raider and truck
_LAYOUT = TEMPLATES_M['m-struttura']['text'][TEMPLATES_M['m-struttura']['text'].index('Layout, on a plain'):]
TEMPLATES_M['m-oggetto'] = {'name': 'Modelli · struttura delle fazioni', 'v': 1,
    'attach': "Allega la tavola approvata del carro leggero (stile e misura delle parti) e, se il passo la porta, la tavola del soldato da cui la fazione prende i colori. Se Gemini disegna fili sottili, persone vere, la prospettiva nelle viste, il rosso e il giallo dell'Orda dove non vanno, o dimentica lo stato in fondo, rigenera.",
    'text': (
        "Construction sheet (a blueprint-style concept) for one original structure or object of the factions of a "
        "post-apocalyptic real-time tactics video game, to be modelled in 3D by hand over its views. The first attached "
        "image is the approved concept of a tank from the same game: copy its drawing style, its level of detail, its "
        "wear and the size of its parts. Any further attached image is an approved figure of the same game: copy only "
        "its drawing style and how worn its colours are. Do not copy any of them: draw the structure described below, "
        "built and painted only as described, in the colours given as hex codes; never the Horde's blood red and yellow "
        "unless the description asks for them. " + _LAYOUT)}


def meshy_polys(a):
    """Meshy's polygon count for catalogue entry `a`: four times the game's budget for its class (section 10), so
    Blender has the shapes to cut and paint before it reduces, at least 1000 and at most 10 000, rounded to 500."""
    n = 4 * BUDGET[a['classe']]
    return int(min(10000, max(1000, round(n / 500) * 500)))


def textured(a):
    """Meshy textures soldiers only (their colour zones help the retopology); a hand weapon's colours come from its
    sheet, and the mesh alone saves the texture's credits (section 9.2)."""
    return a['tavola'] != 'm-armifanti'


def uneven(a):
    """True for a model Meshy must not mirror: the Horde's raiders, built asymmetric (section 6), and the raider who
    joined the Deserters (his plates on one shoulder); not their dog. And the Rats' stealth operative: one eyepiece
    on the right eye, the computer on the left forearm only."""
    return (a['fazione'] == 'orda' and a['tavola'] != 'm-animale'
            or a['nome'] in ('Predone disertore', 'Operativo mimetico'))


# No character has a sex in its model, for every faction (director 2026-12-22): a generic body and a neutral face; who
# the unit is, its portrait says. In every character's Meshy message, and in the notes of the factions' Meshy steps.
NEUTRAL_EN = ('Body: neutral and ungendered. A generic body and a plain neutral face: no beard, no stubble, no '
              'make-up, no chest or hips that show a sex. If the images show any of these, leave them out.')
NEUTRAL_NOTE = ("Nessun personaggio ha un sesso definito (direttore, 2026-12-22): corpo generico, viso neutro senza barba "
                "né trucco, niente petto o fianchi che lo indichino; il messaggio lo chiede a Meshy. Se il modello li ha "
                "lo stesso, il ricalco in Blender li toglie. Scarica il GLB e mandalo a Claude: il ricalco parte da lì.")


def meshy_settings(a):
    """The settings list a Meshy step shows the director (section 9.2), for catalogue entry `a`: the polygons follow
    the class's budget; the pose (characters) and the symmetry (the Horde's broken shapes) follow the entry."""
    person = a['tavola'] in ('m-personaggio', 'm-esoscheletro', 'm-animale')
    sym = 'spenta (sagoma asimmetrica)' if uneven(a) else 'attiva'
    rows = [['Modello', 'il più recente (Meshy 7)'], ['Simmetria', sym], ['Topologia', 'triangoli'],
            ['Numero di poligoni', '{:,}'.format(meshy_polys(a)).replace(',', ' ')], ['Low poly', 'no'],
            ['Texture', 'sì, solo colore base: PBR spento' if textured(a) else 'no: i colori vengono dalla tavola'],
            ['Dimensione texture', '1024' if textured(a) else '-']]
    if person:
        rows.append(['Posa', 'in piedi su quattro zampe' if a['tavola'] == 'm-animale' else 'posa A'])
    rows += [['Rig e animazioni', 'no'], ['Formato da scaricare', 'GLB']]
    return rows


def catalogue():
    """The catalogue, id -> entry, in the file's order."""
    with open(os.path.join(HERE, 'catalogo.toml'), 'rb') as f:
        return tomllib.load(f)['asset']


# LOD0 triangles per budget class (section 10).
BUDGET = {'scafo': 2500, 'arma': 400, 'leggero': 1500, 'medio': 2000, 'pesante': 2500, 'boss': 3500, 'moto': 700,
          'soldato': 800, 'esoscheletro': 1400, 'armafanti': 120, 'cane': 500, 'scena_piccola': 150, 'scena_grande': 400, 'struttura': 1200}


def studio_cards(today):
    """One card per catalogue entry, in the group of the redesign (studio.html reads `pipeline` for its phase names)."""
    out = {}
    for i, a in catalogue().items():
        status = {'pilota': 'da fare', 'da_fare': 'da fare', 'futuro': 'futuro'}[a['stato']]
        out['cards/mod:' + i] = {
            'id': 'mod:' + i, 'name': a['nome'] + (' · pilota' if a['stato'] == 'pilota' else ''), 'group': GROUP,
            'pipeline': 'modelli', 'template': a['tavola'], 'roles': [a['uso']], 'spec': None, 'budget': BUDGET[a['classe']],
            'status': status, 'phases': ['ok'] + ['todo'] * 7, 'subject': a['soggetto'], 'subjectV': 1,
            'log': [{'v': 'T1·D1', 'why': 'Pipeline nuova (design/pipeline-modelli.md): STILE-M v%d dentro la tavola, soggetto dal catalogo.' % STYLE_V, 'at': today}],
            'userNote': '', 'updated': today}
    return out


def studio_templates(today):
    """The six m-* sheets, as config/templates entries."""
    return {k: dict(t, log=[{'v': t['v'], 'why': 'Prima versione: tavola per Meshy, viste separate, regole del filtro pixel (STILE-M v%d).' % STYLE_V, 'at': today}])
            for k, t in TEMPLATES_M.items()}


# ---- Meshy (section 9.2): the director works in Meshy's Agent, a chat; the Studio gives the exact message to paste ----
VIEW_EN = {'fronte': 'front view', 'lato': 'left side view', 'retro': 'back view', 'sopra': 'top view',
           'tre_quarti': 'three-quarter view from the front left and above'}
OBJECT_EN = {'m-scafo': 'armoured vehicle', 'm-mezzo': 'vehicle', 'm-arma': 'tank gun with its mantlet',
             'm-personaggio': 'soldier figure', 'm-esoscheletro': 'big open exoskeleton with its pilot standing inside',
             'm-armifanti': 'hand weapon', 'm-scenografie': 'object',
             'm-animale': 'animal', 'm-struttura': 'structure', 'm-oggetto': 'structure'}


def meshy_msg(a, views):
    """The message for Meshy's Agent for catalogue entry `a` and its cut views (names of VIEW_EN, in the order they are
    attached): one model from all the views, symmetry by faction, A-pose for characters, base colour only, then one
    remesh to triangles at meshy_polys(a); the Agent must say the credits before it spends them."""
    person = a['tavola'] in ('m-personaggio', 'm-esoscheletro')
    order = ', '.join('image %d = %s' % (i + 1, VIEW_EN[v]) for i, v in enumerate(views))
    steps = ['Image to 3D with Multi-view, model Meshy 7.5, using all %d images in this order. Do not generate new '
             'concept images and do not make variants: one model only.' % len(views),
             'Symmetry: %s.' % ('off, the shape is deliberately uneven' if uneven(a) else 'on'),
             'Pose: A-pose.' if person else ('Pose: standing still on four straight legs, as in the images.'
                                             if a['tavola'] == 'm-animale' else 'No pose: it is not a character.'),
             'Texture: on, base colour only, PBR off.' if textured(a) else
             'Texture: off, mesh only: the colours come from my drawings.',
             'Then remesh that model: topology Triangle, target polycount Custom, exactly %d faces. Not one of the '
             'presets (3K, 10K, 30K): the custom number.' % meshy_polys(a),
             'No rigging, no animation.']
    if person:
        steps.insert(3, NEUTRAL_EN)
    if a['tavola'] == 'm-esoscheletro':
        steps.insert(4, 'It is an open machine with a pilot standing inside it: keep the roll cage open, with empty space '
                        'between its bars, and keep the pilot separate from the cage. Do not fill or close the front.')
    if a['nome'] == 'Operativo mimetico':
        steps.insert(4, 'The hood and the cape are separate layers over the body: keep the hood open and deep around the '
                        'face, and keep the cape a thin layer with empty space between it and the legs and arms. Do not '
                        'melt the cape into the body.')
    return ('Make exactly ONE 3D model from the %d images I attached. They are views of the same %s, drawn at the '
            'same scale: %s.\n\nDo it like this, and nothing else:\n' % (len(views), OBJECT_EN[a['tavola']], order)
            + '\n'.join('%d. %s' % (i + 1, t) for i, t in enumerate(steps))
            + '\n\nBefore you spend any credits, tell me what you will run and how many credits it costs. When the '
              'remeshed model is ready, tell me, so I can download it as GLB.')


# The Studio assets of the views Claude cut from the director's sheets (viste.py), in the order Meshy gets them:
# the front first. An asset whose sheet is not approved yet has none, and its Meshy step waits.
VIEWS = {
    'scafo_leggero': [('fronte', '063f9517a89541551c72ea6b6bd65900'), ('lato', '7ef1c7cf6781b6c3b7842cd14658869a'),
                      ('retro', '327144d565119713c79706af38075638'), ('tre_quarti', 'fc3c4835ab31f7fd9e055bcd6393253e')],
    'soldato_fuciliere': [('fronte', '120fd9eeeb1e805facd701288c8eb438'), ('lato', '8ff642fa721e9d0ff4fa811b8f488dde'),
                          ('retro', 'ce400b83a30e16bea1d3226c1e0e0211'), ('tre_quarti', '529f51baad15c8da5a5d39fde94d77b8')],
    'armafanti_noi': [('lato', '335b46f718ce3a1ef74c711bdab73c7f'), ('sopra', 'b7ee00002d1795975a57856ae7191931')],
    'arma_c75': [('fronte', '1842b82573bf91317d1e9e090fc9bac3'), ('lato', 'fc557bceab51519d7fc80dfa0bb31abd'),
                 ('sopra', 'd9386a281b294dbe1b102cc20c293464'), ('tre_quarti', '202feffca04a815d64dda6dcaf9f1407')],
}
LABEL_IT = {'fronte': 'Fronte', 'lato': 'Lato', 'retro': 'Retro', 'sopra': 'Sopra', 'tre_quarti': 'Tre quarti'}
# The views each sheet gives Meshy, when it has no cut views yet (the message is written for them).
SHEET_VIEWS = {'m-scafo': ['fronte', 'lato', 'retro', 'tre_quarti'], 'm-mezzo': ['fronte', 'lato', 'retro', 'tre_quarti'],
               'm-arma': ['fronte', 'lato', 'sopra', 'tre_quarti'], 'm-personaggio': ['fronte', 'lato', 'retro', 'tre_quarti'],
               'm-armifanti': ['lato', 'sopra'], 'm-scenografie': ['fronte', 'lato', 'sopra', 'tre_quarti'],
               'm-animale': ['fronte', 'lato', 'retro', 'tre_quarti'],
               'm-esoscheletro': ['fronte', 'lato', 'retro', 'tre_quarti']}

# The pilot (section 14), asset by asset: the Gemini sheet, then the Meshy model. Document ids stay as first made
# (m01-m04 the sheets, m05-m08 the models); `ord` is the order the director meets them in.
PILOT = [('scafo_leggero', 'Carro leggero', 'm01', 'm05'), ('arma_c75', 'Cannone 75 mm', 'm02', 'm06'),
         ('soldato_fuciliere', 'Fuciliere', 'm03', 'm07'), ('armafanti_noi', 'Armi dei soldati', 'm04', 'm08')]
MESHY_TITLE = {'armafanti_noi': "Fucile d'assalto: il modello in Meshy"}
NOTES = {'m-scafo': 'Controlla che non ci siano moduli e che il cannone si veda bene. Se Gemini ne fa più di una, carica la migliore.',
         'm-arma': 'Allega la tavola del carro. Controlla che la canna sia lunga come sul carro e che dietro la culla non ci sia uno scudo rotondo.',
         'm-personaggio': "Allega il manichino. Se Gemini cambia il corpo, mette un'arma in mano, disegna tasche o macchie mimetiche, rigenera.",
         'm-armifanti': 'Se Gemini disegna armi vere riconoscibili (AK, RPG...) o armi sottili, rigenera.'}
MESHY_NOTE = 'Claude prepara le viste dalla tavola che hai caricato: quando sono pronte, questo passo si apre.'

# Vehicles and weapons without Meshy (2026-12-18, section 9): the director makes the construction sheet in Gemini and
# uploads it; Claude models over it in Blender with MCP. Steps m09 on, after the pilot's eight, one phase per group.
BLUEPRINT = [('APC', [('scafo_apc', 'm09')]),
             ('Carro principale (MBT)', [('scafo_mbt', 'm10')]),
             ('Armi degli scafi', [('arma_ac25', 'm11'), ('arma_c105', 'm12'), ('arma_gl', 'm13'), ('arma_rl', 'm14'),
                                   ('arma_flamer', 'm15'), ('arma_railgun', 'm16'), ('arma_laser', 'm17'),
                                   ('arma_howitzer', 'm18'), ('arma_mlrs', 'm19')])]
BLUEPRINT_NOTE = {
    'm-scafo': ('Allega la tavola del carro leggero. Controlla: le quattro viste piatte e allineate (lato al centro, vista dall\'alto sopra '
                'di essa, fronte a destra, retro a sinistra), la barra di scala in metri, la torretta e il cannone staccati '
                'dallo scafo, nessun modulo. Se Gemini ricopia il carro leggero o mette la prospettiva, rigenera.'),
    'm-mezzo': ('Allega la tavola del carro leggero e la tavola del predone fuciliere. Controlla: le quattro viste piatte e '
                'allineate (lato al centro, vista dall\'alto sopra di essa, fronte a destra, retro a sinistra), la barra '
                'di scala in metri lunga quanto il mezzo, ruote e torretta staccate, nessun uomo a bordo. Se Gemini '
                'ricopia il carro leggero, lo dipinge d\'oliva o mette la prospettiva, rigenera.'),
    'm-mezzo-noi': ('Allega le tavole del carro leggero, dell\'APC e del carro principale. Controlla: le quattro viste piatte e '
                    'allineate (lato al centro, vista dall\'alto sopra di essa, fronte a destra, retro a sinistra), la '
                    'barra di scala in metri lunga quanto il mezzo, ruote e torretta staccate, nessun uomo a bordo, '
                    'oliva e grigio senza rosso né giallo. Se Gemini ricopia uno dei tre scafi, lo dipinge dei colori '
                    'dell\'Orda o mette la prospettiva, rigenera.'),
    'm-arma': ('Allega la tavola del carro leggero. Controlla: le quattro viste piatte e allineate, la barra di scala, la '
               'piastra di attacco rettangolare dietro l\'arma, niente torretta. Se Gemini disegna un carro intero o '
               'un\'arma vera riconoscibile, rigenera.')}


# ---- Soldiers and their weapons on Meshy (section 9.2, from 2026-12-19) ----------------------------------------------
# Step numbers and order from 53, phases from 10: m20-m52 and phases 8-9 are the weapons session's.
FIRST_NEW, FIRST_PHASE = 53, 10
# The approved rifleman and weapons sheets (m03, m04 in the Studio): attached to every new soldier and weapon sheet so
# the whole set keeps one style.
RIFLEMAN_SHEET = {'asset': '7ac9735038e007a23fda718464d2df58', 'label': 'Fuciliere approvato', 'file': 'soldato_fuciliere-c02.png'}
WEAPONS_SHEET = {'asset': '8a93894c1aa3205824e38e1d1e640e43', 'label': 'Armi dei soldati approvate', 'file': 'armafanti_noi-c02.png'}
RIFLEMAN_REF = (". The second attached image is our approved rifleman: the same body, the same style, the same faded "
                "olive, the same level of detail and the same four views; only the role's headgear, equipment and "
                "colours change")
# From the third soldier on (2026-12-19) the approved machine gunner (m61) is attached too.
MG_SHEET = {'asset': '239a8e99ae8366a761c5af997eb72161', 'label': 'Mitragliere approvato', 'file': 'soldato_mitragliere-c01.png'}
MG_REF = (". The second and third attached images are our approved rifleman and machine gunner: the same body, the "
          "same style, the same faded olive, the same level of detail and the same four views; only the role's "
          "headgear, equipment and colours change")
SOLDIER_NOTE = {
    'm-personaggio': "Allega il manichino e le tavole approvate. Se Gemini cambia il corpo, mette un'arma in mano, "
                     "disegna tasche o macchie mimetiche, o il tratto del ruolo non si vede bene dall'alto, rigenera.",
    'm-armifanti': "Allega la tavola delle armi approvata. Se Gemini disegna armi vere riconoscibili o armi sottili, rigenera."}
# The weapons' views cut from the approved sheets (references/concepts/armafanti_noi*/viste), side then top.
_W = lambda side, top: [('lato', side), ('sopra', top)]
# The seven roles (the radio operator dropped 2026-12-19): catalogue entry, sheet step, Meshy step.
SOLDIER_ROLES = [('soldato_mitragliere', 61, 62), ('soldato_anticarro', 63, 64), ('soldato_medico', 65, 66),
                 ('soldato_geniere', 67, 68), ('soldato_cecchino', 69, 70), ('soldato_esploratore', 71, 72),
                 ('soldato_recluta', 73, 74)]
# The soldiers' views cut from their approved sheets (references/concepts/<id>/viste), in Meshy's order.
_V4 = lambda f, l, r, t: [('fronte', f), ('lato', l), ('retro', r), ('tre_quarti', t)]
SOLDIER_VIEWS = {
    'soldato_mitragliere': [('fronte', '7baaffc9ab690c2423224f0f41ef07d3'), ('lato', '882f1b46b99d1e1a5d10a0b0cf57c839'),
                            ('retro', '215f9b824a0e0126f10a3d0f1c69f6ec'), ('tre_quarti', 'c47c14c9f4a63b2a0ade2945226e9f6f')],
    'soldato_anticarro': _V4('3378ff5f74625c4d48067f435409c23b', '9bd9ffbabe764ba27814b30809ebaaa4', 'ce4bfbabb7f82ea8f4454a2f96ede85f', 'c72bdc2228068079c4320edc2ac942c0'),
    'soldato_medico': _V4('5fc7274a6bcd1694e15c31d68f7fbf88', '1307f779e08ed6075a201bb07e55a46a', 'a7225968bfbbee54ef59ff8f4a91d308', '858fd76bfd7956857b8c79ee6a8fbafd'),
    'soldato_geniere': _V4('72400b081961ee19deed0262f3899d1b', '778f7c677785eddc47f8b978dcd3e822', '59bdd7ec7cd28c863fbbc75e9a6dcd34', '6b12a9c9a492533569529c7cf7cbd64d'),
    'soldato_cecchino': _V4('e14053a643ceee845f5279ca61454a1a', '85ff879b7326545fc964fbc194208239', 'f11d5b7b84d2f757f26089ead381eda7', 'db8c4b98099fa4e948eb3accfaa8e295'),
    'soldato_esploratore': _V4('7bc66feed3322191046f78c6759fba0e', '4be72cc42e492511b53dcb7372a436fa', 'bde1c6831046faa959e191f237e0949e', '24364841e0f0f3aaeee45f418de4a8e9'),
    'soldato_recluta': _V4('1150b5cd4b6b00dd33c5ace13a8d5b21', '0473d5f94e5b608c1d8da12c69af2992', '0c3e46e2208b11d247779dc3aeb4fea5', 'c18f3c0bbece5e304f058a94684ca12f'),
}
# The Horde on foot and its dog (director 2026-12-20, «Sì, i predoni»): every sheet in a row, then every Meshy step,
# as for our soldiers. Our approved rifleman gives only the body, the style and the views; the raider rifleman, made
# first, is attached by the director to the others from their own computer (it is not approved yet).
HORDE_REF = (". The second attached image is an approved soldier of the other side, from the same game: copy only its "
             "body, its drawing style, its level of detail and its four views. Do NOT copy its olive uniform, its "
             "helmet or its pack: this figure is an enemy raider, dressed only as described above. The equipment named above on "
             "the back, the chest or the hip is part of the figure and must be drawn; only the hand weapons are left "
             "out. If a third image is attached, it is the Horde's raider rifleman: copy its colours, its wear and its level of detail exactly")
HORDE_NOTE = ("Allega il manichino e il fuciliere approvato (dà solo corpo e stile). Dal secondo predone allega anche la "
              "tavola del predone fuciliere che hai appena fatto, dal tuo computer: tiene uguali i predoni fra loro. "
              "Se Gemini disegna l'uniforme oliva o l'elmetto dei nostri, mette un'arma in mano, cambia il corpo, o il "
              "tratto del ruolo non si vede bene dall'alto, rigenera.")
DOG_NOTE = ("Allega il fuciliere approvato (dà stile e scala). Se Gemini disegna anche l'uomo, un cane in corsa o "
            "seduto, o zampe che si coprono nella vista di lato, rigenera.")
# catalogue entry, sheet step, Meshy step; the order the director makes them (the rifleman first: the others copy it)
HORDE_ROLES = [('orda_fuciliere', 75, 76), ('orda_straccione', 77, 78), ('orda_mitragliere', 79, 80),
               ('orda_lanciarazzi', 81, 82), ('orda_cecchino', 83, 84), ('orda_lanciafiamme', 85, 86),
               ('orda_mortaista', 87, 88), ('orda_kamikaze', 89, 90), ('orda_motociclista', 91, 92),
               ('orda_geniere', 93, 94), ('orda_cane', 95, 96)]
# The Horde's views cut from the director's sheets of 2026-12-21 (references/concepts/<id>/viste), in Meshy's order.
HORDE_VIEWS = {
    'orda_fuciliere': _V4('142bbd7ae8edb238ff9e8efbe6af825d', '57fa70ef83430162411517e88582c42d', 'e08da0fb7789d919d64171427534bbaf', 'db10c6fb25c06b27cdc86dc9b43090a5'),
    'orda_straccione': _V4('13a810c922658817e61b27ee971642ec', '72c59c4e8d1e65420b882bbae06c042b', '189246b98ad229b90a9b80a41f44ff8b', '8e4cfe315e0febbb3171226f60f22e9d'),
    'orda_mitragliere': _V4('b0a9ee13d6993b35507523318ca6121d', 'ba680dc16c41c40d2779273c0317938e', 'c78709bd409224e8d62c337be1e9a383', 'a00b927b19c8dc6fc9fcd2ce6fae37cb'),
    'orda_lanciarazzi': _V4('284da307cde42392069792afc9d3cc2b', 'cb0caa8bf716151510ee990e1bcda60b', '7c8732f10f6f23aa5e133471539801b5', '37dfcd86ed45d5d8ec23b7af917dd16e'),
    'orda_cecchino': _V4('a9144c2b1ed4747d0b5281a10c32cdc6', 'f4dc8f1c70d7129851cdc127ce2ffeee', 'bbff2b08e6ff1daddcec286286971048', '3351e2dfeefb6f7df95f0d72d1b1037f'),
    'orda_lanciafiamme': _V4('bbfd1f715f2244a30d76ee80f3a5e0a3', '6d21031ebe61e7bd7cb5433c39c4d43b', '937026d93077d28048bff2fd9977829f', 'd471f79c4afd4c04975a5958e50a4e4e'),
    'orda_mortaista': _V4('8782057533b700da744372ce5e1c8460', 'fc39d1a781df8bfa0ae574e1e5e35048', '862e6aed78cb16bf9be166c4d68e667a', 'fbdcdc5395a99a36c8efa12f95967a2b'),
    'orda_kamikaze': _V4('8d1604c9b03c839a606a52b22e537a63', '12082e2c2c4cb6ee6f251ffcac296894', '97966d374c19196b6185d3436971c150', 'f6c0e20fa598fedb2fd322fa9654672f'),
    'orda_motociclista': _V4('23d72f5aa1df6925c8a3db91ce825a30', 'ce0a554f306c8267df527f34bb5f9542', '48c4ea493fcfab67471fa8f216b503fb', '1ad358b18b9ec2b3e627ccce077cda79'),
    'orda_geniere': _V4('eec79acedfd9bdb9f22953ab5e59011e', '45e0f6f0fc25ac780c69030b808a8246', '561115274ce27077270620372ace1ded', 'f38e23638015657fd33015ee4f3f0410'),
    'orda_cane': _V4('845d2f01cf4dfef66f357d1b4b6b3fd7', '623bc3ce2e3e5e39b48aa8075a914b10', '1274e372e77970512dfa87d931b407a7', '9f70d0779a30efb6109585273a326351'),
}
# The Horde's new hand weapons (director 2026-12-21, «Armi nuove»): the flamethrower man's lance and the mortarman's
# mortar, a construction sheet each in Gemini, then made by hand in Blender (no Meshy). Attached: our approved weapons
# sheet (style and views) and the raider who carries it (scale and colours).
HORDE_WEAPONS = [('armafanti_orda_lanciafiamme', {'asset': '2554051b685ea840521a8f1f36de092e', 'label': 'Predone lanciafiamme', 'file': 'orda_lanciafiamme-c01.png'}, 97),
                 ('armafanti_orda_mortaio', {'asset': '3d75aee183c09941c3ccea06ae501d24', 'label': 'Predone mortaista', 'file': 'orda_mortaista-c01.png'}, 98)]
HORDE_WEAPON_NOTE = ("Allega le due immagini. Se Gemini disegna fuoco o fumo, armi vere riconoscibili, armi sottili, l'oliva "
                     "dei nostri o l'uomo che la porta, rigenera.")
# The Horde's seven vehicles (coordinator 2026-12-21, pipeline section 14): a construction sheet each in Gemini, then
# made by hand in Blender (no Meshy), every step open at once. Attached: our approved light tank (style, part sizes)
# and the Horde's raider rifleman (colours).
RAIDER_SHEET = {'asset': '7f70ba86081363980f10e8c9b1e79bab', 'label': 'Predone fuciliere', 'file': 'orda_fuciliere-c01.png'}
HORDE_VEHICLES = [('orda_moto', 99), ('orda_buggy', 100), ('orda_tecnica', 101), ('orda_camion', 102),
                  ('orda_carro', 103), ('orda_semovente', 104), ('orda_boss', 105)]
# Our allied vehicles (director 2026-12-21, «I nostri mezzi»): the same construction sheets, then by hand in Blender.
# Attached: our three approved hulls (style, part sizes, our colours and build). The truck has no unit yet.
OUR_HULLS = [HULL_SHEET,
             {'asset': '62b0ae5f54ba713f8f0a66c3f156045b', 'label': 'APC approvato', 'file': 'scafo_apc-c01.png'},
             {'asset': '417bbcdcc2a9dca51b146760cea80775', 'label': 'Carro principale approvato', 'file': 'scafo_mbt-c01.png'}]
# The Horde's structures (director 2026-12-22, «Sì, le strutture»): construction sheets, then by hand in Blender, no
# Meshy. Attached: the light hull (style, part sizes), the raider (the Horde's colours) and the Horde truck's approved
# sheet (how the Horde builds with scrap). The convoy keeps orda_camion: its high sides hide whoever rides in it.
HORDE_TRUCK_SHEET = {'asset': '7453bad930ab552e2a101026a114385f', 'label': 'Camion predoni approvato', 'file': 'orda_camion-c01.png'}
HORDE_STRUCTURES = [('orda_posto_radio', 111), ('orda_deposito', 112), ('orda_palo_radio', 113), ('orda_antenna_ponte', 114),
                    ('orda_gabbia', 115), ('orda_tenda', 116), ('orda_impalcatura', 117)]
STRUCT_NOTE = ("Allega le tre immagini. Controlla: le quattro viste piatte e allineate (fronte al centro, sopra in alto, "
               "lato a destra, retro a sinistra), la barra di scala in metri, l'omino grigio di 1,8 m, lo stato "
               "distrutto (o aperto) in fondo, a parte; pali, sbarre e tralicci grossi, niente fili sottili; rosso, "
               "giallo e rottame dell'Orda. Se manca lo stato distrutto o c'è la prospettiva, rigenera.")
# The Merchants (F4, director 2026-12-22 «aspetta i modelli; aggiorna lo Studio Asset così posso generarli con
# gemini»): one Gemini sheet each, steps 118-124 after the Horde's structures. The vehicles are made by hand in Blender
# over their construction sheet; the men on the calchi we have (no Meshy): the guard on the rifleman, the machine gunner
# on ours, the merchant on the recruit, so each sheet attaches the mannequin and the soldier it starts from. The Horde's
# drape (the sign of a taken settlement) is an m-struttura sheet like the Horde's camps; the flag is every faction's.
RECRUIT_SHEET = {'asset': 'f4b8e566a12b12e1cac932f554130b5c', 'label': 'Recluta approvata', 'file': 'soldato_recluta-c01.png'}
MERCHANT_REF = (". The second attached image is our approved soldier this figure is built on, from the same game: copy its "
                "body, its drawing style, its level of detail, its four views and the size of its gear. Do NOT copy its "
                "olive uniform or its helmet: this figure is a man of the Merchants' caravans, dressed only as described "
                "above, in the Merchants' colours: deep purple #5E3F94, canvas white #F3EFE6 and dark plum #33204F; never "
                "olive, never blood red or yellow")
MERCHANT_NOTE = ("Allega il manichino e la tavola del soldato da cui parte (il calco). Controlla: viola e bianco a strisce "
                 "larghe, porpora scura, niente oliva e niente elmetto; il cappello si legge dall'alto (tesa a disco di "
                 "almeno 40 cm per guardia e mitragliere, cappello alto e bisaccia bianca grande per il mercante); mani "
                 "vuote. Se Gemini disegna l'uniforme oliva, un'arma in mano, strisce sottili o cambia il corpo, rigenera.")
MERCHANT_VEHICLE_NOTE = ("Allega la tavola del carro leggero (stile e misura delle parti). Controlla: le quattro viste piatte "
                         "e allineate (lato al centro, sopra in alto, fronte a destra, retro a sinistra), la barra di scala "
                         "lunga quanto il mezzo, i colori dei Mercanti (viola, bianco tela, porpora scura: niente oliva, "
                         "rosso o giallo), il cerchio bianco della moneta, strisce larghe e poche, nessun uomo a bordo; "
                         "in fondo, a parte, le viste in più: distrutto e, per l'autotreno, parcheggiato col banco aperto "
                         "e la motrice staccata. Se Gemini ricopia il carro leggero, mette la prospettiva o dimentica le "
                         "viste in fondo, rigenera.")
MERCHANT_STEPS = [('mercanti_autotreno', [HULL_SHEET], 118), ('mercanti_blindo', [HULL_SHEET], 119),
                  ('mercanti_guardia', [MANNEQUIN, RIFLEMAN_SHEET], 120), ('mercanti_mitragliere', [MANNEQUIN, MG_SHEET], 121),
                  ('mercanti_mercante', [MANNEQUIN, RECRUIT_SHEET], 122),
                  ('orda_drappo', [HULL_SHEET, RAIDER_SHEET, HORDE_TRUCK_SHEET], 123),
                  ('bandiera_fazioni', [HULL_SHEET], 124)]
OBJECT_NOTE = ("Allega le immagini del passo. Controlla: le quattro viste piatte e allineate (fronte al centro, sopra in "
               "alto, lato a destra, retro a sinistra), la barra di scala in metri, l'omino grigio di 1,8 m, lo stato "
               "distrutto o abbattuto in fondo, a parte; pali, sbarre e tralicci grossi, niente fili sottili; i colori "
               "scritti nel soggetto, senza il rosso e il giallo dell'Orda. Se manca lo stato in fondo o c'è la "
               "prospettiva, rigenera.")
# The flag of every faction (coordinator 2026-12-22, fazioni.md 5 n. 5 and 6.2): one mesh, the pole and seven cloths in
# a row, the six factions and the Horde; it takes the Horde's flag's place, step 124.
FLAG_NOTE = ("Allega la tavola del carro leggero. Controlla: le quattro viste dell'asta col telo blu, poi la fila dei "
             "sette teli piatti, tutti della stessa forma e misura, ciascuno nei suoi due colori con un segno solo e "
             "grande (pentagono a casa, cerchio, X, ingranaggio, mezzaluna, chevron, rombo); in fondo l'asta abbattuta; "
             "asta e traversa grosse. Se i teli cambiano forma, hanno segni piccoli, bordi o scritte, o manca un telo, "
             "rigenera.")
STEP_NOTE = {'bandiera_fazioni': FLAG_NOTE}
# The other factions (coordinator 2026-12-22, design/fazioni.md 3 and 6.2): one Gemini sheet each, no Meshy, in the
# order Free Peoples, Deserters, Cult, Rats, steps 125 on. The men start from the calchi in references/meshy/, so each
# man's sheet attaches the mannequin and the approved sheet of the soldier he is built on; each faction must read
# apart from the others at game distance by its outline and its one dominant colour.
FACTION_LOOK = {
    'coloni': ('a man of the Free Peoples, villagers who keep their wells', 'ultramarine blue #2E63B8, walnut brown #4A3324 and pale periwinkle #9AAEE6',
               "poncho blu oltremare largo a trapezio, bruno noce, niente elmetto"),
    'disertori': ('a deserter, a trained soldier who left the war', 'two blacks, charcoal #222327 and a slightly lighter #383a40, and chalk white #EEEDE8',
                  "tutto in due neri, niente cappotto, X bianca larga sul petto, sulla schiena e sull'elmetto, nessuna insegna"),
    'culto': ('a fanatic of the Rust Cult', 'bone white #E2D8C0, pitch black #1D1719 and rust #8A4A2B',
              "tunica bianco osso a strisce nere larghe, cappuccio ruggine basso e floscio (mai bianco a punta), niente rosso o giallo"),
    'ratti': ('a member of the Desert Rats, an order of scientists in arms', 'sheet grey #7C7F84, tail pink #D47FA3 and tar black #1E1B1C',
              "tuta grigio lamiera, casco a cupola rosa (il rosa si vede dall'alto), niente stracci e niente esoscheletro")}
FACTION_REF = (". The second attached image is the approved soldier this figure is built on, from the same game: copy its "
               "body, its drawing style, its level of detail, its four views and the size of its gear. Dress it only as "
               "described above (where the description names that soldier's helmet, pack or gear, keep its shape): this "
               "figure is %s, in %s; never olive, never the Horde's blood red and yellow")
FACTION_NOTE = ("Allega il manichino e la tavola del soldato da cui parte (il calco). Controlla: %s; il tratto del ruolo si "
                "legge dall'alto; mani vuote. Se Gemini copia l'uniforme o i colori del calco, mette un'arma in mano, "
                "disegna strisce sottili o cambia il corpo, rigenera.")
FACTION_VEHICLE_NOTE = ("Allega la tavola del carro leggero (stile e misura delle parti). Controlla: le quattro viste piatte e "
                        "allineate (lato al centro, sopra in alto, fronte a destra, retro a sinistra), la barra di scala "
                        "lunga quanto il mezzo, i colori scritti nel soggetto (niente oliva, rosso o giallo), il segno della "
                        "fazione grande sul tetto, nessun uomo a bordo; in fondo, a parte, il mezzo distrutto. Se Gemini "
                        "ricopia il carro leggero, mette la prospettiva o dimentica la vista in fondo, rigenera.")
_S = lambda asset, label, file: {'asset': asset, 'label': label, 'file': file}
AT_SHEET = _S('18950c3b1130f42b075403209ed4e792', 'Anticarro approvato', 'soldato_anticarro-c01.png')
MEDIC_SHEET = _S('6e0bb52dfecf7f055a8fff3b754a0f62', 'Medico approvato', 'soldato_medico-c01.png')
SNIPER_SHEET = _S('26a1f14a34c9a79e29108ffb4e1cc2ed', 'Cecchino approvato', 'soldato_cecchino-c01.png')
SCOUT_SHEET = _S('0c8c19b11582d8bf6e86c431bc648303', 'Esploratore approvato', 'soldato_esploratore-c01.png')
RABBLE_SHEET = _S('bb9e08b06dd4f7da27d0bbc80bbf3d92', 'Straccione approvato', 'orda_straccione-c01.png')
BOMBER_SHEET = _S('9549eee6b1163942f5620146a3baef99', 'Kamikaze approvato', 'orda_kamikaze-c01.png')
FLAMER_SHEET = _S('2554051b685ea840521a8f1f36de092e', 'Lanciafiamme approvato', 'orda_lanciafiamme-c01.png')
FREE_STEPS = [('coloni_miliziano', [MANNEQUIN, RECRUIT_SHEET], 125), ('coloni_vedetta', [MANNEQUIN, SNIPER_SHEET], 126),
              ('coloni_guaritore', [MANNEQUIN, MEDIC_SHEET], 127), ('coloni_furgone', [HULL_SHEET], 128)]
DESERTER_STEPS = [('disertori_fuciliere', [MANNEQUIN, RIFLEMAN_SHEET], 129), ('disertori_mitragliere', [MANNEQUIN, MG_SHEET], 130),
                  ('disertori_anticarro', [MANNEQUIN, AT_SHEET], 131), ('disertori_predone', [MANNEQUIN, RAIDER_SHEET], 132),
                  ('disertori_tenda', [HULL_SHEET, RIFLEMAN_SHEET], 133)]
CULT_STEPS = [('culto_zelota', [MANNEQUIN, RABBLE_SHEET], 134), ('culto_profeta', [MANNEQUIN, RABBLE_SHEET], 135),
              ('culto_portatore', [MANNEQUIN, BOMBER_SHEET], 136), ('culto_fiamma', [MANNEQUIN, FLAMER_SHEET], 137),
              ('culto_totem', [HULL_SHEET, RABBLE_SHEET], 138), ('culto_pira', [HULL_SHEET, RABBLE_SHEET], 139)]
RAT_STEPS = [('ratti_tecnico', [MANNEQUIN, SCOUT_SHEET], 140), ('ratti_lettore', [MANNEQUIN, SCOUT_SHEET], 141),
             ('ratti_guardiano', [MANNEQUIN, MG_SHEET], 142), ('ratti_torretta', [HULL_SHEET], 143),
             ('ratti_rover', [HULL_SHEET], 144), ('ratti_antenna', [HULL_SHEET], 145), ('ratti_generatore', [HULL_SHEET], 146)]
# The factions' people on Meshy (director 2026-12-22: «i modelli di esseri umani li devo fare in Meshy come sempre, e poi
# tu ricalchi»): one Meshy step each from its approved Gemini sheet's four cut views, as the Horde's raiders; then the
# hand retopology over that GLB. Vehicles and objects stay by hand from their sheets. Catalogue entry, step id.
FACTION_MESHY = [('mercanti_guardia', 147), ('mercanti_mitragliere', 148), ('mercanti_mercante', 149),
                 ('coloni_miliziano', 150), ('coloni_vedetta', 151), ('coloni_guaritore', 152),
                 ('disertori_fuciliere', 153), ('disertori_mitragliere', 154), ('disertori_anticarro', 155),
                 ('disertori_predone', 156), ('culto_zelota', 157), ('culto_profeta', 158), ('culto_portatore', 159),
                 ('culto_fiamma', 160), ('ratti_tecnico', 161), ('ratti_lettore', 162), ('ratti_guardiano', 163)]
# Their views cut from the approved sheets (references/concepts/<id>/viste), in Meshy's order.
FACTION_VIEWS = {
    'mercanti_guardia': _V4('6180f37dde4fcabdcdf702da3f370b69', '65677b93734c027f0f5bae72fc60c633', 'cf71dcccdb7380bb8857da03b165f872', '4835bb71d64507e25ae3901279340126'),
    'mercanti_mitragliere': _V4('028ef5f4b715184bad56e4928e91d391', 'ce53cca6a7bd8019697d22ba64f4fd86', '1869e2d67d07b064f613385be84cd434', 'daed1cc2e561bd82f6772d96422db045'),
    'mercanti_mercante': _V4('aa372d8c4d21e3c06582a1ada0de5fc9', '03c585f5212b0aabc1725dac712ac4a8', '550c02f37278621e6003abbe573973c0', 'c21cde30e344e052cc49c8637ab70a54'),
    'coloni_miliziano': _V4('de5e7c9f1273b3b7e46919ad05c88739', '2930ac68ef37a263e0407b9608d64977', '8d86035da8afeabaf2573444fe696375', '13b8e180e318556784d0c1d0236c5fdd'),
    'coloni_vedetta': _V4('f81b6a143e13c75c57be36b81f9d1397', '626ea189b3c723a54c39fe28e5892003', '9c947dd38a3669944fb42442292f41e1', '505a489bcdc1a2a5a372cf4c17fb14f1'),
    'coloni_guaritore': _V4('db70d833e317fac914a61af71c173540', 'b371e491719cf3db087b1de66841932e', '21ad48f65c53f2ae561b8d1f6654975a', '3bdcb92b83cb7882a564f37c729ee0a3'),
    'disertori_fuciliere': _V4('003c2e942815f59d5161a01e16eb87c2', '2abece9442e5e4e12db33f830d139f8b', '7a290ed92283f75351cd80cd0f24f8c5', '043c0d09220a440db71420217ea1d2b6'),
    'disertori_mitragliere': _V4('7f38c5898b7e1c2901976e2d52468a2f', '4ce8d1aae88e59a4bd891456eb887b65', '7691300191322c69d81079096a49102a', '4d7fcc3ad5f421455d9214f91dee29f1'),
    'disertori_anticarro': _V4('e511c82cb368af1882537fcc5ae60d77', 'a9e890b72df09a4c9369fd8f87198cf4', '69fb5db8c11d0e6fe19c080854e61618', '0b13268bfef82d9b10bafa829e2082f3'),
    'disertori_predone': _V4('1bad4e05dccca669e1004ea2f03377e3', '6a99933601bdad18e9ac3d545319656f', 'd9efb6e0cc34fd5f88ea561d1df85d5e', 'c1b810d762ecd9b5f3283671322bab08'),
    'culto_zelota': _V4('55233017f5ee002be95fb10d110282bd', 'ebaa3f6aa36c2983f1281056f330049f', '4fceb8b34483e723a23c0403e5942ef4', 'ae67b721fd8d016699e01d72c2d9e769'),
    'culto_profeta': _V4('eba31adf57ace0d06619f0fe4b112aef', '523cb6ababa6b215197741d1141bdf0c', '86079ec0f4000cf37c445b719ac0d16b', '0bba2f9e737891c0bddc153a58c7a4a2'),
    'culto_portatore': _V4('cbb8bf92167a879cc7c1a08e89303f0a', '54bccba675e26d2251eea57e13118b13', '251b9c96875cf4d22525ec05004392cd', 'a47a18c5dbbcaf145c9d8b7104949a8d'),
    'culto_fiamma': _V4('2be23e7dbc724d335935ea73cb9b443d', '0e335d736e17dce60d0893ba55f9439d', 'ef5865f7d1ba425efb5b309c44e385ba', '6a83c038bbe0567d12e1080cfb27bde0'),
    'ratti_tecnico': _V4('2d11a27eab441b6f217505eeb3325df7', '76f298982eb716b4e47cba241eadee8b', 'cb3957f1d297aeb9a3b36eb77c4ff1ce', '4b248849e177b89a46f761bae411e56c'),
    'ratti_lettore': _V4('98d844ded140e3c3913eb087cb9fdfc9', '73d59ddaadbf760e9834fb383c75e4e0', 'debe33e15a66f0fd8712c61e58767ba2', '3f36e7d536681ff92d5b428f8af7725e'),
    'ratti_guardiano': _V4('c49ee85bec2ec5e97bda14aef098962a', '4ea674ef02f66a615d12b1d42d909ce1', '98ec85a24aa5514786988e125c0cab2f', '96308faf3c9f8e0f8fb3b8186c3d4fd0'),
}
# The Desert Rats' new units (design/ratti-nuove-unita.md, cards approved by the director 2026-12-23), steps 164-173 in
# the coordinator's order: the three hulls to pilot, then each super specialist's sheet and right after it his Meshy
# step (every person from the director's Meshy GLB, then traced), then their two weapons and the scout drone. The
# approved Rats sheets give the faction's look: the rover for the hulls, the warden and the technician for the people.
RAT_ROVER_SHEET = _S('743b051c96ea132f586ae2ae533c4a9a', 'Rover dei Ratti approvato', 'ratti_rover-c01.png')
RAT_WARDEN_SHEET = _S('6ea6cab860103096782a5bcf5c2c8a0c', 'Guardiano dei Ratti approvato', 'ratti_guardiano-c01.png')
RAT_TECH_SHEET = _S('4bc3e58bec5e62bc306cc48499d3a262', 'Tecnico dei Ratti approvato', 'ratti_tecnico-c01.png')
RAT_HULL_REF = (". The second attached image is the approved six-wheeled rover of the Desert Rats, from the same game: copy "
                "only its colours, its crescent moon sign and its clean precise build, not its shape. An original machine "
                "of this game: not a copy of any vehicle, robot or design from a film, game or toy")
RAT_MECH_SHAPE = _S('e451ec3144fbc940d2bb1e0645a46899', 'Sagoma in scala del mech', 'mech-sagoma-compatta.png')
RAT_MECH_REF = (". The second attached image is the approved technician of the Desert Rats, from the same game: it gives only the "
                "faction's grey and pink, its clean precise build and the feeling of its closed helmet; do not draw the figure. "
                "The third attached image is the massing diagram described above. An original machine of this game: not a copy "
                "of any vehicle, robot or design from a film, game or toy")
RAT_MAN_REF = (". The second attached image is an approved %s of the Desert Rats, from the same game: copy its body, its "
               "drawing style, its level of detail, its four views and its colours; dress the figure only as described "
               "above. Never olive, never the Horde's blood red and yellow. An original design of this game: not a copy of "
               "any suit or armour from a film or game")
RAT_SNIPER_REF = (". The second attached image is the approved six-wheeled rover of the Desert Rats, from the same game: it gives ONLY "
                  "the faction's colours, grey and pink, and how clean its things are; do not draw it and take no shape from it. Never "
                  "olive, never the Horde's blood red and yellow. An original design of this game: not a copy of any suit or armour "
                  "from a film or game")
RAT_EXO_REF = (". The second attached image is the approved technician of the Desert Rats, from the same game: copy its "
               "drawing style, its level of detail and its colours, and use its one-piece suit for the pilot; it does not "
               "give the size or the shape of the machine. Never olive, never the Horde's blood red and yellow. An original "
               "design of this game: not a copy of any machine from a film or game")
RAT_GUN_REF = (". The first attached image is the approved sheet of our soldiers' hand weapons, from the same game: copy its "
               "drawing style, its two views and its chunky proportions, not its weapons. The second attached image is the "
               "approved technician of the Desert Rats: it gives only the faction's colours and how clean its gear is; do "
               "not draw the figure. An original design of this game: not a copy of any weapon from a film or game")
RAT_HULL_NOTE = ("Allega la tavola del carro leggero (stile e misura delle parti) e quella del rover dei Ratti (colori e "
                 "segno). Controlla: le quattro viste piatte e allineate (lato al centro, sopra in alto, fronte a destra, "
                 "retro a sinistra), la barra di scala, grigio lamiera con il rosa sulle superfici viste dall'alto e la "
                 "mezzaluna nera grande, niente oliva, rosso o giallo, nessun uomo a bordo; in fondo, a parte, il mezzo "
                 "distrutto. %s Se Gemini mette la prospettiva, dimentica la vista in fondo o disegna un mech, un robot o "
                 "un carro di un film o di un gioco che riconosci, rigenera.")
RAT_MAN_NOTE = ("Allega il manichino e la tavola del Ratto da cui parte. Controlla: %s; mani vuote, l'arma si fa a parte; "
                "corpo neutro, viso senza barba né trucco (nessun sesso: il ricalco toglie quello che resta). Se Gemini "
                "mette un'arma in mano, copia la divisa del calco o cambia il corpo, rigenera. Poi carica la tavola: "
                "Claude ne taglia le quattro viste e apre il passo di Meshy che segue.")
RAT_EXO_NOTE = ("Allega il manichino (solo il corpo del pilota) e la tavola del tecnico dei Ratti (tuta e colori), non più "
                "quella del guardiano. Controlla: una macchina grande, circa una volta e mezza il pilota e molto più larga, "
                "con braccia e gambe sue, grosse; il pilota in piedi dentro, visibile davanti, con i piedi sulle pedane e "
                "non a terra; due pinze vuote; piastre militari, niente giallo da cantiere, strisce, lampeggianti o forche; "
                "viso neutro senza barba né trucco. Se viene sottile o aderente al corpo, chiusa come un robot o uguale a "
                "quella del film, rigenera. Poi carica la tavola: Claude ne taglia le quattro viste e apre il passo di Meshy "
                "che segue.")
RAT_GUN_NOTE = ("Allega la tavola delle armi dei soldati (stile e viste) e quella del tecnico dei Ratti (colori). "
                "Controlla: l'arma sola, vista di lato e da sopra, l'omino grigio di 1,8 m per la scala, grigio lamiera e "
                "canna scura con il rosa dove il soggetto lo dice, forme grosse e pulite. Se Gemini disegna un'arma vera o "
                "di un film che riconosci, parti sottili o un uomo che la tiene, rigenera.")
RAT_DRONE_NOTE = ("Allega la tavola del carro leggero e quella del tecnico dei Ratti (colori). Controlla: le quattro viste "
                  "piatte e allineate, la barra di scala e l'omino grigio di 1,8 m (il drone gli arriva sotto il "
                  "ginocchio), il rosa sopra con la mezzaluna, gli anelli dei rotori grossi; in fondo il drone caduto e "
                  "rotto. Se mette la prospettiva o dimentica lo stato in fondo, rigenera.")
RATS_NEW = {
    'ratti_mech': (RAT_MECH_REF, "Allega le tre immagini: la tavola del carro leggero (stile e misura delle parti), quella del "
                   "tecnico dei Ratti (solo colori e pulizia) e la sagoma in scala (proporzioni e giunture). Il rover non serve più: "
                   "tirava il torso verso la forma dei mezzi a ruote. Controlla: 1) il torso è compatto, lungo quanto largo, come un "
                   "casco chiuso, senza muso né parabrezza; 2) nella vista dall'alto le due gambe si vedono, fra il torso e i "
                   "cannoni; 3) di lato ogni gamba ha tre segmenti e quattro giunture, ginocchio in avanti e tallone alzato "
                   "all'indietro; 4) i piedi hanno tre dita separate davanti e una dietro, mai una piastra piatta; 5) le due gambe "
                   "nella stessa posa e il torso staccato dal bacino con l'anello su cui gira; 6) quattro viste piatte e allineate, "
                   "barra di scala, rosa sopra con la mezzaluna nera, quattro attacchi vuoti per i moduli, ugelli dei Jump Jets; in "
                   "fondo il mech distrutto. Se il torso si allunga, le gambe hanno due segmenti o somiglia a un mech di un film o di "
                   "un gioco che riconosci, rigenera."),
    'ratti_hovertank': (RAT_HULL_REF, RAT_HULL_NOTE % "Massiccio e basso come un carro pesante, non un cuneo leggero; "
                        "niente ruote né cingoli, le grosse piastre laterali al loro posto, lo spazio fra scafo e terreno in "
                        "tutte le viste; due reattori grandi incassati nel retro; una sola arma principale; il ponte piatto "
                        "e vuoto tutto intorno alla torretta: nessuna cupola, tamburo o cassa dietro, perché col cannone "
                        "deve fare il giro completo."),
    'ratti_carro_modulare': (RAT_HULL_REF, RAT_HULL_NOTE % "Otto ruote, quattro per lato, niente cingoli; il tetto dello "
                             "scafo piatto, senza nessuna cassa dietro la torretta, che deve poter girare tutta intorno; la "
                             "truppa dentro lo scafo, con la rampa dietro; tre armi principali, una sola in posizione di "
                             "tiro e due nella rastrelliera attaccata alla torretta; il braccio robotico ripiegato sul suo "
                             "fianco."),
    'ratti_armatura': (RAT_EXO_REF, RAT_EXO_NOTE),
    'ratti_mimetico': (RAT_SNIPER_REF, "Allega il manichino e la tavola del rover dei Ratti (solo i colori), non più quella "
                       "del tecnico: il suo casco faceva uscire un motociclista. Controlla: un cecchino con cappuccio largo e "
                       "mantellina a punte irregolari, la tuta a grandi pannelli in tre grigi, un solo oculare tondo sull'occhio "
                       "destro, il computer sull'avambraccio, il rosa solo su bordo del cappuccio, spalle e scatola dietro; "
                       "niente casco né visiera intera; mani vuote, l'arma si fa a parte; corpo neutro, viso senza barba né "
                       "trucco. Se esce una tuta liscia e lucida, un'arma in mano o foglie vere, rigenera. Poi carica la tavola: "
                       "Claude ne taglia le quattro viste e apre il passo di Meshy che segue."),
    'armafanti_ratti_plasma': (RAT_GUN_REF, RAT_GUN_NOTE),
    'armafanti_ratti_railgun': (RAT_GUN_REF, RAT_GUN_NOTE),
    'ratti_drone': ('', RAT_DRONE_NOTE)}
# the views cut from the director's sheets (viste.py), for the Meshy steps of the super specialists
RATS_NEW_VIEWS = {
    'ratti_armatura': _V4('cc7823cd9984bf08305683a9e0b552bc', '05e505be7c640502a21435b24fa2ed99', '33f60d80893871da9972b159700d340d', '78b2a3c2ce6296a715170d452b5fdd89'),
    'ratti_mimetico': _V4('e1eb32c2ea426c7da30568e49862ed61', 'ba307b9f738c3bceba540429bcc3c596', 'a3a808a873288ae47dc235260d3245ee', '401e1157f24493d96d2a3467312e001f'),
}
# Passo 164, the mech's first sheet, is done and stays in the Studio: the director had the mech redrawn (2026-12-24,
# three-segment legs and articulated feet), and its new sheet is Passo 174.
STEP_TITLE = {174: 'Mech nuovo: la tavola di costruzione in Gemini'}
RATS_NEW_STEPS = [('closed', 'ratti_mech', 164),
                  ('sheet', 'ratti_hovertank', [HULL_SHEET, RAT_ROVER_SHEET], 165),
                  ('sheet', 'ratti_carro_modulare', [HULL_SHEET, RAT_ROVER_SHEET], 166),
                  ('sheet', 'ratti_armatura', [MANNEQUIN, RAT_TECH_SHEET], 167),
                  ('meshy', 'ratti_armatura', None, SHEET_VIEWS['m-esoscheletro'], RATS_NEW_VIEWS.get('ratti_armatura'), 168),
                  ('sheet', 'ratti_mimetico', [MANNEQUIN, RAT_ROVER_SHEET], 169),
                  ('meshy', 'ratti_mimetico', None, SHEET_VIEWS['m-personaggio'], RATS_NEW_VIEWS.get('ratti_mimetico'), 170),
                  ('sheet', 'armafanti_ratti_plasma', [WEAPONS_SHEET, RAT_TECH_SHEET], 171),
                  ('sheet', 'armafanti_ratti_railgun', [WEAPONS_SHEET, RAT_TECH_SHEET], 172),
                  ('sheet', 'ratti_drone', [HULL_SHEET, RAT_TECH_SHEET], 173),
                  ('sheet', 'ratti_mech', [HULL_SHEET, RAT_TECH_SHEET, RAT_MECH_SHAPE], 174)]
ALLIED_VEHICLES = [('alleato_jeep', 106), ('alleato_semicingolato', 107), ('alleato_carro', 108),
                   ('alleato_cacciacarri', 109), ('alleato_camion', 110)]
SOLDIER_STEPS = [
    ('Armi dei soldati · Meshy', [
        ('meshy', 'armafanti_noi', 'Carabina (geniere): il modello in Meshy', ['lato', 'sopra'],
         _W('32fc8f0d9a54b029c056b1ca29eb1248', 'db324be0221d09b41e55eab5e4e274be')),
        ('meshy', 'armafanti_noi', 'Fucile di precisione (cecchino): il modello in Meshy', ['lato', 'sopra'],
         _W('e4e401090cad1e73ff6ba16d669f2790', '14b0f51ef00163fce72e9b64f512e255')),
        ('meshy', 'armafanti_noi', 'Mitragliatrice (mitragliere): il modello in Meshy', ['lato', 'sopra'],
         _W('2df8339f4e943423b2497a404571fb1e', '00d250b2d180fa6f92ed9e264079fd01')),
        ('meshy', 'armafanti_noi', 'Lanciarazzi (anticarro): il modello in Meshy', ['lato', 'sopra'],
         _W('a89a61443160cb098950815d414f1a83', '897af2c15356b0943bf8b5f75e1077ef')),
        ('meshy', 'armafanti_noi', 'Pistola (medico): il modello in Meshy', ['lato', 'sopra'],
         _W('1f90bb659f448c70cb63dc20d4bf6ddf', 'c9a7d6c86ece4b03483770d859e3cf55')),
        ('sheet', 'armafanti_noi_b', [WEAPONS_SHEET]),
        ('meshy', 'armafanti_noi_b', "Fucile della recluta: il modello in Meshy", ['lato', 'sopra'],
         _W('70b8dfefef1c06a525703bd77cc76257', '2fcbd6fd86a36c7e6a763c05524305f0')),
        ('meshy', 'armafanti_noi_b', "Fucile dell'esploratore: il modello in Meshy", ['lato', 'sopra'],
         _W('8067be3c4fcc2cfacc2ab1928ed25010', '97024296c62eb6f424d7f8d7554e9d01'))]),
    # all the soldiers' sheets in a row, then all their Meshy steps (director 2026-12-19: every concept at once); the
    # step ids stay those first written (sheet m61, m63... Meshy m62, m64...), the order comes from `ord`
    ('Soldati · tavole in Gemini', [('sheet', i, [MANNEQUIN, RIFLEMAN_SHEET] + ([] if i == 'soldato_mitragliere' else [MG_SHEET]), sid)
                                    for i, sid, _ in SOLDIER_ROLES]),
    ('Soldati · modelli in Meshy', [('meshy', i, None, SHEET_VIEWS['m-personaggio'], SOLDIER_VIEWS.get(i), mid)
                                    for i, _, mid in SOLDIER_ROLES]),
    ('Orda · tavole in Gemini', [('sheet', i, [RIFLEMAN_SHEET] if i == 'orda_cane' else [MANNEQUIN, RIFLEMAN_SHEET], sid)
                                 for i, sid, _ in HORDE_ROLES]),
    ('Orda · modelli in Meshy', [('meshy', i, None, SHEET_VIEWS['m-personaggio'], HORDE_VIEWS.get(i), mid)
                                 for i, _, mid in HORDE_ROLES]),
    ('Orda · armi da mano', [('sheet', i, [WEAPONS_SHEET, raider], sid) for i, raider, sid in HORDE_WEAPONS]),
    ('Orda · mezzi, tavole di costruzione', [('sheet', i, [HULL_SHEET, RAIDER_SHEET], sid) for i, sid in HORDE_VEHICLES]),
    ('Nostri mezzi, tavole di costruzione', [('sheet', i, OUR_HULLS, sid) for i, sid in ALLIED_VEHICLES]),
    ("Orda · strutture, tavole di costruzione", [('sheet', i, [HULL_SHEET, RAIDER_SHEET, HORDE_TRUCK_SHEET], sid)
                                                 for i, sid in HORDE_STRUCTURES]),
    ('Mercanti · tavole in Gemini (F4)', [('sheet', i, att, sid) for i, att, sid in MERCHANT_STEPS]),
    ('Popoli Liberi · tavole in Gemini', [('sheet', i, att, sid) for i, att, sid in FREE_STEPS]),
    ('Disertori · tavole in Gemini (F5)', [('sheet', i, att, sid) for i, att, sid in DESERTER_STEPS]),
    ('Culto della Ruggine · tavole in Gemini (F6)', [('sheet', i, att, sid) for i, att, sid in CULT_STEPS]),
    ('Ratti del Deserto · tavole in Gemini (F7)', [('sheet', i, att, sid) for i, att, sid in RAT_STEPS]),
    ('Fazioni · persone in Meshy', [('meshy', i, None, SHEET_VIEWS['m-personaggio'], FACTION_VIEWS.get(i), sid)
                                    for i, sid in FACTION_MESHY]),
    ('Ratti del Deserto · scafi e super specialisti', RATS_NEW_STEPS),
]


def studio_steps():
    """The director's steps of the pilot, documents modpassi/mNN, asset by asset (one phase per asset).

    This generator owns only the steps it returns (m01-m19). Write them to the Studio path by path (create or update),
    never by replacing or clearing the modpassi collection: m20-m52 (new weapons' sheets and weapon-effect concepts) are
    the weapons session's (production/piano-armi.md), written straight to the Studio. The same holds for
    config/templates, which seed.py rebuilds whole: merge it into the Studio, never overwrite it (m-effetto is theirs)."""
    cat = catalogue()
    steps = {}
    for k, (i, name, sheet, model) in enumerate(PILOT):
        a = cat[i]
        att = [MANNEQUIN] if a['tavola'] == 'm-personaggio' else ([HULL_SHEET] if a['tavola'] == 'm-arma' else [])
        steps['modpassi/' + sheet] = {
            'ord': 2 * k + 1, 'title': name + ': la tavola in Gemini', 'tpl': a['tavola'], 'subject': a['soggetto'],
            'card': 'mod:' + i, 'ready': True, 'attach': att, 'phase': k + 1, 'phaseName': name, 'phaseEnd': False,
            'done': False, 'note': NOTES.get(a['tavola'], '')}
        views = VIEWS.get(i)
        names = [v for v, _ in views] if views else SHEET_VIEWS[a['tavola']]
        steps['modpassi/' + model] = {
            'ord': 2 * k + 2, 'kind': 'meshy', 'title': MESHY_TITLE.get(i, name + ': il modello in Meshy'), 'card': 'mod:' + i,
            'ready': bool(views), 'attach': [{'asset': x, 'label': LABEL_IT[v], 'file': '%d-%s-%s.png' % (n + 1, i, v)}
                                             for n, (v, x) in enumerate(views or [])],
            'msg': meshy_msg(a, names), 'phase': k + 1, 'phaseName': name, 'phaseEnd': True, 'done': False,
            'note': '' if views else MESHY_NOTE}
    # vehicles and weapons without Meshy: only the Gemini construction sheet; the model is Claude's, in Blender
    n, ph = 2 * len(PILOT), len(PILOT)
    for group, items in BLUEPRINT:
        ph += 1
        for j, (i, doc) in enumerate(items):
            a = cat[i]
            n += 1
            steps['modpassi/' + doc] = {
                'ord': n, 'title': a['nome'] + ': la tavola di costruzione in Gemini', 'tpl': a['tavola'],
                'subject': a['soggetto'], 'card': 'mod:' + i, 'ready': True, 'attach': [HULL_SHEET], 'phase': ph,
                'phaseName': group, 'phaseEnd': j == len(items) - 1, 'done': False,
                'note': BLUEPRINT_NOTE[a['tavola']]}
    # soldiers and their weapons on Meshy (from 2026-12-19): steps m53 on, phases 10 on, after the weapons session's
    # m20-m52 (phases 8-9, tools/asset-pipeline/studio/armi-passi.json)
    n, ph = FIRST_NEW - 1, FIRST_PHASE - 1
    for group, items in SOLDIER_STEPS:
        ph += 1
        for j, item in enumerate(items):
            n += 1
            sid = item[-1] if isinstance(item[-1], int) else n     # an explicit step id, or the running number
            if item[0] == 'closed':     # a step made and replaced by a later one: it keeps its number, the Studio its text
                continue
            if item[0] == 'meshy':
                i, title, views, ready = item[1:5]
                title = title or cat[i]['nome'] + ': il modello in Meshy'
                stem = title.split(':')[0].split(' (')[0].lower().replace(' ', '_').replace("'", '')
                d = {'kind': 'meshy', 'title': title, 'card': 'mod:' + i,
                     'ready': bool(ready),
                     'attach': [{'asset': x, 'label': LABEL_IT[v], 'file': '%d-%s-%s.png' % (k + 1, stem, v)}
                                for k, (v, x) in enumerate(ready or [])],
                     'msg': meshy_msg(cat[i], views), 'done': False,
                     'note': (NEUTRAL_NOTE if i in FACTION_VIEWS or i in RATS_NEW_VIEWS or not ready else '') if ready else MESHY_NOTE}
            else:
                i, att = item[1:3]
                a = cat[i]
                if i in RATS_NEW:                # the Rats' new units: their own reference sentence and checks
                    ref, note = RATS_NEW[i]
                    if a['tavola'] == 'm-oggetto':
                        m = a['misura']
                        ref = '; about %g m long, %g m wide and %g m tall' % (m['lunghezza'], m['larghezza'], m['altezza'])
                elif a['tavola'] == 'm-mezzo':     # the length the scale bar must run, and the footprint to keep
                    m = a['misura']
                    ref = '; about %g m long and %g m wide' % (m['lunghezza'], m['larghezza'])
                    note = (MERCHANT_VEHICLE_NOTE if a['fazione'] == 'mercanti' else
                            FACTION_VEHICLE_NOTE if a['fazione'] in FACTION_LOOK else
                            BLUEPRINT_NOTE['m-mezzo-noi' if a['fazione'] == 'noi' else 'm-mezzo'])
                elif a['tavola'] in ('m-struttura', 'm-oggetto'):     # the size to keep: its place in the game
                    m = a['misura']
                    ref = '; about %g m long, %g m wide and %g m tall' % (m['lunghezza'], m['larghezza'], m['altezza'])
                    note = STRUCT_NOTE if a['tavola'] == 'm-struttura' else OBJECT_NOTE
                elif a['tavola'] == 'm-animale':
                    ref, note = '', DOG_NOTE
                elif a['fazione'] == 'orda' and a['tavola'] == 'm-armifanti':
                    ref, note = '', HORDE_WEAPON_NOTE
                elif a['fazione'] == 'orda':
                    ref, note = HORDE_REF, HORDE_NOTE
                elif a['fazione'] == 'mercanti':
                    ref, note = MERCHANT_REF, MERCHANT_NOTE
                elif a['fazione'] in FACTION_LOOK:
                    who, colours, check = FACTION_LOOK[a['fazione']]
                    ref, note = FACTION_REF % (who, colours), FACTION_NOTE % check
                else:
                    ref = (MG_REF if MG_SHEET in att else RIFLEMAN_REF) if a['tavola'] == 'm-personaggio' else ''
                    note = SOLDIER_NOTE[a['tavola']]
                what = ': la tavola di costruzione in Gemini' if a['tavola'] in ('m-mezzo', 'm-struttura', 'm-oggetto') else ': la tavola in Gemini'
                d = {'title': a['nome'] + what, 'tpl': a['tavola'], 'card': 'mod:' + i, 'ready': True,
                     'subject': a['soggetto'] + ref, 'attach': att, 'done': False, 'note': STEP_NOTE.get(i, note)}
            d['title'] = STEP_TITLE.get(sid, d['title'])
            d.update(ord=n, phase=ph, phaseName=group, phaseEnd=j == len(items) - 1)
            steps['modpassi/m%02d' % sid] = d
    return steps


if __name__ == '__main__':
    cat = catalogue()
    for i, *_ in PILOT:
        t = TEMPLATES_M[cat[i]['tavola']]
        print('=' * 20, i, '(' + cat[i]['tavola'] + ')'); print(t['text'].replace('{SUBJECT}', cat[i]['soggetto'])); print()
    print(len(cat), 'assets in the catalogue', file=sys.stderr)
