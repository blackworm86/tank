# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset studio (design/asset-pipeline.md): the standard prompt and the catalogue, as the hosted
# Studio page's starting data. Writes one JSON file per document under tools/asset-pipeline/out/studio/ (config/style,
# config/templates, cards/<id>); Claude loads them into the page's database (ArtifactData). Running it again rewrites
# the files only: what the page holds (concepts, choices, notes, prompt versions) is never touched from here.
#   python tools/asset-pipeline/studio/seed.py
import os, json, sys, time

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
    'part': {
        'name': 'Pezzo in tre livelli (sistema base)', 'v': 2,
        'attach': "Allega l'immagine dei tre scafi (scheda Riferimenti > Tre scafi, qui sotto): Gemini monta il pezzo sui nostri mezzi veri. Se ridisegna gli scafi o fa il pezzo troppo piccolo, rigenera senza allegato.",
        'attachCard': 'ref:hulls',
        'text': (
            "Concept sheet for one upgradeable vehicle part in an original post-apocalyptic real-time tactics video game. "
            "The attached image shows the game's three tracked vehicles at the same scale, left to right: a modular armoured personnel carrier, a light tank and a main battle tank. They are fixed reference models: draw them as they are, do not redesign them. "
            "Top half: the part alone at three upgrade levels in three columns, left to right level 1, level 2, level 3, "
            "each level clearly bigger, heavier or more elaborate than the one before; in every column orthographic front, "
            "side and top views and one three-quarter view, all at the same scale. Bottom half: the level 3 part fitted in "
            "its place on each of the attached vehicles that can take it (the part says which), each vehicle drawn from the "
            "same three-quarter view as in the attached image and unchanged except for the part, so it reads where it sits "
            "on each hull and how it adapts to each. A 1.8 m human figure for scale on the left, plain light grey "
            "background, soft even lighting, no text, no numbers, no labels, no logos.\n\nThe part: {SUBJECT}. Real "
            "military hardware proportions, made from salvaged parts in a field workshop; an original design, not a copy "
            "of any real product.\n\n{STYLE}")},
    'weapon': {
        'name': 'Arma principale (con i 3 livelli)', 'v': 1,
        'attach': "Nessun allegato: con un'immagine allegata Gemini la ricopia quasi uguale. Lo stile sta tutto nel testo.",
        'text': (
            "Concept sheet for an original turret-mounted main weapon of an armoured vehicle in a post-apocalyptic "
            "real-time tactics video game. Top half: the weapon alone with its mantlet and cradle, without the turret, in "
            "orthographic side, front and top views and one three-quarter view from the front left, all at the same scale, "
            "a 1.8 m human figure beside it for scale. Bottom half: three side views of the same weapon left to right, "
            "upgraded at level 1, level 2 and level 3, each one building on the one before. Plain light grey background, "
            "soft even lighting, no text, no numbers, no labels, no logos.\n\nThe weapon: {SUBJECT}. Real military "
            "hardware proportions, visible bolts, clamps and cables, worn and repaired by hand; an original design, not a "
            "copy of any real weapon.\n\n{STYLE}")},
    'addon': {
        'name': 'Sistema avanzato (un pezzo da montare)', 'v': 2,
        'attach': "Allega l'immagine dei tre scafi (scheda Riferimenti > Tre scafi, qui sotto): Gemini monta il pezzo sui nostri mezzi veri. Se ridisegna gli scafi o fa il pezzo troppo piccolo, rigenera senza allegato.",
        'attachCard': 'ref:hulls',
        'text': (
            "Concept sheet for one add-on system bolted onto an armoured vehicle in an original post-apocalyptic "
            "real-time tactics video game. The attached image shows the game's three tracked vehicles at the same scale, left to right: a modular armoured personnel carrier, a light tank and a main battle tank. They are fixed reference models: draw them as they are, do not redesign them. "
            "Top half: the add-on alone in orthographic front, side and top views and one three-quarter view, all at the "
            "same scale, and one more view of it working (deployed, firing or open). Bottom half: the add-on fitted in its "
            "place on each of the three attached vehicles, each drawn from the same three-quarter view as in the attached "
            "image and unchanged except for the add-on, so it reads where it sits on each hull and how big it is. A 1.8 m "
            "human figure for scale, plain light grey background, soft even lighting, no text, no numbers, no labels, no "
            "logos.\n\nThe add-on: {SUBJECT}. Real military hardware proportions, made from salvaged parts in a field "
            "workshop; an original design, not a copy of any real product.\n\n{STYLE}")},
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
    ('Predoni · mezzi', 'raider:technical', 'Tecnica predoni', V, "a rusted civilian pickup truck turned into a gun truck: welded plates on the doors, a heavy machine gun with a shield in the bed, spikes on the bumper, red and yellow paint", ['raider:technical'], None, 1500),
    ('Predoni · mezzi', 'raider:buggy', 'Buggy predoni', V, "a light open dune buggy with a roll cage made of pipes, a machine gun on the cage, oversized tyres", ['raider:buggy'], None, 1500),
    ('Predoni · mezzi', 'raider:bike', 'Moto predoni', V, "a stripped motorcycle with scrap armour and a sidebag, a rider in leather", ['raider:bike'], None, 1000),
    ('Predoni · mezzi', 'raider:truck', 'Camion predoni', V, "a big old cargo truck armoured with scrap plates and grilles on the windows, a troop bed with sheet-metal walls", ['raider:truck'], None, 2000),
    ('Predoni · mezzi', 'raider:tank', 'Carro predoni', V, "an old tank rebuilt by raiders: mismatched plates, a scrap-metal skirt, chains, red and yellow hand paint", ['raider:tank'], None, 2500),
    ('Predoni · mezzi', 'raider:spg', 'Semovente predoni', V, "a self-propelled howitzer on an old tracked chassis, an open-topped scrap gun shield, a big short barrel", ['raider:spg'], None, 2500),
    ('Predoni · mezzi', 'raider:boss', 'Carro del boss', V, "a huge warlord's heavy tank, seven road wheels a side, a dozer blade, exhaust stacks, a wide turret with a long gun, painted dark red with yellow and black stripes and a crude painted face", ['raider:boss'], None, 3500),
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
# The 9 standard systems' looks, one sheet per system with its three levels (design/vehicle-modules-v2.md, B).
# The main gun's own levels are on each weapon's sheet. Vano truppe is the APC's, Maniglie the tanks'.
P = 'part'; W = 'weapon'
SYSTEMS = [
    ('radio', 'Radio', "the commander's radio and its aerial at the rear of the turret roof. Level 1: a radio set in an armoured box with two whip aerials on spring bases; level 2: a telescopic mast with a dipole crossbar and thin guy wires, folding back along the turret; level 3: a compact satellite antenna, a small dome radome or a folding dish on a short post, with a junction box and cables"),
    ('turret', 'Torretta', "the turret's traverse drive, around the turret ring and in the bustle at the turret rear. Level 1: a bolted shrapnel guard collar around the turret ring; level 2: an armoured electric traverse motor housing on the bustle with a cable run; level 3: a hydraulic drive, a bigger housing with pipes, an accumulator cylinder and cooling fins"),
    ('stab', 'Stabilizzatore', "the main gun's stabiliser. Level 1: a gyroscope box with cables bolted on the side of the turret; level 2: two hydraulic actuators on the gun cradle linked to the mantlet; level 3: a stabilised gunner's sight head, a periscope box with armoured shutters, on the turret roof"),
    ('coax', 'Coassiale', "the coaxial machine gun beside the main gun in the mantlet. Level 1: a heavy barrel with a perforated cooling jacket; level 2: a water-cooled barrel with a thick jacket and a hose to a small water can; level 3: twin machine guns side by side fed by belts from an ammunition box"),
    ('armor', 'Corazza', "add-on armour for the hull front, the hull sides and the turret cheeks, following the sloped faces. Level 1: welded steel plates on rails across the sloped front; level 2: the same plus spaced steel plates bolted on the hull sides above the tracks; level 3: the same plus thick bolted composite armour blocks on the front and on the turret cheeks (no slat cage, skirts or reactive bricks: those are separate add-ons)"),
    ('engine', 'Motore', "engine upgrades seen at the rear of the hull and on the rear fenders, never on the engine deck. Level 1: new exhaust pipes and a perforated heat shield on the rear plate; level 2: bigger air filters in boxes on the rear fenders and a larger rear grille; level 3: a turbo, two tall exhaust stacks at the rear corners and an intercooler box"),
    ('tracks', 'Cingoli e ruote', "the running gear of a tracked vehicle. Level 1: wider tracks with extension plates on every link and the fenders widened to match; level 2: grousers (ice cleats) on the track links and long rubber mud flaps; level 3: reinforced road wheels with thicker rims, a heavy-duty idler and track tensioner"),
    ('bay', 'Vano truppe (APC)', "the troop compartment of the armoured personnel carrier (the left vehicle; only it has one, draw it on that vehicle only). Level 1: firing ports with armoured covers along the hull sides; level 2: two rows of roof hatches over the troop compartment; level 3: a big rear ramp door folding down on a hydraulic arm"),
    ('handles', 'Maniglie (carri)', "tank riders' fittings on the two tanks (the middle and right vehicles; they have no troop compartment, the infantry rides outside; not on the personnel carrier). Level 1: steel grab rails welded along the hull sides and the turret sides; level 2: folding seats with footrests on the fenders; level 3: small armoured rider platforms with side shields on the rear fenders, with soldiers seated on them"),
]
# The main weapons (js/content/base/arsenal.js), each with the three levels of the Arma principale system.
WEAPONS = [
    ('ac25', 'Cannoncino 25 mm', "a 25 mm autocannon in a small mantlet: a thin long barrel with a flash hider, a box ammunition feed on the side, a coaxial machine gun beside it. Level 1: a perforated heat shroud on the barrel; level 2: a longer barrel with a muzzle velocity sensor; level 3: a heavy muzzle brake and a second, bigger feed box"),
    ('gl', 'Lanciagranate a tamburo', "an automatic drum-fed grenade launcher: a short fat barrel, a big round drum magazine beside the breech, in a boxy mantlet. Level 1: a second drum; level 2: a longer barrel with a cooling jacket; level 3: twin launchers fed from one drum"),
    ('c75', 'Cannone 75 mm', "a 75 mm tank gun in a cast mantlet with a recoil cylinder housing above the barrel and a double-baffle muzzle brake. Level 1: thermal sleeve bands on the barrel; level 2: a longer barrel with a bore evacuator; level 3: a bigger muzzle brake and a muzzle reference sensor"),
    ('c105', 'Cannone 105 mm', "a long 105 mm tank gun with a bore evacuator halfway along and a thermal sleeve, no muzzle brake, in a wide flat mantlet with a sight aperture. Level 1: a full thermal sleeve; level 2: a lengthened barrel; level 3: a muzzle reference sensor and a heavier cradle"),
    ('rl', 'Lanciarazzi a carica cava', "a turret rocket launcher in place of a gun: a box pod of four anti-tank rocket tubes on a cradle, armoured doors over the front of the tubes. Level 1: a blast deflector at the back of the pod; level 2: a six-tube pod; level 3: an eight-tube pod with a guidance sight box"),
    ('flamer', 'Lanciafiamme', "a heavy flamethrower in place of a gun: a thick nozzle barrel with an igniter at the tip, fuel pipes back to an armoured fuel tank behind the mantlet. Level 1: a longer nozzle; level 2: a second pressure tank; level 3: twin nozzles"),
    # Asked for on 2026-11-29, not in the game yet: concepts first, the weapons themselves come later.
    ('railgun', 'Railgun', "an electromagnetic railgun rebuilt from salvaged industrial parts: two long parallel rails held by heavy clamps along a square open barrel, thick power cables back to a bank of capacitors in an armoured box behind the mantlet, a faint blue glow between the rails. Level 1: cooling fins along the rails; level 2: longer rails and a second capacitor bank; level 3: a muzzle stabiliser ring and liquid cooling pipes along the barrel"),
    ('laser', 'Laser', "a heavy combat laser in place of a gun: a thick lens tube with a recessed armoured lens at the front and a shutter, radiator panels and coolant pipes, a generator box behind the mantlet, improvised from scrap and old optics. Level 1: bigger radiator panels; level 2: a longer focusing tube with a second lens; level 3: twin emitters on one mount"),
    ('mlrs', 'Lanciamissili multiplo', "a multiple rocket launcher in place of a gun: a box launcher of twelve rocket tubes in a 3 by 4 grid on an elevating cradle, a blast shield behind it, armoured covers that swing up over the tube mouths. Level 1: a reload rack with spare rockets beside the pod; level 2: a second pod of twelve tubes; level 3: a longer pod of guided missiles with a targeting sensor box"),
    ('howitzer', 'Obice di artiglieria', "a short, fat-barrelled howitzer for high-angle indirect fire: a big bore with a large double-baffle muzzle brake, a long recoil cylinder above the barrel, a high-elevation cradle, a shell rack behind the mantlet. Level 1: a rammer arm to load faster; level 2: a longer barrel with a fume extractor; level 3: a ballistic computer box and a muzzle velocity radar on the cradle"),
]
# The advanced systems (js/content/base/arsenal.js: the hull's slots, APC 4, light 3, MBT 2), one look each; the
# last ones are new proposals (design/vehicle-modules-v2.md, E), not in the game yet.
ADVANCED = [
    ('cage', 'Gabbia antirazzo', "slat cage armour: a frame of flat steel bars standing 40 cm off the hull sides, the hull rear and the turret, on bolted brackets"),
    ('skirts', 'Minigonne', "heavy side skirts: hinged panels of rubber-faced steel hanging over the whole length of the tracks, a few panels mismatched"),
    ('era', 'Corazza reattiva a cariche', "explosive reactive armour: rows of flat steel bricks with bolted lids on the sloped front and the turret front, a few bricks already blown off"),
    ('thermal', 'Visore termico', "a thermal imaging sight: an armoured box with a big round dark lens window and a sliding shutter, on the turret roof, cables into the turret"),
    ('autorep', 'Kit autoriparante', "a self-repair kit: a folded robotic welding arm, two gas bottles and a toolbox clamped on the rear of the hull; working: the arm unfolded, welding a plate"),
    ('rack', 'Rastrelliera extra', "an extra ammunition ready-rack: an armoured box with blow-off panels on the turret bustle, shell tubes visible through the open lid"),
    ('blade', 'Lama apripista', "a dozer blade on two push arms at the front of the hull, hydraulic rams, scraped bare steel on the cutting edge"),
    ('radar', 'Radar di scoperta', "a small rotating search radar: a slotted bar antenna on a short mast with a motor housing, on the turret rear"),
    ('medbay', 'Infermeria da campo', "a field infirmary kit: a red-cross medical locker, two folded stretchers on a rack and a roll-out awning on the hull side; working: the awning out, a stretcher down"),
    ('smoke', 'Lanciafumogeni', "smoke grenade dischargers: two banks of four angled cups on the turret sides; working: grenades in flight and white smoke"),
    ('turbo', "Iniezione d'azoto", "nitrous oxide injection: two blue gas cylinders strapped on the rear plate with copper pipes into the engine; working: blue flame from the exhausts"),
    ('repair', 'Saldatrice automatica', "an automatic welding rig: a gas cylinder pair, a generator box and an articulated arm folded on the hull side; working: sparks and a glowing seam"),
    ('ping', 'Impulso radar', "a radar pulse emitter: a flat square panel antenna folded down on the turret rear; working: raised on its mast and tilted"),
    ('salvo', 'Lanciarazzi a salve', "a four-tube anti-tank rocket pod on an arm on the side of the turret, armoured caps over the tubes; working: caps open, a rocket leaving"),
    # new (2026-11-29)
    ('rws', 'Mitragliatrice remota', "a remote weapon station: a small armoured mini-turret with a machine gun, a camera head and an ammunition box, on the turret roof"),
    ('aps', 'Protezione attiva', "an active protection system: two flat radar panels and two small launcher boxes at the turret corners; working: a launcher firing a charge at an incoming rocket"),
    ('mortar', 'Mortaio di bordo', "a breech-loaded mortar in a box mount on the rear of the hull roof, behind the turret's reach; working: the box open and the tube raised"),
    ('drone', 'Drone da ricognizione', "a small quadcopter scout drone in an armoured launch box with a hinged lid on the hull; working: the lid open and the drone lifting off"),
    ('relay', 'Ripetitore da campo', "a rack of three droppable radio relay beacons with folding legs and folded aerials on the hull rear; working: one beacon standing on the ground with its aerial up"),
    ('frag', 'Granate antiuomo', "close-in anti-personnel grenade launchers: a ring of short tubes around the base of the turret; working: grenades bursting in a ring close around the vehicle"),
    ('camo', 'Rete mimetica', "a rolled camouflage net with folding poles strapped along the hull side; working: the net spread over the whole vehicle on its poles"),
    ('artillery', 'Richiesta di fuoco', "a long-range artillery radio set: a big radio box with a tall telescopic whip and a map case on the turret rear; working: the whip fully up"),
    ('speaker', 'Altoparlanti', "big horn loudspeakers on a bracket on the turret, a siren between them; working: sound waves drawn as dust shaking off"),
]
# What each advanced system does in play (from js/content/base/arsenal.js, js/loadout.js and config.js), shown on its
# Studio sheet. kind, recharge seconds (active ones), the rule, and for the proposals the values still to tune.
ADV_RULES = {
    'cage': ('passivo', 0, "Le barre fanno scoppiare la testata dei razzi prima che tocchi lo scafo: -45% dei danni da razzi, anche dalle esplosioni dei razzi dei predoni. Nessun effetto su proiettili e cannonate. Contro i predoni lanciarazzi."),
    'skirts': ('passivo', 0, "-30% dei danni sui fianchi e sul retro; il fronte non cambia. Per chi viene aggirato o attraversa strade strette."),
    'era': ('passivo', 0, "3 cariche per partita: ognuno dei primi 3 colpi pesanti (cannonate e razzi) non fa nessun danno e consuma una carica. Le cariche non tornano. (In officina il testo dice \"di ogni settore\", ma il gioco conta 3 cariche in tutto.)"),
    'thermal': ('passivo', 0, "Il mezzo vede il 40% più lontano: scopre nemici e ripari prima di essere a tiro."),
    'autorep': ('passivo', 0, "Dopo 6 s senza subire colpi lo scafo si ripara da solo, 1,5 punti al secondo. Premia chi si ritira dietro un riparo tra uno scontro e l'altro."),
    'rack': ('passivo', 0, "+50% di colpi trasportati per l'arma principale: si sta più a lungo senza rifornirsi."),
    'blade': ('passivo', 0, "-25% dei danni frontali; il mezzo supera gradini e macerie più alti di 0,5 m."),
    'radar': ('passivo', 0, "Rivela la mappa fino a 95 m intorno al mezzo e ogni 5 s mostra un segnale dei nemici entro 85 m, anche dietro i ripari."),
    'medbay': ('passivo', 0, "I soldati entro 8 m dal mezzo guariscono, 2 punti al secondo. La squadra deve restare vicina al mezzo."),
    'smoke': ('attivo', 30, "Una cortina di fumo di 8 m di raggio intorno al mezzo: per 9 s i nemici non vedono attraverso. Per ritirarsi o attraversare un tratto scoperto."),
    'turbo': ('attivo', 25, "+60% di velocità per 5 s. Per fuggire o chiudere la distanza."),
    'repair': ('attivo', 60, "Ripara il 35% dello scafo in 4 s, anche sotto il fuoco."),
    'ping': ('attivo', 40, "Per 6 s mostra tutti i nemici entro 140 m, anche quelli nascosti."),
    'salvo': ('attivo', 20, "Spara 4 razzi anticarro uno dopo l'altro dove miri."),
    'rws': ('passivo', 0, "Proposta. Una mitragliatrice in minitorretta tira da sola al fante nemico più vicino entro 30 m, in qualsiasi direzione, mentre il cannone mira altrove. Debole sui mezzi. Da tarare: danno, cadenza, raggio."),
    'aps': ('passivo', 0, "Proposta. Abbatte a distanza un razzo in arrivo ogni 12 s; non ferma le cannonate. La carica ferisce i propri fanti entro 5 m. Da tarare: ricarica, raggio del danno ai propri."),
    'mortar': ('attivo', 25, "Proposta. 3 granate a tiro curvo dove miri, fino a 120 m: scavalcano muri e colline. Non tira sotto i 25 m. Da tarare: danno, dispersione, portata."),
    'drone': ('attivo', 45, "Proposta. Un drone vola al punto mirato e per 12 s scopre un cerchio di 40 m, anche fuori dal raggio radio. I nemici possono abbatterlo. Da tarare: durata, raggio, portata."),
    'relay': ('attivo', 30, "Proposta. Posa a terra un ripetitore (massimo 3): le squadre entro 40 m da un ripetitore ricevono gli ordini come se fossero nel raggio radio. I nemici possono distruggerlo. Da tarare: raggio, numero, salute."),
    'frag': ('attivo', 18, "Proposta. Una corona di esplosioni entro 8 m intorno al mezzo contro i fanti che lo assaltano (kamikaze, lanciarazzi vicini). Ferisce anche i propri soldati aggrappati o vicini. Da tarare: danno, raggio."),
    'camo': ('attivo', 20, "Proposta. Si stende in 3 s da fermo: finché il mezzo non si muove e non spara, i nemici oltre 25 m non lo vedono. Muoversi o sparare la toglie. Da tarare: tempo di posa, distanza."),
    'artillery': ('attivo', 90, "Proposta. Un colpo d'artiglieria sul punto mirato, dentro il raggio radio: dopo 6 s cadono 5 granate su 15 m e abbattono gli edifici. I nemici vedono arrivare il segnale e possono scappare. Da tarare: ritardo, granate, area."),
    'speaker': ('attivo', 35, "Proposta. Per 6 s i predoni entro 35 m si fermano o scappano, i più deboli per primi; nessun effetto sui mezzi. Da tarare: durata, raggio, chi resiste."),
}
ADV_COMMON = {
    'passivo': "Passivo: funziona da solo finché è montato. Costa 170 rottami.",
    'attivo': "Attivo: lo usi col suo tasto mentre guidi (R T F G V B, nell'ordine degli slot), poi si ricarica. Costa 230 rottami.",
}
ADV_WHERE = "Si compra nelle officine (ognuna ne vende un paio) o si trova nelle casse rare; occupa uno slot avanzato: APC 4, carro leggero 3, MBT 2."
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
    ('dog', "Cane dell'Orda", "a lean feral dog with a spiked collar; front, side and top views instead of the A-pose"),
    ('civilian', 'Profugo', "a ragged civilian survivor in layered patched clothes, a bundle on the back"),
    # iteration 189: the Horde's foot soldiers that were only built in code (js/content/base/enemies.js HORDE_SPECIAL)
    ('raider_sniper', 'Predone cecchino', "a wiry raider sniper in a hooded ragged cloak of stitched sacking over leather, a red scarf over the face, a long old bolt-action rifle with a scrap scope and a bipod, a pouch belt"),
    ('raider_mortar', 'Predone mortaista', "a stocky raider mortarman in a grey welded helmet and a leather apron, a red scarf over the face, a light mortar tube with its square base plate carried on the shoulder, a sack of mortar bombs on the back"),
    ('raider_rabble', 'Predone straccione', "a thin ragged raider in torn sackcloth and scraps of leather, a red rag tied round the arm, bare-headed with matted hair, an old pistol"),
]
# The Studio's groups (studio.html GROUPS): ours, the Horde's men and beasts, the civilians.
SOLDIER_GROUP = {'dog': 'Predoni · fanteria', 'civilian': 'Civili'}
SOLDIER_GROUP.update({i: 'Predoni · fanteria' for i in ('raider', 'raider_mg', 'raider_rpg', 'raider_bomb', 'raider_flame', 'raider_rider', 'raider_sniper', 'raider_mortar', 'raider_rabble')})


