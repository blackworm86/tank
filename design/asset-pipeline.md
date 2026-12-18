# Processo degli asset: dall'idea al gioco

> **Dal 2026-12-18 i modelli poligonali si rifanno con [pipeline-modelli.md](pipeline-modelli.md)** (Nano Banana,
> Meshy, Blender con script, regole del filtro pixel). Di qui restano validi i contratti (nomi dei nodi, agganci, zona
> libera, scheletro e animazioni dei soldati) e lo Studio.

Deciso il 2026-11-29. Vale per mezzi, moduli, soldati e oggetti animati di Rustline Commander. Le regole d'aspetto (V1-V10, S1-S8) e i prompt sono in `design/models-plan.md`; questo documento dice **come** si produce un asset perché regga aggiunte, rimozioni, upgrade e animazioni.

## Principio

Si fissano i **contratti**, non i modelli: nomi, assi, agganci, budget, animazioni. Ogni pezzo che li rispetta si monta; ogni pezzo nuovo che li rispetta funziona senza toccare il codice. Il codice di gioco non nomina mai un asset preciso: legge il catalogo.

## Fasi e controlli

| # | Fase | Prodotto | Controllo che la chiude |
|---|---|---|---|
| 0 | Catalogo | una scheda per unità: id, famiglia, stato, specifica, agganci, animazioni, budget | nessun riferimento rotto |
| 1 | Concept (Gemini / Nano Banana) | tavola con viste ortogonali, senza allegati; Nano Banana poi **modifica** la tavola scelta: moduli montati, stadi di danno, pose | scelta del direttore, provenance |
| 2 | Specifica | misure in metri lette dal concept (`assets/specs/<id>.json`), mappa degli agganci disegnata sulla tavola | approvazione della mappa |
| 3 | Kit Blender a nodi | gruppi di Geometry Nodes per famiglia, parametri esposti, seme per l'usura (`tools/asset-pipeline/kit.py`) | si apre in Blender e si ritocca a vista |
| 4 | Build headless | lo script legge la specifica, monta i gruppi, nomina secondo il contratto, esporta `.glb` e anteprima (`tools/asset-pipeline/build.py`) | stessa specifica, stesso file |
| 5 | Validazione | nomi, perni, agganci, triangoli, ingombro rispetto alla collisione, animazioni, provenance; matrice scafi × moduli (`tools/asset-pipeline/check.py`) | blocca se fallisce |
| 6 | Montaggio in gioco | il gioco carica i `.glb`, monta i moduli sugli agganci, applica lo shader d'usura; senza file usa l'abbozzo | la galleria `?scene=models` mostra ogni unità |
| 7 | Animazione in gioco | procedurale per i mezzi, a scheletro per i soldati | galleria animata, prova sulle 10 mappe |

Stati di un'unità nel catalogo: **abbozzo** (forme semplici, contratto completo: il gioco funziona), **dettaglio**, **finale**. Il dettaglio arriva senza cambiare codice.

## Contratti

**Unità e assi.** Metri. Nel gioco Y in alto e fronte verso +Z; in Blender si modella col fronte verso −Y e l'esportatore glTF converte. La scala di disegno è `model_veh_scale` (V1), i soldati 1,45 (S1).

**Nomi dei nodi** (maiuscolo, punto come separatore):

| Nome | Cos'è | Perno |
|---|---|---|
| `HULL` | lo scafo e tutto ciò che è fisso | a terra, al centro |
| `TURRET` | la torretta | centro dell'anello |
| `GUN` | l'arma principale, figlia di `TURRET` | orecchioni |
| `WHEEL.L.01` … | ruote portanti, sinistra (L, +X) e destra (R) | asse della ruota |
| `TYRE.L.01`, `TYRE.C.01` … | gomma di un mezzo a ruote (L, R, C al centro della moto); extra `r` raggio, `steer` se sterza | asse della ruota |
| `SPROCKET.L`, `IDLER.L` | ruota motrice e tenditore | asse |
| `TRACK.SHOE` | una maglia del cingolo (la catena la fa il gioco) | centro |
| `ANT.<n>` | antenna, si flette | base |
| `SOCK.<tipo>.<n>` | aggancio di un modulo; Z del nodo = fuori dalla superficie | punto d'aggancio |
| `FX.<nome>` | bocca, scarico, fuoco, fumo | punto |
| `DEBRIS.<n>` | pezzo che si stacca quando il mezzo salta | suo centro |

