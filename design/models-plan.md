# Modelli di veicoli e soldati: piano, regole e prompt

Approvato il 2026-11-28, con la scala leggibile. Concept con Gemini, poi modellazione parametrica in three.js: un kit di parti e moduli, ogni tipo descritto da dati con intervalli, mai un modello fisso.

> Dal 2026-11-29 la modellazione passa da Blender con i nodi: il processo è in `design/asset-pipeline.md`. Il kit in three.js (`js/models.js`) resta come abbozzo e come sostituto finché un ruolo non ha il suo modello.

## Fasi

| Fase | Iteration | Cosa |
|---|---|---|
| 0 | - | Regole V (veicoli) e S (soldati), questo documento |
| 1 | - | Concept con Gemini: tavola di stile, poi una tavola per mezzo e per ruolo, scelta e correzioni |
| 2 | - | Specifica parametrica per tipo: misure, parti, intervalli, agganci, stadi di danno |
| 3 | 88 | Kit (primitive, fusione in una mesh, shader di usura, agganci, LOD) e scena galleria `?scene=models` |
| 4 | 89 | Carro di comando: APC, leggero e MBT, con i moduli dei 9 sistemi sui loro agganci |
| 4 | 90 | Mezzi alleati: jeep, carro leggero, half-track, cacciacarri, APC |
| 4 | 91 | Mezzi predoni: tecnica, buggy, moto, camion, carro, semovente, boss |
| 5 | 92 | Soldato: corpo, scheletro, animazioni (cammina, corre, accucciato, prono, arrampicata, mira, lancio, morte) |
| 5 | 93 | Equipaggiamento per ruolo (fucile, recluta, esploratore, cecchino, mitragliere, medico, geniere, radio, anticarro) |
| 5 | 94 | Predoni, cane, civili |
| 6 | 95 | Danni progressivi, parti che cadono, relitti coerenti con quelli delle mappe |
| 7 | ogni volta | Foto alla distanza di gioco, fps (60 soldati + 15 mezzi), test di movimento su 10 mappe |

## Regole V: veicoli

- **V1 Scala leggibile (decisa il 2026-11-28):** proporzioni interne dei mezzi reali, ma ingombri rimpiccioliti rispetto ai soldati come oggi, perché si leggano bene dall'alto. Le misure di collisione (raggio dello scafo) restano quelle del gioco e il modello le rispetta; la scala di disegno è un valore in config.
- **V2 Sistema di marcia, uno per mezzo, con le parti visibili:**
  - cingolato: 5-6 ruote portanti per lato, ruota motrice e tenditore, rulli di rinvio, cingolo a maglie da 50 cm;
  - ruotato: 4x4 o 6x6, parafanghi, sospensioni;
  - semicingolato: ruote davanti, cingolo dietro.
- **V3 Scafo:** piastre inclinate (spalto anteriore a 55-65 gradi), spigoli smussati, saldature, portelli, ganci di traino, fari con griglia, cassette, taniche, carichi legati sopra.
- **V4 Torretta e armi:**
  - torretta fusa arrotondata o saldata a prisma;
  - mantelletto, canna con estrattore fumi e freno di bocca;
  - cupola del capocarro, periscopi, antenna, cesto portaoggetti;
  - mitragliatrici su supporto con scudo.
- **V5 Leggibilità dall'alto:** ogni ruolo ha una sagoma propria.
  - MBT basso e lungo con cannone lungo; APC a scatola alta; cacciacarri a casamatta bassa;
  - jeep aperta; tecnica come pickup con l'arma nel cassone;
  - un dettaglio esiste solo se si vede alla distanza di gioco;
  - strisce e segni di fazione.
- **V6 Mondo morto (A4, A7):**
  - tutti: vernice sbiadita e scrostata, ruggine, lamiere spaiate saldate sui buchi, parafanghi o ruote mancanti, pneumatici, sacchi e reti legati sopra;
  - predoni: corazze improvvisate, lame, spuntoni, rottami, pittura a mano rossa e gialla.
