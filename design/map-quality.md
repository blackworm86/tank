# Qualità tattica delle mappe: misura e valori di partenza

Fase 0 del riprogetto delle mappe (rapporto "Mappe semi procedurali alla XCOM 2", sezione "Metriche tattiche
calcolate in automatico"). Prima di cambiare il generatore si misura che cosa offre oggi. Ogni fase successiva
rifà la misura e la confronta con questi valori.

## Come si misura

- Codice: `src/world/quality.rs` (`measure`, `variety`, `report`, `sample`); regole della misura in
  `[quality]` di `config/game.toml`. La misura non cambia il gioco.
- Rapporto: `cargo test --profile fast --test tactical_quality -- --ignored --nocapture` (test ignorato, 50 semi; `QUALITY_SEEDS` ne cambia il numero). Stampa il rapporto in Markdown.
- Test: `tests/tactical_quality.rs`, su 8 mappe: raggiungibilità a piedi e per lo scafo, nessun edificio
  in acqua, pochi voxel sospesi, varietà fra mappe dello stesso bioma.
- I campioni (`quality::sample`): seme `1000 + k`, biomi, disposizioni, geografie e forme a turno; un settore
  di campagna con 1-3 campi, 0-3 relitti, le fazioni a turno e un settore su sei senza fazione. Lato 192 m,
  224 m nelle valli.

| N. | Metrica | Come la misuriamo |
|---|---|---|
| 1 | Raggiungibilità | flood fill dalla partenza all'uscita sulla griglia dei percorsi (1 m): a piedi con le regole del pathfinder (gradino 1 m, salto 3 m, acqua sotto 1,3 m); per lo scafo leggero con le regole del carro (gradino 1,5 m, acqua sotto 1,3 m, mezza larghezza 1,3 m di spazio libero) |
| 2 | Acqua pulita | celle di edifici con acqua sopra il suolo; fiumi, guadi, laghi, stagni contati |
| 3 | Copertura lungo la via | quota delle celle della via a piedi con una cella coperta (`cover_at`) entro una mossa (`move_m`, 6 m) |
| 4 | Percorsi disgiunti | flusso massimo a nodi disgiunti fra partenza e uscita, su celle da 24 m (`routes_m`) aperte allo scafo; tetto 8 |
| 5 | Strozzature | larghezza minima della via più larga per lo scafo (percorso maximin sulla distanza dagli ostacoli); strozzature sulle strade della mappa tattica (`tacmap`) |
| 6 | Terreno morto | quota della via a piedi che il difensore all'uscita (occhio a 1,7 m) non vede (bersaglio a 1,5 m) |
| 7 | Posti alti | posti di osservazione della mappa tattica; quelli che vedono almeno un quarto della via |
| 8 | Scafo nascosto | per scafo (leggero 1,3 m, APC 1,6 m, MBT 1,5 m da `armour.*.hull_height_m`): celle a 40-300 m dal difensore dove lo scafo sotto 0,4 m è nascosto e il cielo dello scafo si vede; una cella ogni 2 m |
| 9 | Caposaldo | anello a 6 m oltre la piazzola dell'uscita: archi raggiunti a piedi dalla partenza, e quota dell'anello raggiunta |
| 10 | Accesso ai piani | edifici abitabili, edifici a più piani, piani alti raggiunti (zero: non esistono scale) |
| 11 | Varietà | occupazione su celle da 8 m (acqua, edificio, strada, alberi, alto, piano); quota di celle diverse fra due mappe dello stesso bioma |
| 12 | Tempo di generazione | `gen_ms` del generatore |
| 13 | Copertura di squadra | non misurata: serve la tabella dei lavori sulle mappe successive (fase 6) |
| 14 | Posa valida | voxel costruiti senza appoggio (`floating`, come in `tests/map_layout.rs`); oggetti in acqua più profonda di un guado |
| 15 | Natura curva | quota dei pendii del terreno naturale, sfocato di 2 m, orientati entro 7,5° da un asse (e da un asse o da 45°); senza griglia 0,17 e 0,33 (la regola del direttore, sezione "Natura curva, opere geometriche") |

Le soglie non ci sono. La fase 8 le fissa dai playtest. Le regole della misura (6 m di mossa, occhio a 1,7 m,
celle da 24 m) sono nostre stime **[STIMA]**.

## Valori di partenza (5 dicembre 2026, `tank/main` 9b51fb0, 50 semi)

Il generatore è quello del porting. Profilo `fast`, una sola macchina.

### Che cosa dicono

1. **Raggiungibilità: 100 %.** Su tutti i 50 semi si arriva all'uscita a piedi e con lo scafo leggero.
2. **Acqua:** nessun edificio in acqua. In media 0,62 fiumi per mappa (un solo meandro, senza rami), 0,86 guadi,
   1,1 laghi, 7 stagni. La strada passa in media 94 celle sotto l'acqua, fino a 410.
3. **Copertura:** il 43 % della via a piedi ha copertura entro una mossa (dal 7 % al 68 %). Solo l'8 % delle
   celle asciutte ha copertura accanto. Le mappe con meno copertura sono campagne aperte e un fiume largo in
   città (semi 1027 e 1035).
4. **Percorsi disgiunti: 4-8, in media 6.** Le mappe sono aperte: lo scafo passa quasi ovunque e non ci sono
   corridoi. È il sintomo che la fase 1 (rete d'acqua) e la fase 2 (lotti) devono correggere.
5. **Strozzature:** la via più larga si stringe in media a 10,6 m (minimo 4 m). Sulle strade la mappa tattica
   trova 1-2 strozzature, la più stretta in media di 12 m.
6. **Terreno morto:** il 66 % della via è nascosto al difensore dell'uscita (dal 16 % al 94 %). Il rilievo e
   gli edifici nascondono molto; mancano però posti di tiro preparati.
7. **Posti alti:** sempre 5, perché la mappa tattica ne tiene al massimo 5 (`tac_overlooks`). In media 4
   vedono un quarto della via.
8. **Scafo nascosto:** 280 celle per il leggero, 357 per l'APC, 331 per l'MBT, con varianza enorme (da 1 a 1085).
   L'APC, più alto, trova più posti: la metrica conta il cielo dello scafo visibile, non il suo volume.
9. **Caposaldo: assente.** L'anello attorno all'uscita è raggiunto al 99 % (minimo 92 %), cioè un solo arco
   aperto tutto intorno. L'uscita non ha accessi da difendere. La fase 5 deve cambiarlo.
10. **Piani alti:** 18 edifici a più piani per mappa in media (fino a 86 in città), nessun piano alto raggiungibile.
11. **Varietà:** il 69-72 % delle celle da 8 m cambia classe fra due mappe dello stesso bioma (minimo 56 %).
    La rotazione casuale della cornice basta a dare mappe diverse. La varietà delle parti (sempre le stesse
    case e lo stesso forte) non si vede su questa griglia.
12. **Tempo:** 163 ms in media, fino a 294 ms, per mappe da 192-224 m.
14. **Posa:** 48 semi senza voxel sospesi. Il seme 1032 (città) ne ha 18 e il seme 1002 ne ha 6. Gli oggetti in
    acqua sono 0,06 per mappa.

### Sommario sui 50 semi

| N. | Metrica | Media | Mediana | Min | Max |
|---|---|---|---|---|---|
| 1 | raggiunta a piedi (quota) | 1.00 | 1.00 | 1.00 | 1.00 |
| 1 | raggiunta dallo scafo leggero (quota) | 1.00 | 1.00 | 1.00 | 1.00 |
| 1 | via a piedi (m) | 185.45 | 183.04 | 145.49 | 261.21 |
| 2 | celle di edifici in acqua | 0.00 | 0.00 | 0.00 | 0.00 |
| 2 | fiumi | 0.62 | 1.00 | 0.00 | 1.00 |
| 2 | guadi (punti sul fiume) | 0.86 | 1.00 | 0.00 | 2.00 |
| 2 | celle di strada sotto l'acqua | 93.94 | 81.00 | 0.00 | 410.00 |
| 2 | laghi | 1.14 | 0.00 | 0.00 | 3.00 |
| 2 | stagni | 7.10 | 3.00 | 0.00 | 23.00 |
| 3 | via con copertura a una mossa (quota) | 0.43 | 0.44 | 0.07 | 0.68 |
| 3 | celle asciutte con copertura (quota) | 0.08 | 0.07 | 0.03 | 0.15 |
| 4 | percorsi disgiunti per lo scafo | 6.00 | 6.00 | 4.00 | 8.00 |
| 5 | strozzatura della via più larga (m) | 10.59 | 11.31 | 4.00 | 18.14 |
| 5 | strozzature sulle strade (tacmap) | 1.86 | 2.00 | 1.00 | 2.00 |
| 5 | strozzatura più stretta sulle strade (m) | 11.82 | 12.00 | 7.00 | 21.00 |
| 6 | terreno morto sulla via (quota) | 0.66 | 0.71 | 0.16 | 0.94 |
| 7 | posti alti (tacmap) | 5.00 | 5.00 | 5.00 | 5.00 |
| 7 | posti alti che vedono la via | 3.96 | 4.00 | 2.00 | 5.00 |
| 8 | celle scafo nascosto, light | 279.26 | 270.00 | 1.00 | 834.00 |
| 8 | celle scafo nascosto, apc | 356.88 | 347.00 | 2.00 | 1085.00 |
| 8 | celle scafo nascosto, mbt | 331.18 | 326.00 | 2.00 | 988.00 |
| 9 | accessi al sito d'uscita (archi) | 1.00 | 1.00 | 1.00 | 1.00 |
| 9 | anello del sito raggiunto (quota) | 0.99 | 1.00 | 0.92 | 1.00 |
| 10 | edifici abitabili | 29.12 | 22.00 | 11.00 | 87.00 |
| 10 | edifici a più piani | 18.14 | 7.00 | 2.00 | 86.00 |
| 10 | piani alti raggiunti | 0.00 | 0.00 | 0.00 | 0.00 |
| 12 | tempo di generazione (ms) | 162.93 | 168.28 | 120.82 | 293.53 |
| 14 | voxel costruiti sospesi | 0.48 | 0.00 | 0.00 | 18.00 |
| 14 | oggetti in acqua | 0.06 | 0.00 | 0.00 | 2.00 |

| Bioma | Mappe | Varietà media | Min | Max |
|---|---|---|---|---|
| ash | 13 | 0.72 | 0.61 | 0.83 |
| desert | 13 | 0.70 | 0.60 | 0.78 |
| forest | 12 | 0.69 | 0.56 | 0.82 |
| ice | 12 | 0.71 | 0.57 | 0.81 |

Il dettaglio per seme è in fondo.

## Che cosa guardare nelle fasi seguenti

| Fase | Metriche che devono muoversi |
|---|---|
| 1. Acqua | 2 (più fiumi, con rami; guadi per scafo); 4 e 5 (l'acqua crea corridoi e strozzature) |
| 2. Lotti | 14 (nessun edificio ne tocca un altro, nessun voxel sospeso); 3 (fasce di copertura) |
| 3. Fusione | 11 (le parti variano, non solo la cornice) |
| 4. Fazioni | 9 e 10 per fazione; avamposti 0-2 |
| 5. Piani e caposaldi | 9 (2 o più accessi), 10 (piani alti raggiunti) |
| 6. Punti annotati | 7 (posti alti dichiarati dalla mappa e usati dall'IA) |

## Fase 1: rete d'acqua, guadi per scafo, ponti (5 dicembre 2026)

Che cosa è cambiato:

- **Affluenti** (`src/world/hydro.rs`): il terreno è riempito dagli sbocchi (bordo, fiume, laghi) per
  Priority-Flood; da lì si calcola dove scorre la pioggia e quanta terra drena per ogni cella. Le celle che drenano
  almeno 1800 m² (`stream_area`) sono canali. I corsi più lunghi si tracciano per primi, fino a 4 per mappa
  (`streams_max`), lunghi almeno 30 m e lontani 30 m dalla partenza e dall'uscita. La superficie scende lungo il
  corso e non sta mai sotto l'acqua che raggiunge. Larghezza e profondità crescono con la terra drenata, e lungo il
  corso ci sono tratti più bassi e più fondi: i tratti bassi sono i **guadi naturali**, registrati con la loro
  profondità. Valori in `data/base/rules/world.toml` (`stream_*`), nostre stime.
- **Guadi per scafo** (decisione 6 del direttore): sono dati della sessione degli scafi, `hull.<id>.deep_water_m`
  e `swims` in `data/base/upgrades.toml` (leggero 1,3 m, MBT 0,8 m, APC 1,3 m e poi nuota), già letti dalla guida
  (`src/systems/hull.rs`). La misura e gli attraversamenti li leggono da lì. Le penalità su fango e pendenza per scafo
  non ci sono ancora.
- **Attraversamenti** (`Relief::crossings`): i guadi del fiume, i tratti bassi degli affluenti e i ponti, ciascuno
  con la sua profondità. Ogni scafo sa quali può usare.
- **Ponti** (regola B8 riaperta, seconda versione: `design/bridge-rules.md`; `src/world/bridges.rs`): uno per fiume
  (`bridges_max`), fra 20 e 70 m da un guado (`bridge_ford_min`, `bridge_ford_max`): se il ponte salta resta il
  guado. Il tipo viene dalla luce, cioè l'acqua più 1 m per sponda (P1):
  - **legno** fino a 12 m: campate da 4 m su cavalletti di cinque pali con le croci, tavole di traverso, un tronco di
    bordo per lato, spalle a cassone;
  - **cemento** fino a 40 m: campate da 10 m su pile a due colonne con trave di testa, asfalto con la linea gialla,
    un giunto scuro a ogni pila, parapetti;
  - **ferro** oltre: pannelli da 6 m fra due travature alte 5 m, inclinate sul primo e sull'ultimo pannello, con
    traversi e X sopra la strada; oltre 60 m due travate su una pila in muratura.

  Il modulo non si stira mai (P2): il ponte è `ceil(luce / modulo)` moduli, e l'avanzo poggia sulle sponde. L'asse
  è una delle quattro direzioni (0°, 45°, 90°, 135°) e il fiume vi passa sotto in squadra entro 22,5° (P4). A 45° i
  pezzi sottili sono più grossi, così nessuno si spezza in voxel che si toccano solo per lo spigolo. L'impalcato sta
  1,5 / 3 / 2,5 m sopra l'acqua e almeno alla sponda più alta, al massimo `bridge_high` sopra la più bassa (P5); la
  sponda che sale oltre l'impalcato è tagliata. Da ogni testa parte un rettilineo d'accesso lungo almeno un modulo,
  in rampa alla pendenza delle strade, e una strada lo riporta alla rete su ogni sponda: la strada principale guada,
  quella del ponte passa sopra. Ogni modulo sull'acqua è una zona di crollo a sé ("ponte"), le parti sulle sponde
  sono le spalle ("spalla"). Il ponte non si posa dove l'impalcato toccherebbe una strada o dove le rampe la
  alzerebbero o abbasserebbero di più di un metro.

  Larghezza e tipo seguono la classe della strada (P3, `road_class` dello schema di mappa in `data/base/lands.toml`):
  pista 0 nel selvaggio, strada 1 in campagna e nei villaggi, statale 2 in città. Una pista su legno è larga 4,5 m;
  una statale non passa mai sul legno, quindi in città il ponte è di cemento anche sotto i 12 m, largo 9 m.

  Distruzione (P6, P8):
  - **Resistenza ai colpi:** i materiali di ogni ponte sono varianti dei loro con l'integrità moltiplicata per
    `bridge_tough_*` (legno 0,6, cemento 1,5, ferro 2,5; da fissare col playtest).
  - **Fuoco:** il legno del ponte brucia col fuoco che c'è già (incendiari, lanciafiamme, molotov, laser). Il fuoco
    passa di tavola in tavola da una campata all'altra, e la campata bruciata crolla. Nel test, un incendiario sulla
    prima campata di un ponte di tre le brucia e le fa cadere tutte in circa 130 s.
  - **Guado di macerie:** una campata rimasta con meno del 40 % dei suoi voxel (`bridge_down`) è giù. Il gioco la
    controlla ogni secondo e riempie il letto sotto di lei di macerie fino a 0,6 m sotto l'acqua (`bridge_rubble`,
    portato da 1 a 0,6 come i guadi stradali, così lo passa anche l'MBT).

  Non ancora: il ferro (i fiumi delle mappe da 192 m sono larghi 10-20 m, quindi escono legno e cemento; il ferro
  verrà con le mappe grandi) con la sua travata che cade per pannello, la fazione e l'usura (P7), e la strada
  principale che passa sul ponte invece di guadare.
- **Correzioni lungo la strada:** l'acqua sopra una strada non supera la profondità di guado (`ford_depth`, 0,6 m),
  come uno sbarramento sull'affluente; un edificio spianato non resta in acqua; avamposti e campi stanno a 24 e 16
  celle dagli affluenti, perché le strade rispianano la loro piazzola.

Misura sui 50 semi, prima e dopo:

| N. | Metrica | Fase 0 | Fase 1 |
|---|---|---|---|
| 1 | raggiunta a piedi / dallo scafo leggero / APC / MBT | 1,00 | 1,00 / 1,00 / 1,00 / 1,00 |
| 2 | celle di edifici in acqua | 0 | 0 |
| 2 | affluenti per mappa | 0 | 1,70 (0-4) |
| 2 | letto degli affluenti con acqua | – | 0,97 (min 0,56) |
| 2 | ponti per mappa | 0 | 0,60 (su 0,62 fiumi) |
| 2 | attraversamenti: tutti / utili al leggero / APC / MBT | 0,86 | 3,74 / 2,12 / 3,74 / 1,48 |
| 3 | via con copertura a una mossa | 0,43 | 0,42 |
| 4 | percorsi disgiunti per lo scafo | 6,00 | 5,96 |
| 5 | strozzatura della via più larga (m) | 10,59 | 10,13 |
| 6 | terreno morto sulla via | 0,66 | 0,66 |
| 12 | tempo di generazione (ms) | 163 | 153 |
| 14 | voxel costruiti sospesi | 0,48 | 0,16 |

Che cosa dicono: gli affluenti ci sono e hanno acqua. L'APC passa ovunque (nuota), il leggero ha 2,1
attraversamenti su 3,7 e l'MBT 1,5 (i guadi stradali da 0,6 m e i ponti); tutti arrivano comunque all'uscita. Ma i percorsi disgiunti non calano: su mappe da 192 m gli affluenti nascono a metà mappa e lo scafo
li aggira dalla sorgente. Per avere corridoi servono i lotti con le fasce (fase 2) o affluenti più lunghi su mappe
più grandi (le mappe di 600-1000 m, decisione 1). Il tempo è sceso per il rumore della macchina, non per il codice.

Sul fiume largo (geografia "fiume") il ponte trova posto in un caso su tre circa: con due guadi e la strada che
guada a sua volta restano pochi tratti fra 20 e 70 m da un guado lontani dalle strade e dai siti. Sugli altri fiumi
quasi sempre.

Prove a schermo in `production/qa/evidence/`:
- `mappe-fase1-ponte.png`: cemento a 0°, foresta, fiume, seme 3;
- `mappe-fase1-ponte-45.png`: cemento a 45°, deserto, fiume, seme 6;
- `mappe-fase1-ponte-legno.png`: legno a 0°, deserto, creste, seme 9;
- `mappe-fase1-ponte-legno-45.png`: legno a 45°, foresta, colline, seme 10;
- `mappe-fase1-fiume-ponte-alto.png`: la mappa del seme 6 dall'alto;
- `mappe-fase1-ponte-crollato.png`: la campata di mezzo del seme 3 tolta (`sito:ponte!`), la vicina che crolla in
  polvere e le macerie grigie sotto il pelo dell'acqua;
- `mappe-fase1-affluente.png`: un affluente in collina, seme 3.

Primo piano con `RUSTLINE_CLOSEUPS="sito:ponte,sito:affluente"` nella corsa `--map`. L'elenco dei ponti per seme
lo stampa `cargo test --profile fast --test water_network -- --ignored --nocapture`.

## Fase 2: lotti con le fasce (5 dicembre 2026)

Che cosa è cambiato (`src/world/lots.rs`):

- Fuori città il terreno è diviso in lotti di 24 m (`lot_m`) con una fascia di 2 m (`lot_gap`) fra un lotto e
  l'altro, dove non si costruisce. Ogni blocco prende un lotto, due affiancati o quattro in quadrato: 24, 24×48 e
  48×48 m, le taglie di XCOM 2. L'interno di un lotto è 22 m, quello di due è 46 m.
- `find_area` cerca dentro i gruppi di lotti liberi e prende quello che usa: fattorie, villaggi, insediamenti,
  capanne, distributore e zona industriale. Il villaggio prende un quadrato di quattro lotti, con la piazza in mezzo e
  le case dentro.
- Le rovine e il bunker del posto di blocco stanno dentro l'interno di un lotto, senza prenderlo.
- I lotti sotto le piazzole dei siti sono presi prima. La città tiene la sua griglia di isolati e strade.
- Il test `tests/lots.rs` controlla che nessun edificio ne tocchi un altro su tutti i tipi di mappa, e che fuori
  città ogni edificio stia dentro i suoi lotti e mai su una fascia.

Prima dei lotti gli edifici non si toccavano già (minimo 1 m in città fra le case a schiera, 3 m altrove), ma erano
sparsi a caso. Ora i blocchi stanno su una griglia. Edifici per mappa sui 50 semi: 27,7 (prima 28,2). In campagna e
nel selvaggio i numeri restano quasi uguali; i villaggi perdono una o due case, che ora devono stare nel quadrato da
48 m.

| N. | Metrica | Fase 1 | Fase 2 |
|---|---|---|---|
| 1 | raggiunta a piedi | 1,00 | 1,00 |
| 3 | via con copertura a una mossa | 0,42 | 0,41 |
| 4 | percorsi disgiunti per lo scafo | 5,96 | 6,04 |
| 5 | strozzatura della via più larga (m) | 10,13 | 10,60 |
| 6 | terreno morto sulla via | 0,66 | 0,67 |
| 10 | edifici abitabili | 28,2 | 27,7 |
| 12 | tempo di generazione (ms) | 153 | 151 |
| 14 | voxel costruiti sospesi | 0,16 | 0,46 |

I voxel sospesi vengono da due marciapiedi di città (semi 1000 e 1049), un difetto della griglia della città che c'era
già nel seme 1000; i lotti non toccano la città.

Prove a schermo: `production/qa/evidence/mappe-fase2-campagna-alto.png` (foresta, colline, campagna, seme 5) e
`mappe-fase2-villaggi-alto.png` (deserto, altipiano, villaggi, seme 7).

## Natura curva, opere geometriche (5 dicembre 2026)

La regola del direttore, per ogni fase: "La natura è curva e morbida; quello che resta dell'uomo ricorda strutture
geometriche e dure, anche se rovinate, vecchie e distrutte." Il terreno naturale (rilievo, fiumi, ruscelli, rive,
pendii, bordi dei campi selvatici) non ha rettilinei, angoli retti o bordi allineati alla griglia; le opere (edifici,
muri, strade asfaltate, ponti, recinti, campi arati, fortificazioni) restano geometriche. Dove si toccano, la natura
si riprende i bordi.

Misura automatica, metrica 15 (`src/world/quality.rs`, `straightness`): sul terreno dove non c'è niente di costruito
(fuori da strade, edifici, interni dei lotti, piazzole dei siti e ponti) le quote sono sfocate di 2 m (due passate),
poi si conta la quota di pendii orientati entro 7,5° da un asse, e da un asse o da 45°. Un terreno senza griglia dà
0,17 e 0,33; i gradini da 1 m dei voxel, senza la sfocatura, alzano la prima oltre 0,30. Il test
`tests/natural_ground.rs` tiene ogni mappa del campione sotto 0,30 e 0,42, e la media sotto 0,22.

Che cosa è cambiato:

- **Fiume:** curva ogni 220 m lungo il corso con 14 m di ampiezza (`river_bend`, `river_bend_len` in
  `data/base/rules/world.toml`); quello del JS curvava ogni 330 m circa e su una mappa di 192 m se ne vedeva mezza
  curva, un rettilineo. La mappa di prova P1 tiene il fiume del JS (`[relief]` in config/game.toml, `river_bend_len_m =
  0`). Le anse non si avvicinano alla partenza e all'uscita più del corso dritto, né più di 45 m: una piazzola alta
  con un guado accanto chiedeva una diga o una parete (sul seme 1011 l'uscita restava irraggiungibile per lo scafo).
  I ponti restano tanti quanti prima: 0,60 per mappa.
- **Ruscelli:** il percorso da cella a cella è lisciato su 4 celle per lato e ondeggia di 4 m ogni 30 m
  (`stream_smooth`, `stream_meander`, `stream_meander_len`): niente più tratti dritti e diagonali a 45° della griglia.
- **Pendii intorno alle opere:** il pendio che raccorda un terreno spianato (`level_ground`, fuori città) e quello
  delle piazzole dei siti hanno angoli arrotondati e larghezza che varia col rumore; la piazzola e il terreno
  spianato restano quadrati.
- **Rive e letti del fiume rimessi a posto:** con anse più ampie si vedevano difetti che c'erano già. Il bordo di un
  lago alzava il letto del fiume (fino a 9,8 m con l'acqua a 4,4); il pendio di una piazzola, il pavimento della regola
  M4b lungo una strada che scende al guado e le spalle della strada riempivano il fiume; una piazzola poteva stare sopra
  il fiume (la sua linea a 12 m dal centro, l'angolo della piazzola a 24 m); le rampe dei ponti e le strade di
  collegamento scavavano le rive asciutte sotto il livello dell'acqua, aprendo guadi profondi 2,7 m. Ora niente
  riempie il letto del fiume e niente scava una riva sotto il pelo dell'acqua; le piazzole controllano le celle vere.
  Il pavimento della M4b che scende da una piazzola si ferma sotto il guado più 1 m ogni due celle, la pendenza che la
  strada tiene; i ruscelli restano come prima, con la briglia sul guado della strada.
  Il test `the_rivers_bends_keep_their_bed_under_the_water_and_no_lakes_rim_fills_one` (tests/water_network.rs)
  falliva prima delle correzioni.

I rettangoli rossi che si vedono dall'alto in campagna sono campi arati: opere, quindi geometrici.

| N. | Metrica | Fase 2 | Natura curva |
|---|---|---|---|
| 1 | raggiunta a piedi | 1,00 | 1,00 |
| 2 | ponti per mappa | 0,60 | 0,60 |
| 1 | raggiunta dallo scafo leggero | 1,00 | 1,00 |
| 3 | via con copertura a una mossa | 0,41 | 0,39 |
| 4 | percorsi disgiunti per lo scafo | 6,04 | 6,06 |
| 5 | strozzatura della via più larga (m) | 10,60 | 10,56 |
| 6 | terreno morto sulla via | 0,67 | 0,66 |
| 10 | edifici abitabili | 27,7 | 26,6 |
| 12 | tempo di generazione (ms) | 151 | 160 |
| 14 | voxel costruiti sospesi | 0,46 | 0,54 |
| 15 | pendii naturali in asse / in asse o a 45° | - | 0,18 / 0,34 |

I voxel sospesi sono tutti nei marciapiedi della città (semi 1000, 1017, 1048), il difetto della griglia della città
già annotato in fase 2; il tempo sale per il rumore della macchina e per la verifica delle anse.

Prove a schermo: `production/qa/evidence/mappe-natura-curva-colline-alto.png` (foresta, colline, campagna, seme 5) e
`mappe-natura-curva-fiume-alto.png` (deserto, fiume largo, campagna, seme 6), senza nebbia, dall'alto.

## Regole del territorio v3, fase 0: le verifiche T11 (5 dicembre 2026)

Il direttore ha bocciato le mappe; le regole nuove sono `design/terrain-rules.md` (T1-T12). Questa fase aggiunge al
banco di misura le verifiche T11 (`src/world/checks.rs`) e misura lo stato attuale su 50 semi. **Il gioco non
cambia:** edifici, ponti, voxel sospesi e metrica 15 danno gli stessi valori di prima. L'unico ritocco al generatore
è che le strade dei ponti ora vengono registrate (`Roads::branches`) invece di essere scartate.

Le verifiche restituiscono osservazioni, non verdetti. Le regole che leggono, come le pendenze per classe, il guado
sull'asse e il tetto delle rive, stanno in `[quality]` di `config/game.toml`.

| Regola | Che cosa si osserva | Media | Min | Max | Mappe con almeno uno |
|---|---|---|---|---|---|
| T5 | tratti di strada in acqua | 1,12 | 0 | 4 | |
| T5 | ... con il solo guado scavato dalla strada (niente ponte, niente guado dichiarato entro 2 m) | 0,90 | 0 | 3 | 34 su 50 |
| T5 | ... celle di quei tratti | 52 | 0 | 212 | |
| T5 | tratti del tronco in acqua senza ponte | 0,58 | 0 | 2 | 28 su 50 |
| T4 | strade che finiscono nel nulla (capi e teste di ponte) | 1,18 | 0 | 2 | 30 su 50 |
| T4 | luoghi fuori dalla rete della partenza (su 2,98 per mappa) | 1,56 | 0 | 3 | 46 su 50 |
| T4 | metri del tronco sopra l'8 % (misurati su 4 m) | 75 | 15 | 155 | 50 su 50 |
| T4 | pendenza massima del tronco | 0,51 | 0,12 | 2,24 | |
| T4 | tratto più lungo sopra il 6 % (m) | 22 | 8 | 40 | |
| T5 | ponti fuori dall'asse di una strada (su 0,60 ponti per mappa) | 0,60 | 0 | 1 | 30 su 50 |
| T5 | strade laterali che toccano un ponte | 0,04 | 0 | 2 | 1 su 50 |
| T3 | celle di riva naturale sopra il 20 % (quota) | 0,60 | 0 | 1 | |
| T3 | pendenza delle rive, 95° percentile | 1,42 | 0 | 2,69 | |
| T1 | conche chiuse non dichiarate (oltre 0,25 m, 4 celle) | 12,3 | 0 | 37 | 49 su 50 |
| T1 | conca più profonda (m) | 3,95 | 0 | 6,67 | |
| T1 | conche vicino a ponte / sito / edificio / strada / natura | 1,4 / 1,1 / 1,8 / 0,5 / 7,5 | | | |

Che cosa dicono:
- **Nessuna mappa passa tutte le verifiche.** Il tasso di scarto, con soglia zero, è 1,00.
- **Ponti:**
  - in 29 dei 30 ponti la strada di ritorno alla rete (`roads::branch`) è lunga una cella: la cella di strada più
    vicina che trova è la rampa del ponte stesso;
  - il ponte e le sue rampe restano un'isola, da cui vengono le due teste di ponte contate fra le strade nel nulla;
  - nessun ponte sta sull'asse di una strada: la strada principale attraversa al guado (T5).
- **Strade:**
  - il tronco non salta mai un tratto su questi semi;
  - le strade nel nulla sono solo le teste dei ponti;
  - i luoghi fuori rete sono i campi: la strada passa a `road_camp_gap` = 18 m dalla piazzola (iterazione 148), una
    sosta che T4 vuole trasformare in accesso vero.
- **Pendenze:**
  - il tronco supera l'8 % per 75 m in media, con pendenze massime del 50 %: è la discesa nei guadi;
  - le rive naturali superano il 20 % sul 60 % delle celle, con il 95° percentile al 142 %: sono gli argini a canyon
    visti dal direttore.
- **Conche:**
  - 12 per mappa, quasi tutte riempite d'acqua come stagni dal passo delle conche (`basins::fill`);
  - quelle vicino a ponti, siti ed edifici sono le conche quadrate delle rampe e delle piazzole.
- **Tipi di mappa (T2):** i tipi non ci sono ancora. L'acqua dei 50 semi è: fiume 31, laghi 9, ruscelli 9, nessuna 1.

Il rapporto intero lo stampa `cargo test --profile fast --test tactical_quality -- --ignored --nocapture`. Le
sezioni sono:
- T11 per ogni verifica;
- la quota di mappe con osservazioni;
- l'acqua per tipo;
- una tabella per seme con la prima cella di ogni osservazione.

### Il set fisso di approvazione (T12)

Sono sempre gli stessi tre semi:
- s1 foresta, campagna, fiume largo, valle, seme 3;
- s2 deserto, villaggi, colline, aperta, seme 10;
- s3 ghiaccio, villaggi, altipiani, conca, seme 8.

Il set si produce così:
1. Mettere `fog = 0` in `data/base/rules/sight.toml` solo per la foto.
2. Lanciare, per ognuno dei tre semi:

   ```
   RUSTLINE_NO_UI=1 RUSTLINE_CLOSEUPS="t12:alto,t12:attraversamento,t12:abitato,t12:pendio,t12:guado" cargo run --features dev -- --map <cartella> --biome forest --layout rural --geo river --shape valley --seed 3
   ```

   (s2: `--biome desert --layout villages --geo hills --shape open --seed 10`; s3: `--biome ice --layout villages
   --geo plateau --shape basin --seed 8`)
3. Rimettere la nebbia con `git checkout data/base/rules/sight.toml`.

Le inquadrature (`src/presentation/map_view.rs`):
- `t12:alto` è la mappa intera vista a piombo;
- le altre sono alla distanza e con l'obiettivo con cui parte la telecamera di gioco (`[camera] start_dist_m`,
  `start_yaw_deg`, `fov_deg`):
  - l'attraversamento è il primo ponte, altrimenti il guado di strada più vicino al centro;
  - il luogo abitato è l'insediamento, altrimenti il gruppo di edifici più fitto;
  - il pendio è il pendio naturale più ripido.
- `RUSTLINE_NO_UI=1` toglie l'interfaccia e i gizmo.

Le foto della fase 0, cioè lo stato di partenza, sono `production/qa/evidence/t12-fase0-s{1,2,3}-{alto,
attraversamento,abitato,pendio}.png`.

## Regole del territorio v3, fase 1: il tipo di mappa (5 dicembre 2026)

Che cosa è cambiato (T2; `src/world/geography.rs` `pick_type`, `preset`; i dati in `data/base/lands.toml`):

- Il tipo di mappa (`maptype.<id>`) si sceglie per primo. Viene prima della geografia, se il pick non la nomina,
  e di tutto il resto. I tipi sono sei:
  - valle con un tratto di fiume;
  - pianura con un fiume lento;
  - pianura con una rete di canali;
  - collina;
  - città in rovina;
  - senza acqua.
- Il tipo è quello nominato (`--type <id>`). Altrimenti si estrae fra i tipi che stanno con la disposizione, le
  geografie e la forma già scelte, ciascuno col suo peso; il peso si moltiplica per `faction_k` quando la fazione del
  settore è fra le sue.
- Il tipo decide l'acqua: probabilità e larghezza del fiume, quanto scende, laghi, stagni, quanti ruscelli. Decide
  anche il rilievo: montagne e ondulazione massima della pianura. La geografia fiume ha sempre il suo fiume.
- **Non ancora:**
  - i canali del tipo «pianura con canali» li disegna la fase 4 (T3): per ora quella pianura è senza acqua;
  - la tappa della campagna non entra ancora nella scelta, perché il numero del settore non arriva al `MapPick`
    (`src/campaign/mod.rs` `sector_pick` e `region.rs`, fuori dall'area delle mappe).
- **Due difetti vecchi emersi con le mappe nuove:**
  - il marciapiede della città stava alla quota intera della cella e restava sospeso dove il terreno a voxel scende;
    ora ha sotto un riempimento di cemento fino al terreno (`kit::sidewalk`);
  - un ciuffo d'erba spostato dentro la sua cella poteva finire in acqua; ora non si posa (`decor::scatter`).
- Il campione del rapporto non nomina più la geografia: la sceglie il tipo.

T11 sui 50 semi, fase 0 → fase 1:

| Verifica | Fase 0 | Fase 1 |
|---|---|---|
| tipi di mappa usciti | - | 6 su 6 (senza acqua 8, collina 10, canali 5, fiume lento 2, città 14, valle 11) |
| fiumi per mappa | 0,62 | 0,52 |
| laghi / stagni / ruscelli per mappa | 1,14 / 6,36 / 1,60 | 0,38 / 2,34 / 0,62 |
| mappe senza fiume né laghi | 10 | 18 |
| tratti di strada in acqua senza ponte né guado dichiarato (mappe) | 0,90 (34) | 0,54 (26) |
| tronco in acqua senza ponte (mappe) | 0,58 (28) | 0,50 (23) |
| strade che finiscono nel nulla (mappe) | 1,18 (30) | 1,00 (25) |
| luoghi fuori dalla rete | 1,56 | 1,64 |
| metri del tronco sopra l'8 % | 75 | 72 |
| ponti fuori dall'asse di una strada | 0,60 su 0,60 | 0,50 su 0,50 |
| rive naturali sopra il 20 % (95° percentile) | 0,60 (1,42) | 0,50 (1,08) |
| conche chiuse non dichiarate (celle) | 12,3 (1647) | 12,2 (2412) |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 |
| edifici abitabili | 26,6 | 29,4 |
| voxel costruiti sospesi | 0,54 | 0,64 |
| metrica 15 (in asse / in asse o a 45°) | 0,18 / 0,34 | 0,17 / 0,34 |

Che cosa dicono:
- l'acqua non è più dappertutto;
- le osservazioni su strade in acqua, ponti e rive calano solo perché c'è meno acqua: le loro regole sono delle
  fasi 4-7;
- le celle delle conche crescono, perché i tipi senza stagni lasciano asciutte le conche che prima diventavano
  stagni; le riempirà la fase 3 (Priority-Flood).

Il set T12 della fase 1 è in `production/qa/evidence/t12-fase1-s{1,2,3}-*.png`, con gli stessi comandi della fase 0:
- s1 è valle con fiume;
- s2 è valle con fiume fra le colline;
- s3 è senza acqua: non ha nessun attraversamento, e la sua foto ripiega sulla vista dall'angolo di partenza.

## Regole del territorio v3, fase 2: il rilievo, pareti naturali (5 dicembre 2026)

Il direttore, sulla foto dall'alto di s3 della fase 1: l'anello di scarpate intorno alla conca era una corona quasi
circolare e regolare, e andava reso naturale, senza forma geometrica leggibile dall'alto (T1.2).

Che cosa è cambiato (`src/world/geography.rs` `Shape::wall`, `Walls`; `src/world/relief.rs`; i numeri in
`data/base/rules/world.toml`):
- **La spinta.** Prima di tracciare la linea della parete, il punto viene spostato da un rumore ampio: fino a
  `wall_warp` = 14 m, a macchie di `wall_warp_scale` = 70 m.
- **La conca.** Il raggio medio è `basin_radius` = 0,44 del lato (nel JS era 0,47, fisso nel codice). Varia di
  `wall_radius_vary` = 0,25 in due modi:
  - un rumore largo che gira sul cerchio e si richiude su se stesso;
  - due lobi larghi, tre e cinque al giro, con la fase del seme e più deboli del rumore, così nessun seme esce tondo.

  Prima c'erano piccole gobbe fitte su un cerchio, che l'occhio non vede.
- **La valle.** La mezza larghezza si gonfia e si stringe su un'onda di 90 m, diversa sui due lati, oltre a quella
  di 30 m che c'era già.
- **Il piede della parete.** È largo da `wall_rim_min` = 6 a `wall_rim_max` = 22 m lungo il bordo; prima era fisso a
  7 m.
- **La cima.** Sale e scende di `wall_height_vary` = 6 m a macchie larghe, oltre alle piccole di prima.
- **La nuova osservazione** (T11, `checks::rim`, `checks::rim_stray`): il bordo interno della parete, misurato con 180
  raggi dal centro nella conca e ogni 4 m sui due lati nella valle, smussato su 6 vicini per parte. Quanto si scosta
  dal cerchio (o dalle rette) che meglio lo seguono, diviso il raggio (o la mezza larghezza): 0 è una figura che
  l'occhio legge dall'alto. Il test `a_basins_rim_is_no_circle_seen_from_above` lo lega su otto semi: almeno 0,04, e
  almeno dieci volte il cerchio fatto con la spinta e i rigonfiamenti a zero.

T11 sui 50 semi, fase 0 → fase 1 → fase 2:

| Verifica | Fase 0 | Fase 1 | Fase 2 |
|---|---|---|---|
| conca: scarto del bordo dal cerchio (minimo) | - | 0,026 (0,021) | 0,068 (0,045) |
| valle: scarto del bordo dalle rette (minimo) | - | 0,031 (0,005) | 0,064 (0,044) |
| conca: quota del bordo oltre la mappa | - | 0,06 | 0,13 |
| conche chiuse non dichiarate (celle) | 12,3 (1647) | 12,2 (2412) | 8,8 (1701) |
| ... nella natura | 7,5 | 7,8 | 4,6 |
| tratti di strada in acqua senza ponte né guado dichiarato (mappe) | 0,90 (34) | 0,54 (26) | 0,66 (27) |
| tronco in acqua senza ponte (mappe) | 0,58 (28) | 0,50 (23) | 0,60 (27) |
| strade che finiscono nel nulla (mappe) | 1,18 (30) | 1,00 (25) | 1,04 (26) |
| luoghi fuori dalla rete | 1,56 | 1,64 | 1,68 |
| metri del tronco sopra l'8 % | 75 | 72 | 71 |
| ponti fuori dall'asse di una strada | 0,60 su 0,60 | 0,50 su 0,50 | 0,52 su 0,52 |
| rive naturali sopra il 20 % (95° percentile) | 0,60 (1,42) | 0,50 (1,08) | 0,50 (1,06) |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 | 1,00 |
| edifici abitabili | 26,6 | 29,4 | 29,8 |
| voxel costruiti sospesi | 0,54 | 0,64 | 0,64 |
| metrica 15 (in asse / in asse o a 45°) | 0,18 / 0,34 | 0,17 / 0,34 | 0,18 / 0,34 |

Che cosa dicono:
- lo scarto del bordo dalla figura semplice raddoppia, e la mappa più regolare della fase 2 è più irregolare della
  media della fase 1;
- le conche chiuse calano di un quarto: il piede fisso a 7 m e il gradino del terrazzo lungo la corona chiudevano
  conche nella natura ai piedi della parete;
- la conca si apre più spesso oltre il bordo della mappa (0,13 dei raggi), sui lati più vicini al centro: è una
  sella, non un muro tagliato;
- strade in acqua e ponti si muovono di poco perché le strade seguono il terreno nuovo; le loro regole sono delle
  fasi 4-7.

Il set T12 della fase 2 è in `production/qa/evidence/t12-fase2-s{1,2,3}-*.png`, con gli stessi comandi:
- s3 (conca), vista dall'alto: la corona ha lobi, baie e uno sperone, e si apre a destra;
- s1 (valle): le due pareti non corrono più parallele;
- s2 è una mappa aperta, senza pareti: non cambia.

## Regole del territorio v3, fase 2b: terrazze e scarpate naturali (5 dicembre 2026)

Il coordinatore, su `t12-fase2-s1-pendio.png`: i ripiani rossi a strati avevano pareti verticali a gradoni con i bordi
dritti, e si leggevano come scavi fatti dall'uomo. Servivano:
- un bordo deformato dal rumore;
- una parete che scende in pendenza, con un raccordo morbido al piede;
- dove la roccia è ripida, una falesia corta e irregolare, non un gradone lungo e dritto.

Che cosa è cambiato (`src/world/relief.rs` `terraces`, `faces`; `src/world/geography.rs` `GeoShape::raise`; i numeri
in `[relief]` di `config/game.toml` e in `data/base/rules/world.toml`):
- **Il bordo.** Le soglie di ogni terrazza sono spinte in su e in giù da un rumore a due misure: `terrace_edge_warp_m`
  = 2 m di quota, a macchie di `terrace_edge_scale_m` = 26 m e di un terzo. Così nessun bordo segue una curva di
  livello del terreno sotto, né il tratto dritto di una parete.
- **La parete** (`faces`). Scende al massimo di `terrace_face` = 1 m per metro (45°). Un salto più ripido si divide a
  metà: la cima arretra e il piede cresce, finché non ne resta.
- **Le falesie.** Arrivano a `terrace_cliff_face` = 2,6 m per metro solo dove un rumore fine supera
  `terrace_cliff_k` = 0,64: chiazze corte e irregolari, circa una faccia su otto.
- **Il piede.** Viene riempito a metà verso i vicini (`terrace_toe` = 0,5), due volte: un raccordo morbido.
- **La banda della mesa** (nei deserti). Prima erano due gradoni lunghi e paralleli; ora:
  - ha il bordo spinto fino a `mesa_warp_m` = 24 m;
  - la mezza larghezza va da 11 m ± `mesa_vary_m` = 10 m;
  - la cima sale e scende fino a interrompersi.
- **Le creste.** La linea di cresta piega in curve larghe fino a `ridge_bend` = 20 m. Ogni fianco si allarga per conto
  suo di `ridge_flank_vary` = 3 m, così i due fianchi non corrono paralleli. `block`, che tiene i siti lontani dalle
  creste, segue la stessa curva.
- **La nuova osservazione** (T11, `checks::scarps`). Le scarpate naturali sono le celle asciutte che salgono almeno del
  60 % su 4 m. Ne restano fuori le opere (strade, siti, edifici, ponti) e le rive entro `bank_m` + 4 m dall'acqua, che
  sono di T3. Per ognuna si conta se:
  - guarda lungo un asse della griglia entro 6° (a caso 0,13);
  - sta su un bordo rettilineo, cioè le scarpate entro 5 m guardano tutte dalla stessa parte entro 4°;
  - è a piombo, cioè scende più di 2 m in un metro.
- **Il test** `a_terraces_face_is_a_slope_with_short_cliffs_not_a_plumb_wall` lo lega: nessun salto oltre quello
  delle falesie, e meno del 3 % delle coppie di celle più ripide della faccia.

T11 sui 50 semi, fase 2 → fase 2b:

| Verifica | Fase 2 | Fase 2b |
|---|---|---|
| scarpate naturali, celle per mappa | 4424 | 4930 |
| ... a piombo, oltre 2 m in un metro | 0,30 | 0,04 |
| ... col bordo in asse con la griglia (a caso 0,13) | 0,19 | 0,16 |
| ... col bordo rettilineo | 0,04 | 0,05 |
| conche chiuse non dichiarate (nella natura) | 8,8 (4,6) | 10,8 (5,4) |
| tronco in acqua senza ponte (mappe) | 0,60 (27) | 0,58 (28) |
| strade che finiscono nel nulla | 1,04 | 1,04 |
| metri del tronco sopra l'8 % | 71 | 75 |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 |
| edifici abitabili | 29,8 | 29,3 |
| voxel costruiti sospesi | 0,64 | 0,70 |
| metrica 15 (in asse / in asse o a 45°) | 0,18 / 0,34 | 0,18 / 0,34 |

Che cosa dicono:
- **Le pareti a piombo** passano da tre scarpate su dieci a quattro su cento: restano quasi solo le falesie a chiazze.
- **I bordi in asse** si avvicinano al caso.
- **I bordi rettilinei su 5 m** restano pochi come prima. Su quella misura le facce in pendenza sono piani larghi, e
  la spinta più forte provata (3,5 m a macchie di 20 m) li portava a 0,02. Però faceva fallire quattro test, perché
  un pilone e una casa di mattoni non trovavano più posto, e toglieva case abitabili: resta a 2 m.
- **Le conche nella natura** crescono un poco, perché il bordo spinto chiude qualche avvallamento sui ripiani. Le
  riempirà la fase 3 (Priority-Flood).
- **Le lunghe scarpate parallele ai fiumi**, a 15-20 m dall'acqua, sono i fianchi della valle del fiume: le riscrive la
  fase 4 con il profilo del fiume.

Il set T12 della fase 2b è in `production/qa/evidence/t12-fase2b-s{1,2,3}-*.png`, con gli stessi comandi:
- s3, pendio: le terrazze scendono in pendenza con bordi irregolari e qualche falesia corta;
- s1, pendio: la vista cade sulla riva del fiume e sul taglio della strada del ponte, che restano alle fasi 4 e 7.

## Regole del territorio v3, fase 3: conche e drenaggio (5 dicembre 2026)

T1, fase 3: si riempiono le conche chiuse (Priority-Flood) e restano solo i laghi dichiarati.

Che cosa è cambiato (`src/world/drain.rs`, chiamato da `generate_map_staged` subito dopo il rilievo, prima di siti e
strade; i numeri in `data/base/rules/world.toml`):
- **Il flood.** La terra si allaga dalle sue uscite, la più bassa per prima (Priority-Flood, Barnes 2014). Le uscite
  sono il bordo della mappa, il fiume, i ruscelli e i laghi. Una cella che il flood raggiunge più in basso dell'acqua
  intorno sta in una conca chiusa.
- **Gli stagni.** Se il tipo di mappa li tiene (T2), le conche più larghe diventano stagni dichiarati, al massimo
  `pond_max` (le stesse regole di prima: da 16 a `pond_max_cells` celle, profonde almeno 1 m). Non sono mai più
  profondi di `pond_depth_m`: il fondo si alza fin lì.
- **Le conche poco profonde** (fino a `drain_fill_max` = 2 m) si riempiono di terra fino al labbro, con una caduta di
  `drain_eps` = 2 mm a metro verso l'uscita (Priority-Flood+ε), così la pioggia scorre via.
- **Le conche più profonde** si riempiono fino a `drain_breach` = 3 m sotto il labbro. Poi si taglia una gola
  attraverso il labbro, lungo la via d'uscita del flood, con i fianchi a `drain_notch_side` = 1 m a metro: un varco
  che un ruscello avrebbe scavato, non un lago di terra.
- **Le opere dopo.** Strade, siti, piazzole e ponti arrivano dopo e lasciano le loro conche a `basins` e alle loro
  fasi (T8).
- **I test** `drain::tests` legano i tre casi: una conca bassa si riempie e drena; una profonda viene aperta, non
  colmata; la più larga diventa uno stagno dichiarato se il tipo li tiene. In tutti e tre non resta nessuna conca
  chiusa.

T11 sui 50 semi, fase 2b → fase 3:

| Verifica | Fase 2b | Fase 3 |
|---|---|---|
| conche della natura: riempite / aperte da una gola / dichiarate stagni | - | 30,1 / 1,4 / 1,2 |
| conche chiuse non dichiarate (celle) | 10,8 (2061) | 6,2 (1100) |
| ... vicino a: natura | 5,4 | 1,7 |
| ... vicino a: ponte / sito / edificio / strada | 1,2 / 1,6 / 2,0 / 0,5 | 1,1 / 1,1 / 1,7 / 0,5 |
| conca più profonda (m) | 4,0 | 3,3 |
| stagni / laghi | 2,0 / 0,38 | 2,5 / 0,38 |
| tronco in acqua senza ponte | 0,58 | 0,58 |
| strade che finiscono nel nulla | 1,04 | 1,04 |
| metri del tronco sopra l'8 % | 75 | 77 |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 |
| edifici abitabili | 29,3 | 28,8 |
| voxel costruiti sospesi | 0,70 | 0,86 |
| scarpate a piombo | 0,04 | 0,04 |

Che cosa dicono:
- **Dopo il drenaggio** la terra naturale non ha più conche chiuse: lo dice il flood, e lo legano i test.
- **Le 6,2 conche che restano** non c'erano dopo il drenaggio. Su 12 mappe le ho cercate una per una, confrontando la
  terra dopo il drenaggio con quella finita. Le fanno tutte le opere che vengono dopo:
  - piazzole e lotti spianati a metri interi (9, 10, 12 m), fino a 30 m dalla strada più vicina: per questo la
    verifica le mette «vicino alla natura»;
  - i tagli delle strade nei guadi, fino a 1,25 m;
  - qualche terrapieno che fa da diga.

  Sono delle fasi 5-9 (T8: dopo ogni modifica del terreno si ricalcola il drenaggio).
- **La quota «almeno una conca» resta 49 su 50,** per le stesse opere.

Il set T12 della fase 3 è in `production/qa/evidence/t12-fase3-s{1,2,3}-*.png`, con gli stessi comandi:
- s1 (valle con fiume) tiene tre stagni dichiarati;
- s3 (senza acqua) non ha più conche nella terra; la piazzola quadrata in basso a sinistra è delle fasi 8-9.

## Regole del territorio v3, fase 4: l'acqua (6 dicembre 2026)

T3, fase 4: il fiume, i ruscelli e i canali si tagliano nella terra come profili, con rive dolci.

Che cosa è cambiato (`src/world/relief.rs`, `src/world/hydro.rs`, `src/world/drain.rs`, `src/world/kit.rs`; i numeri
in `data/base/rules/world.toml`):
- **Il fiume si taglia per ultimo.** Prima le pareti di roccia e le terrazze coprivano le sue estremità: il fiume di
  s1 nasceva e moriva nella mappa. Ora (`river_t3`) si taglia dopo pareti e terrazze, quindi entra da un bordo ed
  esce da un altro.
- **Il livello del fiume** scende dal capo più alto all'altro e non risale mai:
  - parte dalla terra più bassa lungo l'alveo e la sua piana, meno `river_freeboard` = 0,8 m;
  - un test lo lega su 4 semi.
- **Il profilo (T3).** Ogni cella prende la più bassa tra la sua terra e il profilo:
  - un alveo parabolico, largo `river_half` = 4,2 m per lato (più `river_wide` = 3,2 m sul fiume largo) e profondo
    `river_depth` = 2,6 m;
  - una riva bassa di `river_shore` = 3 m;
  - una piana di `river_floodplain` = 6 m, alta `river_floodplain_h` = 0,4 m sull'acqua;
  - la riva vera a `stream_bank_slope` = 15 % per `bank_run` = 8 m, con un inizio morbido;
  - infine un raccordo smoothstep alla terra naturale, a `bank_side` = 0,6 m a metro in media.

  Il raccordo è lungo quanto la terra sopra la riva richiede, e la sua lunghezza oscilla di `bank_side_vary` = 0,45
  lungo la riva: la cima della sponda segue il terreno, mai un piano parallelo al corso. Prima c'era un cono a 0,6
  costante, e su una mappa di colline una faccia sola correva dritta per tutta la mappa.
- **I ruscelli** hanno lo stesso profilo, senza piana.
- **I guadi del fiume** sono fasce di circa 10 m lungo il corso, con bordi irregolari e il fondo a
  `river_ford_depth` = 0,7 m. Prima erano dischi.
- **I canali** («pianura con canali», T2) sono opere, quindi geometrici:
  - un canale maestro attraversa la via, `canal_branches` = 2 rami ne partono a squadra, ad almeno `canal_clear` =
    35 m;
  - l'acqua sta a un solo livello, `canal_bank_h` = 0,8 m sotto la terra più bassa lungo la rete;
  - il fondo è piatto e c'è un'alzaia di `canal_berm` = 3 m;
  - i muri di cemento (`kit::canal_walls`, «muro del canale») sono alti `canal_wall` = 0,5 m e si rompono come le
    altre opere;
  - la verifica T2 li chiama «canali».

  Le chiuse non ci sono.
- **Le gole delle conche profonde (correzione del coordinatore).** Erano a 45°, cioè di nuovo un piccolo canyon. Ora
  sono trattate come ruscelli:
  - il corso segue la via d'uscita del flood, smussato e mosso in meandri;
  - i fianchi salgono al massimo a `drain_notch_side` = 15 %, il tetto delle rive;
  - per stare nel tetto la conca si riempie più in basso, `drain_breach` = 1,5 m sotto il labbro (prima 3 m).
- **Le opere vicino all'acqua.** Un avamposto si mette dove la sua strada può scendere all'acqua accanto al passo
  delle strade (M4b, 1 m ogni 2 celle). Prima una piazzola 4 m sopra un guado a 4 celle lasciava un gradino di 2 m
  nella strada.

T11 sui 50 semi, fase 3 → fase 4:

| Verifica | Fase 3 | Fase 4 |
|---|---|---|
| rive sopra il tetto di pendenza (quota) | 0,54 | 0,20 |
| pendenza delle rive, 95° percentile | 1,03 | 0,50 |
| conche chiuse non dichiarate (celle) | 6,2 (1100) | 4,7 (507) |
| ... vicino a: natura | 1,7 | 0,8 |
| conca più profonda (m) | 3,3 | 2,0 |
| stagni / laghi | 2,5 / 0,38 | 1,8 / 0,38 |
| tipi con acqua: plain_canals con acqua | 0 di 5 | 5 di 5 (canali) |
| celle di strada sotto l'acqua | 69,5 | 95,6 |
| tronco in acqua senza ponte (mappe) | 0,58 (28) | 0,84 (36) |
| ponti | 0,52 | 0,48 |
| strade che finiscono nel nulla (mappe) | 26 | 24 |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 |
| voxel costruiti sospesi | 0,86 | 1,12 |
| scarpate a piombo | 0,04 | 0,03 |

Che cosa dicono:
- **Le rive** sono più che dimezzate sopra il tetto. Le ripide che restano stanno dove una parete di valle o una
  terrazza arriva all'acqua, e sui ruscelli delle colline.
- **Più strada in acqua e più tronco senza ponte.** Il fiume ora attraversa tutta la mappa, quindi la strada lo
  incontra più spesso, e un ponte si trova in metà delle mappe di valle. Sono delle fasi 5-7 (strade come grafo,
  guadi solo sul loro asse, ponti). Lì sta anche l'imbuto dove la strada scende in acqua: la rampa della strada è al
  50 % con le spalle a 1:1, ed è della fase 6.
- **Le conche** scendono ancora, perché le gole basse ne aprono di più.

Il set T12 della fase 4 è in `production/qa/evidence/t12-fase4-s{1,2,3}-*.png`, con gli stessi comandi:
- **s1:** il fiume entra dal bordo sinistro ed esce dal destro, con la piana e le rive basse; il ponte sta sulla
  strada.
- **s2:** l'attraversamento mostra le rive larghe e il taglio della rampa del ponte nella riva (fasi 6-7).
- **Una pianura con canali** (foresta, villaggi, seme 4) è in `t12-fase4-canali-{alto,attraversamento}.png`: canali
  diritti, acqua piatta, muri sulle due sponde, salvo dove passa una strada.

## Regole del territorio v3, fase 5: i luoghi (6 dicembre 2026)

T6, fase 5: i siti si scelgono con un punteggio sul terreno e un veto, e il veto viene dai limiti di T8.

I siti sono la partenza, l'uscita o la fortezza, gli avamposti e i campi. Cosa cambia (`src/world/sites.rs`; i numeri
sono in `data/base/rules/world.toml`):
- **Il veto (T8).** Un posto candidato si esclude se il terreno sotto la sua piazzola chiede:
  - più di `place_cut` = 1 m di scavo a monte;
  - più di `place_base` = 1,5 m di basamento a valle.

  In pratica si esclude quando il terreno varia più di 2,5 m dentro l'impronta. Restano anche i veti di prima:
  acqua, pareti, creste, bordo, distanze dagli altri siti.
- **Il punteggio (T6).** Fra i posti rimasti vince il punteggio:
  - per l'avamposto conta l'acqua vicina;
  - per il campo contano il posto alto e la via;
  - per tutti conta il terreno piano, con peso `place_flat_k`.
- **Il livello della piazzola** è la media del terreno, tenuta fra scavo e basamento. Prima era la media e basta, e su
  un pendio lasciava una parete.
- **Avamposti e campi** senza nessun posto valido non si mettono (T8: «se non lo trova, non si mette»).
- **La partenza e l'uscita** ci sono su ogni mappa:
  - prendono il posto piano più vicino all'angolo, entro `place_end_r` = 32 m;
  - se non c'è, prendono il più piano e la verifica lo conta.
- **Le paline lungo la strada** non stanno più a meno di metà passo l'una dall'altra. Dove la strada tornava su se
  stessa, un filo andava fra due pali a 3,4 m.

T11 sui 50 semi, fase 4 → fase 5 (le righe T6 sono nuove):

| Verifica | Fase 4 | Fase 5 |
|---|---|---|
| luoghi esclusi per veto: posti candidati, pendenza oltre T8 | - | 393 |
| ... posti candidati, altro (acqua, pareti, bordo, distanze) | - | 653 |
| ... luoghi lasciati fuori, ogni posto escluso (avamposti, campi) | - | 0,14 (7 in tutto) |
| luoghi su pendenza oltre i limiti di T8 (partenza o uscita) | - | 0,62 |
| luoghi fuori dalla rete della partenza | 1,68 | 1,54 |
| celle di strada sotto l'acqua | 95,6 | 90,2 |
| tronco in acqua senza ponte (mappe) | 0,84 (36) | 0,74 (33) |
| ponti | 0,48 | 0,52 |
| strade che finiscono nel nulla | 0,96 | 1,04 |
| rive sopra il tetto | 0,20 | 0,20 |
| conche chiuse non dichiarate | 4,7 | 4,6 |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 |
| edifici abitabili | 28,7 | 28,2 |

Che cosa dicono:
- **I candidati esclusi** sono tanti perché un tentativo costa poco: ne servono uno o due validi per sito.
- **La partenza o l'uscita fuori limite**, 0,62 per mappa: la piazzola larga 35 m non trova 2,5 m di dislivello entro
  32 m dall'angolo. Con 16 m erano 1,04.
- **Avamposti e campi** lasciati fuori in tutto: 7 su 50 mappe.
- **Strade, acqua e conche** si muovono poco: seguono i posti nuovi.

Il set T12 della fase 5 è in `production/qa/evidence/t12-fase5-s{1,2,3}-*.png`:
- **s2:** la partenza si sposta verso il centro del lato sinistro, su un terreno che sta nei limiti. I due avamposti
  sono lasciati fuori, perché nessun posto lungo la via sta nei limiti.
- **Le spianate arancioni** di s2 non sono piazzole. Sono le pedate delle terrazze del rilievo (`relief::terraces`):
  ogni livello sopra il primo sta a quota esatta (`low(th0) + k × terrace_step`). La fase 2b ha reso naturali i bordi
  e le facce, ma non le pedate. L'arancione è la fascia rossa degli strati che cade su quella quota.
- **La piazzola quadrata** della partenza, spianata dalla strada, è il resto delle opere. La sfuma la fase 9
  (impronta sfumata, scavo ≤ 1 m, basamento ≤ 1,5 m).

## Regole del territorio v3, fase 2c: le pedate delle terrazze (6 dicembre 2026)

T1.2, fase 2c: le pedate delle terrazze ondulano, così nessuna quota esatta si legge come un piano. Si fa prima
della fase 6, perché le strade si tracciano sul rilievo definitivo.

Cosa cambia (`relief::terraces`; i numeri sono in `[relief]` di `config/game.toml`):
- **Prima:** ogni livello sopra il primo stava a `low(th0) + k × terrace_step`, cioè a quota esatta. In s2 il 9,8 %
  della terra asciutta stava entro 5 cm da 20,75 m: sono le spianate arancioni della fase 5.
- **Ora le pedate ondulano** di circa `terrace_tread_roll_m` = 1 m per parte, su un rumore a bassa frequenza con onde
  di circa `terrace_tread_scale_m` = 40 m.
- **La terra bassa** compressa da `terrace_low_k` ondula della metà.
- **Nessuna quota** raccoglie più del 3,3 % della terra entro 5 cm; prima arrivavano al 9,8 %.
- **Le facce** passano ancora da `faces()`, quindi restano nelle regole della fase 2b, che i test legano.
- **Il drenaggio della fase 3** gira dopo tutto il rilievo, quindi riempie le conche nuove delle pedate.
- **Il fiume della fase 4** si taglia dopo, sul rilievo nuovo.
- **La mappa di prova P1** tiene le pedate piatte del JS.
- **Una rovina** non si mette più dove una parte della sua impronta sta in acqua. Prima `free_spot` guardava solo la
  cella centrale, e una rovina riempiva il letto del fiume.

T11 sui 50 semi, fase 5 → fase 2c:

| Verifica | Fase 5 | Fase 2c |
|---|---|---|
| conche della natura riempite / aperte da una gola / stagni | 24,4 / 1,1 / 0,9 | 40,4 / 1,2 / 1,0 |
| conche chiuse non dichiarate (celle) | 4,6 (689) | 4,4 (569) |
| ... vicino a: natura | 0,9 | 0,8 |
| rive sopra il tetto (quota) | 0,20 | 0,21 |
| rive, 95° percentile | 0,49 | 0,49 |
| pendii naturali in asse / in asse o a 45° | 0,17 / 0,34 | 0,17 / 0,34 |
| scarpate in asse / rettilinee / a piombo | 0,14 / 0,10 / 0,03 | 0,14 / 0,10 / 0,03 |
| raggiunta a piedi e da ogni scafo | 1,00 | 1,00 |
| luoghi lasciati fuori / oltre T8 | 0,14 / 0,62 | 0,24 / 0,62 |

Che cosa dicono:
- **Le pedate ondulate fanno conche**, e il drenaggio le riempie (16 per mappa in più). Le conche chiuse che restano
  calano.
- **Rive, assi e raggiungibilità** non cambiano.
- **I luoghi lasciati fuori** crescono un poco, perché c'è meno terra piana.

Il set T12 della fase 2c è in `production/qa/evidence/t12-fase2c-s{1,2,3}-*.png`:
- **s2, pendio:** la pedata alta ora ha curve di livello.
- **La piazzola della partenza di s2** è larga, con bordi dritti e una parete sul lato destro: è il **caso di prova
  fisso della fase 9**.

## Regole del territorio v3, fase 6: la rete stradale (6 dicembre 2026)

T4, fase 6: le strade sono un grafo connesso, posato con il profilo lungo l'asse e poi la sezione. Il direttore aveva
bocciato due strade parallele a pochi metri, una delle quali entrava in acqua.

Cosa cambia (`roads::lay`; i numeri sono in `world.toml`, chiavi `road_*`):
- **Il grafo.** Il tronco va dalla partenza alla fortezza o all'uscita. È principale, o pista sulle mappe selvagge.
  - I rami vanno agli altri luoghi, prima i più vicini al tronco. Ciascuno parte a 1-2,5 m dalla piazzola, in una
    sola direzione, e finisce sul nodo più vicino di una strada già posata: lì nasce un incrocio.
  - Non c'è più una strada propria per ogni ponte, né i quattro accessi alla piazzola: la piazzola resta alla fase 9.
  - Un ramo non cerca una strada che non può raggiungere alla pendenza della sua classe.
  - `road_camp_gap` è tolto: i rami entrano anche negli accampamenti.
- **La ricerca (A\*)** usa nodi ogni `road_node` = 2 m su 16 direzioni.
  - Nessuna svolta supera 50°, e ogni svolta costa `road_turn_k` × (gradi/45)².
  - La pendenza del terreno costa fino a quella della classe: 8 % la principale, 10 % la secondaria, 15 % la pista.
    Oltre costa terra spostata, e oltre `road_grade_hard` = 35 % non si passa.
  - Un ramo paga la vicinanza a un'altra strada entro `road_near` = 15 m, così si unisce invece di correrle accanto.
  - Le piazzole degli altri luoghi sono vietate, con `road_pad_clear` = 5 m di margine.
- **L'acqua** si attraversa solo con un salto apposito, dove il fiume è adatto a un ponte:
  - diritto, cioè gli attraversamenti a ±4 m e ±8 m hanno la stessa lunghezza e lo stesso centro;
  - ad angolo retto ±22,5°, cioè non più lungo che a 45°;
  - con rive stabili, cioè l'accesso entro `road_span_bank` e asciutto a lato.

  Sul tronco, fuori dalla finestra dei guadi del fiume, il salto costa in più `road_span_ford_k`.
- **Se il tronco non trova via** la fase fallisce: T11 lo conta. La ricerca si ripete allora senza limite di
  pendenza e con il guado ovunque, perché la mappa resti giocabile.
- **L'asse** è smussato (Chaikin) tra i punti fermi, con gli attraversamenti diritti, e diviso in stazioni ogni 1 m.
- **Il profilo** sta a metà tra l'inviluppo alto e quello basso del terreno, alla pendenza della classe × 0,9. Lo
  tengono le piazzole, il fondo dei guadi e, per un ramo, la quota della strada che incontra.
  - Due punti fermi troppo distanti in quota si uniscono con la pendenza minima, distribuita uniforme. T11 lo conta.
  - Accanto all'acqua la strada resta sopra il pelo dove la pendenza lo permette.
- **La sezione** porta ogni cella della carreggiata al profilo. Le spalle si sfumano in 2-4 m
  (`road_feather_min`/`max`), più larghe dove il salto è maggiore. Le piazzole tengono il loro terreno.
- **Il vecchio taglio M4b è tolto.** Tagliava ogni gradino oltre 1 m entro 2 celle, e si propagava da una piazzola o
  da una strada più bassa alla strada accanto, facendone una scala da 1 m ogni 2 celle. Era la causa dei tratti
  ripidi di 1029, 1035 e 1049: ora i gradini lungo le strade sono quelli del profilo. Restano il pavimento dei guadi
  e l'adattamento delle spalle.
- **I ponti** stanno sui salti di fiume delle strade, il tronco per primo, nella finestra dei guadi.
  - Prima di costruire, il fiume riprende il suo letto sotto l'impalcato.
  - Dopo, la linea si riprofila con l'impalcato come punto fermo.
- **Le celle in acqua** restano finché la fase 7 non fa gli attraversamenti.

Nuove righe T11:
- nodi di grado uno che non sono destinazioni;
- tratti sopra la pendenza della loro classe;
- coppie di strade parallele a meno di `parallel_m` = 15 m per più di `parallel_len_m` = 30 m, lontano dagli
  incroci;
- celle di strada in acqua senza ponte;
- tronco fallito e rami scartati.

T11 sui 50 semi, fase 2c → fase 6:

| Verifica | Fase 2c | Fase 6 |
|---|---|---|
| strade che finiscono nel nulla / nodi di grado uno non destinazioni | 1,00 | 0 |
| luoghi fuori dalla rete della partenza | 1,42 | 0,06 |
| metri del tronco sopra la sua pendenza | 83,0 | 3,2 |
| metri delle altre strade sopra la loro | 0 | 0,7 |
| pendenza massima del tronco / delle altre | 0,45 / – | 0,09 / 0,09 |
| tratti sopra la pendenza della loro classe (mappe) | – | 0,26 (10) |
| coppie di strade parallele (mappe) | – | 0,06 (3) |
| tronco fallito / rami scartati | – | 0,06 / 0,06 |
| tronco in acqua senza ponte | 0,72 | 0,34 |
| ponti / fuori dall'asse di una strada | 0,50 / 0,50 | 0,34 / 0 |
| celle di strada sotto l'acqua / senza ponte | 77,7 / – | 65,9 / 28,2 |
| conche chiuse non dichiarate | 4,4 | 4,2 |
| tempo di generazione (ms) | 196 | 227 |

Che cosa dicono:
- **La rete è connessa.** Nessuna strada muore fuori da un luogo o dal bordo, e quasi ogni luogo è in rete. I 3
  luoghi fuori (0,06) sono i rami scartati.
- **Le pendenze** stanno nelle classi quasi ovunque. I tratti oltre sono:
  - punti fermi in conflitto, distribuiti uniformi;
  - il rumore della misura sulle celle da 1 m, perché un profilo al 14 % si legge fino al 17 %.

  Il tratto più lungo sopra il 6 % cresce (28 → 44 m), perché ora le strade salgono alla pendenza della loro classe.
- **I ponti** stanno tutti sull'asse di una strada. Sono meno di prima, perché la strada propria di ogni ponte non
  c'è più, e il tronco passa a guado dove il fiume è nella finestra dei guadi.
- **Le parallele rimaste** sono il tronco che torna su sé stesso in 3 mappe.

Test riseminati: il test delle tinte di `map_layout` usa il seme 1956, perché al 1955 il villaggio ha due sole tinte.

Il set T12 della fase 6 è in `production/qa/evidence/t12-fase6-s{1,2,3}-*.png`:
- **s1:** il tronco passa il fiume su un ponte unico, diritto e ad angolo retto, senza strada parallela. La rampa a
  zigzag è sostituita da un tornante largo sotto il villaggio.
- **s2:** il ponte è sul tronco, in alto, ad angolo retto. A ovest due strade corrono a circa 25 m l'una
  dall'altra, sopra la soglia di 15 m.
- **s3:** il tronco gira largo sul pianoro e segue il pendio senza gradini.

## Regole del territorio v3, fase 7: gli attraversamenti (6 dicembre 2026)

T5 e bridge-rules P1-P5, fase 7: ogni attraversamento d'acqua di una strada è un ponte o un guado vero, sul suo asse.
Il direttore aveva chiesto che il tronco passi sempre su un ponte e che un guado sia un tratto basso e largo, non un
taglio a imbuto nella riva.

Cosa cambia (`roads::lay`, `bridges::build`, `Roads::unbridged`; i numeri sono in `world.toml`):
- **Ponte o guado si decide nella posa**, attraversamento per attraversamento:
  - **la principale** (il tronco sulle mappe non selvagge) ha sempre il ponte. La ricerca del tronco prende solo i
    salti dove un impalcato della sua classe sta, ad almeno `bridge_ford_min` dai guadi naturali del fiume;
  - **la secondaria** ha il ponte dove l'acqua è più lunga di `road_ford_span_max` = 12 m, il ponte sta, è lontana
    dai guadi naturali e dagli altri ponti, entro `bridges_max` = 1 ponte secondario per mappa. Altrimenti guada;
  - **la pista** guada sempre. Il tronco delle mappe selvagge è una pista, quindi guada.
- **Il ponte prende il tipo dalla classe** (P3): per la principale vale la classe della disposizione (rurale: legno
  fino a 12 m), per le altre quella della strada.
- **La rampa sale all'impalcato fin dalla posa.** Il profilo tiene il tratto da pontare alla quota stimata
  dell'impalcato, e il fiume riprende il suo letto sotto prima della misura. Poi il profilo si alza soltanto, dove
  l'impalcato vero lo chiede: una strada non scende più sotto l'acqua accanto al ponte.
- **Il guado vero** è il tratto in acqua dell'asse, con il fondo a `ford_depth` sotto il pelo:
  - largo quanto la carreggiata più `road_ford_wide` = 4 m, allargamento che sfuma in `road_span_straight` + 5 m;
  - con le rampe lungo l'asse alla pendenza della classe;
  - dichiarato come attraversamento (`Ford`, `land.crossings`), così ogni scafo lo legge con la sua profondità.
- **Un ponte che non sta** (impalcato senza appoggi) diventa guado. La linea si riprofila fino al fondo del guado,
  alzato a passi di 25 cm finché la strada resta sopra l'altra acqua che attraversava su un argine. Se è il tronco,
  T11 lo conta come fallito.
- **Niente tornanti doppi.** Il tronco che torna su sé stesso, a meno di `road_double_gap` = 30 m per più di
  `road_double_len` = 30 m, si ricerca fino a `road_double_tries` = 3 volte. Ogni volta la vicinanza al tratto
  doppio costa `road_double_k` = 3 in più, e si tiene la via che si raddoppia meno.
- **Rami lontani dagli attraversamenti.** Un ramo non attraversa entro `bridge_ford_min` da un altro attraversamento,
  e non si innesta sulla testa di un ponte: il tratto diritto e i 25 + 15 m dell'asse oltre.
- **Le celle di carreggiata in acqua** fuori da un attraversamento si alzano su un argine.

Righe T11 nuove o cambiate:
- «celle di strada in acqua senza ponte né guado sull'asse» al posto di «senza ponte»;
- «tronco fallito o senza ponte»;
- «guadi delle strade».

T11 sui 50 semi, fase 6 → fase 7:

| Verifica | Fase 6 | Fase 7 |
|---|---|---|
| celle di strada in acqua senza ponte né guado sull'asse | 28,2 | 0 |
| celle di strada sotto l'acqua (guadi compresi) | 65,9 | 21,0 |
| ponti / guadi delle strade | 0,34 / – | 0,54 / 0,34 |
| capi di strada laterali a un ponte / a un guado | 0 / 0,02 | 0 / 0,02 |
| luoghi fuori dalla rete della partenza | 0,06 | 0,02 |
| tronco fallito o senza ponte (mappe) | 0,06 (3) | 0,06 (3) |
| coppie di strade parallele (mappe) | 0,06 (3) | 0,08 (4) |
| metri del tronco / delle altre sopra la pendenza | 3,2 / 0,7 | 0,65 / 1,4 |
| pendenza massima del tronco / delle altre | 0,36 / 0,29 | 0,66 / 0,42 |
| conche chiuse non dichiarate | 4,2 | 3,6 |
| tempo di generazione (ms) | 227 | 241 |

Che cosa dicono:
- **Nessuna cella di strada è in acqua fuori da un ponte o da un guado sull'asse.**
- **I tre tronchi falliti** sono i canali di 1026, 1041 e 1042: il ponte non trova un salto adatto, quindi la strada
  guada, e T11 lo conta.
- **Le pendenze massime** sono picchi di pochi metri, le punte di 1030 e 1049, dove una rampa di ponte incontra un
  punto fermo. A 1049 il tronco passa accanto a sé stesso e lascia un avvallamento di una cella.
- **Le parallele rimaste** sono rami o tronchi che la riparazione dei tornanti non riesce a separare del tutto
  (1011, 1029, 1038, 1049).

Test riseminati: il test del fuoco di `bridge_destruction` usa il seme 2. Al seme 1 la campata centrale ora poggia su
cavalletti più alti e non prende fuoco. Nel test di `water_network` il guado naturale resta almeno a
`bridge_ford_min` dal ponte; il limite superiore è tolto.

Il set T12 della fase 7 è in `production/qa/evidence/t12-fase7-s{1,2,3}-*.png`. In più ci sono due foto di guado
(`t12:guado`): il guado di strada più vicino al centro, altrimenti un guado naturale.
- **s1:** il tronco passa il fiume su un ponte unico, ad angolo retto, con la barricata dei predoni in testa. Il
  tornante a nord-est della fase 6 è tolto: era il tronco che risaliva dal ponte e tornava a 8-10 m da sé stesso.
- **s2:** il ponte è sul tronco. A ovest il tronco non torna più su sé stesso: la via scelta non ha tratti doppi
  (109 passi contro 117). `t12-fase7-s2-guado-naturale.png` mostra il guado naturale del fiume accanto al ponte.
- **s3:** non ha acqua. Il tronco gira largo sul pianoro, come nella fase 6.
- **`t12-fase7-guado-strada.png`** (bosco, selvaggia, conca, seme 1030, `--biome forest --layout wild --shape basin
  --seed 1030`): la pista attraversa il fiume bassa e larga sul suo asse, ad angolo retto, con le rampe lungo l'asse.
  Nella stessa foto, in basso a sinistra, l'acqua di uno stagno sta in piedi più alta del terreno accanto. Viene
  dalle fasi dell'acqua, non dai guadi.

### Fase 7, le correzioni dopo le foto (6 dicembre 2026)

Il coordinatore ha chiesto sette correzioni prima del push.

1. **Facce delle terrazze curve** (commit `fix:` a parte, 3100e9b). Il test `natural_ground` falliva al seme 1009:
   una scarpata diritta di 7 m lungo l'asse z, sul fianco di una cresta, già nel rilievo prima delle strade.
   - La causa: `relief::faces` teneva la pendenza sugli otto vicini. L'ottagono che ne viene ha lati lunghi e diritti
     lungo gli assi e le diagonali, e allarga ogni bordo ondulato in una faccia piana.
   - Ora, sulle sole mappe delle regole v3, la pendenza si tiene su un intorno tondo di 3 m. La ripidità della faccia
     cresce e cala del 30 % su un rumore lento (`terrace_face_vary`, `terrace_face_scale_m`). Il bordo di ogni
     terrazza si legge dal terreno spostato di lato fino a 5 m da un rumore (`terrace_edge_shift_m`), così piega anche
     sopra un fianco diritto.
   - La mappa di prova P1 resta com'era.
   - T11: pendii naturali in asse 0,17 di media e 0,28 al massimo, contro 0,30.
2. **L'acqua non sta mai sopra la sua riva più bassa** (`basins::hold`, dopo ogni scavo e riporto).
   - Uno stagno o un lago scende tutto alla riva più bassa intorno; le celle che ne escono si asciugano.
   - Accanto all'acqua che scorre (fiumi, ruscelli: le celle segnate in `wriv`), il livello resta. Il terreno asciutto
     più basso della superficie è un taglio nella riva e si rialza appena sopra.
   - Fa eccezione la discesa di un guado di strada, che va sott'acqua e tiene il suo fondo. Il guado si allunga poi su
     di essa (`Roads::refit_fords`).
   - I canali restano ai loro muri.
   - Nuova riga T11 «celle d'acqua più alte del terreno vicino», su tutta la mappa: 0.
3. **Teste dei ponti.**
   - Il tratto diritto di un attraversamento sale da 10 a 14 m (`road_span_straight`), così resta un modulo diritto
     oltre la spalla.
   - Il tratto diritto di un ponte, rampe comprese, è chiuso ai rami. Un ramo non passa sopra una strada già posata se
     non dove la incontra, e parte dal lato della sua piazzola lontano dalle strade.
   - Nuove righe T11: «incroci entro un modulo dalla testa di un ponte», a 0; «spalle di ponte senza un modulo diritto
     oltre».
4. **Pendenza del tronco.** I gradini venivano da una strada che passa accanto a sé stessa o sopra un'altra a quota
   diversa.
   - Una cella sulle carreggiate di due tratti della stessa strada va al tratto più alto.
   - La riparazione dei tornanti conta anche una strada che si sfiora (due nodi a meno di 10 m, con più di 25 m di
     strada fra loro).
   - Il picco di 0,66 della 1030 non c'è più; quello di 1049 scende da 0,55 a 0,08.
5. **Strade parallele.** La riparazione conta anche un ramo che corre per più di 20 m a meno di `road_near` da una
   strada posata, lontano dal suo incrocio, e ricerca una via che non lo fa.
6. **Guadi di lunghezza zero.** I guadi di una strada che si toccano diventano uno solo; quelli senza lunghezza sono
   tolti.
7. **Il tronco fallito sui canali** resta aperto, per la fase del tipo di mappa. Un canale murato vuole un ponticello
   di cemento corto, non un guado.

T11 su 50 semi, da 29a1e1a a dopo le correzioni (media, e il massimo dove conta):

| Verifica | 29a1e1a | Ora |
|---|---|---|
| pendii naturali in asse (quota) | 0,17, max 0,30 (1009) | 0,17, max 0,28 |
| celle d'acqua più alte del terreno vicino | (nuova) | 0,06, max 2 |
| incroci entro un modulo dalla testa di un ponte | (nuova) | 0 |
| spalle di ponte senza un modulo diritto oltre | (nuova) | 0,04 (1002, 1049) |
| pendenza massima del tronco | max 0,66 (1030) | max 0,18 (1029, una pista al 15 %) |
| pendenza massima delle altre strade | max 0,42 | max 0,64 (1049) |
| metri del tronco sopra la sua pendenza | 0,65, max 19 | 3,23, max 92 (1022) |
| tratti sopra la pendenza della loro classe | 0,28 | 0,44 |
| coppie di strade parallele | 4 mappe | 3 mappe (1028, 1031, 1049) |
| tronco fallito | 3 mappe | 2 mappe (canali 1026, 1042) |
| luoghi fuori rete | 0,02 | 0,02 |
| ponti / guadi delle strade | 0,54 / 0,34 | 0,52 / 0,36 |
| conche chiuse non dichiarate | 3,56 | 4,00 |
| tempo di generazione (ms) | 241 | 281 |

Restano aperti:
- 1022: il tronco sopra l'8 % per 92 m, fra due punti fissi (la piazzola di partenza e l'impalcato). Vuole una via più
  lunga o un impalcato a un'altra quota.
- 1043: un picco di 0,15 del tronco, dalle celle di strada rialzate accanto al fiume.
- Rami ripidi: 1041 (0,36) e 1049 (0,64).
- Acqua più alta del terreno: 3 mappe con 1-2 celle; a 1031 una strada che attraversa un ruscello senza guado.
- I ruscelli di montagna scendono ancora a gradini di 1,1-1,4 m (WSTEP), ammessi. I ruscelli pensili sono tolti e
  lasciano un solco asciutto.

### Fase 7b, i guadi come i ponti (6 dicembre 2026)

Dopo il push di c18f8d6 il coordinatore ha visto nelle foto nuove cinque difetti.

1. **Guadi a X in s2.** Un ramo saltava il tronco con il suo attraversamento: la mossa di un attraversamento salta i
   nodi fra le due rive, e non guardava le strade già posate.
   - Un attraversamento di un ramo non passa più sopra una strada posata.
   - Il tratto diritto di un guado è chiuso ai rami come quello di un ponte.
   - Un ramo non incontra una strada entro `road_junction_water` (12 m, un modulo di ponte e poco più) dall'acqua. Se non resta altro incrocio lo fa
     comunque, per non lasciare un luogo fuori rete, e T11 lo conta.
   - Quadratura: la via più corta sull'acqua passa per il suo mezzo e sta entro 20° (22,5° meno un passo di scansione).
     Prima il guado era confrontato con le traverse a ±45°, che lasciavano passare un guado a 28°.
   - Canale diritto: il mezzo dell'acqua, letto a 1, 5 e 8 m oltre i bordi della strada, sta su una retta in squadra
     entro 20°. Un'ansa proprio sull'attraversamento lascia un lato obliquo e ora è scartata.
   - Nuove righe T11 «incroci in acqua o entro un modulo dalle sponde» e «guadi obliqui oltre 22,5°». Il secondo misura
     il mezzo dell'acqua ai due lati della strada, fuori dal letto e dalle rampe allagate del guado.
2. **Massi sulle strade.** Gli affioramenti di roccia sono tirati da `kit::rock_outcrop` per un raggio di circa 11 m,
   oltre il riquadro che `free_spot` controlla. Ora non mettono roccia su una cella di strada né a un metro da essa.
   - Nuova riga T11 «oggetti sulla carreggiata»: le chiazze di celle di strada, fuori dai ponti, con qualcosa di solido
     fra 0,5 e 1,5 m sopra la strada, più gli oggetti su una cella di strada.
   - Non conta le piazzole, che sono il terreno del luogo, e nemmeno lo sbarramento dei predoni sul tronco, che è
     voluto.
3. **Rami che si fermano prima della casa.** Un ramo ora entra nella piazzola, in squadra al lato da cui arriva, fino
   all'aia: a 5 m dal centro per un campo (la baracca è di 5 m), a `pad_r − 6` per gli altri luoghi.
4. **Pendenze.**
   - Una piazzola cede il suo bordo dove la quota fissa successiva lungo la strada (fondo di guado, impalcato, strada
     incontrata) è troppo vicina per la pendenza della classe. La strada entra nella piazzola in rampa. Era il caso di
     1022 (tronco) e di 1041 (ramo).
   - Un ramo il cui profilo supera la sua pendenza è cercato di nuovo con gli incroci entro 20 m dal suo vietati, fino a
     tre volte. Si posa il più dolce.
   - `relay` parte dalla strada com'è già posata: le rampe del secondo ponte non abbassano più quelle del primo
     (1043).
5. **1031.** Il ruscello senza guado era lo stesso caso del punto 1: un ramo passava sopra il tronco dentro il guado.
6. **Teste dei ponti.** Il tratto diritto di un attraversamento passa da 14 a 16 m (`road_span_straight`). Un impalcato
   fatto di moduli sporge fino a circa 6 m oltre l'acqua, e a 14 m restava meno di un modulo diritto oltre la spalla
   (P4). A 16 m nessuna spalla ne resta senza, e nessuna strada in più fallisce.
7. **Misura dell'obliquità.** `skew` prendeva, fra le direzioni entro 0,3 m dalla più corta, quella più vicina
   all'asse. Il fondo della curva è piatto, e su 8 m d'acqua questo vuol dire ±15°: un guado obliquo passava per
   quadrato. Ora prende il mezzo di quelle direzioni (test di unità).
8. **La X di s2 era un guado asciutto.** Il ponte del ramo non entrava e il ramo è stato riposato a guado, ma
   `Roads::unbridged` alzava il fondo sopra il fiume. Prendeva come «altra acqua» da scavalcare il fiume stesso, che a
   monte, entro 7 m dalle rampe, sta qualche centimetro più alto. La carreggiata attraversava il fiume come una diga, e
   dall'alto la striscia asciutta sul fiume si leggeva come una seconda strada a X. Ora conta solo l'acqua almeno 0,5 m
   più alta di quella dell'attraversamento (`OTHER_WATER_M`), e il guado sta sott'acqua.
9. **Rive oblique sotto la carreggiata.** Il bordo della carreggiata incontra una riva obliqua prima dell'asse: quelle
   celle d'acqua erano rialzate a 5 cm sopra il fiume, come l'argine di una strada che entra in acqua fuori da un
   attraversamento. Ora l'acqua sotto la carreggiata, per 4 stazioni da ogni lato del tratto in acqua, è il fondo del
   guado. Il test `water_network` sui letti dei fiumi l'ha preso.

T11 su 50 semi, da c18f8d6 a dopo la fase 7b (media, e il massimo dove conta):

| Verifica | c18f8d6 | Ora |
|---|---|---|
| incroci in acqua o entro un modulo dalle sponde | (nuova) | 0 |
| guadi obliqui oltre 22,5° | (nuova) | 0,04 (1025, 1026: i tronchi falliti sui canali) |
| oggetti sulla carreggiata | (nuova) | 0 |
| celle d'acqua più alte del terreno vicino | 0,06, max 2 | 0 |
| spalle di ponte senza un modulo diritto oltre | 0,04 | 0 |
| pendenza massima del tronco | max 0,18 (pista al 15 %) | max 0,15 (pista al 15 %) |
| pendenza massima delle altre strade | max 0,64 (1049) | max 0,14 (piste al 15 %) |
| metri del tronco sopra la sua pendenza | 3,23, max 92 (1022) | 0,02, max 1 (1042, tronco fallito) |
| metri delle altre strade sopra la loro | 4,98 | 0 |
| tratti sopra la pendenza della loro classe | 0,44 | 0,02 (1042) |
| coppie di strade parallele | 3 mappe | 2 mappe (1028, 1049) |
| tronco fallito | 2 mappe (1026, 1042) | 3 mappe (1025, 1026, 1042: canali) |
| luoghi fuori rete | 0,02 | 0,02 (1026, canali) |
| ponti / guadi delle strade | 0,52 / 0,36 | 0,46 / 0,32 |
| celle di strada in acqua senza ponte né guado sull'asse | 0 | 0 |
| tempo di generazione (ms) | 281 | 250 |

Restano aperti:
- I canali (1025, 1026, 1042): il tronco non trova un attraversamento in squadra e diritto, fallisce e guada di
  traverso. Con la quadratura misurata bene si aggiunge 1025. Resta per la fase del tipo di mappa: un canale murato
  vuole un ponticello di cemento corto.
- In s2 il ramo verso il campo a est del fiume è lungo 352 m: il tronco a est passa quasi tutto nella piazzola della
  fortezza e sulle rampe del ponte, e il ramo va a cercare un incrocio dall'altra parte del fiume. Prima di 7b era già
  di 257 m per la stessa ragione.
- Lo sbarramento dei predoni e la sbarra del pedaggio stanno sulla strada di proposito: T11 non li conta come oggetti.

## Regole del territorio v3, fase 8: i lotti (6 dicembre 2026)

T7. Le decisioni del coordinatore: lotti solo dentro le zone costruite; fasce di 4-6 m di terreno sfumato fra un lotto
e l'altro, mai incise come linee dritte; ogni lotto un pezzo pronto del catalogo, taglie 24 e 48 m; nessun lotto sulle
strade, sui loro tratti diritti davanti ai ponti e ai guadi, né sulle rive. Gli sbarramenti e la sbarra del pedaggio
restano sulla strada.

1. **Zone costruite** (`layout::close_lots`, `Lots::close`). Dopo le piazzole dei luoghi, un lotto si chiude se:
   - nessuna strada passa entro `lot_zone_m` (40 m, due file di lotti lungo la strada; 60 m dopo le correzioni);
   - una strada passa entro `lot_road_m` (2 m) dal suo interno;
   - l'acqua sta entro `lot_bank_m` (6 m, la riva di T3);
   - sta entro `lot_run_m` (8 m) dal tratto diritto di un attraversamento, ponte o guado.

   La griglia si sposta a passi di 4 m dove lascia più lotti aperti, e ogni quadrato di quattro vale tre (`Lots::shifted`).
   Le distanze sono quelle di `settle_maps`, a passi di 4 vicini.
2. **Fasce di 5 m** (`lot_gap` da 2 a 5). L'interno di un lotto è 19 m, quello di un quadrato di quattro 43 m.
   `Plot::feather_strips` sfuma il terreno delle fasce, e un metro dentro il bordo dei lotti. Lo porta verso la media
   5 x 5 m dei vicini, per una quota che un rumore lento fa variare da 0,35 a 0,85, tre volte. Non tocca quello che sta
   in piedi e il metro intorno, le strade, l'acqua e i campi. La sfumatura viene prima dei pali, delle rocce e dei
   relitti, che ci stanno sopra.
3. **Pezzi del catalogo.** Un blocco è un quadrato di uno o quattro lotti (24 o 48 m con le fasce), mai due in fila.
   Lo decide l'impronta, non più il margine, perché le fasce intorno sono comunque libere. Così:
   - una fattoria di 18 x 16 sta in un lotto;
   - la zona industriale di 28 x 22 sta in quattro.

   Anche le rovine isolate ora prendono un lotto tutto loro, con `find_area` 9 x 9. Prima stavano dentro un lotto
   senza prenderlo. In città la griglia resta quella di `city_grid`.
4. **Villaggi di lotti singoli.** Nelle zone costruite un quadrato libero di quattro lotti è raro: su 12 mappe di
   villaggi ne restava uno su due, e la mappa di prova 1955 non aveva più un villaggio. Dove manca, il villaggio si fa
   di lotti singoli:
   - la piazza su un lotto;
   - una casa su ciascuno degli otto lotti intorno che è libero, con il suo recinto, tirata di 3 m verso la piazza e
     con la porta rivolta a lei.

   Dove il quadrato di quattro c'è, il villaggio resta quello di prima.
5. **Rami nei luoghi grandi.** In s3 il ramo a uncino sotto l'anello finiva in un angolo vuoto della piazzola
   dell'avamposto, a 13,5 m dalla prima casa. Le case dell'avamposto stanno negli angoli della piazzola, e quella in
   cui arriva una strada viene lasciata fuori. Ora un ramo entra in un luogo grande a metà del lato, entro 1 m
   (`YARD_SIDE_M`), fra le case d'angolo, e si ferma a 5,5 m da loro. I campi restano come prima.
6. **Parallela di s1.** Le strade si posano prima dei lotti, quindi i lotti non cambiano gli accessi. Il ramo a sud
   del ponte resta dov'era: il tratto diritto del ponte e la sua testa sono chiusi agli incroci, e il ramo va a
   incontrare il tronco più a sud. Per T11 resta sotto la soglia delle parallele (meno di 15 m per più di 30 m).
7. **Righe T11 nuove** (`checks::lots`):
   - edifici fuori dalle zone costruite: un edificio fuori dai lotti presi da ogni blocco. Non conta quelli sulla
     piazzola di un luogo né il bunker di un posto di blocco entro 16 m dalla sua sbarra, che è un'opera della strada;
   - lotti che toccano una strada (entro un metro) o un altro lotto;
   - fasce sotto i 4 m (`strip_min_m`) fra due lotti affacciati.

T11 su 50 semi, da 0bb92ac a dopo la fase 8 (media, e il massimo dove conta):

| Verifica | 0bb92ac | Ora |
|---|---|---|
| edifici fuori dalle zone costruite | (nuova) | 0 |
| lotti che toccano una strada o un altro lotto | (nuova) | 0 |
| fasce sotto i 4 m | (nuova) | 0 (la più stretta 5 m) |
| edifici abitabili | 27,08 (mediana 20) | 23,54 (mediana 13) |
| edifici a più piani | 17,94 | 16,88 |
| via con copertura a una mossa (quota) | 0,35 | 0,35 |
| celle scafo nascosto, light | 271,7 | 278,8 |
| pendii naturali col bordo rettilineo (quota) | 0,10 | 0,11 |
| coppie di strade parallele | 2 mappe (1028, 1049) | 2 mappe (le stesse) |
| tronco fallito | 3 mappe (canali) | 3 mappe (le stesse) |
| tempo di generazione (ms) | 250 | 248 |

Restano aperti:
- Gli edifici calano di circa un settimo, soprattutto le fattorie delle mappe rurali. Circa metà dei lotti si chiude, e
  le cause più frequenti sono le rive e le strade che li attraversano. Il calo è il prezzo di «solo nelle zone
  costruite». Se serve più abitato, la leva è `lot_zone_m` oppure lotti tagliati dalla strada (il «vecchio blocco
  diviso dal suo scheletro» di T7).
- Le varianti generate di ogni pezzo del catalogo (casa, fattoria, officina, rovina) sono quelle che i generatori
  già fanno. Un catalogo dichiarato in dati resta per la fase degli edifici.

### Fase 8, le correzioni dopo le foto (6 dicembre 2026)

Il coordinatore ha visto nelle foto sottili linee scure, dritte e ad angolo retto, e una mediana di edifici troppo bassa.

1. **Che cosa erano le linee.** Una nuova misura (`quality::grid_step_runs`) disegna sulla mappa i gradini di un
   voxel diritti lungo la griglia. Le linee erano quasi tutte i lati delle piazzole quadrate dei luoghi (campi,
   avamposti). Fuori dal quadrato il terreno poteva restare fino a 0,6-1,5 m dalla quota della piazzola, e lungo il
   lato dritto la curva di livello cadeva sempre sullo stesso bordo di cella. Le altre venivano da tre punti:
   - l'anello di margine attorno alle impronte livellate, lasciato naturale entro 1 m dalla quota: un solco o una
     cresta larghi una cella lungo il lato;
   - la rampa della gonna attorno all'impronta, una scala di gradini paralleli al lato;
   - il piede della sfumatura delle fasce, dove la media 5 x 5 m smette di spostare il terreno, circa 6 m fuori dal
     lotto.
2. **Le correzioni.**
   - Piazzole (`roads::lay_pads`): il piano resta intatto fino a 4 m dal bordo. Oltre, il limite del piano ondeggia
     con un rumore a scala di 3 m, e lo scarto del terreno dal piano cresce da zero su 4 m (`roads::blend`).
   - Impronte livellate: con i lotti anche il margine si livella, tranne le celle di strada. La gonna
     (`Plot::soft_skirt`, ora 9 m) parte da un bordo che il rumore sposta fino a 3,5 m fuori; da lì il limite di
     pendenza e lo scarto crescono da zero su 3 m.
   - Fasce (`Plot::feather_strips`): il peso è pieno nelle fasce e va a zero su 4 m dentro i lotti, verso ciò che sta
     in piedi e verso il terreno livellato intorno. Fuori dai lotti si esaurisce entro la larghezza della fascia,
     prima del piede della media; ogni distanza è mossa da un rumore di ±2,5 m.
3. **Riga T11 «gradini di un voxel allineati alla griglia per più di 4 m fuori dalle opere».** Conta un confine fra
   due colonne di voxel dove il terreno scende di un voxel, piano per 2 m da ciascun lato (`STEP_FLAT_M`), per più di
   4 m lungo la griglia, su terreno naturale, piazzole e cortili compresi. Una scala di gradini fitti è un pendio, e
   non conta. La riga si divide in due:
   - entro 12 m da un lotto, una piazzola o un edificio (`STEP_WORKS_M`; in città solo le piazzole, perché la sua
     griglia è un'opera geometrica): sono i bordi delle opere;
   - oltre, sul terreno aperto: sono curve di livello naturali in asse (T1.2), già misurate da «pendii naturali in
     asse».

   Su 0bb92ac, con la stessa misura (gli edifici della città contati), la media era 7,6 vicino alle opere e 3,4 sul
   terreno aperto. Ora è 3,8 vicino alle opere e 3,4 sul terreno aperto: vicino alle opere la densità è vicina a quella
   della natura. Le foto di s3 non mostrano più le righe intorno alle case.
4. **Edifici.**

   | Variante | Mediana | Media | Lotti chiusi |
   |---|---|---|---|
   | `lot_zone_m` 40, lotti tagliati dalla strada | 15,5 | 25,0 | 22,1 su 52 |
   | `lot_zone_m` 60, senza tagli | 18 | 25,7 | 22,3 su 52 |
   | `lot_zone_m` 60 e lotti tagliati dalla strada (scelta) | 19 | 26,7 | 17,1 su 52 |

   Prima della fase 8 la mediana era 20. Tutte le varianti hanno anche le due correzioni che seguono, che da sole non
   bastavano: con le due leve senza di esse la mediana era 17,5.
   - Un villaggio di lotti singoli prende le case anche dalla seconda corona di lotti, fino a 7 come quello di prima.
   - Un blocco più largo di metà lotto (una fattoria, un insediamento) che nessun lotto singolo tiene, perché il
     terreno è irregolare, prova un quadrato di quattro.

   Il lotto tagliato (`lot_cut_min_m`, 12 m) si accorcia da un lato o da due che si incontrano, un metro alla volta,
   fino al rettangolo più grande libero da strade, rive e tratti diritti. Non entra mai in un quadrato di quattro. Con i
   tagli si chiudono 17 lotti su 52 invece di 22.
5. **Il cartello del pedaggio**, a 8,6 m dalla sua sbarra sulla mappa 1042, è del posto di blocco come la sbarra:
   «oggetti sulla carreggiata» non lo conta.

Le piazzole cambiate spostano la ricerca delle strade, quindi le reti di s1, s2 e s3 non sono più quelle delle foto di
prima.

T11 su 50 semi, da 0bb92ac a dopo le correzioni (media, e il massimo dove conta):

| Verifica | 0bb92ac | Ora |
|---|---|---|
| edifici fuori dalle zone costruite | (nuova) | 0 |
| lotti che toccano una strada o un altro lotto | (nuova) | 0 |
| fasce sotto i 4 m | (nuova) | 0 |
| gradini allineati alla griglia, entro 12 m dalle opere | (7,6 con la stessa misura) | 3,8 |
| ... sul terreno aperto | (3,4) | 3,4 |
| edifici abitabili | 27,08 (mediana 20) | 26,60 (mediana 19) |
| edifici a più piani | 17,94 | 18,04 |
| celle scafo nascosto, light | 271,7 | 258,8 |
| oggetti sulla carreggiata | 0 | 0 |
| metri delle altre strade sopra la loro | 0 | 0,04 (1041: 2 m dove il ramo passa sulle celle di un'altra strada più alta) |
| guadi obliqui oltre 22,5° | 0,04 | 0,06 (1025, 1026, 1042: i tronchi falliti sui canali) |
| coppie di strade parallele | 2 mappe | 2 mappe |
| tempo di generazione (ms) | 250 | 247 |

## Regole del territorio v3, fase 9: fondazioni e rampe (6 dicembre 2026)

La regola è T8 di design/terrain-rules.md. Il caso fisso è la piazzola quadrata della partenza di s2, che faceva anche
una croce con le strade.

1. **Piazzole dei luoghi rotonde** (`roads::lay_pads`).
   - Ogni luogo ha un nucleo piano rotondo (`Site::core_r`: campo 6 m, uscita 9 m, gli altri 10 m), con dentro
     quello che sta sulla piazzola: la capanna e i fuochi del campo, l'anello dell'uscita, il cortile.
   - Il bordo del nucleo esce fino a 2,5 m con un rumore a scala di 2 m (`PAD_WOBBLE_M`). Oltre, lo scarto del
     terreno dalla quota del luogo cresce da zero su 3-6 m, mosso da un rumore. La larghezza si allunga dove il
     terreno è lontano dalla quota, così la sponda resta percorribile (fino a 12 m).
   - Le strade tengono la quota del luogo solo dentro il nucleo, un cerchio, non più nel quadrato della piazzola.
     La prova di salita dei rami misura dal cerchio.
   - Le case d'angolo dell'avamposto, fuori dal nucleo, hanno ciascuna la propria impronta livellata.
2. **Impronte** (`Plot::level_ground`, `Plot::soft_skirt`).
   - Ogni impronta si livella con il suo margine. Fuori, la quota resta piena fino a un contorno che il rumore
     sposta fino a 3 m, poi sfuma sul terreno in 3-6 m.
   - La gonna non ha più il limite di pendenza a gradini.
   - Il rumore è stirato su tutto 0-1 (`plot::wobble`). Il rumore a valori interpolato resta quasi sempre fra 0,33 e
     0,67, e teneva il bordo del piano sulla stessa fila di celle per metri.
3. **Limiti** (`found_cut_m` 1 m, `found_base_m` 1,5 m in world.toml).
   - Un posto vale se una quota intera tiene lo scavo entro 1 m dal punto più alto sotto l'impronta e il basamento
     entro 1,5 m dal più basso (`Plot::found_span`). `area_g` sceglie in quell'intervallo la quota più vicina alla
     media. Vale in ogni impianto, città compresa.
   - Se il posto non va, la ricerca ne prova un altro nel lotto o in un altro lotto: l'edificio si sposta.
   - Un luogo dell'impianto che non trova posto diventa una rovina su un lotto libero (`build_ruin`, al massimo
     7 x 7 m) o, se nemmeno quella entra, un orto recintato di 12 x 10 m. La recinzione segue il terreno, quindi
     l'orto non livella nulla (`kit::garden`).
   - Ogni impronta livellata registra scavo e basamento (`Found`, in `MapLand::founds`).
4. **Drenaggio dopo le fondazioni** (`drain::refill_new`).
   - Prima di costruire si segnano le conche esistenti.
   - Dopo l'impianto si rifà il Priority-Flood. Ogni conca chiusa nuova si colma di terra fino al labbro, sulle celle
     libere: niente sotto edifici o strutture, niente strade, niente acqua.
   - Le conche delle strade e delle piazzole restano al loro passo (`basins`), come prima.

Righe T11 nuove:

- **impronte oltre i limiti di scavo o di basamento**: fuori dai luoghi, e a parte quelle dei luoghi. Gli edifici
  dei luoghi stanno alla quota della piazzola, scelta dal veto T8 dei luoghi.
- **conche chiuse nuove dopo le fondazioni**, divise in:
  - rimaste sul terreno aperto;
  - trovate e colmate;
  - rimaste sotto un edificio o una strada. Sono un pavimento o una carreggiata qualche centimetro sotto il terreno
    intorno (0,1-0,26 m), e il riempimento non può alzare quelle celle.
- **bordi di piazzola dritti più lunghi di 4 m** (`quality::pad_edge_runs`). La riga si legge sulle colonne di voxel
  come il terreno è disegnato, cioè bilineare fra le celle di 1 m.
  - Un piano è l'insieme delle colonne entro mezzo voxel dalla quota del luogo, collegate al centro della
    piazzola, o dalla quota di un'impronta, collegate all'impronta. Il terreno alla stessa quota oltre un pendio non
    conta.
  - Conta il bordo verso il terreno aperto. Non conta il bordo verso una strada, un edificio o l'acqua.
  - In città contano solo le piazzole, perché i suoi isolati sono un'opera geometrica, come per i gradini di T7.
  - Un cerchio di 7 m su questa griglia ha già corde di circa 4 m: quasi tutti i casi che restano misurano 4-5 m.

T11 su 50 semi, da 377d4a3 (fase 8) a oggi (media, e il massimo dove conta):

| Verifica | 377d4a3 | Fase 9 |
|---|---|---|
| impronte oltre i limiti (fuori dai luoghi) | (nuova; senza limiti 4,6, tutte in città) | 0 |
| ... degli edifici dei luoghi | (nuova) | 0 |
| conche nuove dopo le fondazioni, sul terreno aperto | (nuova) | 0 |
| ... trovate e colmate | (nuova) | 16,4 |
| ... sotto un edificio o una strada | (nuova) | 3,8 |
| bordi di piazzola dritti oltre 4 m | (nuova; 9,9 prima del rumore stirato e del piano collegato) | 4,9 (max 15) |
| conche chiuse non dichiarate (T1) | 3,88 | 3,20 |
| gradini allineati alla griglia, entro 12 m dalle opere | 3,80 | 2,72 |
| edifici abitabili | 26,60 (mediana 19) | 17,24 (mediana 15) |
| edifici a più piani | 18,04 | 9,58 |
| celle scafo nascosto, light | 258,8 | 296,4 |
| oggetti sulla carreggiata | 0 | 0 |
| metri delle altre strade sopra la loro | 0,04 (1041) | 0,04 (1041, gli stessi 2 m) |
| guadi obliqui oltre 22,5° | 0,06 | 0,04 |
| tempo di generazione (ms) | 247 | 252 |

**Il costo dei limiti sono gli edifici.** Media degli edifici per impianto, sugli stessi 50 semi:

| Impianto | Senza limiti | Limiti 1,5 / 2 m | Limiti 1 / 1,5 m (scelti) |
|---|---|---|---|
| città | 55,8 | 38,5 | 27,6 |
| villaggi | 18,7 | 16,8 | 13,6 |
| campagna | 15,8 | 15,2 | 13,9 |
| natura | 13,2 | 13,6 | 12,1 |
| mediana di tutte | 21 | 18 | 15 |

La città perde metà degli isolati: i suoi lotti di 20 x 12 m (o le metà di 9 m) sui pendii superano 2,5 m di
dislivello. Le fattorie di 18 x 16 m, su un lotto di 19 m, non hanno spazio per spostarsi, quindi cambiano lotto o
diventano rovina. La leva è `found_cut_m` / `found_base_m` in world.toml; un'altra sarebbe gradinare gli isolati
della città, ogni casa alla sua quota.

Il test dei colori dei villaggi passa al seme 1957: nel villaggio del 1956 resta una sola casa intonacata.

### Fase 9, le correzioni dopo la foto della partenza di s2 (6 dicembre 2026)

1. **Il cuneo di gradini nella piazzola.** Era il tronco, che dalla partenza (20 m) scende al ponte (7,5 m) in circa
   170 m.
   - Al 90 % della pendenza di classe (`PROFILE_K`), cioè il margine di progetto, il tratto non bastava per 0,3 m.
   - Per questo la regola della fase 7b («la piazzola cede il bordo») rinunciava a tutta la piazzola, e la strada la
     attraversava a 17 m, 3 m sotto la sua quota.
   - Ora la prova si fa al 95 % della pendenza di classe (`PAD_HOLD_K`). Fra i due punti fissi il profilo distribuisce
     la pendenza minima, entro la classe.
   - La piazzola resta piana, la strada ci entra a quota e scende fuori dal cerchio, lungo il suo asse.
   - Con la classe piena (100 %) la mappa 1043 aveva 22 m sopra la pendenza: le celle di 1 m aggiungono qualcosa.
2. **Il disco rosso.** È un piccolo poggio naturale in (16,101): 0,7 m sopra il terreno intorno, largo 5 m, colorato
   come pendio. Non c'è niente di costruito, quindi non è un orto né una rovina mancata.
3. **La buca conica.** È uno stagno dichiarato (T2, fase 3) in (14,110). L'acqua è a 13,84 m, un metro sopra il
   fondo e appena sotto il bordo verso valle (14,1 m). A sud il pendio sale a 16,4 m in 6 m: da quel lato si legge
   come una buca. Non è un cratere né una conca chiusa.

Nella fase 9 la sostituzione nel documento aveva tolto il titolo «Dettaglio per seme»: ora è di nuovo al suo posto.

## Regole del territorio v3, fase 10: natura e rovine (6 dicembre 2026)

La regola è T9 di design/terrain-rules.md.

1. **Il bosco segue il terreno** (`trees::plant`).
   - La soglia del rumore del bosco si sposta con il terreno:
     - scende vicino all'acqua (`tree_water_k` 0,08), su una maschera dell'acqua sfumata per circa 16 m
       (`tree_water_m`);
     - scende nelle valli, di `tree_valley_k` 0,02 per metro sotto la media del terreno su 32 m (`tree_valley_m`);
     - sale sui crinali, della stessa misura.
   - Gli alberi si diradano oltre metà di `tree_steep` (0,8) e restano al 15 % sulle pareti.
   - La distanza a 4 vicini delle mappe del luogo dà curve di livello a rombo, a 45°. Per questo l'acqua si legge da
     una sfocatura a tre passate, che dà contorni tondi.
   - Il rumore del bosco si legge in un riferimento ruotato di 37° e deformato da un rumore lento di ±7 m. Il rumore
     a valori, sulla sua griglia, lascia bordi lungo gli assi.
2. **Spazio libero** (`trees::kept_clear`). Nessun albero entro 3 m dai muri di un edificio, dove ci sono le finestre
   e le feritoie (`tree_wall_m`), né entro 5 m dalla porta (`tree_door_m`). Le strade restavano già libere per 2 m.
3. **Terreno calmo vicino alle strade** (`Plot::calm_road_sides`).
   - Da 3 m (oltre la spalla) a 10 m dalla carreggiata (`road_calm_m`), il terreno è tirato verso la sua media su
     pochi metri: del 70 % (`road_calm_k`) alla spalla, a zero verso l'esterno.
   - Il peso è sfumato, quindi il suo bordo è tondo.
   - Restano come sono l'acqua e le sue rive (3 m), le opere e le piazzole.
   - Il campo `terrain_grain` di world.toml non è usato dal codice Rust.
4. **Le rovine hanno un evento** (`house::ruin`, `fine::RuinEvent`). Ogni casa con un danno oltre 0,2 ha il suo
   evento, scelto dal seme della rovina e non da un'estrazione del piano, così il resto della mappa non cambia
   (`ruin_fire_p` 0,25, `ruin_collapse_p` 0,15, `ruin_neglect_p` 0,2):
   - **Bombardamento** (il resto): com'era, brecce e fori di granata peggiori dal lato che guardava i cannoni, il
     tetto crollato da quel lato.
   - **Incendio**: il tetto sparisce tutto; legni, tegole e stoffe bruciano; le brecce sono al 40 % e i solai bucati
     al 135 %; nessun foro di granata; la tinta B6 scende al 55 % (`ruin_soot`).
   - **Crollo**: cede sempre un angolo, più grande del 30 %; nessun lato colpito, nessun foro di granata.
   - **Abbandono**: il tetto cade dal mezzo; le cime dei muri sono consumate in modo uniforme, di un corso o due;
     brecce al 30 % e solai al 70 %; il legno marcisce.
5. **Il decadimento dipende dal materiale** (`house::decay` e il profilo dei muri):
   - l'intonaco si stacca a chiazze e lascia vedere il mattone (il 30 % del danno, il 60 % con l'abbandono);
   - il mattone si rompe a gradini di due celle fini, per corsi;
   - l'adobe si consuma in curve morbide;
   - il cemento tiene i ferri d'armatura, come già faceva.

Righe T11 nuove (T9):

| Verifica | Alberi di prima | Fase 10 |
|---|---|---|
| alberi su strade, davanti a porte o feritoie | 35,5 (min 4) | 0 |
| contorni del bosco allineati a 0°, 45° o 90° (quota) | 0,34 | 0,33 (senza griglia 0,33) |
| alberi per mille celle, quarto di quota più basso / più alto | 35,0 / 42,0 | 45,1 / 18,3 |
| ... pendenza sotto il 10 % / oltre il 60 % | 34,7 / 33,2 | 36,9 / 9,9 |
| ... entro 12 m dall'acqua / più lontano | 32,9 / 36,3 | 44,5 / 29,9 |
| rovine bombardate / bruciate / crollate / abbandonate | (nuova) | 7,1 / 4,0 / 2,3 / 3,4 |

I contorni del bosco di prima non erano già allineati agli assi più del caso: il rumore a 3 ottave lo nascondeva. Il
riferimento ruotato ne fa una regola invece di una fortuna. La densità per fascia è un'osservazione, non un verdetto.

Il resto di T11, da 1756791 (fase 9) a oggi:

| Verifica | 1756791 | Fase 10 |
|---|---|---|
| edifici abitabili | 17,24 (mediana 15) | 16,88 (mediana 15) |
| metri delle altre strade sopra la loro | 0,04 | 0,04 |
| metri del tronco sopra la sua pendenza | 0,03 (1042) | 0,03 (1042) |
| bordi di piazzola dritti oltre 4 m | 4,92 | 5,12 |
| gradini allineati alla griglia vicino alle opere | 2,72 | 2,50 |
| conche nuove dopo le fondazioni, sul terreno aperto | 0 | 0 |
| pendii naturali in asse o a 45° | 0,34 | 0,34 |
| tempo di generazione (ms) | 252 | 260 (la vegetazione e il terreno calmo 10-13 ms) |

## Regole del territorio v3, le città in pianura (6 dicembre 2026)

Il direttore ha fermato la città a gradoni (fase 9b): «le città devono SEMPRE essere in pianura, con rilievi minimi;
in collina e campagna le case devono essere limitate». La regola è in T6 e T7 di design/terrain-rules.md. Il lavoro
dei gradoni è messo da parte (stash `rustline-9b-gradoni-fermata-2026-12-06`), mai committato.

1. **La città spianata nella fase 2** (`relief::city_flatten`).
   - I quartieri sono le celle che il rumore della città marca (`relief::city_district`, lo stesso di
     `kit::city_grid`).
   - Ogni quartiere connesso prende una sola quota, la mediana del terreno sotto di lui.
   - La quota resta piena fino a 12 m oltre il quartiere (`city_flat_pad`), dove arrivano i suoi isolati, più un bordo
     che il rumore sposta fino a 6 m (`city_flat_wobble`). Poi torna al terreno in 30 m (`city_flat_blend`): niente
     gradino e niente bordo dritto.
   - Lo spianamento avviene prima dell'acqua, dei luoghi e delle strade. L'acqua e le pareti della mappa restano come
     sono.
2. **Il fiume in città scorre fra muri di sponda.**
   - Il profilo del fiume scavava una valle attraverso la città spianata, fino a 5-6 m di dislivello.
   - Ora il fiume taglia solo il suo letto. Il terreno della città torna alla sua quota fino all'acqua (`Relief::quay`).
   - Dove la quota della città sta più di 1 m sopra l'acqua, la cella di bordo è un muro di cemento con un parapetto
     di 0,75 m (`kit::quay_walls`, «muro di sponda»). Le strade ci passano, e ogni struttura copre al massimo 32 m.
3. **Case per tipo di mappa nei dati.**
   - Fattorie, borghi e capanne di ogni disposizione stanno in lands.toml (`farms`, `villages`, `huts`), con gli
     stessi numeri di prima.
   - Ogni tipo di mappa li moltiplica per `houses_k`: 0,75 per la collina (*da provare*), 1 per gli altri.
   - Le case che in collina calano per i limiti di fondazione non si recuperano: i limiti restano 1 m e 1,5 m.

Righe T11 nuove (T6, 50 semi):

| Verifica | Fase 10 | Città in pianura |
|---|---|---|
| pendenza media del terreno dei quartieri, subito dopo lo spianamento | (nuova) | 0 % |
| ... sulla mappa finita, strade e fondazioni comprese | (nuova) | 3,0 % (la peggiore 9,7 %, la 1017) |
| dislivello del quartiere peggiore, sulla mappa finita | (nuova) | 1,85 m in media (il massimo 5,4 m, la 1017) |
| edifici della città | 27,6 (mediana 28) | 67,4 (mediana 67) |
| edifici abitabili, tutte le mappe | 16,9 (mediana 15) | 28,4 (mediana 16) |

Il dislivello e la pendenza rimasti sulla mappa finita vengono dalle strade: il tronco e i rami scendono nella città
dalle piazzole dei luoghi in collina, e salgono ai ponti o scendono ai guadi, con tagli e riporti fino a 5 m. Nella
1017 un ramo scende in trincea a un guado attraverso il lungofiume: è il ramo che passa di 65 m la sua pendenza (T4,
«metri delle altre strade sopra la loro» da 0,04 a 1,36). La revisione delle strade lo sistema: in città il fiume si
attraversa solo sui ponti.

Edifici abitabili per disposizione e tipo di mappa (osservazione):

| Disposizione | Tipo | Mappe | Media | Mediana | Min | Max |
|---|---|---|---|---|---|---|
| città | città in rovina | 14 | 67,4 | 67 | 38 | 99 |
| campagna | secco | 4 | 16,5 | 16 | 15 | 20 |
| campagna | collina | 5 | 14,6 | 15 | 10 | 17 |
| campagna | valle con fiume | 3 | 8,3 | 9 | 5 | 11 |
| borghi | secco | 1 | 22 | 22 | 22 | 22 |
| borghi | collina | 1 | 18 | 18 | 18 | 18 |
| borghi | pianura con canali | 5 | 16 | 13 | 12 | 21 |
| borghi | pianura con fiume | 2 | 6,5 | 9 | 4 | 9 |
| borghi | valle con fiume | 3 | 11 | 13 | 6 | 14 |
| selvaggia | secco | 3 | 16 | 16 | 15 | 17 |
| selvaggia | collina | 4 | 12,2 | 13 | 9 | 16 |
| selvaggia | valle con fiume | 5 | 9,8 | 10 | 5 | 15 |

Fuori città cambiano solo le 9 mappe di collina del campione, per `houses_k` 0,75: da 137 a 127 edifici in tutto,
circa uno in meno per mappa. Qualcuna ne ha uno o due in più, perché con meno tentativi il resto del piano estrae
altri posti. In collina i limiti di fondazione ne lasciavano già meno di quante se ne cercano.

Il resto di T11 non cambia fuori città. Il tempo di generazione è salito da 260 a 368 ms anche sulle mappe che non
cambiano (da 255 a 356 ms): è il carico della macchina. Le città, con più edifici, stanno a 397 ms.

## Regole del territorio v3, la revisione delle strade (6 dicembre 2026)

La regola è il nuovo T4 di design/terrain-rules.md: una gerarchia di strade, le principali geometriche, le altre
che seguono il terreno.

1. **Tre classi, con larghezze e materiali nei dati** (world.toml e game.toml).
   - La **strada principale** è d'asfalto, larga 8 m (`road_w_main`), con la mezzeria tratteggiata gialla e le linee
     bianche di bordo, come sul ponte.
   - La **secondaria** è d'asfalto consumato, larga 6 m (`road_w_road`).
   - La **pista** è di terra battuta, larga 4 m (`road_w_track`).
   - L'usura (`road_wear`) sporca il manto, ma non cancella mai la classe.
   - Dove due strade si incrociano, la cella prende la classe più alta. La minore si innesta sulla maggiore, e la
     maggiore resta continua.
2. **La principale è geometrica** (`roads::straights_and_arcs`).
   - Va a rettilinei a 0° e 90°. I 45° costano il 25 % in più al metro (`road_diag_main`), quindi li prende solo
     quando deve attraversare la mappa.
   - Ogni svolta costa come 120 m di strada (`road_turn_main`), e gli angoli diventano archi di raggio fisso (30 m,
     `road_arc_main`).
   - Paga la pendenza del terreno al 30 % di una strada minore (`road_slope_main_k`): tiene il rettilineo, in
     trincea o su rilevato.
   - Le scarpate sono piani a 0,67 (`road_scarp`), lunghe al massimo 10 m oltre la carreggiata.
3. **Le altre seguono il terreno** (`roads::smooth_curve`). Sono curve lisce a curvatura continua, con raggio minimo
   15 m per la secondaria e 8 m per la pista, sempre entro la loro pendenza.
4. **Borghi a griglia** (`kit::village_streets`). Attorno ai lotti di un borgo c'è un anello di strada asfaltata, più
   un vicolo fino alla rete. Sulle strade non cresce niente.
5. **In città il fiume si attraversa solo sui ponti.**
   - Un ramo cerca prima una via con le uscite lontane dai guadi e con un ponte possibile.
   - Se non la trova entro la pendenza, rifà la ricerca come altrove e tiene la più dolce delle due.
   - Così il ramo della 1017 che passava 65 m oltre la sua pendenza ora passa sul ponte.

Righe T11 nuove (T4, 50 semi):

| Verifica | Media | Mediana | Max |
|---|---|---|---|
| strade principali: svolte per km | 16,2 | 18,5 | 30,8 |
| strade principali: quota di lunghezza a 0° o 90° | 0,31 | 0,31 | 0,76 |
| altre strade: cambi di curvatura bruschi per km | 7,8 | 0 | 58,8 |
| archi sotto il raggio minimo, strade principali | 2,3 | 2 | 9 |
| ... altre strade | 0,78 | 1 | 3 |
| incroci sotto 60° | 0,28 | 0 | 2 |

Le righe vecchie, città in pianura → strade:

| Verifica | Prima | Dopo |
|---|---|---|
| tratti sopra la pendenza della loro classe | 0,14 | 0,20 |
| metri del tronco sopra la sua pendenza | 0,07 | 0,14 |
| metri delle altre strade sopra la loro | 1,36 | 1,60 |
| celle di strada sotto l'acqua | 27,7 | 19,2 |
| ponti / guadi delle strade | 0,46 / 0,32 | 0,48 / 0,34 |
| capi di strada laterali a un ponte | 0,04 | 0,10 |
| edifici abitabili | 28,4 (mediana 16) | 28,7 (mediana 17) |
| tempo di generazione (ms) | 368 | 256 |

Il resto di T11 (fondazioni, lotti, rovine, bosco) si muove di poco. Le strade più larghe spostano qualche albero e
qualche conca colmata.

La suite ha due test da aggiornare:
- Le pitture dell'intonaco ora si contano sul seme 1958: il borgo del 1957 ha una sola casa intonacata.
- Nella città 1955 un voxel di muro di una casa sta sul selciato un voxel sotto la scatola di un marciapiede. Il test
  ora lo conta appoggiato, come già i voxel ai lati della scatola.

**Problemi noti.**
- Sui pendii la principale fa ancora qualche S a 45°.
- La quota a 0°/90° è bassa (0,31). Le strade principali di una mappa da 192 m sono corte (160-200 m), quindi poche
  svolte fanno molte svolte per km.
- Gli archi sotto il raggio minimo vengono da svolte più strette di quanto l'arco riesca a raccordare.
- Non ci sono ancora muri di sostegno lungo le strade: le scarpate sono solo piani dritti.

## Revisione delle strade, le quattro correzioni del coordinatore (6 dicembre 2026)

Le correzioni vengono dalle foto della revisione. Le regole sono in T4 di design/terrain-rules.md.

1. **Vie della città e dei borghi in asfalto.**
   - La terra battuta marrone della foto della città era la vecchia foto, scattata prima della revisione, più le
     toppe dove l'asfalto si rompeva in terra.
   - Ora le vie maestre della città, una per asse attraverso il suo mezzo, sono in asfalto con la mezzeria gialla
     tratteggiata. Le altre sono in asfalto consumato, senza segnaletica e senza terra.
   - Anche le vie dei borghi sono in asfalto consumato.
2. **La principale senza S.**
   - Gli angoli si fondono in un rettilineo dove la via se ne scosta di 8 m al massimo (`road_jog_m`), restando
     asciutta per tutta la larghezza, entro la pendenza e senza tagli o riporti oltre i 6 m.
   - Dove il terreno sta più di 2,5 m sopra o sotto la carreggiata (`road_wall_m`), c'è un muro di sostegno in
     cemento («muro di sostegno», `kit::road_walls`) con le stesse tessere da 32 m dei muri di sponda.
   - Nuova vista `t12:tornante`: la curva più stretta della principale, almeno 100° su 15 m per lato.
3. **La carreggiata libera.**
   - La riga «oggetti sulla carreggiata» ora guarda ogni colonna della cella, da 0,25 m sopra il suo terreno, quindi
     vede anche rovine e macerie basse.
   - Il muro rotto di una rovina è al massimo di 7 m e finisce a 2 m dalle strade.
   - I bordi bianchi della principale prendono la distanza dal punto più vicino di tutto l'asse, non da ogni tratto
     da solo, quindi seguono l'arco senza zig-zag.
   - Il mucchio di mattoni rossi della foto dell'incrocio (1040) è il muro dei predoni: un ostacolo messo apposta
     sulla principale, che T11 esclude. Non è una rovina.
4. **I borghi a croce** (`kit::village_cross`).
   - Due vie si incrociano sulle fasce fra i lotti, nel punto con più lotti liberi lungo le due vie.
   - La piazza sta sull'angolo di un lotto all'incrocio. Fino a 7 case stanno sui lotti lungo le vie, contro la
     via, con la porta sulla via.
   - Una via va dalla prima casa all'ultima, quindi con poche case il borgo è una fila.
   - Il vecchio borgo di lotti singoli e il blocco di quattro con le case in cerchio non ci sono più. Fuori dai lotti
     resta il borgo in cerchio.

**Difetti trovati lungo la strada e corretti.**
- **Muro dei predoni sul ponte.** Nella 1049 (deserto, città in collina) era finito di traverso sull'unico ponte,
  dopo che lo spianamento aveva cambiato l'ordine delle estrazioni. Nessuno scafo arrivava all'uscita.
  - Ora sta a 12 m da ogni ponte o guado e dalla loro rampa.
  - Si posa dopo i ponti, che abbassano le rampe.
  - È fatto di voxel fini dal terreno vero. I cubi da 1 m sul metro intero della cella restavano sospesi sopra
    l'asfalto: erano i 384 voxel sospesi di prima.
  - Un test sulla 1049 controlla tutto questo, e senza la correzione fallisce.
- **Tralicci sui lotti dei borghi.** Un traliccio guardava solo la sua base di 6 m. Il braccio di un traliccio su un
  lotto di borgo cadeva su una cella di una casa e non veniva disegnato, così il cavo restava appeso al nulla. Ora
  il quadrato dei suoi bracci dev'essere libero.

Le righe T11 cambiate rispetto al commit delle strade (50 semi):

| Verifica | Strade | Correzioni |
|---|---|---|
| strade principali: svolte per km | 16,2 | 11,3 |
| strade principali: quota di lunghezza a 0° o 90° | 0,31 | 0,28 |
| archi sotto il raggio minimo, strade principali | 2,3 | 1,7 |
| muri di sostegno delle strade principali (m) | (nuova) | 40,5 (mediana 20, max 344) |
| oggetti sulla carreggiata, anche rovine e macerie | 0 (vecchia misura) | 0 |
| voxel costruiti sospesi | 7,7 (max 384) | 0 |
| metri del tronco sopra la sua pendenza | 0,14 | 0,22 |
| metri delle altre strade sopra la loro | 1,6 | 2,1 |
| edifici abitabili | 28,7 (mediana 17) | 31,5 (mediana 16) |
| tempo di generazione (ms) | 256 | 299 |

**Problemi noti.**
- **La S dopo il ponte di s1** non è sparita. La principale esce dal ponte e 20 m più avanti passa un affluente a
  guado. Ponte e guado sono punti fissi della via, e il tratto fra loro è troppo corto per bracci dritti e un arco.
  Serve una regola nella ricerca: due attraversamenti della principale lontani almeno 40 m.
- **Nessuna mappa del campione ha un vero tornante.** La vista `t12:tornante` mostra la curva più stretta, che su
  s1 è quella S.
- **I muri di sostegno** lungo una principale a 45° stanno su celle a scaletta e si leggono come pilastri vicini.
- **Nel borgo a croce** una via con poche case fa un angolo a L con l'altra, invece di passarla.

## Dettaglio per seme (valori di partenza)

| Seme | Mappa | Lato | Piedi | Scafo | Via m | Cop. via | Disg. | Strozz. m | Morto | Alti/vedono | Scafo nasc. | Accessi | Edifici | ms | Sospesi |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1000 | bioma ash, city, creste e passi, mappa aperta | 192 | sì | sì | 161 | 0.41 | 7 | 4.8 | 0.77 | 5/2 | 119/162/147 | 1 | 55 | 189 | 0 |
| 1001 | bioma desert, city, colline, mappa aperta | 192 | sì | sì | 191 | 0.41 | 5 | 13.3 | 0.79 | 5/3 | 95/136/119 | 1 | 55 | 202 | 0 |
| 1002 | bioma forest, city, altipiani, mappa aperta | 192 | sì | sì | 183 | 0.57 | 6 | 8.5 | 0.86 | 5/4 | 136/169/156 | 1 | 42 | 190 | 6 |
| 1003 | bioma ice, city, fiume largo, mappa aperta | 192 | sì | sì | 188 | 0.41 | 5 | 8.0 | 0.71 | 5/3 | 232/293/271 | 1 | 44 | 177 | 0 |
| 1004 | bioma ash, rural, fiume largo, mappa valle tra pareti di roccia | 224 | sì | sì | 255 | 0.50 | 6 | 14.8 | 0.60 | 5/5 | 377/540/491 | 1 | 21 | 196 | 0 |
| 1005 | bioma desert, rural, creste e passi, mappa valle tra pareti di roccia | 224 | sì | sì | 208 | 0.46 | 6 | 18.0 | 0.79 | 5/5 | 477/597/550 | 1 | 21 | 183 | 0 |
| 1006 | bioma forest, rural, colline, mappa conca tra le montagne | 192 | sì | sì | 183 | 0.44 | 5 | 12.5 | 0.40 | 5/4 | 318/451/400 | 1 | 16 | 140 | 0 |
| 1007 | bioma ice, rural, altipiani, mappa conca tra le montagne | 192 | sì | sì | 198 | 0.38 | 5 | 13.7 | 0.80 | 5/5 | 320/382/359 | 1 | 16 | 136 | 0 |
| 1008 | bioma ash, villages, altipiani, mappa aperta | 192 | sì | sì | 187 | 0.48 | 5 | 8.0 | 0.80 | 5/4 | 218/270/256 | 1 | 26 | 138 | 0 |
| 1009 | bioma desert, villages, fiume largo, mappa aperta | 192 | sì | sì | 147 | 0.49 | 7 | 8.0 | 0.51 | 5/5 | 260/340/300 | 1 | 24 | 147 | 0 |
| 1010 | bioma forest, villages, creste e passi, mappa aperta | 192 | sì | sì | 170 | 0.37 | 6 | 9.7 | 0.82 | 5/4 | 220/243/234 | 1 | 21 | 134 | 0 |
| 1011 | bioma ice, villages, colline, mappa aperta | 192 | sì | sì | 162 | 0.53 | 7 | 8.0 | 0.50 | 5/3 | 383/506/477 | 1 | 17 | 140 | 0 |
| 1012 | bioma ash, wild, colline, mappa valle tra pareti di roccia | 224 | sì | sì | 213 | 0.40 | 7 | 18.1 | 0.68 | 5/2 | 421/554/515 | 1 | 19 | 191 | 0 |
| 1013 | bioma desert, wild, altipiani, mappa valle tra pareti di roccia | 224 | sì | sì | 216 | 0.50 | 7 | 13.3 | 0.83 | 5/5 | 635/850/787 | 1 | 15 | 182 | 0 |
| 1014 | bioma forest, wild, fiume largo, mappa conca tra le montagne | 192 | sì | sì | 166 | 0.29 | 6 | 8.0 | 0.32 | 5/5 | 463/559/528 | 1 | 15 | 127 | 0 |
| 1015 | bioma ice, wild, creste e passi, mappa conca tra le montagne | 192 | sì | sì | 175 | 0.54 | 5 | 13.7 | 0.77 | 5/5 | 270/318/297 | 1 | 11 | 129 | 0 |
| 1016 | bioma ash, city, creste e passi, mappa aperta | 192 | sì | sì | 214 | 0.38 | 5 | 8.0 | 0.74 | 5/4 | 111/133/125 | 1 | 67 | 188 | 0 |
| 1017 | bioma desert, city, colline, mappa aperta | 192 | sì | sì | 168 | 0.64 | 6 | 4.0 | 0.78 | 5/2 | 47/55/53 | 1 | 46 | 181 | 0 |
| 1018 | bioma forest, city, altipiani, mappa aperta | 192 | sì | sì | 151 | 0.38 | 6 | 12.0 | 0.75 | 5/4 | 273/380/340 | 1 | 46 | 177 | 0 |
| 1019 | bioma ice, city, fiume largo, mappa aperta | 192 | sì | sì | 188 | 0.21 | 5 | 8.0 | 0.50 | 5/2 | 137/174/160 | 1 | 51 | 182 | 0 |
| 1020 | bioma ash, rural, fiume largo, mappa valle tra pareti di roccia | 224 | sì | sì | 209 | 0.56 | 6 | 12.8 | 0.47 | 5/3 | 440/558/534 | 1 | 23 | 186 | 0 |
| 1021 | bioma desert, rural, creste e passi, mappa valle tra pareti di roccia | 224 | sì | sì | 204 | 0.32 | 6 | 11.7 | 0.80 | 5/5 | 321/437/402 | 1 | 20 | 177 | 0 |
| 1022 | bioma forest, rural, colline, mappa conca tra le montagne | 192 | sì | sì | 145 | 0.42 | 7 | 12.0 | 0.70 | 5/5 | 332/424/388 | 1 | 17 | 129 | 0 |
| 1023 | bioma ice, rural, altipiani, mappa conca tra le montagne | 192 | sì | sì | 170 | 0.60 | 6 | 8.0 | 0.33 | 5/5 | 435/555/523 | 1 | 16 | 121 | 0 |
| 1024 | bioma ash, villages, altipiani, mappa aperta | 192 | sì | sì | 185 | 0.57 | 5 | 14.8 | 0.52 | 5/2 | 258/347/326 | 1 | 24 | 128 | 0 |
| 1025 | bioma desert, villages, fiume largo, mappa aperta | 192 | sì | sì | 162 | 0.51 | 4 | 8.0 | 0.68 | 5/3 | 175/220/204 | 1 | 24 | 127 | 0 |
| 1026 | bioma forest, villages, creste e passi, mappa aperta | 192 | sì | sì | 147 | 0.60 | 7 | 8.0 | 0.77 | 5/5 | 154/186/180 | 1 | 28 | 134 | 0 |
| 1027 | bioma ice, villages, colline, mappa aperta | 192 | sì | sì | 154 | 0.07 | 6 | 12.0 | 0.73 | 5/4 | 86/106/99 | 1 | 19 | 136 | 0 |
| 1028 | bioma ash, wild, colline, mappa valle tra pareti di roccia | 224 | sì | sì | 259 | 0.67 | 7 | 13.3 | 0.88 | 5/4 | 78/98/89 | 1 | 17 | 164 | 0 |
| 1029 | bioma desert, wild, altipiani, mappa valle tra pareti di roccia | 224 | sì | sì | 176 | 0.27 | 7 | 14.0 | 0.16 | 5/5 | 834/1085/988 | 1 | 17 | 166 | 0 |
| 1030 | bioma forest, wild, fiume largo, mappa conca tra le montagne | 192 | sì | sì | 261 | 0.22 | 5 | 13.7 | 0.68 | 5/5 | 554/663/631 | 1 | 15 | 119 | 0 |
| 1031 | bioma ice, wild, creste e passi, mappa conca tra le montagne | 192 | sì | sì | 166 | 0.21 | 5 | 8.5 | 0.71 | 5/5 | 195/240/227 | 1 | 14 | 151 | 0 |
| 1032 | bioma ash, city, creste e passi, mappa aperta | 192 | sì | sì | 169 | 0.38 | 7 | 12.0 | 0.72 | 5/3 | 97/116/109 | 1 | 64 | 189 | 18 |
| 1033 | bioma desert, city, colline, mappa aperta | 192 | sì | sì | 180 | 0.48 | 6 | 8.0 | 0.70 | 5/4 | 93/113/105 | 1 | 37 | 180 | 0 |
| 1034 | bioma forest, city, altipiani, mappa aperta | 192 | sì | sì | 202 | 0.40 | 5 | 8.0 | 0.66 | 5/3 | 212/244/237 | 1 | 67 | 221 | 0 |
| 1035 | bioma ice, city, fiume largo, mappa aperta | 192 | sì | sì | 192 | 0.08 | 5 | 9.7 | 0.82 | 5/5 | 1/2/2 | 1 | 35 | 180 | 0 |
| 1036 | bioma ash, rural, fiume largo, mappa valle tra pareti di roccia | 224 | sì | sì | 223 | 0.50 | 7 | 11.3 | 0.94 | 5/5 | 220/275/262 | 1 | 22 | 202 | 0 |
| 1037 | bioma desert, rural, creste e passi, mappa valle tra pareti di roccia | 224 | sì | sì | 202 | 0.54 | 8 | 14.5 | 0.74 | 5/5 | 541/670/624 | 1 | 22 | 176 | 0 |
| 1038 | bioma forest, rural, colline, mappa conca tra le montagne | 192 | sì | sì | 161 | 0.42 | 7 | 5.7 | 0.49 | 5/4 | 386/466/439 | 1 | 17 | 134 | 0 |
| 1039 | bioma ice, rural, altipiani, mappa conca tra le montagne | 192 | sì | sì | 189 | 0.49 | 5 | 16.0 | 0.77 | 5/5 | 310/349/331 | 1 | 16 | 131 | 0 |
| 1040 | bioma ash, villages, altipiani, mappa aperta | 192 | sì | sì | 152 | 0.57 | 7 | 7.7 | 0.24 | 5/3 | 313/421/386 | 1 | 30 | 138 | 0 |
| 1041 | bioma desert, villages, fiume largo, mappa aperta | 192 | sì | sì | 178 | 0.36 | 6 | 4.0 | 0.85 | 5/5 | 218/312/284 | 1 | 28 | 142 | 0 |
| 1042 | bioma forest, villages, creste e passi, mappa aperta | 192 | sì | sì | 171 | 0.68 | 6 | 11.3 | 0.79 | 5/3 | 314/384/364 | 1 | 22 | 126 | 0 |
| 1043 | bioma ice, villages, colline, mappa aperta | 192 | sì | sì | 153 | 0.63 | 7 | 12.0 | 0.56 | 5/5 | 399/499/461 | 1 | 21 | 137 | 0 |
| 1044 | bioma ash, wild, colline, mappa valle tra pareti di roccia | 224 | sì | sì | 187 | 0.30 | 7 | 12.0 | 0.37 | 5/4 | 227/292/262 | 1 | 23 | 180 | 0 |
| 1045 | bioma desert, wild, altipiani, mappa valle tra pareti di roccia | 224 | sì | sì | 214 | 0.39 | 7 | 12.0 | 0.49 | 5/4 | 433/611/542 | 1 | 16 | 172 | 0 |
| 1046 | bioma forest, wild, fiume largo, mappa conca tra le montagne | 192 | sì | sì | 250 | 0.47 | 4 | 6.0 | 0.79 | 5/4 | 423/527/499 | 1 | 16 | 126 | 0 |
| 1047 | bioma ice, wild, creste e passi, mappa conca tra le montagne | 192 | sì | sì | 182 | 0.46 | 6 | 14.5 | 0.50 | 5/5 | 282/368/346 | 1 | 16 | 120 | 0 |
| 1048 | bioma ash, city, creste e passi, mappa aperta | 192 | sì | sì | 157 | 0.22 | 6 | 9.7 | 0.64 | 5/2 | 59/80/74 | 1 | 87 | 194 | 0 |
| 1049 | bioma desert, city, colline, mappa aperta | 192 | sì | sì | 147 | 0.43 | 6 | 6.0 | 0.64 | 5/2 | 61/84/76 | 1 | 55 | 187 | 0 |

