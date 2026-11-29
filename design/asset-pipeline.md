# Processo degli asset: dall'idea al gioco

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
| `SPROCKET.L`, `IDLER.L` | ruota motrice e tenditore | asse |
| `TRACK.SHOE` | una maglia del cingolo (la catena la fa il gioco) | centro |
| `ANT.<n>` | antenna, si flette | base |
| `SOCK.<tipo>.<n>` | aggancio di un modulo; Z del nodo = fuori dalla superficie | punto d'aggancio |
| `FX.<nome>` | bocca, scarico, fuoco, fumo | punto |
| `DEBRIS.<n>` | pezzo che si stacca quando il mezzo salta | suo centro |

Una mesh di nome `*.LOD1` è il livello di dettaglio semplice dello stesso nodo.

**Agganci.** Tipi: `glacis`, `side.L`, `side.R`, `rear`, `roof`, `turret.roof`, `mantlet`, `muzzle`, `cupola`, `antenna`, `tracks`. Ogni aggancio ha un volume massimo (nella specifica). Ogni modulo dichiara i tipi su cui va e il suo ingombro. Uno scafo è compatibile con un modulo se offre un aggancio del tipo giusto e abbastanza grande; se no il modulo non è offerto su quello scafo (lo dice la matrice).

**Soldati.** Uno scheletro unico, ossa con nomi fissi (`hips, spine, chest, neck, head, upperarm.L/R, forearm.L/R, hand.L/R, thigh.L/R, shin.L/R, foot.L/R`). L'equipaggiamento si aggancia alle ossa (`head`, `chest`, `back`, `hand.R`, `hip`). Animazioni con nomi fissi: `idle, walk, run, crouch, crouch_walk, prone, crawl, aim, fire, throw, cover_lean_L, cover_lean_R, climb, hit, death_1..3`.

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
- **Plancia** (`tools/asset-pipeline/out/board.html`, rifatta da `board.py` a ogni build; si apre da disco o dal server `asset-board`): le 8 fasi con quanti asset le hanno chiuse (clic su una fase: chi è fermo lì), una riga per asset con i pallini delle fasi, triangoli sul budget, concept e anteprima Blender; la scheda con il prossimo passo, le immagini (concept, build, prove in gioco), i pezzi del kit, gli agganci, i file e il comando per ricostruire; la matrice scafi × moduli. L'arretrato si legge dal codice: ogni scafo, unità e modulo che il gioco disegna ancora in codice compare come "in codice". Una specifica può nominare `concept` (la tavola scelta) ed `evidence` (le prove in gioco); il controllo verifica che esistano.
- I sorgenti del kit sono codice Python (gruppi di nodi costruiti da script: si leggono e si confrontano); il `.blend` che lo script salva in `tools/asset-pipeline/out/` si può aprire e ritoccare, e i parametri buoni tornano nella specifica. Lì ci sono anche un'anteprima `.png` e un resoconto con i triangoli per pezzo del kit.
- Uscite nel prototipo: `assets/models/<id>.glb`, e `assets/models/models.js` con tutti i modelli in base64 e il catalogo (il gioco si apre anche da disco senza server), con una voce in `assets/provenance.yaml`.
- Ruoli: ogni specifica dice in `use` a cosa serve (`hull:apc`, `unit:apc`, `look:f_plates`); il gioco chiede un ruolo al catalogo e non nomina mai un modello. Senza modello per quel ruolo resta il sostituto fatto in codice.
- Caricatore: il `GLTFLoader` di three.js r186, nella cartella `vendor/` (`three-addons.js`); il lato gioco è `js/assets.js` (lettura, sockets, cingoli, sospensioni, antenne, esplosione).

## Stato (spike APC, 2026-11-29)

- Riuscito: l'APC del giocatore e gli APC alleati arrivano dal `.glb`; le lamiere frontali (`mod_glacis_plates`) si montano sul socket del glacis; i cingoli scorrono (in curva ogni lato col suo passo), le ruote seguono il terreno (fino a 0,15 m di corsa), l'antenna si flette, nell'esplosione la torretta salta (`veh_turret_toss` delle volte) e i pezzi `DEBRIS` volano.
- Prova parametrica: 5 ruote da 0,37 m portate a 6 da 0,32 m solo nella specifica; rilanciata la build, il cingolo si è riavvolto da solo e il check è passato. Rimesso a 5.
- Prove: `prototypes/rustline-commander/evidence/i89-*.jpg`.
- Da fare: gli altri moduli in Blender (oggi in codice, montati con le misure di `HULL_DIM`), gli altri scafi, i soldati con lo scheletro.

## Decisioni aperte

- Animazioni dei soldati: libreria CC0 adattata al nostro scheletro (consigliata), generate da script, o fatte a mano.