- **V7 Moduli:** agganci con nome (spalto, fianchi, retro, tetto torretta, mantelletto, bocca, cupola, antenna, cingoli). Ogni livello dei 9 sistemi si vede sul suo aggancio.
- **V8 Danno:** tre stadi.
  - integro;
  - danneggiato: piastre e carichi persi, fumo;
  - distrutto: bruciato, torretta spostata o saltata, coerente con i relitti delle mappe.
- **V9 Varietà:** ogni tipo ha intervalli (lunghezza, ruote, carichi, rattoppi, colori), presi dal seme dell'entità. Due mezzi non sono mai uguali.
- **V10 Budget:**
  - triangoli al massimo: MBT 3000, mezzi leggeri 1500;
  - una mesh fusa più le parti che si muovono (torretta, canna, ruote);
  - un livello di dettaglio più semplice da lontano.

## Regole S: soldati

- **S1 Proporzioni:** 7,5 teste, 1,75-1,85 m con variazione per persona. Scala leggibile (decisa il 2026-11-28): il soldato resta ingrandito come oggi (1,45), valore in config.
- **S2 Scheletro:** bacino, busto, testa, spalla, gomito, anca, ginocchio; le mani tengono l'arma.
  - Pose: in piedi, cammina, corre, accucciato, prono, arrampicata, mira, lancio, ferito, morte.
- **S3 Silhouette di ruolo, leggibile dall'alto:** copricapo, zaino, forma e lunghezza dell'arma, più un segno proprio:
  - radio con antenna;
  - croce del medico;
  - ghillie del cecchino;
  - tubo anticarro;
  - cassetta del geniere.
- **S4 Fazioni:**
  - noi: vecchie uniformi militari, oliva sbiadito spaiato, rattoppi;
  - predoni: pelle, rottami come armatura, maschere, rosso e giallo, niente di uguale.
- **S5 Equipaggiamento a moduli:**
  - testa: elmetto, berretto, cappuccio, maschera antigas;
  - torso: giubbetto, tasche, bandoliera;
  - schiena: zaino, radio, razzi;
  - armi: fucile, carabina, mitragliatrice, fucile di precisione, lanciarazzi, lanciafiamme, pistola.
- **S6 Usura:** tessuti sbiaditi, fango alle gambe, metallo opaco.
- **S7 Varietà:** corporatura, colori del kit e accessori dal seme del soldato.
- **S8 Budget:** al massimo 600 triangoli per soldato, una mesh per arto.

## Fase 1: concept con Gemini

**Come lavoriamo**
1. Prima la tavola di stile, che fissa il look comune; poi le tavole delle unità, nell'ordine delle iteration (il carro di comando per primo).
2. Salva ogni immagine in `references/concepts/<unità>/<unità>-v01.png` (v02, v03 per le correzioni).
3. Io le guardo e propongo correzioni ai prompt finché non scegli.
4. Ogni immagine scelta viene registrata in `assets/provenance.yaml` (origin: ai, tool: Gemini).
5. Progetti originali: si possono ispirare a mezzi reali, ma senza copiare un mezzo, un marchio o un gioco esistente.

I prompt sono in inglese, perché i generatori di immagini lo rendono meglio.

**Tavola di stile (una sola immagine)**

Scelta del 2026-11-28: la base è `references/concepts/stile/stile-v03.webp`, scelta fra v01-v04. Motivi: tutto in oliva, ruggine sugli spigoli, lamiere leggibili, carichi legati con la corda, soldati con proporzioni giuste. Dalla v01 si prendono il roll bar e le piastre sui finestrini del pickup dei predoni. Correzioni rispetto alla v03:
- mezzi originali: la v03 ricalcava l'M1 Abrams, l'M113 e la griglia a sette feritoie della Jeep (un marchio);
- niente contorni neri né ombre da fumetto, perché il gioco disegna superfici piatte ombreggiate;
- una sola palette oliva per i nostri, senza sabbia né mimetica a macchie.

Il prompt corretto qui sotto è stato usato allegando `stile-v03.webp` a Gemini e ha dato `stile-v05.webp` … `stile-v08.webp`.

