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

TEMPLATES_M = {
    'm-scafo': {'name': 'Modelli · scafo del giocatore', 'v': 1,
        'attach': "Nessun allegato: con un'immagine allegata Gemini la ricopia quasi uguale.",
        'text': (
            "Concept sheet for one original armoured vehicle of a post-apocalyptic real-time tactics video game, made to "
            "be turned into a 3D model. Five separate views of the same vehicle at the same scale, laid out in a grid with "
            "wide empty space between them, nothing overlapping: orthographic front view, orthographic left side view, "
            "orthographic rear view, orthographic top view, and one three-quarter perspective view from the front left and "
            "above. In every view the turret faces forward and the main gun points straight ahead, level. Draw only the "
            "bare vehicle: hull, turret, running gear and its main gun mounted in the turret. No add-on armour, no extra "
            "equipment, no aerial masts, no crew, no cargo piled on top; at most a few flat stowage boxes on the track "
            "guards. The main gun is the most visible part: a thick barrel in dark gunmetal steel, clearly darker than the "
            "hull, in a big blocky mantlet. " + _VIEWS_NOTE + " A plain grey 1.8 m human figure stands apart at the far "
            "right, outside the views, for scale.\n\nThe vehicle: {SUBJECT}. An original design, not a copy of any real "
            "vehicle or brand.\n\n" + STYLE_M)},
    'm-arma': {'name': 'Modelli · arma principale', 'v': 2,
        'attach': "Allega la tavola approvata dello scafo che porta l'arma (per un'arma che nessuno scafo mostra, quella del carro leggero): Gemini ne copia stile, scala, colori e culla.",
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
            "the barrel long and straight, several times longer than the mantlet is wide; the mantlet a compact block, "
            "smaller than the human figure's torso. " + _VIEWS_NOTE + " A plain grey 1.8 m human figure stands apart at "
            "the far right, at the same scale as the weapon.\n\nThe weapon: {SUBJECT}. Real military hardware made from "
            "salvaged parts; an original design, not a copy of any real weapon.\n\n" + STYLE_M)},
    'm-mezzo': {'name': 'Modelli · mezzo (alleati e Orda)', 'v': 1,
        'attach': "Nessun allegato.",
        'text': (
            "Concept sheet for one original vehicle of a post-apocalyptic real-time tactics video game, made to be turned "
            "into a 3D model. Five separate views of the same vehicle at the same scale, laid out in a grid with wide empty "
            "space between them, nothing overlapping: orthographic front view, orthographic left side view, orthographic "
            "rear view, orthographic top view, and one three-quarter perspective view from the front left and above. Any "
            "turret or weapon mount faces forward, the weapon level. No crew, no passengers. " + _VIEWS_NOTE + " A plain "
            "grey 1.8 m human figure stands apart at the far right, outside the views, for scale.\n\nThe vehicle: "
            "{SUBJECT}. An original design, not a copy of any real vehicle or brand.\n\n" + STYLE_M)},
    'm-personaggio': {'name': 'Modelli · personaggio', 'v': 1,
        'attach': "Allega il manichino: Gemini veste il nostro corpo, così il modello si lega allo scheletro del gioco.",
        'text': (
            "Character concept sheet for one original figure of a post-apocalyptic real-time tactics video game, made to "
            "be turned into a 3D model and rigged. The attached image is the game's body mannequin, shown from the front, "
            "the left side, the back and three-quarters: copy its body proportions, its height and its A-pose exactly and "
            "dress it; do not change the body. Four separate full-body views of the same figure at the same scale, side by "
            "side with wide empty space between them, in the same order and the same pose as the mannequin: orthographic "
            "front view, orthographic left side view, orthographic back view, and one three-quarter view from the front "
            "left and above - arms straight down and out at about 20 degrees, legs slightly apart, looking straight ahead. "
            "Empty hands: no weapon in the hands or anywhere on the body, the weapons are made separately. Chunky "
            "proportions for a game seen from high above: the headgear about 15 percent bigger than real, the pack and the "
            "role's equipment big and simple. " + _VIEWS_NOTE + "\n\nThe figure: {SUBJECT}.\n\n" + STYLE_M)},
    'm-armifanti': {'name': 'Modelli · armi dei soldati', 'v': 1,
        'attach': "Nessun allegato.",
        'text': (
            "Concept sheet of the hand weapons of the soldiers of a post-apocalyptic real-time tactics video game, made to "
            "be turned into 3D models. Each weapon alone, in a column from top to bottom with wide empty space between "
            "them: every weapon in an orthographic left side view, muzzle to the right, with its orthographic top view just "
            "below it, all at the same scale, and a plain grey 1.8 m human figure on the far left for scale. Chunky "
            "proportions for a game seen from high above: every weapon about 1.3 times its real length, the body of the "
            "weapon (receiver and magazine) about twice its real thickness, simple blocky shapes, no small parts. "
            + _VIEWS_NOTE + "\n\nThe weapons, in this order: {SUBJECT}. Old, worn, repaired by hand; original designs, not "
            "copies of real weapons.\n\n" + STYLE_M)},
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