Una mesh di nome `*.LOD1` è il livello di dettaglio semplice dello stesso nodo.

**Agganci.** Tipi: `glacis`, `side.L`, `side.R`, `rear`, `roof`, `turret.roof`, `mantlet`, `muzzle`, `cupola`, `antenna`, `tracks`. Ogni scafo descrive i suoi agganci con le misure vere della superficie (larghezza, altezza lungo la superficie, profondità verso fuori) e la loro inclinazione. Ogni modulo dichiara i tipi su cui va. Uno scafo è compatibile con un modulo se offre un aggancio del tipo giusto e abbastanza grande; se no il modulo non è offerto su quello scafo e la matrice dice perché ("manca l'aggancio", "troppo grande", "troppo piccolo").

**Zona libera della torretta** (deciso il 2026-11-29). Il cannone gira sopra lo scafo: dove passa non c'è niente.
- La zona è il cerchio che la canna spazza attorno all'anello della torretta (dagli orecchioni alla bocca, più il raggio del freno). Dentro, nessun pezzo dello scafo, nessun carico, nessuna antenna e nessun volume d'aggancio sale sopra il bordo basso della canna tenuta orizzontale, meno 4 cm. Tra l'anello e gli orecchioni niente sale sopra la base della torretta.
- La build la calcola dalla specifica e il controllo blocca: "nella zona libera, HULL.p28: 5 cm troppo alto".
- Il carico va sui fianchi, sui parafanghi e sulla piastra posteriore; sul ponte motore restano griglie, teli e casse piatte. Le antenne stanno sulla torretta (girano con lei) o fuori dal cerchio. Un aggancio per moduli alti (traliccio radio) sta fuori dal cerchio.
- Canne più lunghe di quella del concept (arma da 105, canna lunga) e moduli fatti in codice: il gioco misura il modello montato e, per ogni direzione della torretta, calcola quanto il cannone può abbassarsi o deve alzarsi per passarci sopra (come i carri veri alzano il cannone sopra il vano motore). Il cannone non attraversa mai niente.

**Moduli che vanno su scafi diversi** (deciso il 2026-11-29). Lo stesso potenziamento si monta su ogni scafo, anche futuro, perché il modulo non è disegnato per uno scafo ma per un tipo d'aggancio:
- **Moduli adattati** (lamiere, gonne laterali, gabbie, griglie, carico sul retro): la specifica è una ricetta (`fitted`: righe, misura di una cella, margini, pezzo del kit, materiali). La build legge l'aggancio di ogni scafo e costruisce una variante per scafo, `<modulo>@<scafo>.glb`: le lamiere si dispongono su quanto è largo quel glacis, le gonne sulla lunghezza di quel cingolo. Uno scafo nuovo con il suo glacis riceve le sue lamiere alla prossima build, senza toccare il modulo.
- **Moduli fissi** (radio, faro, lanciafumogeni, mitragliatrice sulla cupola, traliccio): un solo modello con il suo ingombro; vanno su qualunque aggancio del tipo giusto che li contiene. Poiché i volumi d'aggancio sono già fuori dalla zona libera, un modulo che ci sta non tocca il cannone.
- La coerenza viene dal kit (stesse piastre, bulloni, cinghie, palette e usura) e dal concept: il modulo si disegna una volta, su uno scafo di riferimento, con la tavola "modulo" dello Studio.
- Nel gioco il modulo si chiede per ruolo e scafo (`assetFor('look:f_plates', scafo)`): la variante fatta per quello scafo, mai quella di un altro. Finché un modulo non è in Blender resta quello in codice, posato con le misure che lo scafo porta nel catalogo (`dim`).

