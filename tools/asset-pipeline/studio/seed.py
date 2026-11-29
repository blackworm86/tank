# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset studio (design/asset-pipeline.md): the standard prompt and the catalogue, as the hosted
# Studio page's starting data. Writes one JSON file per document under tools/asset-pipeline/out/studio/ (config/style,
# config/templates, cards/<id>); Claude loads them into the page's database (ArtifactData). Running it again rewrites
# the files only: what the page holds (concepts, choices, notes, prompt versions) is never touched from here.
#   python tools/asset-pipeline/studio/seed.py
import os, json, time

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'out', 'studio')
TODAY = time.strftime('%Y-%m-%d')

# ---- The three blocks --------------------------------------------------------------------------------------------
# STYLE: the chosen style board (references/concepts/stile/stile-v08.webp) in words, the same for every asset.
STYLE = (
    "Style, the same for every asset of this game: chunky, clean low-poly 3D, like a game model lit by the sun - flat-shaded "
    "faces with small bevelled edges, no black outlines, no ink lines, no cel shading, no cartoon or toy look. Realistic "
    "proportions (people about 7.5 heads tall), dense small detail: bolts, hatches, hinges, tow hooks, lights with guards. "
    "Everything is decades old and has been kept running by hand: faded and chipped paint, rust on the edges and in patches "
    "with orange runs, mismatched scrap plates bolted and welded over holes, cargo, crates, jerrycans, tyres and sandbags "
    "strapped on with rope. The soldiers' side uses one palette: faded olive drab with grey steel and rust, an occasional "
    "yellow-black hazard stripe; no sand colour, no camouflage pattern. The raiders use blood red and yellow hand paint over "
    "bare scrap metal.")

TEMPLATES = {
    'vehicle': {
        'name': 'Tavola di un mezzo', 'v': 1,
        'attach': "Nessun allegato: con un'immagine allegata Gemini la ricopia quasi uguale. Lo stile sta tutto nel testo.",
        'text': (
            "Concept sheet for an original vehicle in a post-apocalyptic real-time tactics video game seen from a high "
            "isometric camera: orthographic front, side, rear and top views plus one three-quarter perspective view from the "
            "front left, all of the same vehicle at the same scale, a 1.8 m human figure beside it for scale, plain light grey "
            "background, soft even lighting, no text, no logos.\n\nThe vehicle: {SUBJECT}. An original design, not a copy of "
            "any real vehicle or brand; real-vehicle proportions; visible running gear.\n\n{STYLE}")},
    'module': {
        'name': 'Modulo montato (modifica con Nano Banana)', 'v': 1,
        'attach': "Allega la tavola scelta del mezzo (oggi l'APC di comando, apc-comando-v01) e chiedi una modifica: qui l'allegato serve proprio perché il mezzo resti uguale.",
        'attachCard': 'hull:apc',
        'text': (
            "Edit the attached concept sheet. Keep the vehicle, every view, the scale, the camera, the colours and the "
            "rendering exactly as they are. Add one thing, shown in every view where it would be visible: {SUBJECT}. It is "
            "old and worn like the rest of the vehicle, fitted by hand in a field workshop. Change nothing else; add no text "
            "and no labels.\n\n{STYLE}")},
    'soldier': {
        'name': 'Tavola di un personaggio', 'v': 1,
        'attach': "Nessun allegato: con un'immagine allegata Gemini la ricopia quasi uguale. Lo stile sta tutto nel testo.",
        'text': (
            "Character concept sheet for an original figure in a post-apocalyptic real-time tactics video game seen from a "
            "high isometric camera: front, side and back views in a neutral A-pose plus one three-quarter action pose, plain "
            "light grey background, soft even lighting, no text, no logos.\n\nThe figure: {SUBJECT}. Realistic proportions "
            "about 7.5 heads tall, not a cartoon or chibi figure, a clear silhouette readable from above; worn, faded gear, "
            "mud on the boots and trousers.\n\n{STYLE}")},
}