# RIDER: a rider on his vehicle (iteration 185, the director: the raider bikes' rider, fitted to the bike, throwing the
# incendiary bottle with the LEFT hand). v3: no bike on the sheet (Gemini redrew its own); he sits on a grey posing
# stand at the built bike's measures (raider_bike: seat, bar, pegs), with nothing attached.
TEMPLATES['rider'] = {'name': 'Pilota (posa di guida su un cavalletto, e lancio)', 'v': 3,
    'attach': "Nessun allegato, e apri una CHAT NUOVA in Gemini: nella stessa chat ridisegna la tavola di prima (il chopper). La moto non serve: il pilota sta su un cavalletto grigio con le misure della nostra moto, e la moto la aggiungo io nel gioco. Se disegna una moto, se lancia con la destra o all'indietro, rigenera.",
    'text': 'Character concept sheet for an original motorcycle rider in a post-apocalyptic real-time tactics video game seen from a high isometric camera. Draw NO motorcycle anywhere on the sheet. Instead the rider sits on a simple riding stand, a plain mid-grey posing rig made of flat boxes and round bars, like a mannequin stand in a workshop: a narrow box seat 0.85 m high, a straight horizontal handlebar 0.92 m wide placed 0.32 m above the seat and 0.86 m in front of it, and two small round foot pegs 0.5 m apart, 0.28 m above the ground and 0.3 m in front of the seat. The stand is plain grey with no detail, so only the rider has colour.\n\nThe sheet, two rows on a plain light grey background:\nTop row: the rider on the stand in the riding pose of an upright scrambler motorcycle - sitting on the box seat, both hands gripping the ends of the bar, both boots on the pegs, knees bent and close together, the back upright and leaning a little forward - in orthographic side view facing right, front view and back view, and one three-quarter view from the front left, all at the same scale.\nBottom row: four side views facing right, all on the same stand, of one action, left to right: (1) riding with both hands on the bar; (2) his LEFT hand lets go of the bar and pulls an incendiary bottle - a glass bottle of fuel with a burning rag in its neck - from the bandolier on his chest; (3) the left arm swung back and up behind his head, wound up to throw; (4) the left arm thrown FORWARD over his shoulder toward the RIGHT edge of the image, the burning bottle just leaving his hand in front of his face. In the side views facing right we see his left side, so the throwing arm is the one nearest to us. In all four his RIGHT hand stays on the right end of the bar and his hips stay on the seat.\nSoft even lighting, no text, no numbers, no labels, no logos.\n\nThe rider: {SUBJECT}. Realistic proportions about 7.5 heads tall, a 1.8 m man, not a cartoon or chibi figure, a clear silhouette readable from above; worn, faded gear, dust and mud on the boots and trousers.\n\n{STYLE}'}