def meshy_polys(a):
    """Meshy's polygon count for catalogue entry `a`: four times the game's budget for its class (section 10), so
    Blender has the shapes to cut and paint before it reduces, at least 1000 and at most 10 000, rounded to 500."""
    n = 4 * BUDGET[a['classe']]
    return int(min(10000, max(1000, round(n / 500) * 500)))


def meshy_settings(a):
    """The settings list a Meshy step shows the director (section 9.2), for catalogue entry `a`: the polygons follow
    the class's budget; the pose (characters) and the symmetry (the Horde's broken shapes) follow the entry."""
    person = a['tavola'] == 'm-personaggio'
    sym = 'spenta (sagoma asimmetrica)' if a['fazione'] == 'orda' else 'attiva'
    rows = [['Modello', 'il più recente (Meshy 7)'], ['Simmetria', sym], ['Topologia', 'triangoli'],
            ['Numero di poligoni', '{:,}'.format(meshy_polys(a)).replace(',', ' ')], ['Low poly', 'no'],
            ['Texture', 'sì, solo colore base: PBR spento'],
            ['Dimensione texture', '1024']]
    if person:
        rows.append(['Posa', 'posa A'])
    rows += [['Rig e animazioni', 'no'], ['Formato da scaricare', 'GLB']]
    return rows


def catalogue():
    """The catalogue, id -> entry, in the file's order."""
    with open(os.path.join(HERE, 'catalogo.toml'), 'rb') as f:
        return tomllib.load(f)['asset']


# LOD0 triangles per budget class (section 10).
BUDGET = {'scafo': 2500, 'arma': 400, 'leggero': 1500, 'medio': 2000, 'pesante': 2500, 'boss': 3500, 'moto': 700,
          'soldato': 800, 'armafanti': 120, 'cane': 500, 'scena_piccola': 150, 'scena_grande': 400}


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


# The pilot (section 14): four Gemini steps, then four Meshy steps that wait for Claude's views.
PILOT = [('scafo_leggero', 'Carro leggero: la tavola dello scafo con il cannone montato'),
         ('arma_c75', 'Cannone 75 mm: la tavola dell\'arma'),
         ('soldato_fuciliere', 'Fuciliere: la tavola del personaggio'),
         ('armafanti_noi', 'Armi dei nostri soldati: la tavola del kit')]
MESHY_OF = {'scafo_leggero': 'Carro leggero', 'arma_c75': 'Cannone 75 mm', 'soldato_fuciliere': 'Fuciliere',
            'armafanti_noi': 'Fucile d\'assalto (dalla tavola delle armi)'}
NOTES = {'m-scafo': 'Controlla che non ci siano moduli e che il cannone si veda bene. Se Gemini ne fa più di una, carica la migliore.',
         'm-arma': 'Allega la tavola del carro. Controlla che la canna sia lunga come sul carro e che dietro la culla non ci sia uno scudo rotondo.',
         'm-personaggio': 'Allega il manichino. Se Gemini cambia il corpo o mette un\'arma in mano, rigenera.'}


# The order the director meets the steps in: the hull's sheet, the gun's sheet (it copies the hull's), then the hull's
# Meshy step before the other sheets (the studio shows the steps strictly in `ord` order).
ORD = {1: 1, 2: 2, 5: 3, 3: 4, 4: 5, 6: 6, 7: 7, 8: 8}


def studio_steps():
    """The director's steps of the pilot, documents modpassi/mNN."""
    cat = catalogue()
    steps, n = {}, 0
    for k, (i, title) in enumerate(PILOT):
        n += 1; a = cat[i]
        steps['modpassi/m%02d' % n] = {
            'ord': ORD[n], 'title': title, 'tpl': a['tavola'], 'subject': a['soggetto'], 'card': 'mod:' + i, 'ready': True,
            'attach': [MANNEQUIN] if a['tavola'] == 'm-personaggio' else ([HULL_SHEET] if a['tavola'] == 'm-arma' else []), 'phase': 1, 'phaseName': 'Concept del pilota',
            'phaseEnd': k == len(PILOT) - 1, 'done': False, 'note': NOTES.get(a['tavola'], '')}
    for k, (i, _) in enumerate(PILOT):
        n += 1; a = cat[i]
        steps['modpassi/m%02d' % n] = {
            'ord': ORD[n], 'kind': 'meshy', 'title': MESHY_OF[i] + ': il modello in Meshy', 'card': 'mod:' + i, 'ready': False,
            'attach': [], 'mode': 'Multi-Image to 3D', 'settings': meshy_settings(a), 'phase': 2, 'phaseName': 'Modelli 3D del pilota',
            'phaseEnd': k == len(PILOT) - 1, 'done': False,
            'note': 'Claude prepara le viste dalla tavola che hai caricato: quando sono pronte, questo passo si apre.'}
    return steps


if __name__ == '__main__':
    cat = catalogue()
    for i, _ in PILOT:
        t = TEMPLATES_M[cat[i]['tavola']]
        print('=' * 20, i, '(' + cat[i]['tavola'] + ')'); print(t['text'].replace('{SUBJECT}', cat[i]['soggetto'])); print()
    print(len(cat), 'assets in the catalogue', file=sys.stderr)