# ---- The catalogue: every asset the game uses or will use (design/models-plan.md, js/modules.js) --------------------
V = 'vehicle'; M = 'module'; S = 'soldier'
CARDS = [
    # group, id, name, template, subject, roles, spec, budget
    ('Mezzi del giocatore', 'hull:apc', 'APC di comando', V, "a tracked armoured personnel carrier, boxy high hull about 6.5 m long and 3 m wide, five road wheels a side, a small one-man turret with a 25 mm autocannon offset to one side, a rear troop door, a tall radio mast, faded olive drab with a yellow-black hazard stripe", ['hull:apc', 'unit:apc'], 'apc_cmd', 3000),
    ('Mezzi del giocatore', 'hull:light', 'Carro leggero di comando', V, "a fast light tank about 5.5 m long and 2.8 m wide, a low hull, five road wheels a side, a small welded angular turret with a 75 mm gun and a muzzle brake, a commander's cupola, a radio aerial, faded olive drab", ['hull:light'], None, 3000),
    ('Mezzi del giocatore', 'hull:mbt', 'Carro principale di comando', V, "a main battle tank about 7 m hull length, a sloped glacis, a wide rounded cast turret with a long 105 mm gun with a fume extractor, six road wheels a side, side skirts, faded olive drab", ['hull:mbt'], None, 3000),
    ('Alleati', 'unit:jeep', 'Jeep', V, "an open 4x4 light utility vehicle with a flat grille of horizontal bars (not vertical slots), round headlights in guards, a folding windscreen, a machine gun on a post at the back with a gunner, a radio aerial", ['unit:jeep'], None, 1500),
    ('Alleati', 'unit:ltank', 'Carro leggero alleato', V, "a light tank about 5 m long, four road wheels a side, a small turret with a short gun, olive drab and grey", ['unit:ltank'], None, 1500),
    ('Alleati', 'unit:htrack', 'Semicingolato', V, "a half-track: wheels in front, tracks behind, an open armoured troop bed with six seats, a heavy machine gun on a ring mount", ['unit:htrack'], None, 1500),
    ('Alleati', 'unit:td', 'Cacciacarri', V, "a tank destroyer with a low sloped casemate hull and a very long gun in a limited-traverse mount, no turret", ['unit:td'], None, 1500),
    ('Predoni', 'raider:technical', 'Tecnica predoni', V, "a rusted civilian pickup truck turned into a gun truck: welded plates on the doors, a heavy machine gun with a shield in the bed, spikes on the bumper, red and yellow paint", ['raider:technical'], None, 1500),
    ('Predoni', 'raider:buggy', 'Buggy predoni', V, "a light open dune buggy with a roll cage made of pipes, a machine gun on the cage, oversized tyres", ['raider:buggy'], None, 1500),
    ('Predoni', 'raider:bike', 'Moto predoni', V, "a stripped motorcycle with scrap armour and a sidebag, a rider in leather", ['raider:bike'], None, 1000),
    ('Predoni', 'raider:truck', 'Camion predoni', V, "a big old cargo truck armoured with scrap plates and grilles on the windows, a troop bed with sheet-metal walls", ['raider:truck'], None, 2000),
    ('Predoni', 'raider:tank', 'Carro predoni', V, "an old tank rebuilt by raiders: mismatched plates, a scrap-metal skirt, chains, red and yellow hand paint", ['raider:tank'], None, 2500),
    ('Predoni', 'raider:spg', 'Semovente predoni', V, "a self-propelled howitzer on an old tracked chassis, an open-topped scrap gun shield, a big short barrel", ['raider:spg'], None, 2500),
    ('Predoni', 'raider:boss', 'Carro del boss', V, "a huge warlord's heavy tank, seven road wheels a side, a dozer blade, exhaust stacks, a wide turret with a long gun, painted dark red with yellow and black stripes and a crude painted face", ['raider:boss'], None, 3500),
]
MODS = [
    ('f_plates', 'Lamiere frontali', "six rectangular steel plates welded on two rails across the sloped front (glacis), one plate rusted orange, one plain grey replacement"),
    ('f_blade', 'Lama apripista', "a dozer blade on two push arms at the front, scraped bare steel on the edge"),
    ('f_comp', 'Corazza composita frontale', "a thick layered composite armour block bolted over the whole front, its layers visible on the edges"),
    ('s_plates', 'Lamiere laterali', "a row of steel plates hung on the hull sides above the tracks, some dented, one missing"),
    ('s_skirts', 'Gonne a rete', "slat armour: frames of steel bars standing off the hull sides above the tracks"),
    ('s_comp', 'Corazza a strati', "thick layered side armour panels covering the hull sides and the top of the tracks"),
    ('d_diesel', 'Diesel rifatto', "a rebuilt diesel engine deck at the back: a new grille, a big air filter and a rusty exhaust pipe"),
    ('d_wide', 'Cingoli larghi', "wider tracks with extension plates bolted to the outside of every link, the fenders widened to match"),
    ('d_race', 'Cingoli da corsa', "light racing tracks with rubber pads and fewer, lighter road wheel covers"),
    ('d_turbo', 'Turbina da camion', "a truck turbocharger bolted on the engine deck, a fat intake pipe and a second exhaust stack"),
    ('d_v12', 'V12 di recupero', "a salvaged V12 engine with its cover cut open, twin tall exhaust stacks and a cooling fan grille"),
    ('t_ring', 'Anello oliato', "a reinforced turret ring: a thick steel collar with grease fittings around the base of the turret"),
    ('t_gyro', 'Giroscopio', "a small gyroscope housing, a round armoured box with cables, on the turret roof"),
    ('t_servo', 'Servomotore elettrico', "an electric traverse motor in an armoured box on the side of the turret, with a cable run"),
    ('t_stab', 'Stabilizzatore attivo', "an active stabiliser: a sensor mast and an armoured electronics box on the turret roof, cables to the gun"),
    ('c_heavy', 'Canna pesante', "a heavy machine gun barrel with a perforated cooling jacket on the coaxial mount beside the main gun"),
    ('c_water', 'Coassiale ad acqua', "a water-cooled coaxial machine gun: a thick barrel jacket and a water can with a hose"),
    ('c_twin', 'Binata a nastro', "twin coaxial machine guns side by side, fed by ammunition belts from a box"),
    ('g_brake', 'Freno di bocca', "a big slotted muzzle brake on the end of the main gun"),
    ('g_long', 'Canna lunga', "a much longer main gun barrel with a fume extractor halfway along"),
    ('r_radio', 'Radio militare', "a military radio box strapped on the hull roof with a tall whip aerial"),
    ('r_mast', 'Ripetitore a traliccio', "a folding lattice radio mast on the hull roof with guy wires, raised"),
    ('r_radar', 'Radar di scoperta', "a small rotating search radar dish on a short mast on the hull roof"),
    ('r_long', 'Radio a lungo raggio', "a long-range radio set: two boxes, a telescopic mast and a wire aerial"),
    ('b_handles', 'Maniglie esterne', "grab handles and footsteps welded along the hull sides for infantry riding outside"),
    ('b_bay', 'Vano ampliato', "an enlarged troop compartment: a raised boxy roof extension at the back with a hatch and vision slits"),
]
SOLDIERS = [
    ('rifle', 'Fuciliere', "a rifleman in faded olive fatigues and a steel helmet, a chest rig, a small backpack, an assault rifle"),
    ('recruit', 'Recluta', "a young recruit in mismatched fatigues and a field cap, a short carbine, no armour"),
    ('scout', 'Esploratore', "a scout in a boonie hat and a light vest, binoculars, a carbine, a small pack"),
    ('sniper', 'Cecchino', "a sniper in a shaggy ghillie suit with a hood, a long scoped rifle"),
    ('mg', 'Mitragliere', "a machine gunner, broad build, helmet, ammunition belts across the chest, a light machine gun, a big pack"),
    ('medic', 'Medico', "a medic with a white helmet and a red cross, a big white medical pack, a pistol"),
    ('engineer', 'Geniere', "an engineer with a yellow helmet, a tool box, a welding torch, a carbine"),
    ('radio', 'Radio', "a radio operator with a big radio pack and a tall whip antenna, a rifle"),
    ('at', 'Anticarro', "an anti-tank soldier with a rocket launcher tube on the shoulder and two rockets on the back"),
    ('raider', 'Predone fuciliere', "a raider in leather and scrap armour, a red scarf over the face, a yellow mohawk, an old rifle"),
    ('raider_mg', 'Predone mitragliere', "a big raider with a grey welded helmet, yellow scrap chest plate, a heavy machine gun"),
    ('raider_rpg', 'Predone lanciarazzi', "a raider in a leather cap with goggles, a rocket launcher with a red warhead"),
    ('raider_bomb', 'Predone kamikaze', "a raider strapped with explosive charges and wires, running pose"),
    ('raider_flame', 'Predone lanciafiamme', "a raider with a gas mask, fuel tanks on the back, a flamethrower"),
    ('dog', 'Cane', "a lean feral dog with a spiked collar; front, side and top views instead of the A-pose"),
    ('civilian', 'Civile', "a ragged civilian survivor in layered patched clothes, a bundle on the back"),
]