RIDERS = [
    ('raider_rider', 'Predone motociclista', "a lean raider biker in a cracked leather jacket with scrap plates on the shoulders and the forearms, a yellow mohawk under a pair of goggles pushed up, a red scarf over the face, fingerless gloves, leather trousers and heavy boots, a bandolier of three incendiary bottles with rags across the chest, a short sawn-off shotgun in a holster on the right thigh"),
]


# KIT: a man-made structure as a kit of repeating pieces (iteration 137, rule B8): the bridges first, buildings next.
TEMPLATES['kit'] = {'name': 'Kit di una struttura (ponti, edifici)', 'v': 1, 'attach': "Nessun allegato: con un'immagine allegata Gemini la ricopia quasi uguale. Lo stile sta tutto nel testo.",
    'text': 'Concept sheet for a modular kit of one man-made structure in an original post-apocalyptic real-time tactics video game seen from a high isometric camera. Top half: the whole structure assembled, one three-quarter view from above and one orthographic side elevation, a 1.8 m human figure and a 7 m long tracked tank on it for scale. Bottom half: the same structure taken apart into its repeating pieces laid out in a row, each piece alone in a three-quarter view and an orthographic side view at the same scale as above, in this order: {SUBJECT} Every piece shows its real construction - members, joints, bolts, rivets, reinforcement, planks - and the materials read clearly: concrete, brick, stone, timber, steel, corrugated iron. Plain light grey background, soft even lighting, no text, no numbers, no labels, no logos. An original design, not a copy of any real structure.\n\nStyle: chunky, clean low-poly 3D, like a game model lit by the sun - flat-shaded faces with small bevelled edges, no black outlines, no ink lines, no cel shading, no cartoon or toy look. Realistic proportions. Everything is decades old, damaged and mended by hand: weathered and stained concrete with exposed rusty rebar where it broke, rotten and replaced planks, rust with orange runs, missing pieces, steel plates and logs laid over the gaps, rope lashings.'}
