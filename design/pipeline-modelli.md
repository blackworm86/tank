# Pipeline dei modelli: dal concept al modello animato in gioco

Richiesta del direttore, 2026-12-18:

> «voglio preparare un flusso di lavoro completo, dal concept al modello riggato e animato, per tutti i modelli,
> usando gemini nano banana per il concepting, Meshy per la modellazione e Blender per quello che rimane.»

Aggiunta del direttore, lo stesso giorno: il mezzo del giocatore è modulare. La sua definizione non mostra più i
moduli nuovi, ma mostra l'arma principale montata, chiaramente visibile sullo scafo (sezione 4).

**Stato:** approvato dal direttore il 2026-12-18.

**Cosa sostituisce.**
- Sostituisce la decisione del 2026-12-01 «pipeline fatta in casa, senza servizi image-to-3D» (`soldier-procedure.md`).
- Sostituisce il kit a nodi come fonte delle forme (`asset-pipeline.md` fasi 3-4).
- **Restano validi:**
  - i contratti dei nomi e degli agganci di `asset-pipeline.md`;
  - lo scheletro unico e le animazioni scritte per script dei soldati (`tools/asset-pipeline/soldier.py`);
  - il kit del rodiggio (`kit.py`);
  - i confronti di sagoma (`concept_measure.py`, `vehicle_measure.py`);
  - lo Studio.

**Cosa si rifà:** tutti i modelli poligonali del gioco.
- Gli scafi del giocatore e le loro armi principali.
- I mezzi alleati e dell'Orda.
- I soldati di ogni mestiere, i predoni, il cane, i civili.
- Le scenografie: relitti, barili, fieno, sacchi, cavalli di frisia.

Terreno, edifici e coperture restano voxel.

---

## 1. Principio

Si fissano le **regole comuni**, non i modelli: scala, nomi delle parti, perni, budget, palette e misure minime per
il filtro pixel. Un modello che le rispetta entra nel gioco con una riga di configurazione, senza toccare il codice.
Ogni regola misurabile ha il suo **controllo automatico**: un modello che non lo passa non entra.

Divisione del lavoro:

| Chi | Che cosa |
|---|---|
| Direttore | incolla i prompt in Gemini e in Meshy, carica i risultati nello Studio, giudica le foto in gioco |
| Claude | scrive e aggiorna i prompt, ritaglia le viste, lancia Blender, i controlli, il gioco e le foto |
| Script | tutto ciò che si ripete: import, scala, colori, riduzione, taglio in parti, scheletro, LOD, controlli, esportazione |

Il direttore non apre Blender: ogni passo di Blender è uno script che legge la **ricetta** dell'asset (sezione 11).

---

## 2. Che cosa si vede col filtro pixel: i numeri

Il filtro (F12, `src/presentation/pixel_units.rs`, `config/game.toml [pixel_units]`) disegna unità, mezzi e
scenografie a blocchi di N × N pixel. Un blocco copre 12,5 cm alla distanza a cui guarda la telecamera, arrotondato a
pixel interi, con N fra 2 e 12. Ogni blocco prende il colore del pixel al suo centro: niente sfumature, niente medie.
Un contorno scuro largo un blocco gira **fuori** dalla sagoma (`#16120e`). Fra due parti della stessa unità il
contorno compare solo se una sta almeno 0,75 m davanti all'altra.

Alla qualità «bassa» la vista 3D si disegna a metà risoluzione (`ui.quality_scale`), quindi i blocchi crescono. Lato
del blocco nel mondo, calcolato con la formula del gioco (`block_px`, campo visivo 32°):

| Schermo e qualità | Vicino (35 m) | **Normale (84 m)** | Lontano (160 m) |
|---|---|---|---|
| 1080p, alta | 13 cm | 13 cm | 17 cm |
| **1080p, bassa (PC del direttore, UHD 770)** | 11 cm | **18 cm** | 34 cm |
| 1080p, minima | 14 cm | 22 cm | 43 cm |
| 1440p, bassa | 11 cm | 13 cm | 26 cm |

**Il caso di progetto è 1080p, qualità bassa, zoom normale: un blocco = 18 cm.** In questo documento lo chiamiamo
**B**.

Misurato sulle foto del filtro (`production/qa/evidence/filtro-pixel-unita/partita/`, 1080p alta, zoom normale):
- un soldato occupa circa **5 × 15 blocchi**, contorno compreso;
- il fucile non si vede;
- la canna del carro leggero è spessa 2 blocchi e si legge.

A zoom lontano resta solo la sagoma.

**Il soldato si disegna nei suoi metri veri** (il direttore, 2026-12-28: «la fanteria NON DEVE ESSERE PIU INGRANDITA»):
- il gioco non applica più nessuna scala: un metro del modello è un metro sullo schermo;
- il Fuciliere v2, alto 1,8 m con l'elmetto, si vede alto 1,8 m accanto ai mezzi.

Sul modello del soldato perciò **B vale 18 cm**, come sui mezzi. I modelli fatti fino a questa data erano pensati per
una scala di 1,43 e un B di 12,5 cm: le misure dei soldati nella tabella qui sotto sono ancora quelle, da rivedere
quando si rifà un modello.

**Da confermare nella prova pilota:** si monta nel gioco un righello, barre e fessure da 6, 9, 12, 18, 24 e 36 cm.
Si fotografa a qualità bassa, 1080p, con lo zoom normale e lontano. Se il righello smentisce la tabella, si correggono
i numeri di questa sezione.

### Regole di leggibilità (L)

Valgono per ogni modello poligonale. Le misure sono in B: **18 cm sui mezzi e sulle scenografie, 12,5 cm sul modello
dei soldati**.