def card(group, cid, name, tpl, subject, roles, spec=None, budget=None):
    return {'id': cid, 'name': name, 'group': group, 'template': tpl, 'roles': roles, 'spec': spec, 'budget': budget,
            'status': 'in codice' if not spec else 'abbozzo', 'phases': ['ok'] + ['todo'] * 7,
            'subject': subject, 'subjectV': 1,
            'log': [{'v': 'S1·T1·D1', 'why': 'Prompt standard: stile, tavola e soggetto in tre blocchi.', 'at': TODAY}],
            'userNote': '', 'updated': TODAY}


def main():
    for d in ('cards', 'config'): os.makedirs(os.path.join(OUT, d), exist_ok=True)
    docs = {'config/style': {'v': 1, 'text': STYLE, 'board': None, 'log': [{'v': 1, 'why': "Ricavato dalla tavola di stile scelta (stile-v08): look comune, usura, palette, scala.", 'at': TODAY}]},
            'config/templates': {k: dict(t, log=[{'v': 1, 'why': 'Prima versione standard.', 'at': TODAY}]) for k, t in TEMPLATES.items()}}
    for c in CARDS: docs['cards/' + c[1]] = card(*c)
    for i, n, s in MODS: docs['cards/look:' + i] = card('Moduli', 'look:' + i, n, M, s, ['look:' + i], 'mod_glacis_plates' if i == 'f_plates' else None, 400)
    for i, n, s in SOLDIERS: docs['cards/soldier:' + i] = card('Soldati', 'soldier:' + i, n, S, s, ['soldier:' + i], None, 600)
    for path, d in docs.items():
        with open(os.path.join(OUT, path.replace(':', '_') + '.json'), 'w', encoding='utf-8') as f: json.dump(d, f, ensure_ascii=False, indent=1)
    print('studio seed:', len(docs), 'documents ->', os.path.relpath(OUT))


if __name__ == '__main__':
    main()