BRIDGES = [
    ('wood', 'Ponte di legno (fino a 12 m)', "a timber trestle road bridge about 6 m wide for one lane of traffic. Pieces: (1) the abutment, a stone or log crib wall that holds the bank and carries the deck's end; (2) one 4 m bay of deck - planks laid across on longitudinal stringers, a kerb log on each edge; (3) one trestle bent - four or five round piles driven into the river bed, a cap beam on top, diagonal cross braces, iron bands; (4) one 2 m stretch of railing - square posts and two horizontal rails, lashed; (5) a damaged bay mended with logs laid across."),
    ('conc', 'Ponte di cemento (12-40 m)', 'a reinforced concrete girder road bridge about 7 m wide carrying a two-lane road over a river. Pieces: (1) the abutment, a concrete wall with wing walls that hold the bank; (2) one 10 m span - a deck slab on three or four precast concrete beams; (3) one pier - two round columns on a footing in the river bed under a cap beam; (4) one 2 m stretch of parapet - a low concrete wall with drain holes; (5) a fallen span replaced by steel girders under riveted steel plates with a pipe railing.'),
    ('steel', 'Ponte di ferro (oltre 40 m)', 'a riveted steel through-truss road bridge about 7 m wide over a wide river, the road deck between two trusses about 5 m tall. Pieces: (1) the abutment, a stone or concrete pier head with the bearing shoes; (2) one 6 m truss panel - top chord, bottom chord, verticals and diagonals built from riveted plates and angles, the cross beams under the deck and the top bracing between the two trusses; (3) one 6 m bay of deck - a concrete slab or timber planks on steel stringers; (4) one masonry river pier under a span joint; (5) a panel with a bent, shot-through diagonal mended with a welded rail and chains.'),
]