| # | Regola | Mezzi / scenografie | Soldati (sul modello) | Controllo |
|---|---|---|---|---|
| L1 | **Spessore minimo** di ogni parte che deve vedersi sempre (canna, tubo, arma, antenna, palo). Sotto, sparisce o lampeggia | 1 B = 18 cm | 1 B = 12,5 cm | prova a blocchi |
| L2 | **Arma principale e tratto di ruolo**: devono leggersi anche a «minima» | 1,5 B = 27 cm | 1,5 B = 19 cm | prova a blocchi |
| L3 | **Macchia di colore** che deve leggersi (fazione, ruolo, striscia), vista dall'alto | almeno 2 × 2 B = 36 × 36 cm | almeno 2 × 2 B = 25 × 25 cm | isole di colore |
| L4 | **Sporgenza** che cambia la sagoma (canna oltre lo scafo, tubo in spalla, cresta, spuntoni) | esce di almeno 1 B ed è lunga almeno 2 B | esce di almeno 1 B ed è lunga almeno 2 B | prova a blocchi |
| L5 | **Fessura fra due parti** che devono leggersi separate (torretta e scafo, ruote, gambe) | almeno 1 B, oppure 0,75 m di dislivello verso la telecamera | almeno 1 B | prova a blocchi |
| L6 | **Contrasto** fra due colori vicini che devono distinguersi (arma sullo scafo, colore di ruolo sull'uniforme) | differenza di luminosità L* ≥ 15 | differenza di luminosità L* ≥ 15 | palette |
| L7 | **Niente colore più scuro di L\* 22** sulle superfici esterne: si confonderebbe col contorno | | | palette |
| L8 | **Niente dettaglio sotto 1 B**: bulloni, cinghie, tasche, saldature, scritte, piccoli cartelli. Non si modellano e non si dipingono: un dettaglio di mezzo blocco appare e scompare quando la telecamera scorre | | | isole di colore, riduzione |
| L9 | **Il colore va dove guarda la telecamera** (dall'alto, fra 33° e 56°): tetti, spalle, elmetti, zaini, ponti dei mezzi. Una macchia su una parete verticale si vede accorciata | | | lettura della tavola |
| L10 | **A zoom lontano (2 B = 34 cm) ogni mezzo si riconosce da tre masse e ogni soldato dalla sagoma**. Si guarda nella foto lontana | | | foto in gioco |

**Proporzioni esagerate.** Sono una conseguenza di L1-L4, non un gusto. Si chiedono già nel concept.
- **Armi dei soldati:**
  - lunghe 1,3 volte il vero;
  - corpo dell'arma (castello e caricatore) spesso almeno 1 B;
  - la canna sottile può sparire.
- **Copricapi:** più grandi del 15%, sono il tratto più visto dall'alto (L9).
- **Zaini e casse di ruolo:** almeno 2 × 2 B visti dall'alto.
- **Canne dei mezzi:**
  - spesse almeno 1,5 B (27 cm);
  - freni di bocca e manicotti almeno 2 B;
  - mantelletto almeno 2 × 2 B.
- **Ruote e cingoli:** fianco del cingolo alto almeno 2 B, ruote portanti di diametro almeno 3 B.
- **Antenne:** spesse almeno 1 B. Le stilo sottili e le antenne «a frusta» non si fanno: il gioco può disegnarle a
  parte, con una linea che non passa dal filtro.

---

## 3. Scala e proporzioni comuni

- **Unità:** metri, Y in alto nel gioco. In Blender si modella col fronte verso −Y e Z in alto; l'esportatore glTF
  converte.
- **Mezzi:** metri veri (`model_veh_scale` 1). L'ingombro lo decide il gioco: la ricetta scala il modello alla
  lunghezza e larghezza del mezzo nel catalogo, non a quelle del concept. Il concept dà le proporzioni.
- **Soldati:**
  - modello alto **1,79 m** con l'elmetto, come il Fuciliere v2 di oggi: in gioco resta grande uguale;
  - **corporatura fissa del manichino**, una sola per tutti i ruoli: spalle, bacino e lunghezze degli arti sono
    quelle dello scheletro di `soldier.py`;
  - il ruolo cambia vestiti, copricapo, equipaggiamento e arma, non le ossa;
  - unica eccezione, la corporatura larga del mitragliere: busto e braccia 1,1 volte.
- **Coerenza fra modelli:**
  - **stessa scala:** il controllo confronta l'ingombro con il catalogo, tolleranza ±5%;
  - **stessa luce:** il gioco;
  - **stesso STILE** nel prompt;
  - **stessa palette:** sezione 8.
- **Nessun modello si scala a occhio:** la ricetta scrive la misura di riferimento.

---

## 4. Il mezzo del giocatore modulare

Decisione del direttore, 2026-12-18.

**La definizione dello scafo non mostra i moduli: mostra l'arma principale montata.**

- **La tavola e il modello di uno scafo (APC, carro leggero, MBT e quelli futuri) contengono:**
  - scafo;
  - torretta;
  - rodiggio;
  - l'arma principale di serie, montata sul mantelletto;
  - nient'altro che cambi la sagoma.

  Niente livelli dei sistemi (radio, corazza, motore…), niente sistemi avanzati, niente moduli nuovi. È ammesso solo
  il carico piatto sui fianchi e sul retro, fuori dalla zona libera del cannone (`asset-pipeline.md`, Zona libera).
- **L'arma principale è un asset a sé** (famiglia `arma`): un modello per arma, con la sua culla e il suo
  mantelletto.
  - Il perno sta agli orecchioni (nodo `GUN`); la bocca è `FX.muzzle`.
  - Si monta sulla torretta di ogni scafo all'aggancio `SOCK.gun`, la posizione degli orecchioni.
  - Si cambia in officina senza toccare lo scafo.
  - Il cannone che si vede nella tavola dello scafo serve a dare la misura e la sagoma; il modello vero dell'arma
    viene dalla sua tavola.
- **L'arma si deve vedere chiaramente sullo scafo:**
  - canna spessa almeno 1,5 B (L2);
  - mantelletto almeno 2 × 2 B;
  - colore più scuro dello scafo di almeno 15 di luminosità: acciaio scuro `gunmetal` su oliva (L6);
  - sul carro leggero e sull'MBT la canna esce oltre il muso dello scafo di almeno 2 B, con la torretta in avanti.
    Sull'APC il cannoncino esce almeno oltre il bordo della torretta.

  Se un'arma è più corta (lanciagranate, lanciarazzi), la massa del suo mantelletto o del suo contenitore fa da
  segno: almeno 3 × 2 B visti dall'alto.
- **I livelli dell'arma non si vedono:** un modello per arma, uguale ai livelli 1, 2 e 3. Se un livello dovrà
  vedersi, sarà un'arma nuova con la sua tavola.
- **I moduli non si disegnano sul mezzo.**
  - Gli agganci (`SOCK.*`) restano nello scafo, misurati, così un giorno un modulo potrà tornare visibile senza
    rifare lo scafo.
  - Il gioco smette di mostrare i livelli fatti in Blender (`UPG.*`) quando arriva lo scafo nuovo.
- **Ogni arma su ogni scafo:** la matrice scafi × armi la calcola il controllo.
  - Con la torretta girata ogni 5° e il cannone abbassato al minimo dell'arma, si misura quanto il cannone deve alzarsi
    per passare sopra lo scafo.
  - Il gioco lo usa come profilo di alzata.
  - Errore solo se l'alzata supera l'alzo massimo dell'arma, o se la culla tocca la torretta.

### 4.1 L'attacco standard delle armi principali

Nel gioco **ogni arma principale va su ogni scafo** (il direttore, 2026-11-30, `design/vehicle-modules-v2.md`
sezione F; in officina `systems/loadout.rs` controlla solo che l'arma sia stata comprata). Perciò tutte le armi hanno
**lo stesso attacco**, e cambia per scafo solo il punto della torretta dove l'attacco sta.

Gli scafi sono quelli di `data/base/units.toml` (`[hull.apc]`, `[hull.light]`, `[hull.mbt]`); le armi quelle con
`mount = "tank"` di `data/base/weapons.toml`: `ac25`, `gl`, `c75`, `c105`, `rl`, `flamer`, `railgun`, `laser`,
`howitzer`, `mlrs`. Le schede del catalogo si chiamano `scafo_<id>` e `arma_<id>`.

**L'arma (uguale per tutte; proposta del 2026-12-18, da confermare sul primo scafo rifatto):**

| Quota | Valore | Perché |
|---|---|---|
| Piastra d'attacco (la faccia del mantelletto che si imbullona alla torretta) | **0,8 m di larghezza × 0,6 m di altezza × 0,35 m di profondità** | è il mantelletto del 75 mm sulla tavola approvata del carro leggero; regola L2 (almeno 2 × 2 B) |
| Asse di alzo (orecchioni, nodo `GUN`) | orizzontale, al **centro della piastra** | tutto quello che sta davanti alla piastra ruota su quest'asse |
| Ingombro dietro la piastra (culatta dentro la torretta) | **al più 0,6 m** | la torretta più piccola, quella dell'APC |
| Larghezza massima dell'arma | **1,2 m** | sta davanti al fronte della torretta più stretta |
| Nodi | `MANT` (la piastra, fissa alla torretta), `GUN` (la parte che alza: canna, culla, contenitore), `FX.muzzle`; facoltativo `PILOT`, un punto vuoto figlio di `GUN` sulla bocca dell'ugello (ricetta: `fiamma_pilota`): lì il gioco accende la fiamma pilota del lanciafiamme, sempre accesa, fatta con lo stesso fuoco a volumi di tutti i fuochi (`plumes.rs`, `[tank_model] pilot_flame`). Il fuoco non si modella mai in poligoni | regola M8: il mantelletto resta fermo, alza solo la parte davanti |

Le armi a contenitore (`rl`, `mlrs`) usano lo stesso attacco: il contenitore sta sulla culla davanti alla piastra e
alza con lei. Il lanciafiamme tiene il serbatoio sopra la canna, davanti alla piastra, non dietro.

**Lo scafo (quote fisse per classe):** ogni torretta ha un aggancio `SOCK.gun.1` al centro della sua bocca
rettangolare, grande quanto la piastra. Lo scafo dichiara nella ricetta, e il controllo misura:

| Quota | APC | Carro leggero | MBT |
|---|---|---|---|
| Asse di alzo sopra il piano dell'anello della torretta | 0,32 m (dal 2026-12-19, misurato sulle viste della tavola) | 0,35 m (dal 2026-12-19, sagoma della torretta sovrapposta alle viste della tavola) | 0,43 m (dal 2026-12-19, misurato sulle viste della tavola) |
| Asse di alzo davanti al centro dell'anello | 0,79 m (la faccia anteriore dell'ottagono) | 1,00 m (la faccia anteriore con lo smusso basso) | 2,15 m (la punta del cuneo, 0,9 m di larghezza) |
| Spostamento laterale dell'aggancio | 0 sull'anello; l'anello sta 0,30 m a sinistra del centro dello scafo (la torretta decentrata, il direttore 2026-12-19) | 0 (misurato) | 0 |
| Spazio per la culatta dietro l'asse | almeno 0,6 m | almeno 0,6 m | almeno 0,6 m |

Le quote si scrivono quando lo scafo è modellato (carro leggero: 2026-12-18, `costruisci.py` le scrive in
`costruisci.json`, voce `attacco`). L'asse di alzo sta sulla faccia anteriore della piastra: la piastra occupa i
0,35 m dietro l'asse. La regola M8 lascia una fessura davanti alla piastra (13 cm per il 75 mm); un anello fisso del
`MANT` la copre. I modelli di oggi (`apc_cmd.glb`, `unit_ltank.glb`,
`mbt_cmd.glb`) hanno il perno del cannone in punti diversi e tengono tutte le armi dentro lo scafo; i nuovi no.
Il controllo dei movimenti (sezione 5) prova **ogni arma su ogni scafo** e dà il profilo di alzata.

---

## 5. Mezzi: parti mobili senza compenetrazioni

### Le parti

Si tengono i nomi del contratto (`asset-pipeline.md`, Contratti):

| Nodo | Movimento | Perno | Da dove viene |
|---|---|---|---|
| `HULL` | fermo (beccheggio e rollio li fa il gioco) | a terra, al centro | Meshy, tagliato |
| `TURRET` | brandeggio, 360° | centro dell'anello | Meshy, tagliato all'altezza dell'anello |
| `GUN` | alzo, dal minimo al massimo dell'arma | orecchioni | asset dell'arma (sezione 4) |
| `WHEEL.L.01`…, `SPROCKET.L`, `IDLER.L` | rotazione; le portanti anche su e giù | asse | **kit** (`kit.py`), alle misure della ricetta |
| `TRACK.SHOE` | maglia del cingolo, la catena la fa il gioco | centro | **kit** |
| `TYRE.L.01`… (`steer` se sterza) | rotazione e sterzo | asse | Meshy, tagliato, o kit |
| `ANT.<n>` | flessione | base | kit, spessa 1 B |
| `SOCK.<tipo>.<n>`, `FX.<nome>` | punti | | ricetta |
| `DEBRIS.<n>` | si stacca nell'esplosione | centro | Meshy, tagliato (facoltativo) |

**Il rodiggio non viene da Meshy.** Meshy fonde ruote e cingoli in un blocco che non si può animare. La ricetta
misura sul modello Meshy le ruote e il cingolo (numero, raggio, posizione) e:
- li taglia via sotto la linea dei parafanghi;
- li rifà con il kit che ha già fatto i cingoli dell'APC: le maglie girano, le ruote seguono il terreno.

Il colore lo prende dal modello Meshy.

### Regole di movimento (M)

| # | Regola |
|---|---|
| M1 | Ogni parte che si muove è una mesh separata, figlia della parte su cui gira, con il perno nel punto vero di rotazione |
| M2 | **Gioco minimo 2 cm** fra due parti, in ogni posizione del loro movimento. Serve a non compenetrarsi, non a vedersi: con il filtro 2 cm non si vedono |
| M3 | **Torretta:** il fondo sta 2,5 cm sopra il tetto dello scafo (così il gioco resta sopra i 2 cm anche dopo la riduzione). Dentro il raggio dell'anello più 5 cm, niente dello scafo sale sopra il fondo della torretta |
| M4 | **Cannone:** vale la zona libera di `asset-pipeline.md`. Dove l'arma lunga non ci sta, il gioco alza il cannone col profilo della matrice (sezione 4) |
| M5 | **Ruote portanti:** sotto i parafanghi c'è almeno la corsa della sospensione più 2 cm (oggi 15 cm, `asset-pipeline.md`); fra due ruote vicine almeno 2 cm |
| M6 | **Ruote che sterzano:** il passaruota contiene la gomma a tutto sterzo (35°) |
| M7 | Le parti tagliate si chiudono: niente buchi visti dalla telecamera, nemmeno con la torretta girata |
| M8 | **Culla del cannone:** il mantelletto resta sulla torretta e gira solo la canna, col perno sulla faccia del mantelletto. La canna comincia poco davanti, alla distanza che lo script calcola: con la canna spessa 2h e l'alzo massimo del gioco a, il suo retro resta 2 cm davanti al mantelletto. Sul carro leggero (h ≈ 10 cm, a = 35°) la fessura viene di 12 cm, meno di un blocco. Se girasse anche il mantelletto (h = 20-25 cm) la fessura passerebbe i 15-20 cm |

### Controllo automatico dei movimenti

`check_moto.py` gira in Blender, senza finestra: ogni coppia di parti si prova in ogni posizione del movimento, con
un albero di intersezione (`mathutils.bvhtree`) per i contatti e la distanza minima per il gioco.
- **Torretta:** ogni 5° su 360°.
- **Cannone:** ogni 2° dal minimo al massimo dell'alzo del gioco (`config/game.toml [tank_model]`, oggi da −8° a +35°).
  Contro la torretta ogni alzo deve essere libero. Contro lo scafo, dove il cannone abbassato non passa, il controllo
  scrive l'alzo più basso libero per quella direzione (`alzata` nel rapporto): è il profilo di alzata della sezione 4.
- **Ruote:** alla corsa massima della sospensione.
- **Gomme:** a tutto sterzo.

Ogni errore dice parte, posizione e misura, per esempio: «TURRET a 135° tocca HULL.cassetta_sx: 3 cm dentro»,
«GUN a −8° passa a 0,6 cm da HULL: serve 2 cm». Riprende il controllo a modello completo di `build.py`
(`level_audit`), che è già provato su due errori messi apposta.

### 5.1 I mezzi dell'Orda a mano (dal 2026-12-21)

> **Dal 2026-12-22 tutti i veicoli si rifanno con [procedura-veicoli.md](procedura-veicoli.md)**, approvata dal
> direttore sul rover dei Ratti: la tavola si ricalca, non si riassume con i pezzi di `forme.py`. Di questa sezione
> restano validi il contratto, i controlli e le foto.

Tavola di costruzione in Gemini (`m-mezzo` v2, passi m99-m105), poi un modello fatto a mano in Blender, senza Meshy:
- **Lo script:** `tools/asset-pipeline/modelli/mano_src/orda_<mezzo>.py`, con i pezzi di `forme.py` misurati sulle viste
  della tavola, portata alla misura del catalogo. Scrive direttamente `assets/models/orda_<mezzo>.glb` col contratto
  dei mezzi: `HULL` (vuoto, con `budget`, `collision`, `running`), i pezzi sotto, `TYRE.*` attorno al loro asse,
  `FX.*`. Il gioco non sterza le gomme: la forcella della moto è dello scafo.
- **I controlli:** `check_moto.py` (gomme alzate della corsa delle molle, gioco 2 cm) e `blocchi.py` alla scala di
  disegno del mezzo (1, anche per la moto).
- **Le foto:** il copione del sandbox `mezzi-orda` (`RUSTLINE_SANDBOX_QA_SCENARIO=mezzi-orda --sandbox`), ogni mezzo
  da 9 m e da 25 m, col filtro acceso e spento.
- **La moto** (`orda_moto`, 598 triangoli su 700): sella, manopole e pedane sono quelle del motociclista
  (`ricette/orda_motociclista.toml`). Nel `.glb` sono anche nodi vuoti con nomi fissi, accordati con la sessione
  Blender: `RIDE.seat`, `RIDE.grip.L/R`, `RIDE.peg.L/R`. Prove in
  `production/qa/evidence/modelli-redesign/orda_moto/`.

---

## 6. Soldati: scheletro, animazioni e ruoli

### Scheletro e animazioni

- **Uno scheletro unico per tutti, nostri e predoni**, con i nomi del contratto: `hips, spine, chest, neck, head,
  upperarm.L/R, forearm.L/R, hand.L/R, thigh.L/R, shin.L/R, foot.L/R`.
- **Niente rig né animazioni di Meshy.** Il soldato arriva da Meshy in posa A e senza arma. Lo script:
  - mette lo scheletro alle misure del manichino;
  - lega la pelle con i pesi automatici di Blender, al più 4 ossa per vertice;
  - monta l'arma sull'osso `hand.R`;
  - tiene le **14 clip** dello scheletro di oggi (`soldier.py`): `idle, walk, run, crouch, crouch_walk, prone, crawl,
    aim, crouch_aim, fire, reload, hit, death_1, death_2`. Altre clip (lancio, sporgersi dal riparo, scavalcare) si
    aggiungono a `soldier.py` e valgono per tutti.

  **Come lo fa `tools/asset-pipeline/modelli/soldato.py`** (provato sul fuciliere, 2026-12-18; la ricetta è
  `ricette/<id>.toml`). Dal 2026-12-19 i soldati si fanno a mano sul calco con le clip Mixamo (sezione 6.1); questa
  strada resta per i confronti:
  1. la **forma di Meshy** saldata e portata a 1,79 m, poi ridotta **in due passi**: prima la sola testa a circa 160
     triangoli, poi il resto del corpo. Con un passo solo la testa, piccola, resta una piramide;
  2. i **colori pieni della palette**, letti faccia per faccia dalla texture di Meshy. Meshy dipinge la divisa molto più
     scura della palette e il viso già del colore giusto: i colori vicini alla divisa si spostano per intero sul suo tono,
     quelli lontani (viso, stivali) quasi niente (`tono = "sposta"`). La texture poi si butta: nel gioco zero memoria;
  3. le **parti** che Meshy dipinge nel tono della divisa ma che il filtro deve separare prendono un colore dall'osso
     che le porta: oggi l'elmetto, grigio, dall'osso `head` (`parti = { head = "helmet" }`, regola L4);
  4. i **pesi** presi in posa A da una copia dello scheletro con le braccia aperte come il manichino, poi il corpo torna
     alla posa di riposo del gioco;
  5. i **LOD lontani** rifatti a voxel da 2 cm, con i colori e i pesi del modello vicino: il corpo di Meshy sotto i 560
     triangoli non si riduce più. Dal 2026-12-24 si rifanno **con le braccia in orizzontale e le gambe aperte** (16° per
     coscia), poi tornano alla posa di riposo: in posa di riposo i voxel saldavano le mani alle cosce, e oltre i 55 m chi
     muoveva le braccia le tendeva come ali. Prima della riduzione si tolgono le cavità interne e le schegge, dopo si
     ridà il volume che la riduzione ha mangiato. Il colore di ogni faccia è quello che il modello vicino ha sotto la
     maggior parte di lei, non sotto il suo centro. Chi porta lamine aperte (un poncho, un cappuccio) mette
     `lamine = true` nella ricetta: prendono spessore prima dei voxel, che altrimenti le bucano. Chi ha tanti
     colori piccoli (fasce, un grembiule, candelotti) mette `tinte = true`: ogni colore tiene la sua parte di
     superficie, che le poche facce lontane gli toglierebbero. Chi perde una cosa piccola (una borsa) mette
     `maglia = 0.014`, voxel più fitti dei soliti 0,02 m. Il test
     `tests/far_bodies.rs` rifiuta ogni triangolo lontano che unisce mano o avambraccio a bacino o gamba;
  6. l'**arma** dal suo modello di Meshy (`arma = "armafanti_noi"`): messa dove sta il fucile di oggi (stessa lunghezza,
     canna verso il punto di sparo, caricatore in basso), ridotta a 130 triangoli, ferro e legno della palette con la
     saturazione di Meshy portata a quella della palette (`tono = "croma"`), tutta su `hand.R`.
     Da lontano (`ARMA_LOD1`, `ARMA_LOD2`) è la stessa arma in poche scatole dei suoi colori (`far_weapon`). Fino al
     2026-12-24 era il fucile vecchio, rimasto com'era nella vecchia mano: oltre i 55 m ogni arma puntava 33° in alto.

  La strada «intero» (mesh e texture di Meshy senza riduzione) resta solo per i confronti: sotto il filtro è più scura e
  meno leggibile, e la texture da 2048 costa circa 20 MB per mestiere.

  Perché funzioni, il soldato di Meshy deve avere la corporatura del manichino. Per questo la tavola del personaggio
  allega l'immagine del manichino (sezione 9).
- **Le armi dei soldati sono asset a sé** (famiglia `armafanti`): fucile d'assalto, carabina, fucile di precisione,
  mitragliatrice, lanciarazzi, pistola, lanciafiamme, mortaio leggero. Si modellano da una tavola di kit: più armi in
  fila, ognuna nel riferimento dell'impugnatura come oggi in `WEAPONS` di `soldier_kit.py`.
- **Le pose dei ruoli:**
  - le scrive `soldier.py`, con le stesse impugnature;
  - un'arma col tubo sopra l'impugnatura (il lanciarazzi) finisce sulla spalla da sola;
  - per un ruolo con una posa propria (il mortaista, il lanciafiamme) si aggiunge una variante delle clip, non un
    altro scheletro.
- **Ogni stato si riconosce dalla sola sagoma** (bibbia artistica, sezione 5): in piedi, accucciato, prono, in fuga.

### 6.1 Il soldato fatto a mano, passo per passo (approvato dal direttore il 2026-12-19)

Gli otto soldati nostri (fuciliere, mitragliere, anticarro, medico, geniere, cecchino, esploratore, recluta) sono fatti
così. Il direttore ha scelto di tenerli fatti a mano invece di usare direttamente i modelli Meshy: «No, teniamo quelli
fatti a mano». Questa sezione sostituisce la strada «palette» descritta sopra (forma di Meshy ridotta e colorata), che
resta solo per i confronti. Un soldato nuovo si fa ripetendo questi passi, nell'ordine.

**1. Il calco.**
- Il calco è il modello Meshy del ruolo, in `references/meshy/soldato_<ruolo>/` (fuori da git).
- Se il GLB c'è, si usa quello: non si ridisegna mai dalla sola tavola.
- Se non c'è, non si genera niente su Meshy senza l'accordo del direttore: ogni modello gli costa crediti.
- La tavola (`references/concepts/soldato_<ruolo>/`) serve solo per controllare.

**2. Il corpo, a mano** (`tools/asset-pipeline/modelli/mano_src/soldati.py`).
- Ogni ruolo ha una funzione `build_<ruolo>(S)` con il decoratore `@role`.
- `Soldier('<ruolo>').load()` carica:
  - il calco, portato a 1,79 m e poggiato a terra;
  - lo scheletro del gioco in posa A (braccia aperte di 16°), che dà le linee degli arti.
- Gli strumenti:
  - `measure` e `section` per leggere le misure sul calco;
  - `stack` per una pila di anelli a 8 lati;
  - `prism_x`, `prism_y` e `box` per prismi e scatole;
  - `strap` per le cinghie e `loft` per i tubi;
  - `legs`, `arms`, `hands` e `boots` per le parti comuni.
- **Il nome di ogni pezzo decide le sue ossa.** Il prefisso prima del punto deve stare in `PIECE_BONES` di `soldato.py`
  (per esempio `'HAT_BRIM': ('head',)`). Un nome nuovo va aggiunto lì, se no la costruzione si ferma con un `KeyError`.
  Il suffisso `.L` o `.R` sceglie le ossa del lato.
- I colori sono solo le chiavi della palette (materiali `VC.<chiave>`), piatti. Il fronte guarda verso −Y.
- I triangoli: da 800 a 1900 (recluta 832, cecchino 1860).
- Nel Blender aperto (MCP) si esegue il file con `sys.argv = ['blender']` e si guarda il risultato con `look`. Senza
  finestra:
  `<blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/soldati.py -- export <ruolo>`.
  Il risultato va in `tools/asset-pipeline/modelli/mano/soldato_<ruolo>.glb`.
- Se Blender MCP non si collega, Claude apre Blender da sé: l'addon avvia il suo server.

**3. L'arma, a mano sul suo Meshy** (`mano_src/armifanti_calco.py`).
- Si ricalca il modello Meshy dell'arma. La tavola serve solo per controllare.
- Ogni arma resta fra 72 e 200 triangoli.
- La ricetta `ricette/armafanti_<arma>.toml` dà la lunghezza, i colori e i **punti di presa** (punto 6).
- Le sette armi della fanteria sono già ricalcate (7025166b).

**4. La ricetta del soldato** (`ricette/soldato_<ruolo>.toml`). Le chiavi:

| Chiave | Che cosa fa |
|---|---|
| `mano` | il corpo fatto a mano (`tools/asset-pipeline/modelli/mano/soldato_<ruolo>.glb`) |
| `scheletro` | il vecchio modello del ruolo, da cui si prende lo scheletro |
| `colori` | le chiavi della palette usate, la prima è la base |
| `arma` | la ricetta dell'arma (`armafanti_<arma>`) |
| `arma_avanti` | **`0.0` per ogni arma corta o lunga diversa dal vecchio fucile**: l'arma tiene la lunghezza del suo disegno. Senza questa chiave l'arma viene scalata alla lunghezza della vecchia, e la carabina, l'arma dell'esploratore e il fucile della recluta erano finiti a 0,37 m. Il mitragliere usa `-0.07` |
| `animazioni` | la cartella delle clip Mixamo e il file di ogni clip (punto 5) |
| `rinculo` | una clip di fuoco fatta da una clip di mira: `{ clip = "fire", secondi = 0.5, gradi = 12.0, indietro_m = 0.03 }` (il medico) |
| `senza_clip` | `["prone", "crawl"]`: nel gioco nessun soldato si sdraia o striscia |

Si costruisce con:
`<blender> -b --factory-startup -P tools/asset-pipeline/modelli/soldato.py -- tools/asset-pipeline/modelli/ricette/soldato_<ruolo>.toml`.
Il risultato va in `assets/models/soldato_<ruolo>.glb`. Il gioco lo legge dalla riga
`models = { rifle = …, mg = …, sniper = …, at = …, medic = …, eng = …, scout = …, recruit = … }` di `config/game.toml`:
si cambia solo la voce del ruolo.

**5. Le clip Mixamo.**
- I file sono gli scaricamenti del direttore, in `references/anim/mixamo/`.
- Restano fuori da git: i termini di Adobe permettono di usarle in un gioco venduto, non di passarle così come sono.
- Non si rinominano, nemmeno `fucile_morte_2.fbx.fbx`.
- Non esistono clip per sparare con la pistola o con il lanciarazzi, né clip per il geniere.

| Clip del gioco | Fucile (fuciliere, mitragliere, anticarro, geniere, cecchino, esploratore, recluta) | Pistola (medico) |
|---|---|---|
| `idle` | `fuciliere_fermo.fbx` | `pistola_fermo.fbx` |
| `walk` | `fuciliere_camminata.fbx` | `pistola_camminata.fbx` |
| `run` | `fucile_corsa.fbx` | `pistola_corsa.fbx` |
| `aim` | `fuciliere_mira.fbx` | `pistola_mira.fbx` |
| `fire` | `fuciliere_fuoco.fbx` | `pistola_mira.fbx` con il `rinculo` |
| `crouch` | `fucile_accovacciato.fbx` | `pistola_accovacciato.fbx` |
| `crouch_walk` | `fucile_accovacciato_cammina.fbx` | uguale al fucile |
| `crouch_aim` | `fucile_accovacciato_mira.fbx` | uguale al fucile |
| `reload` | `fucile_ricarica.fbx` | uguale al fucile |
| `hit` | `fucile_colpito.fbx` | uguale al fucile |
| `death_1`, `death_2` | `fucile_morte_1.fbx`, `fucile_morte_2.fbx.fbx` | uguali al fucile |

- **Clip in più per i predoni** (scaricate dal direttore il 2026-12-21, stessa cartella):
  - `corsa_disarmato.fbx`: corsa a mani vuote, la `run` del kamikaze; il detonatore resta nel pugno destro e la
    sinistra si stacca: la ricetta lo dice con `sinistra_libera = ["run"]` (le clip in cui la mano sinistra lascia
    l'arma, oltre a ricarica, colpito e morti);
  - `morte_esplosione.fbx`: sbalzato all'indietro, la morte di chi muore vicino a un'esplosione.
- **Clip fatte a mano in Blender** sullo stesso scheletro, perché Mixamo non le ha (direttore, 2026-12-21). Si fanno
  al giro sui predoni, con gli stessi controlli di compenetrazione e le foto col filtro acceso:
  - `resa`: mani alzate sopra la testa, arma lasciata cadere, in ciclo fermo con un respiro e qualche spostamento del
    peso, per le bande che si arrendono (G3c);
  - `guida`: seduto in sella, mani sul manubrio, piedi sulle pedane, in ciclo con un piccolo dondolio, per il
    motociclista. La sella si misura sul modello della moto (`raider_bike` o quello che lo sostituirà).

  Come sono fatte (2026-12-21, `tools/asset-pipeline/modelli/clip_mano.py`). La ricetta le chiede con una tabella
  `[clip_mano.<nome>]`; `soldato.py` le costruisce dopo le clip Mixamo:
  - ogni fotogramma parte dalla posa di riposo: bacino e busto girati a mano, poi braccia e gambe portate ai loro
    punti con l'IK a due ossa;
  - la costruzione si ferma se una mano o una caviglia resta oltre 15 mm dal suo punto (27 mm nella `resa`, dove le
    mani salgono di 1 cm col respiro);
  - la presa dell'arma (`hold`) le salta: le mani sono quelle della clip.

  Le due clip:
  - `guida`: `mezzo = "assets/models/orda_moto.glb"`. I punti sono i suoi nodi vuoti `RIDE.seat`, `RIDE.grip.L` e
    `RIDE.peg.L` (il lato destro è specchiato); in alternativa si scrivono a mano `sella`, `manopole` e `pedane`. Il
    pilota va all'origine della moto e la clip lo mette in sella. Il motociclista ha `senza_arma = true` e tiene solo
    `guida` e `idle`. In gioco lo monta `src/presentation/rider_view.rs` (`[tank_model] riders`), figlio della moto: si
    piega con lei e sparisce col relitto. Prova: `tests/bike_rider.rs`;
  - `resa`: `mani`, il palmo sinistro sopra la testa (la destra specchiata), gomiti larghi a candelabro, palmi verso il
    nemico, piedi piantati, il peso che passa da un piede all'altro in 3 s. `spalle` (facoltativo) accosta le spalle al
    collo, come fa chi alza le braccia: serve ai nostri otto, che non hanno spallacci, o la manica si stacca dal busto.
    Nelle altre clip le spalle restano al loro posto (`still_shoulders`). Hanno la `resa` l'Orda, il Culto, i nostri
    otto, l'operativo mimetico dei Ratti e ogni armato delle fazioni che scende in campo (guardia e mitragliere dei
    Mercanti, miliziano e vedetta dei Coloni, fuciliere, mitragliere e anticarro dei Disertori, tecnico e guardiano dei
    Ratti). Non ce l'hanno mercante, guaritore, lettore, profeta e predone dei Disertori: in gioco non formano mai una
    banda, e solo una banda si arrende. L'armatura potenziata ha la sua in `macchina.py`: `[passi.resa]` per gambe e
    respiro, `[resa]` per le pinze (`raised`), alzate davanti e fuori da casco, gabbia e zaino.

  Dal 2026-12-21 l'arma di ogni soldato ricostruito è un nodo a sé (`ARMA`, `ARMA_LOD1`, `ARMA_LOD2`), e i pugni stanno
  nel corpo. Così il gioco toglie l'arma dalle mani di un uomo arreso (`Soldier::yielded`):
  - fermo, suona `resa`;
  - in cammino, le gambe camminano sotto il busto della `resa`.

  Dal 2026-12-24 anche i nostri otto (fuciliere, mitragliere, cecchino, anticarro, medico, geniere, esploratore,
  recluta) hanno `ARMA`: nel nodo sta solo ciò che l'uomo impugna per sparare. Borsa, attrezzi, nastro, cassetta, razzi
  di scorta e binocolo restano nel corpo. Così l'arma cade quando l'uomo muore (`src/presentation/dropped_weapon.rs`).
  Il foro del pugno chiuso ad anello ha un tappo a metà, del colore della mano (`animazioni.py`, `_plug`): senza arma non
  si vede dentro il pugno. Vale per i nostri otto, per l'Orda e per le fazioni. Prove: `tests/surrender_look.rs`, `tests/faction_figures.rs`.
- **Dove punta la canna** (`tests/weapon_aim.rs`, direttore 2026-12-24):
  - in mira e allo sparo, a rinculo finito, sta sulla linea di tiro entro 3°, in piedi e in ginocchio;
  - la pistola non mirata non punta mai in alto: gli attori la portano davanti agli occhi, 30-40° sopra il piano, e
    `carry_down` abbassa braccia e arma attorno alla spalla fino al `porto` della sua presa (-10°);
  - in cammino con l'arma puntata il gioco toglie dal busto il bacino del passo (`Level`, `soldier_model.rs`), con la
    rotazione che `clip_meta` scrive in `anims` (`hips`). Con la sola media delle clip restava fino a 14° in alto;
  - la corazza potenziata in mira accucciata tiene fermo il busto (`macchina.py`): il dondolio dell'attore portava la
    canna fino a 12° di lato.
- **Anticarro:** usa le clip del fucile. Il tubo va sulla spalla con le chiavi `spalla` e `dita_sinistra` della sua
  presa.
- **Geniere:** usa le clip del fucile.
- **Altri file:** `medico_cura.fbx` per ora non è usato, perché il gioco non ha una clip di cura. Nemmeno
  `Firing Rifle.fbx` e `riserva_camminata.fbx` sono usati.
- **Canna in alto:** in tre clip (accovacciato fermo, corsa, momento della ricarica) la canna punta in alto come nella
  clip Mixamo. Il direttore ha detto di lasciarla così.

**6. I punti di presa** (`presa` nella ricetta dell'arma).
- Le coordinate sono nel riferimento dell'arma, in metri: x verso la bocca (+) o il calcio (−), y di lato, z in alto.
- Le misure si prendono sul disegno dell'arma, **sull'asse della canna**. Se y non è 0 sull'asse, le mani entrano
  nell'arma (il fucile di precisione e quello dell'esploratore partivano da y −0,011 e −0,012).

| Chiave | Che cosa è |
|---|---|
| `destra` | il centro dell'impugnatura, dove si chiude il pugno destro (il palmo va 28 mm a destra, `PALM_TO_GRIP_M`) |
| `sinistra` | dove la mano sinistra regge l'arma, di solito sotto il paramano |
| `calcio` | il tallone del calcio, che nelle clip di mira va sulla spalla destra |
| `spalla` | dove sta il calcio rispetto alla spalla: [x verso l'esterno = −x, avanti = −y, su = +z]. Di base è (0, −0,035, −0,035) (`SHOULDER_OFFSET`). Le armi con un calcio corto (carabina, precisione, esploratore, recluta) vogliono il calcio 8-9 cm più avanti, se no il polso destro si piega oltre 60°. Il lanciarazzi usa [−0,07, −0,08, 0,04] |
| `sinistra_pugno` | la sinistra chiusa a pugno su un'impugnatura anteriore (il lanciarazzi), invece della mano aperta sotto il paramano |
| `dita_sinistra` | di quanti gradi girano le dita della sinistra su un'impugnatura anteriore: di base 30, il lanciarazzi 15 |

**7. I pugni.**
- La mano destra si chiude a pugno sull'impugnatura.
- La sinistra si chiude a coppa sotto il paramano, oppure a pugno con `sinistra_pugno`. Con `sinistra_pugno` il palmo
  sta sul fianco sinistro dell'impugnatura e l'anello si ferma 3 mm sotto l'arma.
- Nessun vertice di un pugno può entrare nell'arma più di 3 mm (`fist_report`).
- Se un pugno entra, si sposta il punto `sinistra`, di pochi millimetri in z: la recluta è passata da 0,025 a 0,015.
  Se si scende sotto il fondo del paramano, la coppa perde la misura.

**8. I controlli automatici.** Fermano la costruzione e scrivono il valore peggiore di ogni clip:

| Controllo | Soglia |
|---|---|
| Presa | ogni palmo a non più di 15 mm dal suo punto (`GRIP_TOL_M`) |
| Polso | la mano attaccata all'avambraccio (stacco ≤ 3 mm); piega ≤ 60° (`WRIST_MAX_DEG`); torsione rimasta al polso ≤ 30° |
| Gomito | piegato in avanti sul suo cardine, non al contrario, ≤ 155° (`ELBOW_MAX_DEG`) |
| Mira | la canna sulla linea di tiro entro 3° nelle clip di mira e di fuoco (`AIM_TOL_DEG`); i fotogrammi del rinculo non contano |
| Arma dritta | l'arma mai capovolta nelle clip in cui è tenuta (`upright_report`); la ricarica può girarla su un fianco (`UPRIGHT_SLACK`) |
| Pugni | nessun pugno dentro l'arma oltre 3 mm |

Valori raggiunti dagli otto soldati: polsi fino a 59°, gomiti fino a 146°, mira 0°, pugni a 2 mm.

**9. La velocità delle clip.**
- Il gioco va a 24 fotogrammi al secondo (`FPS` in `animazioni.py`), le clip Mixamo a 30.
- L'import di un FBX rimette la scena a 30. Per questo `retarget` rimette `scene.render.fps = 24` dopo ogni import.
  Senza questa riga le clip uscivano 1,25 volte più veloci del dovuto.
- Il controllo: la camminata del fuciliere dura 1,29 s, uguale ai metadati del file.

**10. Le foto, obbligatorie per ogni soldato**, in `production/qa/evidence/modelli-redesign/soldato_<ruolo>/`:
- `mano/confronto-tavola.png`: il corpo nelle quattro viste, sotto la tavola;
- `mixamo/mani.png`: le mani sull'arma, due viste per clip;
- `mixamo/gioco-filtro-acceso.png` e `mixamo/gioco-filtro-spento.png`: la squadra nel gioco (`rustline --squad <cartella>`
  con una config temporanea che dà al fuciliere il modello nuovo);
- `mixamo/vicino-filtro-acceso.png` e `mixamo/vicino-filtro-spento.png`: un ritaglio ingrandito.

Il soldato deve riconoscersi dalla forma e dal colore con il filtro acceso (sezione 6, Ruoli).

**11. Errori di oggi, da non ripetere.**
- Ridisegnare un soldato o un'arma dalla sola tavola quando il GLB di Meshy c'è già: crediti sprecati.
- Un pezzo con un nome nuovo non aggiunto a `PIECE_BONES`.
- Un'arma corta senza `arma_avanti = 0.0`: finisce lunga 0,37 m.
- Un'arma col calcio corto senza `spalla` portata avanti: il polso destro si piega fra 60° e 66°.
- Punti di presa fuori dall'asse della canna: la coppa della sinistra entra nell'arma.
- Il lanciarazzi tenuto come un fucile: polsi fra 65° e 80°. Servono `spalla`, `dita_sinistra` e `sinistra_pugno`.
- Clip esportate a 30 fotogrammi al secondo (punto 9).
- Una ricarica con il polso a 63° (la vecchia ricarica del medico): si usa `fucile_ricarica.fbx`.
- Il colore principale troppo scuro (il primo cecchino, verde scuro): con il filtro sparisce. Il cecchino è passato alla
  tela `canvas`.
- Il percorso di uscita di `mani.py` relativo: le foto finiscono nella cartella sbagliata. Si passa sempre un percorso
  assoluto.

### 6.2 I predoni a mano (dal 2026-12-21)

I predoni a piedi si fanno come i nostri (sezione 6.1), con lo stesso scheletro e le stesse clip Mixamo:
- **Il calco:** `references/meshy/orda_<ruolo>/orda_<ruolo>-m01.glb`, fuori da git. I dieci arrivati il 2026-12-21 vanno
  tutti bene. L'undicesimo, il geniere, è arrivato la sera stessa e va bene anche lui. Porta la carabina del nostro
  geniere, come vuole `design/ia-generale.md` §2.9, e la sua cassa sulla schiena, con le due mine e il filo, è il suo
  segno (`orda_geniere`, 1780 triangoli, `production/qa/evidence/modelli-redesign/orda_geniere/`).
- **Il corpo:** `tools/asset-pipeline/modelli/mano_src/predoni.py`, una funzione `build_<ruolo>(S)` per ruolo. Usa gli
  strumenti di `soldati.py` con i colori dell'Orda (`fazione = "orda"`). Si costruisce con
  `<blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/predoni.py -- export <ruolo>` e va in
  `mano/orda_<ruolo>.glb`.
- **La ricetta:** `ricette/orda_<ruolo>.toml`, uguale a quella dei nostri con `fazione = "orda"`. Il risultato va in
  `assets/models/orda_<ruolo>.glb`.
- **I colori:** il rosso deve coprire la figura vista dall'alto.
  - Prima prova nel gioco: il giubbotto marrone della tavola faceva leggere il fuciliere marrone, non rosso. Il cuoio
    dei predoni è quindi `rred2`, il cuoio rosso ruggine (L* 40).
  - Piastre e spallacci di rottame sono grigi `steel`, i loro spuntoni chiari `bare`.
  - Il giallo `rgiallo` sta solo sul tratto del ruolo.
- **Le armi in mano:** finché le armi dell'Orda non sono disegnate, il fuciliere porta il nostro fucile d'assalto. Il
  suo Meshy è un AK. Per questo il legno del calcio (`stock`) vale anche per l'Orda.
- **La forma:** la testa deve sporgere sulla bandana. Un cranio largo quanto la bandana si legge come un'unica capsula;
  la bandana si stringe al collo come sul calco (0,077 a 1,50 m).
- **Il campione:** il fuciliere (`orda_fuciliere`, 1208 triangoli, `production/qa/evidence/modelli-redesign/orda_fuciliere/`).
  Gli altri si fanno dopo l'approvazione del direttore. Fino ad allora il gioco usa ancora il vecchio predone
  (`r_rifle` in `config/game.toml`).

### 6.3 Il cane dell'Orda (dal 2026-12-21)

Il cane non ha clip Mixamo: scheletro e cicli sono fatti a mano.
- **Il calco:** `references/meshy/orda_cane/orda_cane-m01.glb`, fuori da git, portato a 1,45 m di lunghezza.
- **Il modello:** `tools/asset-pipeline/modelli/mano_src/cane.py`. Si costruisce con
  `<blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/cane.py -- export` e va in
  `assets/models/orda_cane.glb`.
- **Il corpo:** pezzi a otto lati misurati sul calco: tronco, testa, naso, orecchie, coda, zampe, collare a punte e lo
  straccio rosso dell'Orda. 888 triangoli; i corpi lontani (`BODY_LOD1`, `BODY_LOD2`) sono lo stesso corpo ridotto a 394
  e 187.
- **I colori:** pelo `skin` (L55), straccio e collare `hshirt` (L36), punte `bare`, naso `rubber`.
- **Lo scheletro:** il «lupo» di Rigify, solo le ossa del corpo (34), con i nomi di Rigify.
- **Le clip:** fatte a mano, con gli stessi nomi dei soldati, così `soldier_model.rs` le usa senza cambiamenti:
  - `idle`: fermo che respira;
  - `walk`: trotto, 2,5 m/s;
  - `run`: galoppo, 6 m/s;
  - `aim`, `crouch`, `crouch_aim`: ringhio, basso;
  - `fire`: il morso, con lo scatto al fotogramma 8;
  - `hit`;
  - `death_1`, `death_2`: cade su un fianco;
  - `death_3`: scagliato dall'esplosione;
  - `crouch_walk`: trotto basso.
- **Il punto `FX.muzzle`:** sta in punta al naso, sull'osso della testa. `tests/soldier_muzzle.rs` lo chiede a ogni
  ruolo con un modello; per il cane non controlla l'altezza «da arma in mano».
- **Nel gioco:** ruolo `dog` in `config/game.toml` `[soldier_model] models`.
- **Prove:** in `production/qa/evidence/modelli-redesign/orda_cane/mano/`:
  - il confronto col calco;
  - le clip;
  - i corpi lontani;
  - il branco in gioco, col filtro acceso e spento.

### Ruoli: sagoma e colore

Tre livelli in quest'ordine (bibbia artistica, sezione 5):
1. il colore di fazione su tutto il corpo;
2. il **tratto di sagoma** del ruolo;
3. il **colore di ruolo** su una superficie grande vista dall'alto (L3, L9).

Colori riservati, mai usati come colore di ruolo: il verde nostro come segnale, il rosso e il giallo dell'Orda,
il ciano, l'arancio del fuoco. Per questo il geniere non ha più l'elmetto giallo dei prompt vecchi.

**I nostri.** Base comune per tutti: uniforme oliva `uniform`, luminosità L* 46.

| Mestiere | Tratto di sagoma, visto dall'alto | Colore di ruolo e dove | Arma |
|---|---|---|---|
| **Recluta** | berretto da campo piatto, niente zaino, niente giubbetto: la sagoma più magra | uniforme spaiata grigio tela `canvas` (L* 60) sul busto e sulle spalle | vecchio fucile a otturatore (`weapon.recruit`) |
| **Fuciliere** | elmetto tondo, zaino quadrato medio | nessuno: l'oliva è la base | fucile d'assalto |
| **Esploratore** | cappello a tesa larga, un disco di almeno 40 cm, zainetto basso | kaki `khaki` (L* 53) sul cappello e sulle spalle | fucile leggero con cannocchiale corto (`weapon.scout`) |
| **Geniere** | elmetto con visiera da saldatore alzata, cassetta degli attrezzi grande sulla schiena (almeno 50 × 30 cm) | acciaio chiaro `bare` (L* 74) su elmetto e cassetta | carabina |
| **Medico** | zaino sanitario grande e alto, croce rossa grande sul coperchio (almeno 25 × 25 cm) | bianco `white` (L* 79) su elmetto e zaino | pistola, quasi invisibile: il medico si riconosce disarmato |
| **Mitragliere** | corporatura larga, zaino grande, mitragliatrice lunga e spessa con nastro | acciaio scuro `gunmetal` (L* 25) su arma e cassetta munizioni | mitragliatrice |
| **Cecchino** | tuta ghillie col bordo sfrangiato (frange di almeno 1 B), cappuccio | paglia `ghillie` (L* 48) su tutto il corpo | fucile lungo, sporge oltre la testa |
| **Anticarro** | tubo in spalla lungo 1,2 m, sporge davanti e dietro; due razzi sullo zaino | testate dei razzi `bare` sullo zaino | lanciarazzi |

Il medico bianco e il geniere acciaio chiaro differiscono di sole 5 luminosità: li separa la forma (zaino alto e
croce contro cassetta e visiera). È una proposta da vedere sulle foto della prova pilota.

**I predoni (Orda).**
- **Base comune:**
  - camicia e pantaloni rossi `hshirt` / `hpants`;
  - pelle `hleather`;
  - sagoma asimmetrica, spuntoni e piastre di rottame che rompono il contorno (almeno 1 B).
- **Tratti per ruolo** (riscritti il 2026-12-20 per le tavole: ogni tratto si vede dall'alto, il giallo solo dove è
  il tratto; le armi in mano si fanno a parte, come per i nostri):
  - **fuciliere:** cresta gialla alta, piastra a spuntoni su una spalla; è il modello degli altri predoni;
  - **straccione:** il più magro, a capo scoperto, stracci a strisce, niente sulla schiena;
  - **mitragliere:** il più grosso, elmetto saldato grigio con la feritoia, piastra gialla sul petto, cassa di munizioni
    sulla schiena;
  - **lanciarazzi:** berretto con occhialoni, sacco sulla schiena con tre razzi che spuntano sopra la testa, testate
    rosso ruggine;
  - **cecchino:** mantello di sacco marrone col cappuccio a punta, fino sotto le ginocchia;
  - **lanciafiamme:** maschera antigas, due bombole grosse in acciaio scuro con una fascia rossa (non più gialle: il
    giallo grande resta al kamikaze);
  - **mortaista:** elmetto saldato con uno spuntone, la piastra tonda del mortaio sulla schiena come un guscio, sacco di
    bombe al fianco;
  - **kamikaze:** cariche gialle su petto e schiena, il giallo più grande di tutti;
  - **motociclista:** casco di cuoio con occhialoni, spolverino lungo fino alle ginocchia; la posa di guida viene
    dall'animazione;
  - **geniere** (`r_eng`, `design/ia-generale.md` §2.9): berretto con occhiali da saldatore, grembiule da attrezzi,
    cassa sulla schiena con due mine tonde e un rotolo di filo;
  - **cane:** magro, collare rosso a spuntoni, uno straccio rosso sulla schiena.
- **Postura:** scomposta e spavalda, contro quella compatta e chinata dei nostri.

**Le altre fazioni** (Mercanti, Comune, Disertori, Culto, Ratti) entrano con la stessa tabella. La palette e la
sagoma sono già decise nella bibbia artistica, sezione 5.

---

## 7. Scenografie

- **Oggetti:** relitti d'auto e di camion, barili, balle di fieno, sacchi, casse, cavalli di frisia, cartelli, pali.
  Sono poligoni che si distruggono interi.
- **Tavola di kit:** si fanno da una sola tavola con più oggetti in fila (sezione 9). Meshy li fa uno alla volta.
- **Nessuna parte mobile, nessuno scheletro.** Il relitto annerito lo fa lo shader del gioco.
- **Variante:** ogni oggetto ha al più 2 varianti di colore dalla stessa mesh. Il gioco ruota e varia per seme.
- **Nel gioco oggi le scenografie sono scatole fatte in codice** (`src/presentation/props_view.rs`). Alla prima
  scenografia fatta con questa pipeline il gioco impara a leggerle dal file, per tipo (`[props_model]`), come fa già
  per i mezzi. Senza file resta la scatola di oggi.

---

## 8. Palette e fazioni

- Una sola palette per tutti i modelli, in un file: `tools/asset-pipeline/modelli/palette.toml`.
  - Si parte dalle chiavi di oggi (`palette.json` del prototipo) e dai colori della bibbia artistica, sezioni 4 e 5.
  - Ogni chiave ha esadecimale, luminosità L* e fazione.
- **Il gioco non usa texture:** prende un colore piatto per materiale e lo mette nei vertici (`vehicle_model.rs`,
  `merge`). Quindi:
  - lo script legge la texture di Meshy faccia per faccia;
  - porta ogni faccia al colore più vicino della palette, nello spazio CIELAB;
  - le isole di colore più piccole di 2 × 2 B passano al colore vicino (L3, L8).

  La texture non entra nel gioco: zero memoria di texture.
- **Colori per modello:** al più 8 per un mezzo, 6 per un soldato più la sua arma, 4 per un'arma principale e per
  una scenografia.
- **L'usura:** una macchia di ruggine larga almeno 2 × 2 B è un colore della palette (`rust`). L'usura fine resta
  allo shader del gioco, quando arriverà (`vehicle_model.rs`, «Not yet: weathering»).
- **Colori riservati:**
  - la palette dei nostri non usa rosso o giallo saturi;
  - quella dell'Orda non usa l'oliva;
  - nessuno usa il ciano;
  - il controllo legge la fazione nella ricetta e rifiuta un colore di un'altra fazione.

---

## 9. Le fasi

Ogni fase ha un prodotto e un controllo che la chiude.

| # | Fase | Chi | Prodotto | Controllo |
|---|---|---|---|---|
| 0 | **Scheda** | Claude | una voce nel catalogo e una scheda nello Studio | la voce ha famiglia, classe di budget, misura di riferimento, uso in gioco |
| 1 | **Concept** in Nano Banana | direttore | la tavola delle viste | Claude la guarda: viste coerenti, regole L leggibili, niente moduli sullo scafo |
| 2 | **Viste per Meshy** | Claude | 3-4 immagini ritagliate dalla tavola, sfondo pulito, stessa scala | `concept_measure.py --find` |
| 3 | **Modello** in Meshy | direttore | un `.glb` con texture | si apre, è uno solo, ha la texture |
| 4 | **Blender** | script | il `.glb` del gioco | i controlli della fase 5 |
| 5 | **Controlli** | script | un resoconto | nomi, budget, palette, isole, prova a blocchi, movimenti, scala |
| 6 | **In gioco** | Claude | una riga di configurazione, foto F12 acceso e spento, zoom normale e lontano | la foto in `production/qa/evidence/modelli-redesign/` |
| 7 | **Revisione** | direttore | approvato, o problemi segnati sulle foto nello Studio | stato «approvato» nel catalogo |

**Due rami, dal 2026-12-18** (il direttore: «con Blender MCP, penso sia inutile passare da Meshy»):

- **Mezzi e armi: Gemini → Blender MCP, senza Meshy.** La tavola di Gemini è una **tavola di costruzione**: Claude
  la usa come immagini di riferimento in Blender e modella a blocchi sopra le viste ortogonali, con Blender MCP, una
  foto della vista dopo ogni passo. Niente riduzione automatica: la mesh nasce già al budget.
- **Soldati: Gemini → Meshy → Blender MCP.** Qui il calco 3D di Meshy aiuta (corpo, pieghe, proporzioni): la mesh
  per il gioco si ridisegna sopra il calco (retopologia), non si riduce con un algoritmo.

Le regole già approvate restano: le misure minime del filtro (sezione 2), il budget per classe (sezione 10), niente
compenetrazioni (sezione 5) e la regola M8 per le fessure.

### 9.1 Concept in Nano Banana

Il prompt è sempre **STILE + TAVOLA + SOGGETTO**, in inglese perché il modello lo segue meglio. Ogni blocco ha la sua
versione; ogni modifica la aumenta e scrive il perché nel registro dello Studio, come oggi.

- **STILE-M** (nuovo, per il filtro pixel):
  - lo STILE di oggi (`stile-v08`: usura, ruggine, carico legato, palette);
  - più le regole di forma: masse grosse e semplici, poche grandi zone di colore piatto, niente dettaglio fine,
    parti sottili ingrossate, armi e copricapi esagerati, macchie di ruggine grandi.
- **Le tavole:**

  | Tavola | Per | Viste | Allegato |
  |---|---|---|---|
  | `m-scafo` | scafi del giocatore | davanti, lato, dietro, sopra, tre quarti; scafo, torretta e arma di serie, **niente moduli**; figura umana di 1,8 m a parte, fuori dalle viste | nessuno |
  | `m-arma` | armi principali | lato, davanti, sopra, tre quarti, con culla e mantelletto | la tavola approvata dello scafo che la porta (per un'arma che nessuno scafo mostra, quella del carro leggero). Senza, la prima prova ha dato una canna corta dietro uno scudo rotondo di 2 m |
  | `m-mezzo` (v2, 2026-12-21) | mezzi alleati e dell'Orda | tavola di costruzione per Blender, come `m-scafo`: lato al centro, sopra in alto, fronte a destra, retro a sinistra, barra di scala lunga quanto il mezzo (la misura è nel soggetto), un piccolo tre quarti a parte; ruote e torretta staccate, nessun uomo | la tavola approvata del carro leggero (stile, misura delle parti) e, per l'Orda, quella del predone fuciliere (colori) |
  | `m-personaggio` | soldati, predoni, civili | davanti, lato, dietro in posa A, **senza arma in mano**, più un tre quarti | l'immagine del manichino: dà la corporatura e la scala |
  | `m-animale` | il cane dell'Orda | davanti, lato, dietro, tre quarti, in piedi su quattro zampe dritte | il fuciliere approvato, per stile e scala (l'uomo non si disegna) |
  | `m-armifanti` | armi dei soldati | più armi in fila, lato e sopra | nessuno |
  | `m-scenografie` | scenografie | più oggetti in fila, ognuno davanti, lato, sopra, tre quarti | nessuno |
  | `m-struttura` (v1, 2026-12-22) | strutture dell'Orda (posto radio, deposito, palo e antenna, gabbia, tenda, impalcatura) | tavola di costruzione per Blender: fronte al centro, sopra in alto, lato a destra, retro a sinistra, barra di scala e omino grigio di 1,8 m; in fondo, a parte, lo stato distrutto, abbattuto o aperto; pali, sbarre e tralicci di almeno 18 cm (L1), niente fili sottili | le tavole approvate del carro leggero (stile), del predone fuciliere (colori) e del camion dei predoni (come l'Orda costruisce) |

- **La tavola di costruzione (mezzi e armi, `m-scafo` v2 e `m-arma` v4):** perché Blender la usi come
  riferimento deve avere:
  - **viste ortogonali vere** (lato, sopra, fronte, retro), senza prospettiva, alla stessa scala;
  - **allineate come un progetto:** il lato al centro, la vista dall'alto sopra di esso e lunga uguale, il fronte a
    destra e il retro a sinistra, alti uguali e sulla stessa linea di terra, su una griglia leggera e sfondo neutro;
  - una **barra di scala in metri** sotto il lato, l'unico testo della tavola;
  - un **tre quarti** piccolo in un angolo, solo come riferimento d'insieme;
  - le **parti mobili staccate** da una fessura o una linea scura: torretta, mantelletto, cannone, ruote, rulli,
    ruota motrice, tenditore, portelli; per le armi, la piastra d'attacco fissa e la parte che alza (sezione 4.1);
  - niente dettagli sotto la misura minima del filtro (lo dice lo STILE-M).
- **Gli allegati:**
  - Le tavole di costruzione di mezzi e armi allegano **la tavola approvata del carro leggero**: Gemini ne copia
    stile, colori, usura e misure delle parti. Il rischio, visto a novembre, è che ricopi il mezzo allegato: il
    prompt lo vieta e la nota del passo dice di rigenerare se succede.
  - Il manichino si allega alle tavole dei personaggi, dove copiare è proprio lo scopo.
  - Se una tavola esce bene ma un pezzo è troppo sottile, un secondo passo lo corregge: Nano Banana **modifica** la
    tavola («rendi la canna due volte più spessa, cambia solo questo»).

### 9.2 Modello in Meshy (solo soldati, dal 2026-12-18)

Mezzi e armi non passano più da Meshy. Le righe qui sotto valgono per i soldati.

**Il direttore lavora nell'Agent di Meshy** (la chat a sinistra, «Agent»). Lo Studio gli dà, per ogni modello, le viste
numerate e il **messaggio esatto da incollare** (`prompts.py`, `meshy_msg`): un modello solo, da tutte le viste
nell'ordine (la prima è il fronte), poi un remesh. Prima di spendere crediti l'Agent dice cosa farà e quanto costa: si
conferma solo un modello e un remesh. Il GLB va nella cartella `references/meshy/arrivi/`. Il pannello Image to 3D (con «Multi-view») fa le stesse cose a mano, ma non si
usa, per non sbagliare impostazioni. Il messaggio chiede queste impostazioni (dalla documentazione di Meshy,
docs.meshy.ai, letta il 2026-12-18):

| Voce | Valore |
|---|---|
| Modalità | Image to 3D con **Multi-view**, con le 2-4 viste preparate da Claude nell'ordine dato, la prima è il fronte |
| Modello | Meshy 7.5 |
| Simmetria | attiva per mezzi, armi, soldati e il cane; spenta per i mezzi e i predoni asimmetrici |
| Topologia | triangoli |
| Numero di poligoni | **4 volte il budget della classe** (sezione 10), fra 1000 e 10 000: scafo 10 000, mezzo leggero 6000, soldato 3000, arma principale 1500, arma dei soldati 1000. Blender ha così le forme per tagliare e leggere i colori, poi riduce. Lo Studio scrive il numero giusto in ogni passo |
| Modalità low poly | **no**: scavalca la topologia e il numero di poligoni |
| Texture | **sì**, solo colore base, PBR spento, 1024: serve solo a dare i colori. Il peso del file viene soprattutto dalle texture: le mappe PBR e il 2048 o 4096 lo moltiplicano |
| Posa (personaggi) | posa A |
| Rig e animazioni | **no** |
| Esporta | **GLB** |

- **Licenza:** sul piano gratuito i modelli potrebbero richiedere l'attribuzione (CC BY); su un piano a pagamento sono
  del direttore. Da verificare sul suo account prima del primo modello che entra nel gioco.
- **Text to 3D:** non si usa. Senza la tavola di Nano Banana si perde la coerenza dello stile.
- **Più tentativi:** se Meshy sbaglia, si rigenera con le stesse viste. Si carica nello Studio il tentativo migliore.

### 9.3 Blender

**Mezzi e armi, con Blender MCP** (dal 2026-12-18). Claude lavora nel Blender aperto sul PC del direttore:
1. mette le viste della tavola come **immagini di riferimento** ortogonali, scalate con la barra di scala;
2. modella a blocchi sopra le viste, una parte mobile alla volta, già al budget; dopo ogni passo una foto della
   vista, e corregge subito;
3. mette i nodi del contratto (sezione 5) e, per le armi, l'attacco standard (sezione 4.1);
4. colora con le chiavi della palette leggendo i colori dalla tavola;
5. passa i controlli (sezione 9.4) e mostra al direttore il modello prima di metterlo nel gioco.

Lo script qui sotto (`fai.py`) resta per i modelli che arrivano da Meshy e per rifare i controlli.

Un comando per asset, `python tools/asset-pipeline/modelli/fai.py <id>`, lancia Blender senza finestra. Lo script
legge la ricetta (sezione 11) e fa, in ordine:

1. **Import e misura:**
   - carica il `.glb` di Meshy;
   - lo orienta col fronte verso −Y;
   - lo poggia a terra e lo centra;
   - lo scala alla misura di riferimento della ricetta.
2. **Pulizia:** salda i vertici doppi, toglie le isole staccate e piccole, chiude i buchi, rifà le normali.
3. **Colori:**
   - porta la texture alla palette, faccia per faccia;
   - fonde le isole più piccole di 2 × 2 B;
   - ne fa un materiale per colore (`VC.<chiave>`): il gioco lo legge già così.
4. **Taglio in parti (mezzi).** La ricetta dice:
   - il piano dell'anello della torretta (altezza, centro, raggio);
   - gli orecchioni e l'asse del cannone;
   - la linea dei parafanghi, sotto cui il rodiggio va via;
   - le ruote e le gomme da tagliare.

   Lo script taglia, chiude i tagli, mette i perni e rifà il rodiggio col kit. Toglie dallo scafo il cannone di
   riferimento (`cannone = "togli"`, il valore di partenza): l'arma viene dal suo asset, e `GUN` resta come perno
   vuoto con `SOCK.gun.1`. Con `cannone = "tieni"` il cannone dello scafo resta, finché l'arma non ha il suo asset.
5. **Scheletro (soldati):**
   - ossa alle misure del manichino;
   - pesi automatici;
   - l'arma della ricetta su `hand.R`;
   - le 18 animazioni di `soldier.py`.
6. **Riduzione al budget:** dissolve le facce piane, poi la riduzione per collasso con la simmetria, parte per parte
   fino al LOD0. Per i soldati anche LOD1 e LOD2 dalla stessa mesh, nello stesso file (`BODY_LOD1`, `BODY_LOD2`, come
   oggi). I mezzi per ora non hanno LOD: il caricatore dei mezzi del gioco non li conosce e li disegnerebbe due volte.
7. **Esporta** il `.glb` con i nodi del contratto e i loro dati (`r`, `steer`, agganci, clip con velocità e
   `hips_yaw`). Lascia in `tools/asset-pipeline/out/modelli/<id>/`:
   - un'anteprima `.png`;
   - le foto a blocchi;
   - il `.blend` da aprire se serve guardarlo.

### 9.4 Controlli (bloccano)

`fai.py <id>` fa già due controlli dopo la costruzione: i movimenti (`check_moto.py`) e la prova a blocchi
(`blocchi.py`). Gli altri arrivano con `controlla.py <id>`:

| Controllo | Che cosa guarda |
|---|---|
| Contratto | nodi, genitori, perni, agganci; per i soldati ossa e clip |
| Budget | triangoli per parte e per LOD, colori, ossa (sezione 10) |
| Scala | ingombro contro il catalogo, ±5% |
| Palette | solo chiavi della palette, della fazione giusta (L6, L7) |
| Isole di colore | nessuna isola visibile dall'alto sotto 2 × 2 B (L3, L8) |
| **Prova a blocchi** | il modello si rende con la telecamera del gioco (8 direzioni, inclinazione dello zoom normale) a un blocco = B, prendendo il pixel centrale come il filtro. Si confronta con la resa piena: una parte che deve vedersi (L1, L2, L4) e sparisce in più di 2 direzioni su 8 è un errore, per esempio «ANT.1 sparisce in 6 viste su 8: spessa 9 cm, ne servono 18» |
| Movimenti | `check_moto.py` (sezione 5) e la matrice scafi × armi (sezione 4) |
| Freschezza | il `.glb` è più recente della ricetta e dello script |

### 9.5 In gioco

- **Una riga di configurazione lega il modello al suo uso:**
  - `[tank_model] models` per gli scafi;
  - `[tank_model] weapons` per le armi principali, una riga nuova;
  - `[tank_model] units` per i mezzi;
  - `[soldier_model] models` per i soldati;
  - `[props_model]` per le scenografie.

  Il modello vecchio resta finché non si cambia la riga.
- **Le foto** si fanno con un comando del gioco, filtro acceso e spento, zoom normale e lontano, a 1080p qualità
  bassa. Vanno in `production/qa/evidence/modelli-redesign/<id>/`.
- **Passi di codice, ognuno alla prima volta che serve:**
  - l'arma principale come asset a sé montato su `SOCK.gun`, e i livelli `UPG.*` spenti, per il carro leggero del
    pilota;
  - le scenografie da file, alla prima scenografia;
  - il cane, con il suo scheletro, quando arriva.

---

## 10. Budget, per la UHD 770 a qualità bassa

> **Veicoli, dal 2026-12-22:** fino a 5000 triangoli per versione, intero e distrutto, al posto dei LOD0 per classe della
> tabella. Vedi [procedura-veicoli.md](procedura-veicoli.md), sezione 2.

**I triangoli non sono il collo di bottiglia.** Una scena piena pesa circa 110 000 triangoli: 16 dei nostri e 40
predoni a 1200, 15 mezzi a circa 2000, 200 scenografie a 200 (circa 135 000). La UHD 770 ne regge molti di più.

**Contano invece:**
- **Le chiamate di disegno:** con il filtro acceso le unità si disegnano una per una, senza raggruppare.
- **Le ossa da animare.**

Per questo ogni parte è una mesh sola con un materiale, e i triangoli si fermano dove il filtro smette di mostrarli.

| Classe | LOD0 | LOD1 | LOD2 | Mesh (chiamate) | Colori | Ossa | Animazioni |
|---|---|---|---|---|---|---|---|
| Scafo del giocatore (senza arma) | 2500 | 1100 | 400 | `HULL`, `TURRET` + rodiggio del kit (ruote e maglie in istanze) | ≤ 8 | — | dal gioco: brandeggio, sospensioni, cingoli, antenna |
| Arma principale | 400 | 180 | 60 | `GUN` | ≤ 4 | — | rinculo dal gioco |
| Mezzo leggero (jeep, buggy, tecnica) | 1500 | 650 | 250 | `HULL`, `TURRET`/supporto, gomme | ≤ 8 | — | dal gioco |
| Mezzo medio (semicingolato, camion, carro alleato, cacciacarri) | 2000 | 900 | 300 | come sopra | ≤ 8 | — | dal gioco |
| Mezzo pesante dell'Orda (carro, semovente) | 2500 | 1100 | 400 | come sopra | ≤ 8 | — | dal gioco |
| Carro del boss | 3500 | 1500 | 500 | come sopra | ≤ 8 | — | dal gioco |
| Moto (senza pilota) | 700 | 300 | 120 | `HULL`, gomme | ≤ 6 | — | dal gioco |
| Soldato, predone, civile (arma compresa) | 1200 | 500 | 180 | 1 mesh con scheletro | ≤ 6 | 17 | le 14 clip di oggi, 24 fotogrammi al secondo |
| Arma del soldato | 130 | il fucile semplice di oggi (76) | quello di oggi (24) | si fonde col corpo, su `hand.R` | ≤ 3 | — | segue la mano |
| Cane | 500 | 220 | 80 | 1 mesh con scheletro | ≤ 4 | 12 | 6 clip (fermo, passo, corsa, morso, colpito, morte) |
| Scenografia piccola (barile, balla, sacchi, cassa) | 150 | 60 | — | 1 mesh | ≤ 4 | — | — |
| Scenografia grande (relitto, cavallo di frisia) | 400 | 150 | 60 | 1 mesh | ≤ 4 | — | — |
| Struttura dell'Orda (posto radio, deposito, palo, antenna, gabbia, tenda, impalcatura) | 1200 | 500 | 180 | 1 mesh, più quella dello stato distrutto o aperto | ≤ 8 | — | — |

**Texture:** nessuna, zero megabyte. Rispetto a oggi:
- il soldato scende da 1487 a 1200 triangoli. Sotto il filtro 3108 e 800 triangoli danno gli stessi blocchi (prova
  del 2026-12-18, `production/qa/evidence/modelli-redesign/soldato_fuciliere/confronto-blocchi.png`), ma a 800 il corpo
  di Meshy perde stivali e mani: la riduzione di Blender si ferma verso 560 triangoli e scioglie le forme sottili.
  1200 è il primo numero a cui il modello regge anche da vicino, e resta sotto il soldato di oggi;
- gli scafi restano vicini a oggi.

**Le distanze dei LOD** sono quelle di oggi (`soldier_lod1`, `soldier_lod2` in `data/`). Un mezzo usa il LOD1 dallo
zoom normale in su, il LOD2 sulla minimappa e lontano.

**Prima di approvare la prima classe** si misura sul PC del direttore la scena peggiore, a qualità bassa: se regge i
60 fps, i budget restano questi.

---

## 11. Nomi, cartelle e versioni

| Che cosa | Dove | In git |
|---|---|---|
| Catalogo: una voce per asset | `tools/asset-pipeline/modelli/catalogo.toml` | sì |
| Ricetta di un asset | `tools/asset-pipeline/modelli/ricette/<id>.toml` | sì |
| Script | `tools/asset-pipeline/modelli/*.py`, più `kit.py`, `soldier.py`, `concept_measure.py` riusati | sì |
| Palette | `tools/asset-pipeline/modelli/palette.toml` | sì |
| Concept scelto | `references/concepts/<id>/<id>-cNN.png` | sì |
| Viste per Meshy | `references/concepts/<id>/<id>-cNN-<vista>.png` | sì |
| Modello grezzo di Meshy | `references/meshy/<id>/<id>-mNN.glb` | **no** (pesa 5-30 MB). Lo Studio non può tenerlo: la pagina carica solo immagini, video, PDF, font e testo, e la piattaforma vieta di travestire il file. Il direttore lo salva in `references/meshy/arrivi/`; `prendi.py <id>` lo archivia qui |
| Modello del gioco | `assets/models/<famiglia>_<id>.glb` (per esempio `scafo_leggero.glb`, `arma_c75.glb`, `soldato_fuciliere.glb`, `orda_buggy.glb`, `scena_barile.glb`) | sì |
| Provenienza | `assets/provenance.toml`: strumento (Gemini, Meshy, Blender), versione del prompt, data | sì |
| Foto | `production/qa/evidence/modelli-redesign/<id>/` | sì |

**Identificativi** in italiano, minuscolo, senza spazi: `scafo_leggero`, `arma_c75`, `soldato_medico`,
`orda_tecnica`, `scena_cavallo_frisia`. La famiglia è il primo pezzo.

**Versioni:**
- **Concept:** `cNN`, e lo Studio lega ogni immagine alla versione del prompt che l'ha prodotta.
- **Meshy:** `mNN`.
- **Ricetta:** campo `v`.
- **Modello del gioco:** non porta il numero nel nome. Il commit e la provenienza dicono da quali `cNN`, `mNN` e `v`
  viene.

**La ricetta** è un file corto. Esempio:

```toml
id = "scafo_leggero"
famiglia = "scafo"
classe = "scafo"            # riga della tabella del budget
fazione = "noi"
meshy = "references/meshy/scafo_leggero/scafo_leggero-m01.glb"
misura = { lunghezza = 5.6, larghezza = 2.8 }   # dal catalogo del gioco
v = 1

[taglio]                    # sezione 5
anello = { y = 1.32, centro = [0.0, -0.4], raggio = 0.92 }
orecchioni = [0.0, 1.62, 0.55]
parafanghi_y = 0.95

[rodiggio]                  # rifatto col kit
ruote = 5
raggio = 0.32
passo = 0.86
motrice = "davanti"
```

---

## 12. Un modello nuovo, più avanti

Molti modelli arriveranno con lo sviluppo. Il percorso è sempre lo stesso.

1. **Claude aggiunge una voce al catalogo**, con una riga di soggetto, e lancia `seed.py`: nello Studio compaiono la
   scheda e i passi del direttore.
2. **Il direttore fa due passi nello Studio:**
   - il prompt del concept in Gemini, poi carica la tavola;
   - le viste in Meshy, poi salva il `.glb` in `references/meshy/arrivi/` e scrive «caricate».
3. **Claude copia la ricetta di un asset della stessa famiglia** e corregge misure e tagli, guardando il modello.
4. **`fai.py <id>`, poi `controlla.py <id>`.**
5. **Una riga di configurazione**, poi le foto in gioco nello Studio.
6. **Il direttore approva o segna i problemi sulle foto.**

**Lista di controllo prima di dire «fatto»:**
- [ ] tavola con tutte le viste, niente moduli sullo scafo, arma principale visibile
- [ ] viste per Meshy alla stessa scala
- [ ] grezzo di Meshy nello Studio e in `references/meshy/`
- [ ] ricetta con misura dal catalogo
- [ ] controlli verdi, compresa la prova a blocchi
- [ ] movimenti senza compenetrazioni (mezzi), 18 clip (soldati)
- [ ] riga di configurazione, il modello vecchio non più usato
- [ ] foto F12 acceso e spento, zoom normale e lontano, a qualità bassa
- [ ] provenienza scritta
- [ ] approvato dal direttore nello Studio

**Una famiglia nuova** (per esempio un drone o un elicottero) è il solo caso che chiede lavoro in più:
- una tavola nuova;
- una riga nella tabella del budget;
- forse un nodo nuovo nel contratto e il suo passo di codice nel gioco.

---

## 13. Lo Studio

Nello Studio asset (https://claude.ai/artifact/B8XShvZ8eVM1p65SJZByY1) c'è un gruppo **«Modelli · rifacimento»**:

- **le tavole fisse:** STILE-M e le sei tavole, versionate;
- **una scheda per asset:** prompt, concept, viste per Meshy, modello Meshy, foto in gioco, revisione;
- **la vista «Modelli · procedura»**, lineare come quella dei ritratti.

**Un passo** è un prompt da copiare più un risultato da caricare. Per ogni asset i passi sono due:
1. **Concept:** copia il prompt, chat nuova in Gemini, carica la tavola.
2. **Meshy:** scarica le viste preparate da Claude, mettile in Meshy con le impostazioni scritte nel passo, salva il
   `.glb` nella cartella `references/meshy/arrivi/` del gioco (lo Studio non accetta i `.glb`).

Fra i due passi c'è un'attesa: Claude ritaglia le viste. Il passo 2 compare quando le viste sono pronte, come nei
ritratti. Dopo il passo 2 Claude mette il modello nel gioco e carica le foto nella scheda, dove il direttore le
giudica.

**Mezzi e armi (dal 2026-12-18) hanno un passo solo:** la tavola di costruzione in Gemini, con la tavola del carro
leggero allegata. Il modello lo fa Claude in Blender con MCP, e il direttore lo vede prima che entri nel gioco. Passi
nello Studio, dopo gli otto del pilota: 9 APC, 10 MBT, 11-19 le armi degli scafi (`ac25`, `c105`, `gl`, `rl`,
`flamer`, `railgun`, `laser`, `howitzer`, `mlrs`; il `c75` è già fatto). I passi di Meshy restano solo per i soldati.

**I passi 20-52 sono della sessione delle armi** (armi nuove ed effetti, fasi 8-9): la loro fonte è
`tools/asset-pipeline/studio/armi-passi.json`. `prompts.py` scrive solo i suoi passi, uno per uno: non svuota mai
`modpassi` né `config/templates`.

**Soldati e armi dei soldati su Meshy (dal 2026-12-19), passi 53-74:**
- **fase 10, «Armi dei soldati · Meshy»:**
  - 53-57: il modello in Meshy di carabina, fucile di precisione, mitragliatrice, lanciarazzi e pistola. Le loro viste
    sono già ritagliate dalla tavola approvata del passo 4, quindi i passi sono pronti subito;
  - 58: la tavola in Gemini delle due armi che mancano, il fucile della recluta e quello dell'esploratore, con la tavola
    del passo 4 allegata;
  - 59-60: i loro modelli in Meshy.
- **fase 11, «Soldati · tavole in Gemini»:** le tavole dei sette ruoli tutte di fila, senza aspettare Claude fra una
  e l'altra (direttore, 2026-12-19). Ordine: mitragliere, anticarro, medico, geniere, cecchino, esploratore, recluta
  (passi 61, 63, 65, 67, 69, 71, 73). Allegati: il manichino, il fuciliere approvato e, dal secondo ruolo, il
  mitragliere approvato. La tavola delle armi no: i soldati vanno a mani vuote, e un'arma allegata invita Gemini a
  metterla in mano.
- **fase 12, «Soldati · modelli in Meshy»:** i sette passi Meshy (62, 64 … 74). Si aprono quando le tavole sono
  caricate: un solo «caricate» e Claude le ritaglia tutte insieme. Gli id dei passi restano quelli della prima
  scrittura; l'ordine nello Studio viene da `ord`.
- Il radiotelegrafista non c'è più (direttore, 2026-12-19): i suoi passi 75-76 sono tolti, e gli id tornano liberi.

**I predoni a piedi e il cane (dal 2026-12-20, il direttore: «Sì, i predoni»), passi 75-96:**
- **fase 13, «Orda · tavole in Gemini»:** le undici tavole di fila (passi 75, 77 … 95). Ordine: fuciliere,
  straccione, mitragliere, lanciarazzi, cecchino, lanciafiamme, mortaista, kamikaze, motociclista, geniere, cane.
  - Allegati: il manichino e il nostro fuciliere approvato, che dà solo corpo, stile e viste; il prompt vieta l'oliva e
    l'elmetto dei nostri.
  - Dal secondo predone il direttore allega anche, dal suo computer, la tavola del predone fuciliere appena fatta:
    tiene uguali i predoni fra loro.
  - Il cane usa la tavola `m-animale`, con il solo fuciliere allegato.
- **fase 14, «Orda · modelli in Meshy»:** gli undici passi Meshy (76, 78 … 96), simmetria spenta per i predoni e accesa
  per il cane. Si aprono quando le tavole sono caricate: un solo «caricate» e Claude le ritaglia tutte insieme.
- **Il cane si anima a mano:** Mixamo ha solo umani. Proposta: in Blender lo scheletro a quattro zampe del metarig
  «lupo» di Rigify, e quattro-cinque cicli corti fatti a mano con Blender MCP (fermo, trotto, corsa, morso, morte),
  dentro il suo `.glb`. Il gioco li suona come le clip dei soldati.

**Strutture dell'Orda (dal 2026-12-22, il direttore: «Sì, le strutture»), passi 111-117, fase 18 «Orda · strutture,
tavole di costruzione»:** sette pezzi poligonali che si distruggono interi, come i mezzi: tavola `m-struttura` in Gemini,
poi a mano in Blender, senza Meshy. Muri di cinta, torri, baracca, soletta e muri del cantiere restano a voxel. Le misure
sono quelle dei provvisori di oggi, così il modello prende il loro posto:
- posto radio e deposito: oggi il mezzo `depot`, una cassa scura di 6,1 m per 3,8 m alta 2,2 m (raggio 3,2 m, preso da
  6 m);
- palo radio della base: 12 m su 2 m per 2 m;
- antenna del ponte radio: 20 m su 2 m per 2 m;
- gabbia: 5 m per 5 m, alta 2,5 m, porta larga 1 m;
- tenda: al posto dei container di 6 m per 3 m;
- impalcatura: lungo il muro del cantiere di 8 m per 6 m, alta 3 m, con l'attrezzatura dei genieri.

Ogni pezzo ha anche il suo stato distrutto o aperto (antenna e palo abbattuti, gabbia aperta). Il convoglio usa il
camion `orda_camion`: le sue sponde alte nascondono chi c'è a bordo, quindi non serve una variante con i prigionieri.
Il collegamento nel gioco si decide quando i modelli sono pronti.

Fatti a mano il 2026-12-22 da `mano_src/orda_strutture.py`, sulle tavole `references/concepts/<id>/<id>-c01.png`:
quattordici file in `assets/models/`, `<id>.glb` intero e `<id>_aperta`, `_abbattuto` o `_distrutto` per il secondo
stato. Ognuno è una mesh sola di al massimo otto colori della tavolozza, sotto i 1200 triangoli (antenna 1148 e 1160,
gli altri sotto i 920), con pali, sbarre e aste da 18 cm (L1). La gabbia ha quattro sbarre per lato, a circa un metro, e
tre sul tetto, senza pavimento: col filtro a 84 m una cella è 0,18 m, e il varco di 0,75 m resta di quattro celle, così
si vedono il terreno e i prigionieri (con sbarre a 46 cm il varco era di 1,6 celle e il filtro lo chiudeva). La sua
porta è gialla, larga 1,2 m; aperta, sta spalancata a 110° verso l'esterno. L'antenna si allarga a 2,8 m alla base e si
stringe a 0,6 m a 18 m, con in cima piattaforma, bracci di 4 m, parabola e lampada rossa, così da lontano non si
confonde col palo radio. L'origine sta a terra al centro
dell'ingombro, il fronte verso -Y di Blender (la porta della gabbia, il timone del posto radio); il palo e l'antenna
abbattuti giacciono verso +X, così il gioco li gira nel verso della caduta. Il visore li mostra nel gruppo
«Orda / strutture» (`[tank_model] structures`). Le tavole hanno due errori di scala, corretti nel modello: il palo è
disegnato alto circa 7,5 m e l'antenna circa 15 m, ma i modelli sono alti 12 m e 20 m come nel gioco. Confronti con le
tavole in `production/qa/evidence/modelli-redesign/orda_strutture/`.

**Bandiera delle fazioni e drappo dell'Orda (passi 123-124), fatti a mano il 2026-12-22** da `mano_src/bandiere.py`,
per i borghi occupati. La bandiera (`bandiera_fazioni.glb`, 320 triangoli più il telo) è un fusto di 6 m in un bidone,
con una traversa di 2,4 m da cui pende un telo di 2,2 m per 1,5 m. I sette teli sono sette mesh sovrapposte,
`TELO.<fazione>` con gli id di `data/base/factions.toml` più `orda` (108-300 triangoli): il gioco ne accende uno e
spegne gli altri. Abbattuta, il bidone giace, il fusto è piegato e il telo è steso a terra. Il drappo dell'Orda
(`orda_drappo.glb`, 400 triangoli) è un tubo di 1,56 m su due staffe al muro, con un drappo rosso di 1,2 m per 2,4 m,
il rombo giallo, tre lingue in fondo e l'orlo bruciato. L'origine sta sulla faccia del muro, al centro del tubo.
Bruciato, restano due brandelli alle cinghie. I colori dei teli sono in `palette.toml` (`m*` per i Mercanti, `f*` per
le altre fazioni). Il visore mostra un telo per voce nel gruppo «Fazioni / bandiera» e il drappo in
«Orda / strutture» (`[tank_model] banners`). Col filtro a 84 m il viola col disco bianco dei Mercanti e il rosso col
rombo giallo dell'Orda si distinguono (`production/qa/evidence/modelli-redesign/bandiere/`).

**Autotreno-negozio dei Mercanti (passo 118), fatto a mano il 2026-12-22** da `mano_src/mercanti_autotreno.py`,
sulla tavola `references/concepts/mercanti_autotreno/`, senza Meshy. Motrice e rimorchio sono due file, staccati
come nella tavola: la motrice è lunga 6,8 m fino al perno del gancio e alta 3,05 m alla cabina; il rimorchio ha un
cassone di 6,2 m per 2,7 m e il colmo della tenda a 3,45 m; col timone di 0,85 m fanno 14 m in tutto.
- `mercanti_motrice.glb` (1100 triangoli) e `_distrutta` (900): `HULL` con sei gomme `TYRE` (le due davanti
  sterzano), `TURRET` con la mitragliatrice dietro lo scudo tondo, `GUN`, `ANT.1` e tre punti: `FX.muzzle`,
  `FX.exhaust` e `FX.hitch`, il perno del gancio a cui il gioco attacca l'occhio del timone;
- `mercanti_rimorchio.glb` (1168) in marcia, `_negozio` (1468) parcheggiato e `_distrutto` (644): `HULL` con quattro
  gomme e `TIMONE`, il timone come pezzo a sé, col perno sull'asse anteriore, così il gioco lo gira verso la motrice.
  Nel negozio i due pannelli laterali sono abbassati a banco, a 1,1 m su due gambe, con casse sopra e sugli scaffali
  dentro, e l'orlo della tenda è calato sopra come una pensilina.

I relitti sono bruciati neri: le gomme ridotte ai cerchioni, la mitragliatrice piegata, della tenda restano stracci
sugli archi nudi. Colori: viola, bianco tela e porpora dei Mercanti, acciaio pulito; mai oliva, rosso o giallo.
Il visore li mostra in «Mercanti / mezzi» (`[tank_model] merchants`); nel gioco li collega F4. Col filtro, a 84 e a
35 m, il viola e la tenda a strisce non si confondono col nostro carro né col camion dell'Orda
(`production/qa/evidence/modelli-redesign/mercanti_autotreno/`).

**Blindo di scorta dei Mercanti (passo 119), fatto a mano il 2026-12-22** da `mano_src/mercanti_blindo.py`, sulla
tavola `references/concepts/mercanti_blindo/`: lungo 5,9 m, largo 2,35 m alle gomme, tetto a 2,3 m, torretta a 2,8 m.
Le gomme stanno in passaruota aperti: la cassa larga comincia sopra di loro, a 1,22 m; sotto ci sono un nucleo
stretto e le fiancate fra le ruote. Viola, con la fascia bianca lungo i fianchi e dietro; la moneta, piena e bianca,
sta sul coperchio della torretta (sul tetto dietro la torretta, come nella tavola, la torretta la copriva a metà e il
filtro ne lasciava mezzo anello).
`mercanti_blindo.glb` (988 triangoli) ha `HULL`, quattro `TYRE` (le due davanti sterzano), `TURRET` con `GUN`,
`FX.muzzle` e `FX.exhaust`. `_distrutto` (844) è bruciato nero, sui cerchioni, con la torretta storta di 24° e la
porta sinistra spalancata. Nel visore sta in «Mercanti / mezzi».

**Blindo, motrice e rimorchio dei Mercanti rifatti col ricalco, approvati dal direttore il 2026-12-22**, con la
procedura dei veicoli ([procedura-veicoli.md](procedura-veicoli.md)): ricalcati punto per punto sulle loro tavole
(`mano_src/mercanti_blindo.py`, `mercanti_motrice.py`, `mercanti_rimorchio.py`, le viste in
`ricalco/mercanti_*.toml`), le ruote di `ruote.py`, i relitti dipinti faccia per faccia con `brucia.py`.
`mercanti_autotreno.py` resta il costruttore che usano. I triangoli: blindo 4148, distrutto 4738; motrice 4988,
distrutta 4646; rimorchio 4040 in marcia, 4828 negozio, 3468 distrutto. Il contratto è quello di prima (`FX.hitch`,
`TIMONE`, `ANT.1`, le gomme), e le misure del gancio in `caravan.rs` non cambiano. Colori nuovi: il crema delle
strisce `mcrema`, i fanali `frosso` e `farancio`, il legno marrone di casse e barili `flegno`; la ruggine bruna
`fruggine` vale anche per i Mercanti. Foto col filtro a 35 m in
`production/qa/evidence/modelli-redesign/mercanti_*/filtro-35m/`.

**Guardia, mitragliere e mercante dei Mercanti (passi 147-149), rifatti sui GLB Meshy del direttore e approvati il
2026-12-23** («Versione 2»), da `mano_src/mercanti_soldati.py`; sostituiscono i segnaposto del 2026-12-22 con gli
stessi nomi di file. Le parti comuni a tutti gli uomini delle fazioni (tronco, braccia, gambe, stivali, testa,
cappucci, teli) stanno in `mano_src/uomini.py`: leggono le sezioni del GLB, quota per quota. Li lega `soldato.py`
con `ricette/mercanti_<ruolo>.toml`, con le clip dei nostri soldati.
- **Colori più chiari delle tavole**, perché a 84 m col filtro il porpora scuro diventava nero: i cappelli hanno il
  viola del cappotto (`mviola`), pantaloni, stivali e gilet la prugna nuova `mprugna` (L 27), piastra e zaini il
  ferro grigio-azzurro `mferro`. Le righe bianche del cappotto sono più larghe di quelle della tavola.
- La guardia ha il nostro fucile e il mitragliere la nostra mitragliatrice, finché i Mercanti non hanno armi loro. Il
  mercante è disarmato in ogni clip (`senza_arma`).
- Corpi: 1818, 1922 e 1820 triangoli. Nel visore in «Mercanti / uomini» (`[soldier_model] merchants`). Foto a 35 e 84 m nella luce di inizio partita, accanto al nostro fuciliere, in
  `production/qa/evidence/modelli-redesign/uomini-fazioni/`.

**Miliziano, vedetta e guaritore dei Popoli Liberi (passi 150-152), rifatti sui GLB Meshy del direttore e approvati
il 2026-12-23**, da `mano_src/coloni_soldati.py`.
- Il poncho è quattro pezzi: il tronco, una mezza manica larga per braccio e due teli davanti e dietro le gambe
  (`PONCHO`), aperti ai lati, che seguono le cosce quando l'uomo corre. Blu oltremare `fblu` con l'orlo pervinca
  `fpervinca`: a 84 m resta un trapezio blu.
- Armi provvisorie, le nostre: il fucile della recluta al miliziano, quello di precisione alla vedetta. Il guaritore è
  disarmato e porta una grande croce bianca sulla schiena, dipinta sul telo.
- Corpi: 1512, 1476 e 1616 triangoli. Nel visore in «Fazioni / coloni / uomini» (`[soldier_model] faction_men`).

**Zelota, profeta, portatore e fiamma del Culto (passi 157-160), rifatti sui GLB Meshy del direttore e approvati il
2026-12-23**, da `mano_src/culto_soldati.py`.
- **Zelota, portatore e fiamma non hanno il cappuccio bianco a punta delle tavole** (il direttore, «Versione 2»):
  portano un cappuccio ruggine `rust`, basso, con la punta floscia che ricade dietro. Niente maschera bianca: zelota e
  portatore hanno un panno ruggine sulla bocca, la fiamma la maschera antigas nera. Tavole e ritratti futuri seguono
  il catalogo, già corretto, non le tavole vecchie. Il profeta resta com'è nella tavola.
- La tunica chiusa fino agli stinchi è un pezzo solo (`TUNIC`), che segue cosce e stinchi.
- Armi provvisorie dell'Orda ricolorate con `arma_colori` nella ricetta: il detonatore al portatore, il lanciafiamme
  alla fiamma, il rosso cambiato in ruggine. La lama dello zelota e il bastone del profeta non ci sono ancora: lo zelota,
  che in partita spara, ha per ora il fucile dell'Orda; il profeta ha le mani vuote (`senza_arma`).
- Corpi: 1696, 1780, 1836 e 1948 triangoli. Nel visore in «Fazioni / culto / uomini».

**Tecnico, lettore e guardiano dei Topi del Deserto (passi 161-163), approvati dal direttore il 2026-12-23**, da
`mano_src/ratti_soldati.py`. Solo il tecnico ha un GLB Meshy; lettore e guardiano sono lo stesso corpo con le cose
delle loro tavole («minime variazioni che puoi generare dal modello e dai concept»): al lettore il mantello lungo
orlato di rosa, il colletto alto e la custodia; al guardiano le piastre, il mantello corto e due spallacci rosa.
- Il casco grande e liscio è rosa `frosa` con la visiera nera: è la cosa che si vede da lontano. Tuta grigio
  `fgrigio`, il grigio della tavola.
- Armi provvisorie, le nostre, con la vernice cambiata in grigio (`arma_colori`): il fucile dell'esploratore al
  tecnico, la mitragliatrice al guardiano. Il lettore ha le mani vuote.
- Corpi: 1372, 1672 e 1582 triangoli. Nel visore in «Fazioni / ratti / uomini».

**Fuciliere, mitragliere, anticarro e predone dei Disertori (passi 153-156), approvati dal direttore il 2026-12-23**,
da `mano_src/disertori_soldati.py`. Non hanno GLB loro, per scelta del direttore («puoi usare i modelli del giocatore o
dell'Orda e dipingerli di nero con la X bianca»): i primi tre sono i corpi dei nostri soldati, il predone è il
fuciliere dell'Orda senza spuntoni e con la cresta corta. Niente cappotto lungo.
- Due neri, perché la sagoma non diventi una macchia sola: elmetto, cinghie, stivali e zaino `fcarbone`; divisa e
  pantaloni `fcarbone2` (L 24), nuovo.
- La X è di fasce bianche `fgesso` stese sul corpo: petto, spalle, schiena o zaino, sopra lo zaino, sull'elmetto; sul
  predone sulle placche delle spalle. Così si legge anche dall'alto.
- Corpi: 1404, 1416, 1812 e 1724 triangoli. Nel visore in «Fazioni / disertori / uomini».

**Operativo mimetico dei Topi del Deserto col suo railgun di precisione (passi 169-170 e 172), approvati dal direttore il
2026-12-23**, da `mano_src/ratti_mimetico.py` e `mano_src/ratti_armi.py`: l'uomo ricalcato sul GLB Meshy del direttore,
l'arma a mano sulla vista di lato della sua tavola.
- 1,79 m. Cappuccio, mantellina e tuta a grandi pannelli piatti in tre grigi (`fgrigio`, con i nuovi `fgrigiochiaro` e
  `fgrigioscuro`), un oculare, poco rosa.
- Railgun di 1,8 m: due rotaie piatte una sopra l'altra col vuoto in mezzo, cella rosa, un cannocchiale solo. Sta in un
  nodo suo (`ARMA`) con i suoi LOD, come ogni arma.
- Triangoli: corpo 1197, arma 204; intero 1421 / 500 / 316. Nel visore in «Fazioni / ratti / uomini»; in partita non
  c'è ancora.
- **Da fare, più avanti:** la posa sdraiata e le sue clip (`prone`, `crawl`) mancano a tutti i soldati fatti a mano.
  Servono soprattutto ai cecchini: il nostro, la vedetta dei Popoli Liberi e questo.

**Armatura potenziata dei Topi del Deserto col mitragliatore al plasma (passi 167-168 e 171), approvata dal direttore il
2026-12-24**: la macchina e il pilota da `mano_src/ratti_armatura.py`, ricalcati sul GLB Meshy del direttore; l'arma da
`mano_src/ratti_armi.py`; scheletro, clip e controlli da `macchina.py`, perché un corpo d'acciaio non si piega come un
uomo.
- 2,7 m. L'arma, 2,0 m, sta contro il fianco sotto il braccio destro, che la tiene per l'impugnatura posteriore; la mano
  sinistra stringe la maniglia tonda che esce di traverso a sinistra della canna, come il bipiede di una MG42. Nel
  brandeggio girano insieme busto e arma. È più snella della tavola: retro più stretto e cella più corta, perché il
  braccio sinistro passi davanti senza toccare il pilota.
- Cinque clip sue, scritte nella ricetta (`[passi]`): fermo, mira, fuoco, cammino, corsa. Le altre prendono le gambe
  dalle clip Mixamo.
- L'arma sta in un nodo suo (`ARMA`) con i suoi LOD, separata dal corpo.
- Triangoli: macchina 2081, arma 428; intera 2509 / 900 / 320. Nel visore in «Fazioni / ratti / uomini»; in partita non
  c'è ancora.
- **Da fare, più avanti:** qualche pezzo si tocca ancora nella corsa, in ginocchio, quando è colpita e nella ricarica;
  nelle tre morti le braccia attraversano la gabbia e le gambe.

**Gli uomini delle fazioni in partita (dal 2026-12-23).** `SoldierModelCfg::figure` sceglie il modello da fazione e
ruolo insieme (`[soldier_model] faction_trades`, `faction_people`; tabella in `design/fazioni.md` 5.1). Hanno già i loro
colori, quindi il gioco non li ritinge (`SoldierFitted::own`). Test: `tests/faction_figures.rs`.

**Persone delle altre fazioni in Meshy (passi 147-163, fase 24 «Fazioni · persone in Meshy», dal 2026-12-22).** Il
direttore: «i modelli di esseri umani li devo fare in Meshy come sempre, e poi tu ricalchi». Ogni persona, di ogni
fazione, ha il suo GLB Meshy fatto dal direttore, dalle quattro viste tagliate dalla sua tavola (fronte, lato,
retro, tre quarti); il ricalco a mano parte solo da quel GLB, mai dai calchi dei nostri soldati né dalla tavola da
sola. Sono 17 passi: i 3 Mercanti, poi Popoli Liberi, Disertori, Culto e Ratti. Il predone disertore ha la simmetria
spenta (porta pezzi diversi a destra e a sinistra).
- **Nessun sesso nei modelli del gioco, per tutte le fazioni.** Corpo generico, viso neutro: niente barba, niente
  trucco, niente petto o fianchi che lo indichino. Il messaggio per Meshy lo chiede (`NEUTRAL_EN` in `prompts.py`)
  e il ricalco toglie quello che Meshy lascia. Il sesso lo dicono solo i ritratti delle unità. Per questo la
  guaritrice dei Popoli Liberi è diventata il guaritore (`coloni_guaritore`); la tavola 127 resta, la barba si
  toglie nel ricalco.
- Mezzi e oggetti restano a mano dalle tavole, senza Meshy: il furgone agricolo dei Popoli Liberi (passo 128,
  `mano_src/coloni_furgone.py`, 732 triangoli, bruciato 476) e la tenda nera dei Disertori (passo 133,
  `mano_src/disertori_tenda.py`, 612, distrutta 352). Nel visore stanno in «Fazioni / <id> / mezzi» e
  «Fazioni / <id> / oggetti» (`[tank_model] faction_vehicles`, `faction_things`); gli uomini ricalcati stanno in
  «Fazioni / <id> / uomini» (`[soldier_model] faction_men`). Il gruppo «Fazioni / <id>» resta quello delle
  controfigure della milizia (`tests/model_viewer.rs`).
- Il rover a sei ruote dei Topi del Deserto (passo 144, `mano_src/ratti_rover.py`), il campione della procedura
  dei veicoli ([procedura-veicoli.md](procedura-veicoli.md)), approvato dal direttore il 2026-12-22 al secondo giro:
  6,46 m, sei ruote di 58 cm (assi a 1,38, 3,97 e 5,31 m dal muso), fianchi 2,42 m, parafanghi sfaccettati 2,9 m,
  gomme a 3,05 m. Ruote a 20 lati col fianco aperto sul cerchio grigio medio `fcerchio` incassato, mozzo e sei
  bulloni, battistrada a due file di tasselli sfalsati; portellone e pannelli in rilievo nel loro contorno scuro,
  fanali chiari in cornici scure, due battenti dietro con la riga in mezzo, griglie a lamelle; tetto rosa con la
  mezzaluna e l'anello cavo su cui va il laser (`TURRET`). 4718 triangoli. Il distrutto, 4966: muso a terra, tetto
  ceduto a V davanti all'anello storto, colore per faccia (`fasta`, fuliggine, ruggine bruna `fruggine`, `rbrown`,
  rosa sporco `frosporca`), vetri frantumati, portellone e un pannello aperti, la ruota di mezzo strappata e
  schiacciata sotto lo scafo. Nel visore in «Fazioni / ratti / mezzi»; nel gioco non lo collega ancora nessuno.
  I pezzi riusabili: `mano_src/ruote.py` (la gomma aperta, i brandelli, la gomma schiacciata; `closed=False` toglie le facce nascoste di
  tasselli e bulloni, 52 triangoli a ruota, per i mezzi a molte ruote), `mano_src/brucia.py`
  (il colore per faccia e la piega del relitto), `mano_src/segni.py` (la mezzaluna). Gli script di confronto,
  per ogni mezzo: `ricalco_viste.py` (le viste ortogonali alla scala dei ritagli della tavola, scritti in
  `ricalco/<id>.toml`), `ricalco_sovrapponi.py` (il modello sulla tavola col contorno rosso), `viste_luce.py` (le
  viste libere e il tre quarti) e `ricalco_foglio.py` (il foglio affiancato), tutti con la stessa luce in ogni vista.

**Ratti del Deserto, unità nuove (passi 164-173, fase 25 «Ratti del Deserto · scafi e super specialisti», dal
2026-12-23)**, dalle schede approvate dal direttore ([ratti-nuove-unita.md](ratti-nuove-unita.md)), nell'ordine del
coordinatore. Grigio lamiera, rosa sulle superfici viste dall'alto, la mezzaluna nera (`fazioni.md` §3.5); nei prompt
nessun nome di film, gioco o modello esistente. La torretta automatica non ha passi: il suo modello è la torretta dei
Ratti che c'è già.
- Scafi da pilotare, tavole di costruzione per il ricalco ([procedura-veicoli.md](procedura-veicoli.md)), senza Meshy,
  con allegate la tavola del carro leggero e quella del rover dei Ratti: 164 mech bipede (busto che gira
  indipendente dalle gambe, un'arma principale per braccio, quattro attacchi vuoti per i moduli, ugelli dei Jump Jets), 165 hovertank d'assalto (rifatto il
  2026-12-23: massiccio come un carro pesante, sospeso, senza ruote né cingoli, due reattori dietro, il ponte vuoto perché
  la torretta giri tutta intorno), 166 carro modulare
  (otto ruote, tetto piatto perché la torretta giri tutta intorno, tre armi di cui una in tiro, il braccio robotico, la
  truppa dentro lo scafo).
- Super specialisti, due passi ciascuno: la tavola in Gemini, poi il GLB di Meshy del direttore, da cui parte il
  ricalco. 167-168 soldato in armatura potenziata (dal 2026-12-23 con una tavola sua, `m-esoscheletro`:
  una macchina aperta di 2,7 m con il pilota in piedi dentro; con `m-personaggio` Gemini vestiva il manichino e usciva una
  tuta sottile), 169-170
  operativo mimetico (cecchino tecnologico: cappuccio e mantellina a grandi pannelli in tre grigi, un oculare, poco rosa). Mani vuote come ogni personaggio:
  le loro armi hanno i loro passi. Corpo neutro, nessun sesso.
- 171 mitragliatore al plasma e 172 railgun di precisione, armi da mano a parte (`m-armifanti`); 173 drone
  esploratore (`m-oggetto`, 0,9 m, con il drone caduto in fondo).
Le voci sono in `catalogo.toml` (`ratti_mech`, `ratti_hovertank`, `ratti_carro_modulare`, `ratti_armatura`,
`ratti_mimetico`, `armafanti_ratti_plasma`, `armafanti_ratti_railgun`, `ratti_drone`), i passi in `prompts.py`
(`RATS_NEW_STEPS`).

**Armi da mano dell'Orda (dal 2026-12-21), passi 97-98, fase 15 «Orda · armi da mano»:** la lancia del predone
lanciafiamme e il mortaio del predone mortaista sono armi nuove (direttore: «Armi nuove»), non le nostre armi da scafo.
Un passo Gemini ciascuna, con la tavola delle nostre armi (stile e viste) e la tavola del predone che la porta (scala e
colori) allegate; niente Meshy: Claude le fa a mano in Blender con le loro prese, come le armi dei fanti (sezione 6.1).

Le armi dei soldati in Meshy vanno **senza texture**: i colori li dà la tavola, e il modello serve solo come forma
sotto la ritopologia a mano in Blender. I soldati tengono la texture del colore base, che separa pelle, stoffa e
stivali. Costo indicativo nell'app di Meshy (docs.meshy.ai, letto il 2026-12-19): circa 20-25 crediti per un
modello, 10 in più con la texture, remesh gratuito. In tutto circa 140-175 crediti per le 7 armi e 210-245 per i
7 soldati. Prima di spendere, l'Agent dice il costo esatto.

---

## 14. La prova pilota e l'ordine dei prossimi asset

**Pilota.** È la prima volta di ogni passo:
1. **Carro leggero:** scafo nudo con torretta, cannone 75 mm di serie montato (`scafo_leggero` + `arma_c75`),
   rodiggio del kit, parti che si muovono senza compenetrazioni.
2. **Fuciliere** (`soldato_fuciliere`): Meshy, scheletro, 18 clip, arma (`armafanti_fucile`).
3. **Righello del filtro**, per confermare B (sezione 2).

Prove richieste:
- foto con F12 acceso e spento in `production/qa/evidence/modelli-redesign/`;
- resoconto di `check_moto.py`;
- prova a blocchi.

**Ordine proposto dopo il pilota.** Prima ciò che si vede di più e che il giocatore comanda:
1. APC e MBT, con le armi di serie (cannoncino 25 mm, cannone 105 mm), senza Meshy (sezione 9).
2. Gli altri 6 mestieri nostri.
3. Le armi principali in vendita, sull'attacco standard (sezione 4.1): lanciagranate, lanciarazzi, lanciafiamme,
   railgun, laser, obice, lanciamissili (tutte già nel gioco).
4. I predoni a piedi (9) e il cane.
5. I mezzi dell'Orda (7): tavole di costruzione in Gemini e poi Blender a mano, senza Meshy. Passi dello Studio m99-m105,
   aperti tutti insieme il 2026-12-21.
6. I mezzi alleati (jeep, semicingolato, carro leggero, cacciacarri, camion): tavole di costruzione in Gemini con le tre tavole dei nostri scafi allegate, poi Blender a mano. Passi dello Studio m106-m110, aperti tutti insieme il 2026-12-21 (template m-mezzo v3). Il camion è solo un modello: nessuna unità alleata lo usa ancora.
7. Le scenografie (prima barile, fieno, cavallo di frisia, relitto d'auto: quelle già in gioco).
8. Civili e altre fazioni, quando il gioco li usa.

---

## 15. Da verificare e decisioni aperte

- **B = 18 cm** si conferma col righello in gioco (sezione 2).
- **Impostazioni di Meshy:** si verificano sul primo modello. La licenza dipende dal piano del direttore.
- **Corporatura dei soldati da Meshy:** per legarsi allo scheletro deve restare quella del manichino. Si scopre nel
  pilota se il manichino allegato basta.
- **Budget sulla UHD 770:** si misurano nella scena peggiore prima di chiudere la prima classe.
- **Colori di ruolo:** geniere acciaio chiaro contro medico bianco, da giudicare sulle foto.
- **Moduli:** non si vedono. Gli agganci restano nello scafo nel caso tornino.
- **Antenne:** sottili come una frusta non passano il filtro. Proposta: spesse 1 B, oppure una linea disegnata a parte
  dal gioco.