**Canna.** Il concept di ogni scafo disegna il 75 mm. Nel gioco la canna è quella del modello per `barrel / 2.6` (un'arma più lunga o la canna lunga la allungano).

**Soldati.** Uno scheletro unico, ossa con nomi fissi (`hips, spine, chest, neck, head, upperarm.L/R, forearm.L/R, hand.L/R, thigh.L/R, shin.L/R, foot.L/R`). L'equipaggiamento si aggancia alle ossa (`head`, `chest`, `back`, `hand.R`, `hip`). Animazioni con nomi fissi: `idle, walk, run, crouch, crouch_walk, prone, crawl, aim, fire, reload, throw, cover_lean_L, cover_lean_R, climb, hit, death_1..3`.

**Danno.** Tre stadi: integro, danneggiato, distrutto. I pezzi che si staccano sono nodi `DEBRIS.*` e `TURRET`; lo stadio distrutto è lo stesso modello bruciato dallo shader.

**Budget.** Triangoli: MBT e mezzo di comando 3000, mezzi leggeri 1500, soldato 600 (V10, S8). Una mesh per parte mobile dopo il montaggio.

## Animazione in gioco

- **Sospensioni:** ogni ruota portante legge il terreno sotto di sé (griglia a 25 cm), con corsa e molla limitate; scafo e ruote restano coerenti.
- **Cingoli:** la catena è fatta di maglie istanziate su un percorso che passa per ruota motrice, tenditore e punti di contatto delle ruote, ricalcolato a ogni frame; le maglie avanzano con la strada fatta, ogni lato con la sua (in curva diverse).
- **Ruote:** girano con la strada fatta dal loro lato.
- **Antenne:** molla smorzata mossa dalle accelerazioni dello scafo e dal rinculo.
- **Distruzione:** la torretta salta con traiettoria balistica e rotazione, i `DEBRIS` volano, fuoco e fumo dai punti `FX`.
- **Soldati:** mixer di animazioni con passaggi morbidi, busto girato verso il bersaglio, stati di copertura.

## Strumenti

- Blender 5.x (ora 5.3), trovato da solo dallo script (la versione più recente installata, o `$BLENDER`).
- Un comando fa tutto: `bash tools/asset-pipeline/build_all.sh [id...]` costruisce le specifiche (`build.py`, gruppi di nodi del kit in `kit.py`), impacchetta (`pack.py`), controlla (`check.py`, esce con errore se qualcosa non va, e stampa la matrice scafi per moduli) e ridisegna la plancia.
- **Controlli a modello completo** (dal 2026-11-29, `level_audit` in `build.py`, errori in `check.py`): per ogni scafo la build monta tutti i livelli insieme e blocca se (1) un livello entra in un livello di un altro sistema (del Coassiale un livello alla volta, come in gioco); (2) girando la torretta ogni 10°, un pezzo della torretta, del cannone o dei loro livelli entra in qualcosa di fisso sullo scafo; (3) un pezzo di un livello non tocca niente a cui possa appendersi (il suo livello, i livelli sotto dello stesso sistema, il modello base; campionato sulle facce, 1,5 cm di tolleranza). Si aggiungono ai controlli di prima: livelli contro scafo, carico e torretta; zona libera del cannone; triangoli per livello. Provato su due errori messi apposta (pannelli del leggero sulla molla del tendicingolo, coassiale del carro principale senza supporto): li segnala entrambi. Le armi disegnate in Blender (`UPG.W*`) e i pezzi che vanno solo con un'arma (i pistoni `UPG.STAB<arma>.2`, quelli della canna base `UPG.STABG.2`) non si controllano contro un'altra arma né contro la canna base, che non si vedono mai insieme; i pistoni di un'arma possono appoggiarsi su di essa.
- **Appoggi letti dal modello** (dal 2026-11-29, `roof_y` e `wall_x` in `build.py`): il giroscopio, la testa di puntamento e la centralina della Torretta prendono l'altezza del tetto della torretta, il motore di brandeggio la parete laterale, con un raggio sul modello valutato. Si appoggiano nel punto più alto (o più esterno) sotto di sé, quindi toccano senza entrare. La fascia dritta della torretta fusa sfugge al raggio: si legge la parete appena sopra o sotto.
- **Plancia** (`tools/asset-pipeline/out/board.html`, rifatta da `board.py` a ogni build; si apre da disco o dal server `asset-board`): le 8 fasi con quanti asset le hanno chiuse (clic su una fase: chi è fermo lì), una riga per asset con i pallini delle fasi, triangoli sul budget, concept e anteprima Blender; la scheda con il prossimo passo, le immagini (concept, build, prove in gioco), i pezzi del kit, gli agganci, i file e il comando per ricostruire; la matrice scafi × moduli. L'arretrato si legge dal codice: ogni scafo, unità e modulo che il gioco disegna ancora in codice compare come "in codice". Una specifica può nominare `concept` (la tavola scelta) ed `evidence` (le prove in gioco); il controllo verifica che esistano.
- I sorgenti del kit sono codice Python (gruppi di nodi costruiti da script: si leggono e si confrontano); il `.blend` che lo script salva in `tools/asset-pipeline/out/` si può aprire e ritoccare, e i parametri buoni tornano nella specifica. Lì ci sono anche un'anteprima `.png` e un resoconto con i triangoli per pezzo del kit.
- Uscite nel prototipo: `assets/models/<id>.glb`, e `assets/models/models.js` con tutti i modelli in base64 e il catalogo (il gioco si apre anche da disco senza server), con una voce in `assets/provenance.yaml`.
- Ruoli: ogni specifica dice in `use` a cosa serve (`hull:apc`, `unit:apc`, `look:f_plates`); il gioco chiede un ruolo al catalogo e non nomina mai un modello. Senza modello per quel ruolo resta il sostituto fatto in codice.
- Caricatore: il `GLTFLoader` di three.js r186, nella cartella `vendor/` (`three-addons.js`); il lato gioco è `js/assets.js` (lettura, sockets, cingoli, sospensioni, antenne, esplosione).

## Studio asset (dal 2026-11-29)

La pagina ospitata **Studio asset Rustline** (https://claude.ai/artifact/B8XShvZ8eVM1p65SJZByY1, privata; sorgente in `tools/asset-pipeline/studio/studio.html`) è il banco di lavoro comune, usabile anche dal telefono. Una scheda per asset (56: mezzi del giocatore, alleati, predoni, moduli, soldati), ognuna con quattro passi:

1. **Prompt.** Il prompt standard è sempre `STILE + TAVOLA + SOGGETTO`, con una versione `S·T·D` per blocco. STILE è la tavola `stile-v08` in parole, uguale per tutti; TAVOLA dipende dalla famiglia (mezzo, modulo con modifica Nano Banana sulla tavola scelta del mezzo, personaggio) e dice cosa allegare; SOGGETTO è l'unica parte dell'asset. Ogni modifica a un blocco aumenta la sua versione e scrive il perché nel registro.
2. **Concept.** L'utente carica le immagini di Gemini: ognuna resta legata alla versione del prompt che l'ha prodotta. Ne sceglie una (fase 1 fatta), scarta le altre, scrive note.
3. **Modello.** Claude mette accanto al concept scelto l'anteprima della build Blender e le prove in gioco.
4. **Revisione.** L'utente tocca un punto di un'immagine e scrive il problema; Claude risponde sulla stessa voce e la segna risolta; l'utente la chiude o la riapre.

Il lavoro di Claude quando l'utente scrive "caricate" o "rivisto":
- legge le schede e le sottoraccolte (`cards/<id>`, `concepts`, `models`, `issues`) con ArtifactData;
- scarica i concept nuovi (Artifact `read` con l'id dell'immagine) in `references/concepts/<asset>/` con il nome `<asset>-vNN` e la voce in provenance; quello scelto diventa il `concept` della specifica;
- aggiorna il SOGGETTO (o lo STILE, o la TAVOLA, se il problema è di tutti) e ne registra la versione e il perché;
- scrive o corregge la specifica, lancia `build_all.sh`, carica anteprima e prove nello Studio (`models`), aggiorna fasi, triangoli e risposte ai problemi.

`tools/asset-pipeline/studio/seed.py` scrive i dati iniziali (stile, tavole, catalogo); non tocca mai ciò che lo Studio contiene.

**Gruppo «Ritratti»** (dal 2026-12-16, [ritratti.md](ritratti.md)). Il direttore lavora dalla vista **«Ritratti · procedura»**, che si apre per prima: 46 passi in fila, uno alla volta (ritratti.md §9). Il catalogo tiene come dettaglio una scheda per ognuna delle 24 teste e per ogni pezzo
(A-E, ferite G), più quattro schede di riferimento (stile e tre manichini) le cui immagini compaiono come allegati nelle
altre. Le tavole `rtesta`, `rpezzo` e `respr` non usano lo STILE dei modelli. Una scheda può avere dei **riquadri**
(`slots`): uno per cranio nei pezzi a tre crani, e nella scheda di una testa la testa neutra più un riquadro per
espressione, ognuno col suo prompt (il testo delle espressioni sta nella tavola `respr`) e la sua scelta
(`chosenSlots`). Ogni immagine si carica nel suo riquadro. Claude la passa in `tools/ritratti/pulisci.py` e carica
l'anteprima pulita nei `models` della scheda. La fonte unica di tavole e schede è `tools/ritratti/scrivi_prompt.py`,
che `seed.py` importa e che scrive anche le copie in `design/ritratti/prompt-*.md`.

## Stato (spike APC, 2026-11-29)

- Riuscito: l'APC del giocatore e gli APC alleati arrivano dal `.glb`; le lamiere frontali (`mod_glacis_plates`) si montano sul socket del glacis; i cingoli scorrono (in curva ogni lato col suo passo), le ruote seguono il terreno (fino a 0,15 m di corsa), l'antenna si flette, nell'esplosione la torretta salta (`veh_turret_toss` delle volte) e i pezzi `DEBRIS` volano.
- Prova parametrica: 5 ruote da 0,37 m portate a 6 da 0,32 m solo nella specifica; rilanciata la build, il cingolo si è riavvolto da solo e il check è passato. Rimesso a 5.
- Prove: `prototypes/rustline-commander/evidence/i89-*.jpg`.
- Da fare: gli altri moduli in Blender (oggi in codice, montati con le misure di `HULL_DIM` o del catalogo), gli altri scafi, i soldati con lo scheletro.

## Stato (carro leggero e zona libera, 2026-11-29)

- Carro leggero di comando dalla tavola v02 (Studio asset): `assets/specs/light_cmd.json`, 2288 triangoli. Ruota motrice davanti, 5 ruote, scafo stretto con parafanghi, torretta saldata esagonale arretrata, 75 mm lungo con freno di bocca, cupola e antenna sulla torretta; il carico della tavola sul ponte motore spostato su fianchi e piastra posteriore (zona libera di 3,64 m).
- APC rimesso nella regola: telaio e sacchi alti tolti dal retro, carico piatto, antenna sulla torretta, aggancio del traliccio radio all'angolo posteriore destro, cupola dello scafo senza moduli (il cannone ci passa sopra).
- Lamiere frontali come primo modulo adattato: una variante per l'APC (3 colonne su 2,6 m) e una per il carro leggero (3 colonne su 2,1 m), dalla stessa ricetta.
- Prove: `prototypes/rustline-commander/evidence/i91-*.jpg`.

## Stato (carro principale, 2026-11-29)

- Le prime 7 tavole (soggetto D1) avevano la sagoma del carro leggero: Gemini le disegna tutte della stessa misura se il soggetto non dà la scala col soldato. Il soggetto D3 la dà ("lungo quanto quattro soldati sdraiati, il soldato arriva al bordo della fiancata") e chiede un carro moderno sul modello dell'M1 Abrams. Scelta la v10.
- `assets/specs/mbt_cmd.json`, 2784 triangoli: scafo 7,1 × 3,54 m con le gonne, 6 ruote, tenditore davanti e motrice dietro (il cingolo si avvolge per posizione, qualunque ruota tiri), torretta saldata a cuneo (nuovo gruppo del kit `RL.TurretWedge`), cannone liscio con estrattore dei fumi, cupola con mitragliatrice, due antenne e tutto il carico nel cesto della torretta. Il cannone spazza 5,18 m: tutto lo scafo resta sotto 1,99 m.
- Le lamiere frontali hanno la loro variante anche qui (2,4 m), senza toccare il modulo.
- Le tavole v03-v07 della prima serie restano come riferimento per i moduli (lama, mitragliatrice in cupola, corazza a piastre e a blocchi).
- Pareti oblique (richiesta del direttore: la v10 ha angoli rastremati per deviare i colpi). Il kit estrudeva profili dritti, quindi ogni parete veniva a piombo. Ora `RL.TurretWedge` ha `Side` (i fianchi rientrano al tetto), `Rake` (faccia e guance arretrano) e `RearRake`; `RL.HullTracked` ha `NoseRake` (il muso sotto il glacis inclinato). Default 0: APC e carro leggero restano uguali finché non li rifacciamo. MBT: fianchi -0,37 m, faccia -0,40 m al tetto, guance 1,45 m, muso -0,26 m; stessi triangoli.
- `Undercut` sulla torretta: il fondo del cesto risale verso il retro (MBT 0,24 m). Mantelletto: lastra inclinata come la faccia, non più una scatola.
- Dimensioni: la v10 disegna l'MBT lungo 7,1 m rispetto al soldato, poco più dell'APC (6,3 m) e più basso, quindi in isometrica sembrava più piccolo. Lo spec è stato scalato per intero di 1,1 (7,8 × 3,9 m, vicino ai 7,9 × 3,7 m del soggetto e dell'M1): proporzioni della tavola invariate, ingombro circa 1,7 volte l'APC.
- Carro leggero rifatto sulla v02: `Taper` nuovo sullo scafo (i fianchi sopra i parafanghi rientrano di 0,18 m per lato, 2,3 m ai parafanghi e 1,94 m al ponte), il carico laterale appoggiato sui parafanghi; torretta esagonale con lo spigolo in avanti come in pianta (`Turn` nuovo su `RL.TurretCast`), 1,84 × 1,59 m alla base e 1,0 m al tetto.
- APC rifatto sulla v01: glacis a 48° come la vista laterale (da 2,1 m davanti al centro al muso a 1,33 m), torretta più bassa a fianchi conici e cupola piatta; i fianchi restano verticali come nel concept (è un M113).
- Nel gioco gli upgrade sul carro sono spenti (`SHOW_UPGRADE_LOOKS` in `js/modules.js`) finché non si ridefinisce come si generano per ogni scafo: si vedono solo le armi (arma principale e coassiale). La tavola dei modelli (?scene=models) li mostra ancora.
- Prove: `prototypes/rustline-commander/evidence/i92-*.jpg`.

## Stato (unità e livelli dalle specifiche, 2026-11-30)

- Dieci unità alleate e predoni (`assets/specs/unit_*.json`, `raider_*.json`), scritte da `tools/asset-pipeline/unit_specs.py` (aiutanti `box`, `cyl`, `plate`, `beam`, `loft`, `figure`, `tracked`...): si rigenerano con `python tools/asset-pipeline/unit_specs.py`, poi `build_all.sh`.
- Famiglie `unit.tracked`, `unit.wheeled`, `unit.halftrack`, `unit.bike` (`build_unit` in `build.py`): `HULL` è uno scafo del kit o un vuoto con i pezzi; `running.tyres` (`{x, y, z, r, w, steer}`) fa le gomme `TYRE.*`, `running.wz` sposta il treno di rotolamento (il semicingolato lo ha dietro); `TURRET` e `GUN` ci sono sempre (vuoti dove il mezzo non ha torretta), così il gioco li gira come sui carri. Il controllo richiede i nodi, i genitori e il numero di ruote e gomme.
- Pezzo del kit `Loft`: un solido da un profilo di punti `[z, y, mezza larghezza]` (musi, cofani, serbatoi).
- Livelli dalla specifica (`levels` in uno scafo, `part_levels` in `build.py`): `{SISTEMA: [[pezzi del livello 1], [2], [3]]}`; un pezzo con `on: "turret"` va in `UPG.<SISTEMA>T.n` e gira con la torretta, uno con `pivot` in un gruppo suo con il perno in `pivot_at` (la rampa dell'APC, `UPG.RAMP.3`, che il gioco ruota). Le ricette di Maniglie e Vano truppe le scrive `unit_specs.py` in fondo alla specifica di ogni scafo, una riga, senza toccare il resto.
- Prove: `production/qa/evidence/i140-*.jpg`.

## Stato (il primo soldato, 2026-12-01)

- Deciso dal direttore: animazioni **generate da script** (non libreria CC0, non a mano). Concept scelto: `references/concepts/fuciliere/fuciliere-v02.png` (B, AK con calcio in legno).
- Famiglia `soldier`, build a sé: `tools/asset-pipeline/soldier.py` (lo chiama `build_all.sh` per le specifiche con `"family": "soldier"`). La specifica (`assets/specs/soldier_rifle.json`, scritta da `soldier_specs.py`) elenca pezzi rigidi `box`, `fbox` (scatola rastremata da una sezione all'altra), `cyl`, `dome`, ognuno su un osso, nella posa di riposo e nel riferimento del gioco; i pezzi dell'arma sono nel riferimento dell'arma (origine all'impugnatura) e vanno sulla mano destra. Una sola mesh con scheletro, nessuna pittura dei pesi.
- Le animazioni sono pose calcolate fotogramma per fotogramma da un rig in codice: bacino e busto per angoli, braccia e gambe per cinematica inversa a due ossa verso l'impugnatura e il paramano dell'arma e verso i piedi; ogni posa diventa le chiavi delle ossa, una traccia NLA per animazione, un'animazione glTF per nome del contratto. Gli extra del nodo `SOLDIER` dicono per ognuna se si ripete, la velocità al suolo (il gioco muove l'uomo a quella, i piedi non scivolano) e la rotazione del bacino (`hips_yaw`). `FX.muzzle` è la bocca dell'arma, figlio di `hand.R`.
- Primo giro: `idle, walk, run, crouch, crouch_walk, prone, crawl, aim, fire, reload, hit, death_1, death_2` (`reload` aggiunto al contratto). Secondo giro: `throw, cover_lean_L, cover_lean_R, climb, death_3`.
- Il controllo (`check.py`) vuole le ossa del contratto, le animazioni del primo giro, la mesh con lo scheletro, il budget, e un modello più recente della specifica e di `soldier.py`. La build lascia in `out/` l'anteprima, 4 fotogrammi di ogni animazione e il `.blend`.
- Nel gioco: `ASSETS.anims[id]` tiene le clip; il banco fanteria (`js/content/base/inflab.js`, dal titolo con F) clona il modello con lo scheletro e mostra lo schema a due strati, gambe e busto, con il busto girato verso il bersaglio e sparo e colpito sommati. La partita non usa ancora il modello: i soldati restano quelli in codice.
- Prove: `production/qa/evidence/i162_fuciliere_*`.

## Il Fuciliere v2: misurato sul concept (2026-12-01)

Il direttore ha scartato il primo modello ("fa schifo") e ha scelto una pipeline fatta in casa, senza servizi
image-to-3D, perché i soldati restino nello stile dei mezzi: colori piatti con l'usura del gioco, budget 1200-1500
triangoli se le prestazioni reggono.

- **Misura del concept** (`tools/asset-pipeline/concept_measure.py`): la specifica dice dove stanno nel concept le
  viste ortogonali (`concept_views`: colonna centrale, cima dell'elmetto, suola, poligoni da ignorare come il fucile).
  Lo script ritaglia le sagome, le porta in un riferimento comune (metri, 200 px/m) e scrive il profilo a ogni 2 cm.
- **Corpo continuo**: i pezzi `loft` sono sezioni (centro, larghezza, profondità, pesi) unite in fila lungo le ossa,
  con il profilo a superellisse. I pesi sfumano tra due ossa su bacino, vita, spalle, gomiti, polsi, ginocchia e
  caviglie, così la pelle si piega invece di spezzarsi. L'equipaggiamento (cinturone, due giberne doppie, tasche sui
  fianchi, bretelle, cinghia del fucile, taschini, zaino con patta e tasca) resta in pezzi rigidi, legati a un osso o a
  una miscela di ossa (`wt`).
- **Verifica della sagoma**: `soldier.py` mette il modello nella posa del concept (A con i gomiti un po' piegati, i
  piedi aperti), toglie il fucile e lo rende ortogonale da fronte, lato e dietro. `concept_measure.py --compare` calcola
  la sovrapposizione (IoU) e compone il confronto e la tavola concept/modello. Il modello raggiunge 0,84
  (fronte 0,86, lato 0,89, dietro 0,79); il dietro paga lo zaino e il busto più largo del concept.
- **LOD dalla stessa specifica** (`lod_parts`): ogni pezzo può dire a quale livello sparisce (`lod`). I loft tengono
  meno anelli e meno lati, e `cap2` chiude un loft al livello 2. Nello stesso `.glb` ci sono `BODY`, `BODY_LOD1` e
  `BODY_LOD2` sullo stesso scheletro: 1487, 574 e 208 triangoli. Il controllo li conta a parte, ciascuno contro la sua
  quota del budget (45% e 15%).
- Scheletro: avambraccio e mano più lunghi (polso a 0,84 m, punta della mano a 0,73 m). Le animazioni sono le stesse
  13: la cinematica inversa usa le lunghezze nuove.
- Nel banco fanteria L cambia il LOD mostrato. Il benchmark usa il LOD0, il caso peggiore.

## Decisioni aperte

- Quando e come il Fuciliere entra in partita (al posto del soldato a cubi), e gli altri soldati sullo stesso scheletro.