# iteration 189: the Horde's fuel depot (HORDE_SPECIAL.depot, the Sabotaggio mission's target). Iteration 190, the
# director: it is a building, generated in voxels like every other building (no Blender model); the kit sheet gives its pieces
DEPOTS = [
    ('depot', 'Deposito di carburante', "a raider fuel depot about 8 by 6 m, a building of the voxel world that blows up when destroyed. Pieces: (1) a rusty horizontal fuel tank on a welded stand, hand-painted red warning marks; (2) a stack of oil drums, some on their side; (3) a hand pump on a post with a hose; (4) one 3 m section of scrap-metal fence on posts; (5) a lean-to shelter of corrugated sheets"),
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
    # the portraits (design/ritratti.md): templates and cards from tools/ritratti/scrivi_prompt.py, the one source of
    # their prompts, so the Studio and design/ritratti/prompt-*.md never drift apart
    sys.path.insert(0, os.path.join(HERE, '..', '..', 'ritratti')); import scrivi_prompt as rit
    docs['config/templates'].update(rit.studio_templates(TODAY)); docs.update(rit.studio_docs(TODAY))
    # the models' redesign (design/pipeline-modelli.md): its sheets, one card per catalogue entry, the pilot's steps,
    # all from tools/asset-pipeline/modelli/prompts.py
    sys.path.insert(0, os.path.join(HERE, '..', 'modelli')); import prompts as mod
    docs['config/templates'].update(mod.studio_templates(TODAY)); docs.update(mod.studio_cards(TODAY)); docs.update(mod.studio_steps())
    for i, n, s in MODS: docs['cards/look:' + i] = card('Moduli superati', 'look:' + i, n, M, s, ['look:' + i], 'mod_glacis_plates' if i == 'f_plates' else None, 400)  # the old looks: replaced by the Sistemi sheets
    for i, n, s in SYSTEMS: docs['cards/sys:' + i] = card('Sistemi', 'sys:' + i, n, P, s, ['sys:%s:%d' % (i, l) for l in (1, 2, 3)], None, 400)
    for i, n, s in ADVANCED:
        k, cd, how = ADV_RULES[i]; new = how.startswith('Proposta.')
        docs['cards/adv:' + i] = dict(card('Sistemi avanzati', 'adv:' + i, n, 'addon', s, ['adv:' + i], None, 400), status='proposto' if new else 'in codice',
                                      rules={'kind': k, 'cd': cd, 'text': how[len('Proposta. '):] if new else how, 'common': ADV_COMMON[k] + (' Ricarica %d s.' % cd if cd else ''), 'where': ADV_WHERE, 'inGame': not new})
    docs['cards/ref:hulls'] = dict(card('Riferimenti', 'ref:hulls', 'Tre scafi', None, '', [], None, None), status='scelto', phases=['ok'] + ['na'] * 7,
                                   chosen='5867f02b242d4262db63b2d61930c63c',  # references/concepts/stile/tre-scafi-riferimento.png
                                   ref="I tre mezzi del giocatore come sono nel gioco, alla stessa scala: da sinistra APC, carro leggero, carro principale. Si allega alle tavole dei Sistemi e dei Sistemi avanzati, così Gemini monta il pezzo sui nostri mezzi veri. Va rifatta quando cambia un modello.")
    for i, n, s in WEAPONS: docs['cards/weapon:' + i] = card('Armi', 'weapon:' + i, n, W, s, ['weapon:' + i] + ['weapon:%s:%d' % (i, l) for l in (1, 2, 3)], None, 800)
    for i, n, s in BRIDGES: docs['cards/bridge:' + i] = card('Ponti', 'bridge:' + i, n, 'kit', s, ['bridge:' + i], None, None)  # spec in assets/voxspecs, off while bridges_on is 0
    for i, n, s in SOLDIERS: docs['cards/soldier:' + i] = card(SOLDIER_GROUP.get(i, 'Soldati'), 'soldier:' + i, n, S, s, ['soldier:' + i], None, 600)
    for i, n, s in RIDERS: docs['cards/soldier:' + i] = card(SOLDIER_GROUP.get(i, 'Soldati'), 'soldier:' + i, n, 'rider', s, ['soldier:' + i], None, 1500)
    for i, n, s in DEPOTS: docs['cards/raider:' + i] = dict(card('Edifici', 'raider:' + i, n, 'kit', s, ['raider:' + i], None, None), status='voxel')
    for path, d in docs.items():
        os.makedirs(os.path.dirname(os.path.join(OUT, path)), exist_ok=True)
        with open(os.path.join(OUT, path.replace(':', '_') + '.json'), 'w', encoding='utf-8') as f: json.dump(d, f, ensure_ascii=False, indent=1)
    print('studio seed:', len(docs), 'documents ->', os.path.relpath(OUT))


if __name__ == '__main__':
    main()