**Tavola di stile scelta (2026-11-28): `references/concepts/stile/stile-v08.webp`.** È la più originale: torretta del carro arrotondata e fusa, con freno di bocca; spuntoni sul pickup. Della tavola valgono il look comune, cioè densità di dettagli, usura, ruggine, carichi legati, palette e rapporto di scala; non il modo di disegnare (i contorni restano, ma i modelli sono 3D nostri). La sagoma dell'APC e la jeep color sabbia si correggono nelle tavole per unità.

**Lezione:** con un'immagine allegata Gemini la ricopia quasi uguale. Le tavole per unità si generano senza allegati, con lo stile solo nel testo.

**Concept scelti per unità**

- **APC di comando (2026-11-28): `references/concepts/apc-comando/apc-comando-v01.webp`**, l'unica delle quattro con tutte e cinque le viste coerenti. Le aggiunte:
  - dalla v03, il freno di bocca del cannoncino e i grilli di traino;
  - dalla v04, la scaletta sul portellone;
  - in più, la striscia gialla e nera sullo spalto, perché dall'alto si veda (V5).

  Le misure lette dal concept sono in `APC_SPEC` (`js/models.js`):
  - scafo 6,3 × 2,9 m, tetto a 2,5 m, spalto a 55 gradi;
  - 5 ruote portanti per lato, di raggio 0,37 m, ogni 1,05 m;
  - torretta di 1,3 m di diametro, spostata a sinistra; cupola del capocarro davanti a destra.

  Primo modello fatto col kit: 2864 triangoli, visibile con `?scene=models` (tasto 1 la tavola in metri reali, tasto 2 la scala di gioco con i moduli). Restano da fare:
  - gli agganci dei moduli, che oggi usano ancora le formule dei vecchi scafi (V7, iteration 89);
  - il livello di dettaglio semplificato da lontano (V10);
  - i tre stadi di danno (V8).

> Style board for an original post-apocalyptic real-time-tactics video game seen from a high isometric camera. Use the attached image as the reference for the look, the weathering and the proportions, but redesign every vehicle so it is original and not a copy of any real vehicle or brand. Show side by side, at the same scale: a tracked armoured personnel carrier with a boxy hull, a sloped front and a small offset turret; a main battle tank with a low long hull, a rounded cast turret and a long gun with a fume extractor; an open light 4x4 utility vehicle with a flat grille of horizontal bars (not vertical slots) and round headlights in guards; a raider pickup truck with a pipe roll bar, steel plates welded over the windows and doors, spikes on the bumper and a heavy machine gun with a shield in the bed; a soldier in faded olive fatigues with a helmet and rifle; and a raider in leather and scrap-metal armour. Realistic proportions for the people, about 7.5 heads tall. Chunky, clean low-poly 3D style: flat-shaded faces with bevelled edges, like a game model lit by the sun, no black outlines, no ink lines, no cel shading, no cartoon look. Everything is decades old: faded and chipped paint, rust on the edges and in patches with orange runs, mismatched scrap plates bolted and welded over holes, cargo, crates, tyres and sandbags strapped on with rope. One palette for the soldiers' side: faded olive drab with grey and rust, no sand colour, no camouflage pattern; the raiders in blood red and yellow hand paint. Plain light grey background, soft even lighting, no text, no logos.

**Modello per i mezzi** (sostituisci [DESCRIZIONE])
> Concept sheet for an original vehicle in a post-apocalyptic tactics video game: orthographic front, side, rear and top views plus one three-quarter perspective view, all of the same vehicle at the same scale, plain light grey background, soft even lighting, no text, no logos. [DESCRIZIONE]. An original design, not a copy of any real vehicle or brand. Real-vehicle proportions, chunky clean low-poly 3D style with flat-shaded bevelled surfaces, no black outlines, no ink lines, no cel shading, visible running gear, hatches, tow hooks, lights with guards, stowage. Decades old: faded chipped paint, rust patches and runs, mismatched welded scrap patches, a missing fender, cargo strapped on top with rope. A 1.8 m human figure beside it for scale.

| Unità | [DESCRIZIONE] |
|---|---|
| APC di comando | a tracked armoured personnel carrier, boxy high hull about 6.5 m long and 3 m wide, five road wheels a side, a small one-man turret with a 25 mm autocannon offset to one side, a rear troop door, a tall radio mast, faded olive drab with a yellow-black hazard stripe |
| Carro leggero di comando | a fast light tank about 5.5 m long, low hull, small welded turret with a 75 mm gun and muzzle brake, commander's cupola, olive drab |
| MBT di comando | a main battle tank about 7 m hull length, sloped glacis, wide cast turret with a long 105 mm gun with fume extractor, six road wheels a side, side skirts, olive drab |
| Jeep | an open 4x4 light utility vehicle with a flat grille of horizontal bars (not vertical slots), folding windscreen, a machine gun on a post at the back with a gunner, a radio aerial |
| Carro leggero alleato | a light tank about 5 m long, four road wheels a side, small turret with a short gun, olive and khaki |
| Half-track | a half-track: wheels in front, tracks behind, an open armoured troop bed with six seats, a heavy machine gun on a ring mount |
| Cacciacarri | a tank destroyer with a low sloped casemate hull and a very long gun in a limited-traverse mount, no turret |
| Tecnica predoni | a rusted civilian pickup truck turned into a gun truck: welded plates on the doors, a heavy machine gun with a shield in the bed, spikes on the bumper, red and yellow paint |
| Buggy predoni | a light open dune buggy with a roll cage made of pipes, a machine gun on the cage, oversized tyres |
| Moto predoni | a stripped motorcycle with scrap armour and a sidebag, a rider in leather |
| Camion predoni | a big old cargo truck armoured with scrap plates and grilles on the windows, a troop bed with sheet-metal walls |
| Carro predoni | an old tank rebuilt by raiders: mismatched plates, a scrap-metal skirt, chains, red and yellow hand paint |
| Semovente predoni | a self-propelled howitzer on an old tracked chassis, an open-topped scrap gun shield, a big short barrel |
| Carro del boss | a huge warlord's heavy tank, seven road wheels a side, a dozer blade, exhaust stacks, a wide turret with a long gun, painted dark red with yellow and black stripes and a crude painted face |

**Modello per i soldati** (sostituisci [DESCRIZIONE])
> Character concept sheet for an original soldier in a post-apocalyptic tactics video game: front, side and back views in a neutral A-pose plus one three-quarter action pose, plain light grey background, soft even lighting, no text, no logos. [DESCRIZIONE]. Realistic proportions about 7.5 heads tall, not a cartoon or chibi figure, chunky clean low-poly 3D style with flat-shaded surfaces, no black outlines, no ink lines, no cel shading, a clear silhouette readable from a high top-down camera. Worn and faded gear, mud on the boots and trousers.

| Ruolo | [DESCRIZIONE] |
|---|---|
| Fuciliere | a rifleman in faded olive fatigues and a steel helmet, a chest rig, a small backpack, an assault rifle |
| Recluta | a young recruit in mismatched fatigues and a field cap, a short carbine, no armour |
| Esploratore | a scout in a boonie hat and a light vest, binoculars, a carbine, a small pack |
| Cecchino | a sniper in a shaggy ghillie suit with a hood, a long scoped rifle |
| Mitragliere | a machine gunner, broad build, helmet, ammunition belts across the chest, a light machine gun, a big pack |
| Medico | a medic with a white helmet and a red cross, a big white medical pack, a pistol |
| Geniere | an engineer with a yellow helmet, a tool box, a welding torch, a carbine |
| Radio | a radio operator with a big radio pack and a tall whip antenna, a rifle |
| Anticarro | an anti-tank soldier with a rocket launcher tube on the shoulder and two rockets on the back |
| Predone fuciliere | a raider in leather and scrap armour, a red scarf over the face, a yellow mohawk, an old rifle |
| Predone mitragliere | a big raider with a grey welded helmet, yellow scrap chest plate, a heavy machine gun |
| Predone lanciarazzi | a raider in a leather cap with goggles, a rocket launcher with a red warhead |
| Predone kamikaze | a raider strapped with explosive charges and wires, running pose |
| Predone lanciafiamme | a raider with a gas mask, fuel tanks on the back, a flamethrower |
| Cane | a lean feral dog with a spiked collar, front, side, top views |
| Civile | a ragged civilian survivor in layered patched clothes, a bundle on the back |
