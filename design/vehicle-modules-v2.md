# Piano: sistemi base per scafo e come si vedono sul modello (v2)

> Rustline Commander · approvato dal direttore il 2026-11-29 · sostituisce `design/vehicle-modules-plan.md`
> (punti di attacco e moduli a carico, iteration 16-18, superati dai 9 sistemi standard dell'iteration 61).
> Richiesta: "andrei avanti con i moduli base … alcuni moduli però non sono disponibili; per esempio il vano
> ampliato per i carri armati non è possibile, può essere sostituito da maniglie a cui i soldati si attaccano.
> In generale, i tre scafi base devono avere differenze sostanziali nel gameplay … trovare come mostrarli sul
> modello in modo coerente (l'upgrade della radio potrebbe modificare come l'antenna evolve: antennina base,
> antenna a dipolo, antenna satellitare)". Approvando: "Aggiungi ai concept le armi principali, dobbiamo modellare
> meglio".

## Com'è oggi (2026-11-29)

- 9 sistemi standard (`STD_SYSTEMS` in `js/modules.js`), 3 livelli ciascuno, con gli stessi effetti su tutti
  gli scafi (anche il Vano ampliato sull'MBT).
- Gli scafi differiscono per pochi moltiplicatori (`hull_*` in `config.js`, `HULLS` in `js/systems/vehicle.js`):
  salute, velocità, rotazione, danni subiti, posti 4/2/0, slot avanzati 4/3/2, arma di partenza.
- Gli aspetti dei livelli sono scatole disegnate in codice (`js/content/base/modules.js`, `HULL_DIM`), uguali
  per tutti gli scafi; livelli ripetuti (stabilizzatore 1 e 2, cingoli 1 e 2), al livello 3 alcuni pezzi del
  livello prima spariscono, diversi pezzi cadono nella zona libera del cannone. Solo le lamiere frontali sono un
  modulo Blender adattato a ogni scafo. In gioco gli aspetti sono spenti (`SHOW_UPGRADE_LOOKS`), restano le armi.

## A. Tre scafi diversi nel gioco

| | APC modulare | Carro leggero | MBT |
|---|---|---|---|
| Ruolo | trasporto e comando | esplorazione e aggiramento | sfondamento |
| Forza unica | vano interno (fanti protetti), radio con più raggio di base, 4 slot | il più veloce e agile, vede più lontano, 3 slot | corazza frontale spessa, cannone pesante, abbatte alberi e muri leggeri, 2 slot |
| Debolezza | corazza sottile ovunque | sagoma fragile, nessun vano | lento, torretta lenta di base, nessun vano |
| Armi | fino al 75 mm | fino al 75 mm | 105 mm e oltre |

Sistemi per scafo:
- **Vano truppe** solo sull'APC (+2 posti interni a livello).
- **Maniglie** al suo posto sui carri: soldati aggrappati fuori, esposti a colpi ed esplosioni (leggero 2/3/4,
  MBT 2/4/6). Sull'MBT, con soldati a bordo la torretta non brandeggia verso il retro (il cannone passerebbe sopra
  di loro).
- Gli altri sistemi su tutti gli scafi, con un peso per scafo (per esempio il Motore dà meno all'MBT, la Corazza
  di più); tutti i valori in `config.js`.

## B. L'aspetto: far evolvere un pezzo che c'è già

Ogni sistema ha un posto fisso sul modello, dato dagli agganci di ogni scafo. Ogni livello è un set completo:
salendo di livello nessun pezzo sparisce.

| Sistema | Liv. 1 | Liv. 2 | Liv. 3 | Dove |
|---|---|---|---|---|
| Radio | due antenne a stilo e scatola radio | antenna a dipolo o telescopica con traversa | antenna satellitare (cupola o parabola) | retro della torretta, l'antenna che c'è già |
| Torretta | paraschegge sull'anello | carter del motore elettrico nel cesto | idraulica: carter, tubi, alette | anello e cesto |
| Stabilizzatore | giroscopio sul fianco della torretta | attuatori sulla culla del cannone | mirino stabilizzato sul tetto | torretta |
| Arma principale | manicotto termico | canna più lunga | freno di bocca o sensore di volata | stazioni lungo la canna, per arma |
| Coassiale | canna pesante | raffreddata ad acqua | binata a nastro | mantelletto |
| Corazza | lamiere sul glacis | più piastre o gonne sui fianchi | blocchi compositi o reattivi su glacis e guance | glacis, fianchi, torretta, sulle pareti inclinate |
| Motore | scarichi nuovi | griglie maggiorate e filtri sui parafanghi | turbo: camini e fumo più forte | retro e parafanghi, mai sul ponte |
| Cingoli | maglie larghe (il cingolo vero cambia larghezza) | ramponi e parafango lungo | ruote e tendicingolo rinforzati | il rodiggio vero |
| Vano (APC) | feritoie sui fianchi | portelli sul tetto | portellone posteriore a rampa | scafo dell'APC |
| Maniglie (carri) | corrimano | sedili sui parafanghi | piattaforme schermate, soldati seduti visibili | fianchi, parafanghi, retro |

Anche le armi principali (cannoncino 25 mm, mitragliatrice pesante, lanciagranate, 75 mm, 105 mm, lanciarazzi,
lanciafiamme) diventano modelli propri, con la loro culla e il loro mantelletto, invece di una canna allungata.
Nello Studio ci sono anche railgun, laser, lanciamissili multiplo e obice di artiglieria (richiesti il
2026-11-29): per ora solo concept, nel gioco non esistono ancora; come funzioneranno è nella sezione F.

## F. Le armi nuove: come funzionano (approvato il 2026-11-30)

Richiesta: "Prima di modellare vorrei proponessi il funzionamento meccanico di quelle nuove (laser, railgun, obice
ecc). Devono avere un twist, un punto di forza, una debolezza e uno stile di gioco unico". Approvando: "Vai avanti
così". Ognuna usa una regola che il gioco ha già e riempie un posto che le sei armi di oggi lasciano vuoto (il
lanciagranate resta la parabola corta a vista, il lanciarazzi il colpo preciso contro i carri, il 105 il colpo
pesante diretto). I livelli 1-3 dell'Arma principale seguono i pezzi dei concept. Nessuna usa i quattro tipi di
colpo (HE, AP, FRAG, INC). Tutti i valori vanno in `config.js`.

| Arma | Twist | Forza | Debolezza | Stile |
|---|---|---|---|---|
| Railgun | colpo da caricare tenendo premuto: da fermo ~1,5 s, in movimento più del doppio; più carica, più gittata e più strati trapassati | proiettile senza scoppio che attraversa in linea retta muri, rocce, alberi e più mezzi, scavando un tunnel | quasi nulla sulla fanteria sparsa, un colpo ogni 4-5 s, tenere la carica oltre il massimo scalda; il lampo rivela il mezzo ai nemici nel raggio | cecchino pesante: dietro una collina, le squadre indicano i mezzi, li buchi attraverso le coperture |
| Laser | raggio continuo e istantaneo, esatto anche in corsa, che segue la torretta e non il mouse: mentre la torretta ruota taglia ciò su cui passa | il danno cresce sullo stesso bersaglio; taglia muri sottili, alberi, teli e accende il fuoco; nessuna munizione | calore: dopo ~4 s si blocca finché non si raffredda; fumo, polvere e incendi lo attenuano molto; poco sulla roccia e sui muri spessi | la spazzata: linee sul campo, una fila di fanti in un passaggio, gestendo il calore |
| Obice | tiro indiretto su qualsiasi punto visto da una tua squadra nel raggio radio, anche fuori vista e dietro le montagne | l'esplosione più grande e la gittata più lunga: crateri, abbatte edifici, rocce e coperture | gittata minima 25-30 m; volo di 2-3 s; per sparare si mette in batteria (fermo, 1-2 s per ripartire); ricarica lenta | comandante d'artiglieria: indietro, fanti e cecchini avanti come occhi; senza squadre in contatto è quasi disarmato |
| Lanciamissili multiplo | salva: tenendo premuto si segnano col cursore fino a 12 punti, al rilascio parte un razzo per punto a raffica | satura un'area in 2 s: il migliore contro gruppi, orde e basi; spiana un fronte largo di strutture | ricarica solo a cassone intero, ~12 s e da fermo, intanto resta la coassiale; razzi singoli imprecisi; il soffio ferisce le squadre dietro e si vede da lontano | colpisci e sparisci: ti avvicini, scarichi, ti ritiri a ricaricare |

Livelli:
- Railgun: 1 alette di raffreddamento, carica più rapida; 2 rotaie lunghe e secondo banco di condensatori, più
  strati trapassati (dall'iterazione 109 non più gittata); 3 anello stabilizzatore e raffreddamento a liquido, la carica tenuta in movimento non scende.
- Laser: 1 radiatori maggiorati, più tempo prima del blocco; 2 secondo obiettivo, il danno cresce più in fretta e il
  fumo lo ferma meno; 3 emettitori gemelli, due raggi affiancati e una striscia più larga.
- Obice: 1 calcatoio, ricarica più veloce; 2 canna lunga, distanza minima x0,6 (dall'iterazione 109, non più gittata); 3 calcolatore balistico e radar, tiro più
  stretto (x0,5); dall'iterazione 110 il punto di caduta si vede sempre, con ogni colpo dall'alto.
- Lanciamissili: 1 rastrelliera, ricarica più breve; 2 secondo cassone, 6 razzi in più (18 a cassone, dall'iterazione 112; prima 24); 3 missili
  guidati, i razzi segnati su un mezzo lo inseguono.

Costi (rottami): Railgun 650, Laser 520, Obice 500, Lanciamissili 420. Scafi: per ora tutte le armi su tutti gli
scafi (il direttore, 2026-11-30: "per ora tieni tutte le armi su tutti gli scafi, valuterò poi se riservare certe armi
a scafi specifici"); il gioco sa già limitare un'arma ad alcuni scafi (`hulls` in `arsenal.js`, `weaponFits`).

In gioco dal 2026-11-30 (iterazione 105, `js/systems/heavyweapons.js`, valori `rail_*`, `laser_*`, `how_*`, `salvo_*`
in `config.js`): meccanica e livelli come sopra; il modello è ancora la canna base allungata, i modelli Blender
aspettano la scelta dei concept.

## G. Le armi in gioco: caratteristiche (2026-11-30)

Richiesta: "prepari una tabella con le caratteristiche di tutte le armi in gioco, inclusa gittata". Valori base
(Arma principale a livello 0), letti dal gioco. Gittata: oltre, il colpo cade alla gittata. Danno/s: danno diretto diviso il ciclo di fuoco, su un
bersaglio, prima di corazza e tipo di danno.

Rivista il 2026-11-30 (iterazione 106, "lavoriamo sulle caratteristiche di tutte le armi in gioco"): ogni arma a
proiettile ha la sua gittata, costruita sulla vista (il carro vede a 50 m, i fanti a 34, cecchini ed esploratori a
54); mirando oltre, il cerchio diventa grigio, l'HUD dice FUORI GITTATA e il colpo cade alla gittata. Il 75 mm
ricarica in 2,2 s (era 2,6); il laser cresce fino a x3 (era x4) e arriva a 60 m (era 70).

Rivista ancora il 2026-11-30 (iterazione 109; il direttore: "le gittate dei tiri eccedono il massimo livello di zoom
della vista del giocatore; valuta di ridefinire le gittate (in base allo stile di gioco dell'arma) e di aumentare
leggermente lo zoom"): lo zoom massimo passa da 130 a 160 con una vista un po' più radente (52° invece di 56°), e
così si vedono circa 72 m davanti al carro, 77 di lato e 42 dietro. Ogni gittata ora sta dentro la vista, al massimo
70 m, e segue il ruolo dell'arma: corta per chi spara in corsa o a contatto (lanciafiamme 16, lanciagranate 40,
25 mm e laser 45-48), media per i cannoni e il lanciarazzi (55-60), lunga per le armi da fermo (lanciamissili 65,
railgun 68, obice 70). I livelli non allungano più la gittata oltre la vista.

Bilanciamento (iterazione 112, 2026-11-30; il direttore: "voglio ora che ragioni sul bilanciamento dei vari sistemi
d'arma", poi "Applicale tutte"). Nei numeri si vedeva: livelli tutti uguali (ricarica -10%, danno +8% a livello, x1,8
al terzo), il 25 mm gratuito sopra ogni cannone per danno al secondo, la coassiale a 78 danni/s, il lanciarazzi che
toglieva al 105 il ruolo contro i mezzi, il secondo cassone che raddoppiava il lanciamissili (131 di media), il
lanciafiamme dominato dal 25 mm, il railgun caro e lento, l'obice a 24 al primo livello. Cambiato:
- livelli generici più leggeri: ricarica -6% e danno +5% a livello (`std_gun_k` 0,06; era 0,1); i perk con nome
  restano, e pesano di più nel totale;
- 25 mm: ricarica 0,45 s (era 0,35), 49 danni/s al livello 0 e 68 al terzo: resta l'arma contro fanti e mezzi
  leggeri, sotto i cannoni;
- coassiale: danno 5 (era 7), 56 danni/s a raffica, circa 27 di media col calore;
- 75 mm: perforazione 110 mm (era 90), passa il frontale dei carri: il generalista;
- 105 mm: scoppio 3,6 m (era 3,05) e peso 1,0 (era 1,3): il cannone d'assalto, il migliore contro gruppi e strutture;
- lanciarazzi: danno 130 (era 150), resta il più forte contro i mezzi ma non annulla il 105;
- lanciamissili: il secondo cassone aggiunge 6 razzi (`salvo_pod2`), non un cassone intero;
- lanciafiamme: 20 m (era 16) e 75 danni/s (era 60), il rischio di stare a contatto è pagato;
- railgun: carica 1,5 s (era 2) e 270 di danno (era 240), circa 45 danni/s contando la carica;
- obice: ricarica 5,5 s (era 7), calcatoio x0,8 (era x0,7): 31 danni/s al primo livello, il salto del calcatoio è
  più piccolo.

| Arma | Scafi | Costo | Tipo di danno | Danno | Ciclo | Danno/s | Gittata | Perforazione | Scoppio | Colpi | In movimento | Peso |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Cannoncino 25 mm | tutti | 0 | HE/AP/FRAG/INC | 22 | 0,45 s | 49 | 48 m | 30 mm | 0,75 | 60 | dispersione x0,6 | 0 |
| Lanciagranate | tutti | 180 | HE/AP/FRAG/INC | 55 | 1,1 s | 50 | 8-40 m, parabola alta | 20 mm | 2,2 | 36 | x1 | 0,2 |
| Cannone 75 mm | tutti | 280 | HE/AP/FRAG/INC | 110 | 2,2 s | 50 | 55 m | 110 mm | 2,1 | 30 | x0,85 | 0,7 |
| Cannone 105 mm | tutti | 460 | HE/AP/FRAG/INC | 187 | 3,6 s | 52 | 60 m | 140 mm | 3,6 | 20 | x1,6 | 1,0 |
| Lanciarazzi a carica cava | tutti | 380 | carica cava | 130 | 2,6 s | 50 | 55 m | 180 mm a ogni distanza | 0,9 | 14 | x1,1 | 0,4 |
| Lanciafiamme | tutti | 200 | fuoco | 75/s | continuo | 75 | 20 m | — | — | 7 s di carburante, torna da solo | x1 | 0,3 |
| Railgun | tutti | 650 | perforante | 270 a piena carica, su ogni bersaglio in linea | 1,5 s di carica + 4,5 s | 45 | 68 m | 320 mm, trapassa 7 m di solido | — | infiniti | carica x2,3 più lenta | 1,2 |
| Laser | tutti | 520 | fuoco (fanti), carica cava (mezzi) | 26/s, fino a x3 sullo stesso bersaglio | continuo, 4 s al blocco | 26-78 | 45 m | 45-135 mm | — | infiniti, calore | esatto | 0,6 |
| Obice | tutti | 500 | esplosivo dall'alto | 170 | 5,5 s | 31 | 22-70 m (13-70 al liv. 2), solo punti visti | — | 4,2 | infiniti | solo da fermo | 1,4 |
| Lanciamissili multiplo | tutti | 420 | esplosivo | 55 a razzo, 12 razzi in 2 s | salva + 12 s di ricarica da fermo | 47 (660 a salva) | 10-65 m | — | 2,3 | 12 a cassone | Maiusc + click sui bersagli | 0,8 |
| Coassiale (tasto destro) | tutti | — | proiettile | 5 | 0,09 s | 56 | 46 m | 4 mm | — | infiniti, calore | x1 | — |

## E. Sistemi avanzati (reintegrati il 2026-11-29)

Nel gioco non sono mai spariti: i 14 di `js/content/base/arsenal.js` si montano negli slot avanzati (APC 4,
leggero 3, MBT 2). Erano spariti solo dal piano e dallo Studio, e i loro aspetti in gioco sono spenti con gli
altri (`SHOW_UPGRADE_LOOKS`). Richiesta: "Voglio che li reintegri, e aggiungine altri".

- Ogni sistema avanzato è **un pezzo solo** (nessun livello), con un aggancio suo che non si sovrappone a quelli
  dei sistemi base; nello Studio ha una scheda nel gruppo "Sistemi avanzati", tavola "Sistema avanzato".
- La Corazza base resta fatta di lamiere e blocchi imbullonati: gabbia, gonne e corazza reattiva sono avanzati.

| Sistema | Tipo | Aspetto | Dove |
|---|---|---|---|
| Gabbia antirazzo | passivo | griglia di barre staccata dallo scafo | fianchi, retro, torretta |
| Minigonne | passivo | pannelli incernierati sopra i cingoli | fianchi |
| Corazza reattiva | passivo | mattoni con coperchio imbullonato | glacis e fronte della torretta |
| Visore termico | passivo | scatola con lente scura e otturatore | tetto della torretta |
| Kit autoriparante | passivo | braccio saldatore ripiegato, bombole | retro dello scafo |
| Rastrelliera extra | passivo | cassa con pannelli di sfogo | cesto della torretta |
| Lama apripista | passivo | lama su due bracci e pistoni | fronte |
| Radar di scoperta | passivo | barra fessurata su albero corto | retro della torretta |
| Infermeria da campo | passivo | armadietto, barelle, tenda | fianco dello scafo |
| Lanciafumogeni | attivo | due batterie di tubi inclinati | fianchi della torretta |
| Iniezione d'azoto | attivo | due bombole blu e tubi di rame | piastra posteriore |
| Saldatrice automatica | attivo | generatore, bombole, braccio | fianco dello scafo |
| Impulso radar | attivo | pannello piatto che si alza | retro della torretta |
| Lanciarazzi a salve | attivo | contenitore a quattro tubi su braccio | fianco della torretta |

Nuovi (proposti, solo concept: nel gioco vanno aggiunti con effetti, costi e test):

| Sistema | Tipo | Cosa fa | Aspetto |
|---|---|---|---|
| Mitragliatrice remota | passivo | seconda arma automatica che tira da sola ai fanti vicini | minitorretta con camera sul tetto |
| Protezione attiva | passivo | abbatte un razzo in arrivo ogni tanto | pannelli radar e lanciatori agli angoli della torretta |
| Mortaio di bordo | attivo | tiro curvo oltre le coperture | mortaio in cassa sul retro |
| Drone da ricognizione | attivo | scopre un'area lontana per qualche secondo | cassa di lancio con coperchio |
| Ripetitore da campo | attivo | posa un ripetitore che allarga il raggio radio | rastrelliera di tre beacon |
| Granate antiuomo | attivo | esplosione a corona contro i fanti vicini | anello di tubi alla base della torretta |
| Rete mimetica | attivo | da fermo il mezzo non si vede da lontano | rete arrotolata con pali sul fianco |
| Richiesta di fuoco | attivo | un colpo d'artiglieria su un punto dopo un ritardo | radio grande con stilo telescopico |
| Altoparlanti | attivo | i predoni vicini si fermano o scappano | trombe e sirena sulla torretta |

## C. Come si costruiscono

- Concept: nello Studio asset (hosted) ogni sistema ha una scheda con una tavola del pezzo nei livelli 1-3, ogni
  arma principale una sua scheda; il direttore sceglie la versione. Le tavole nuove: "Pezzo in tre livelli" e
  "Arma principale" (`tools/asset-pipeline/studio/seed.py`).
- Modelli: ogni livello è uno spec Blender adattato (come le lamiere frontali): una ricetta stesa sugli agganci di
  ogni scafo, una variante per scafo (`id@scafo`); il check verifica triangoli e zona libera del cannone.
- Agganci: un giro sui tre scafi aggiunge quelli che mancano (retro della torretta, scarichi, parafanghi, stazioni
  della canna) e dà a quelli sulle pareti oblique la loro inclinazione.
- In gioco: un sistema con i livelli costruiti in Blender (concept approvato nello Studio) si vede sempre, anche in
  partita (il direttore, 2026-11-29: "accendi in partita sempre i moduli che abbiamo approvato"); oggi Cingoli,
  Radio, Coassiale, Corazza, Motore, Stabilizzatore, Torretta e tutte le dieci armi. `SHOW_UPGRADE_LOOKS` resta
  spento solo per gli aspetti ancora disegnati in codice; alla fine spariscono `HULL_DIM` e le scatole disegnate in
  codice.
- Armi (dal 2026-11-29; tutte e dieci dal 2026-11-30, iterazione 107): ogni arma è un modello Blender sul cannone di
  ogni scafo: 25 mm `WAC25`, 75 mm `WC75`, 105 mm `W105`, lanciafiamme `WFLAM`, lanciagranate `WGL` (concept v02),
  lanciarazzi `WRL` (v02), railgun `WRAIL` (v02), laser `WLAS` (v01), obice `WHOW` (v01), lanciamissili multiplo
  `WMLRS` (v01); il gruppo di base è `UPG.<tag>.0`. I cassoni dei lanciarazzi sono rialzati sul perno della culla, così
  girando la torretta non spazzano lo scafo. Montata quell'arma, il gioco nasconde la canna base e mostra il suo modello,
  con la volata dove la build l'ha segnata (`FX.muzzle.<tag>`); i livelli dell'Arma principale (1-3) stanno sopra.
  I pistoni dello Stabilizzatore (livello 2) hanno una versione per la
  canna base e una per ogni arma Blender (sul castello del 25 mm, sulla canna del 105 davanti alla piastra), e il
  gioco mostra quella dell'arma montata. La piastra del 105 lascia libero il lato della coassiale.
- Raggio laser (il direttore, 2026-11-30: "più visibile, spesso e con un glow e effetto di impatto con scintille contro
  i bersagli"): il raggio è un'asta con alone rosso largo, bagliore rosso e nucleo bianco, attenuato da fumo e polvere;
  dove tocca getta scintille (il doppio su un'unità che su un muro) e un lampo. Valori in `config.js`
  (`laser_beam_w`, `laser_core_w`, `laser_sparks`).
- Gittata e cerchio (iterazione 108; il direttore, 2026-11-30: "fai in modo che il cerchio di previsione caduta colpi
  sia coerente con la gittata"): la mira di ogni arma, anche le raffiche del 25 mm, si ferma alla sua gittata. Un
  proiettile che oltre il punto mirato non incontra nulla cade quasi a picco entro `shell_overfly` metri, quindi dentro
  il suo cerchio, invece di proseguire radente oltre la gittata. I cerchi di mira sono dipinti piatti all'altezza
  dell'impatto (su un edificio un disco sul tetto o sul muro, mai una colonna), con un riempimento visibile su ogni
  superficie: arancione per l'arma principale, giallo per la coassiale (tratteggiata), grigio fuori gittata o in
  ricarica (`aim_fill` per l'opacità).
- Mira col Maiusc (iterazione 108; il direttore, 2026-11-30: "Maiusc lo dedichiamo alla gestione dei bersagli
  multipli"): l'andatura cambia solo con Bloc Maiusc, il Maiusc tenuto non la cambia più. Le armi e i sistemi che
  lanciano più colpi si puntano col Maiusc, e mentre è premuto il click non spara l'arma principale:
  - iterazione 109 (il direttore: "premere e tenere premuto maiusc, spostare il mouse sul bersaglio, premere tasto
    sinistro… quando ha finito di designare i bersagli, rilascia maiusc: tutti i colpi partono"): col Maiusc tenuto
    ogni click sinistro segna un bersaglio, spostare il mouse non segna nulla; ogni click destro toglie l'ultimo
    bersaglio segnato (più click, a ritroso); al rilascio partono i colpi. Mentre il Maiusc è premuto il destro non
    spara la coassiale;
  - lanciamissili multiplo: fino a 12 bersagli (24 col secondo cassone), un razzo per bersaglio; sotto la distanza
    minima il click è rifiutato, oltre la gittata il bersaglio va al suo limite;
  - lanciafumogeni: premi il suo tasto (si mette in allerta, di nuovo per annullare), tieni Maiusc e clicca il punto;
    un nuovo click lo sposta, il destro lo toglie. Al rilascio la granata cade lì (entro `smoke_launch_range`); senza
    punto il lancio è annullato e il tempo di ricarica non parte. Il reticolo mostra in arancione dove cade e col bordo
    tratteggiato l'estensione massima del fumo;
  - lanciarazzi a salve: premi il tasto, tieni Maiusc, clicca fino a 4 punti e rilascia; i 4 razzi si dividono fra i
    punti; senza punti è annullato (`sys_rocket_range`, `sys_rocket_scatter`).
  Il tempo di ricarica parte al lancio, non quando si preme il tasto.
- Vista (iterazione 109; il direttore: "voglio anche che ruoti di più il punto di vista in orizzontale (alle spalle del
  mezzo) avvicinandoti al mezzo con lo zoom, la progressione deve essere più evidente"): avvicinando lo zoom la vista
  si abbassa verso l'orizzonte (da 52° a 20°, con una progressione regolare) e gira dietro lo scafo: allo zoom minimo
  è alle spalle del mezzo, a metà circa per due terzi, allo zoom massimo resta l'angolo scelto con Q/E
  (`cam_behind`, `cam_pitch_near`, `cam_pitch`, `cam_dist_max`).
- Fumo (iterazione 109; il direttore: "il fumo lanciato dal carro del giocatore deve avere maggior volume, quello
  delle granate fumogene dei soldati deve durare lo stesso periodo ma avere un volume minore"): la granata del carro
  fa una nube di 13 m di raggio, quella dei soldati di 4,5 m; entrambe durano 25 s (`smoke_radius`, `smoke_time`,
  `smoke_nade_r`, `smoke_nade_time`). La nube è un volume, a più altezze, rinnovato a ondate fino alla fine.
- Proiettili (iterazione 110; il direttore: "segna anche che i proiettili dovranno essere rappresentati in modo
  diverso, a seconda del tipo di proiettile (HE, AP ecc) e arma usata (granate, razzi ecc)", poi "Opzione ibrida,
  colpi dei nemici uguali ai miei"): la forma dice l'arma, il colore il tipo di colpo, la scia il peso. I colpi dei
  predoni sono disegnati con le stesse regole.
  - forma: proiettile con ogiva e una scia luminosa (25 mm piccolo, 75 mm medio, 105 mm grosso, l'AP più sottile e con
    la scia più lunga); granata tonda che rotola; razzo con alette e fiamma del motore (il guidato lampeggia verde in
    punta); razzo della salva più piccolo, con una scia bianca densa; proiettile d'obice scuro e pesante; molotov con
    la fiammella; fumogeno a cilindro che rotea;
  - colore del tipo: HE arancio, AP bianco-azzurro, FRAG giallo, incendiario rosso, HEAT ambra;
  - in volo: fumo dietro razzi, salve, fumogeni e granate, scintille dietro gli incendiari;
  - all'impatto, oltre all'esplosione: AP lampo bianco e scintille di metallo; FRAG un anello piatto di schegge e
    polvere; HEAT un getto di fuoco stretto in avanti; un colpo dall'alto alza una colonna di polvere. Un AP che
    rimbalza su un mezzo fa un lampo e qualche scintilla;
  - un colpo dall'alto (obice, mortai dei predoni, molotov) mostra dove cade: un anello arancione che si stringe fino
    all'impatto, grande quanto l'esplosione;
  - railgun: una sbarra blu elettrico che svanisce in un secondo, con archi che crepitano lungo il tiro.
- Squadre, fase 1 di 5 (iterazione 114; il direttore: "le icone dei soldati sono difficili da leggere; voglio che trovi
  un'iconografia più semplice, ispirata alle icone NATO, ma quadrate, magari con codice colore, sempre con il livello del
  soldato e la sua specializzazione; voglio anche che ogni soldato o soldatessa abbia un nome unico", poi "il movimento
  al passo non serve a nulla, metti solo corsa o stealth"). Le fasi approvate: 1 icone e nomi; 2 ordini semplificati,
  postura e composizioni delle squadre; 3 morale e reazioni autonome; 4 edifici (finestre, uscita, assalto con
  flashbang); 5 campi distrutti o catturati.
  - icone: un quadrato con la cornice nel colore della squadra e il simbolo della specializzazione ispirato alla NATO:
    X fuciliere, X tratteggiata recluta, X con la barra dell'arma mitragliere, mirino cecchino, diagonale esploratore,
    croce rossa medico, il ponte del genio geniere, fulmine radio, V rovesciata anticarro; per i mezzi l'ovale dei
    cingoli (carro leggero), l'ovale con la V (cacciacarri), la X sui cingoli (semicingolato), la linea sulle ruote
    (jeep). Sulle schede: la barra della salute a sinistra, il grado in tacche d'oro sopra, giallo se soppresso, un
    angolo d'oro quando può prendere un incarico. Sopra la testa di ogni soldato la stessa icona, più piccola, col grado;
  - nomi: ogni soldato o soldatessa ha nome e cognome unici nella campagna (45% donne), che restano da un settore
    all'altro; si leggono passando il mouse sull'icona e alla radio quando cade ("Mara Conti è caduta!");
  - andature: solo "Di corsa" (la solita: 1,25 volte più veloce, spara anche correndo con mira x0,7) e "Furtiva"; il
    passo normale è tolto (`run_speed`, `run_acc`).
- Squadre, fase 2a (iterazione 115; il direttore: "la gestione degli ordini è molto complessa, il giocatore è saturato
  di informazioni"): un click destro rapido dà l'ordine ovvio per ciò che c'è sotto il mouse (nemico: attacca; edificio:
  entra; carro comando: sali o seguimi; mezzo da trasporto: sali; terreno: vai al riparo, o assalto se la squadra è
  aggressiva); tenendo premuto il destro per 0,3 s si apre il menu, di quattro voci al massimo: l'ordine ovvio, fino a
  due adatti al bersaglio e ai mestieri della squadra (esci o scendi, ripara, soppressione, granata, piazza la
  mitragliatrice, fumogeno, raccogli, scorta) e Ripiega sul carro (Fermi qui sul carro). Regole d'ingaggio, andatura e
  formazione diventano un'unica postura, sulla scheda e col tasto I: Prudente (furtiva, risponde solo al fuoco),
  Normale (di corsa, spara a tutto, al riparo), Aggressiva (di corsa, un ordine sul terreno è un assalto). Escono dal
  menu: vai senza sparare, agguato, sorveglia il settore, aggiungi tappa, le impostazioni (`menu_hold`, `POSTURES`).
  Restano i tasti V, F, R, T, H, B, U, Z, X, C e Shift + click destro per le tappe.
- Squadre, fase 2b (iterazione 116; il direttore: "i cecchini dovrebbero essere battitori liberi, in squadra con al
  massimo un altro soldato (un esploratore aumenta la gittata; un medico cura automaticamente le truppe, un geniere
  aumenta la velocità di costruzione dei nidi di mitragliatrice [...])" e "i mitraglieri costruiscono i nidi di
  mitragliatrice in modo strano"). Composizioni: un cecchino sta da solo o con un compagno (`sniper_team` 2); al
  massimo un medico, un geniere, un radiofonista e un anticarro per squadra (`spec_max` 1) e due mitraglieri
  (`mg_max` 2); fucilieri, esploratori e reclute quanti ne stanno. Uno spostamento che rompe la regola è rifiutato
  via radio; nella scelta del mestiere la voce che la rompe è grigia con il motivo. Un soldato che diventa cecchino in
  una squadra grande ne esce in una squadra sua ("battitore libero"); se le squadre sono già al massimo, aspetta.
  Bonus: un esploratore accanto al cecchino porta gittata e vista del cecchino a x1,2 (`spotter_k`); un geniere nella
  squadra dimezza il tempo del nido e dei sacchi (`eng_nest_k` 0,5); il medico cura già da solo. Nido: il mitragliere
  si interra solo se c'è un fronte, cioè una minaccia o una direzione data dall'ordine (la freccia trascinata, Fortifica
  qui), mai verso dove guardava per caso; i sacchi sono una mezzaluna di cinque a 2 m, da -75° a +75° verso quel fronte
  (`nest_arc`, `nest_radius`); dove ci sono già sacchi non ne mette altri sopra; nel nido resta lì e non va a
  scavarne un altro. Il geniere mette sacchi da solo solo se la squadra tiene la posizione E c'è una minaccia, verso di
  essa. Cecchino: per una squadra con cecchino il click destro rapido sul terreno è "Appostati qui": il cecchino cerca
  entro 7 m il posto più alto con visuale libera e lontano dal nemico (`orderPerch`).
- Squadre, fase 3 (iterazione 117; il direttore: "vorrei inserire una meccanica di morale delle truppe, sia proprie che
  nemiche" e "i soldati dovrebbero essere più intelligenti e reagire in autonomia a pericoli"). Ogni fante, nostro e
  nemico, ha un morale da 0 a 100: i nostri partono da 70 più 6 a livello, i nemici da 60. Lo abbassano la
  soppressione (6 al secondo), le ferite (40 x la parte di salute persa), un compagno che cade entro 12 m (15) e, per i
  nemici, il nostro carro entro 14 m (5 al secondo); un nemico abbattuto vicino ne ridà 4. Dopo 4 s senza perdite
  risale di 4 al secondo, x1,25 al riparo, x1,5 entro 15 m dal carro e x1,5 con un radiofonista in squadra; i veterani
  perdono il 10% in meno a livello. Sotto 50 il soldato è scosso (mira x0,75); sotto 25 è in rotta: non spara e
  scappa, finché non torna sopra 45. I nostri in rotta corrono dietro il carro, dal lato opposto al nemico, ignorando
  gli ordini, e lì si riprendono tre volte più in fretta; non si arrendono mai. I nemici in rotta escono dagli edifici
  e fuggono lontano da noi, verso casa; se uno dei nostri arriva entro 7 m si arrendono: mani in alto, bandierina
  bianca, nessuno gli spara, e dopo 6 s sono presi come prigionieri (contano come abbattuti, anche per liberare un
  campo). Reazione: un nostro soldato vicino al punto di caduta di un colpo nemico (raggio dello scoppio + 1,5 m, più
  di 0,5 s all'impatto) si sposta fuori dal raggio. Sulle schede una barretta a destra di ogni icona mostra il morale
  (blu, ambra se scosso, rossa se in rotta, con la cornice che lampeggia); sopra la testa un "!" ambra o rosso; la
  radio dice chi è scosso, chi ripiega e chi si riprende (js/systems/morale.js, chiavi `mor_*`, `surr_*`, `dodge_*`).
- Squadre, fase 4 (iterazione 118; il direttore: "la fanteria dovrebbe poter 'assaltare' gli edifici usando flashbang"
  e "i soldati negli edifici devono sfruttare al meglio la propria posizione, spostarsi in posizioni di tiro migliori, o
  abbandonando l'edificio se compromesso o in fiamme"). Vale per noi e per i nemici. Chi è dentro un edificio, ogni 3 s,
  va al posto libero sul lato che guarda il nemico più vicino visto entro 60 m, preferendo quello con la linea di tiro
  libera (la finestra); attraversa la stanza camminando. Entrando prende subito quel lato. Se nell'edificio bruciano 2
  fuochi escono tutti dalla porta (morale -10); se sotto il fuoco nemico i muri scendono sotto il 70% escono prima che
  crolli (il crollo, sotto il 45%, resta com'era). I nostri, usciti, si mettono al riparo 7 m oltre la porta, dal lato
  lontano dal nemico. Assalto: su un edificio con nemici dentro il click destro rapido della fanteria diventa
  "Assalta l'edificio": la squadra va alla porta, chi arriva entro 4 m lancia dentro un flashbang (2 per squadra a
  settore) che dopo 1,2 s stordisce per 4 s tutti i nemici dentro e quelli entro 4 m fuori (non sparano, morale -25),
  poi entrano tutti, anche oltre la capienza. Dentro, ogni secondo, ognuno che non è stordito spara a un nemico della
  stanza: 45% di colpire (x1,8 su uno stordito, +10% a livello per i nostri), 30 di danno. Quando dentro non resta
  nessun nemico (morti o arresi), "Edificio preso!" e la squadra lo tiene. Senza flashbang entrano lo stesso; dopo 40 s
  l'assalto si annulla (js/systems/garrison.js, chiavi `bld_*`, `cqb_*`, `flash_*`, `squad_flashes`, `storm_time`).
- Squadre, fase 5 (iterazione 119; il direttore: "per neutralizzare un campo/fortezza nemico non dovrebbe essere
  necessario uccidere tutte le truppe che la difendono; si potrebbe distruggere completamente, o catturare con un
  assalto"). Un campo dei predoni cade in tre modi. Catturato: la nostra fanteria (non in rotta) sta nel cerchio di 9 m
  attorno al centro, o nel suo bunker, e lì non c'è nessun difensore in grado di combattere; una barra si riempie in
  20 s con un soldato, il 25% più in fretta per ogni soldato in più (al massimo il doppio). Con un difensore nel cerchio
  il campo è conteso e la barra si ferma; senza nessuno dei nostri torna indietro a metà velocità. Distrutto: il bunker
  al centro scende sotto il 45% dei muri (il cannone). Ripulito: tutti i difensori morti o presi prigionieri, come
  prima. Quando cade, i difensori rimasti vanno in rotta per sempre: fuggono lontano da noi e si arrendono se raggiunti.
  Ricompense: catturato x1,5 rottami, esperienza x1,5, doppia probabilità di cassa e munizioni; distrutto x0,6 e
  nessuna cassa (le scorte bruciano); ripulito come prima. Vicino al campo un cerchio tratteggiato a terra e un riquadro
  con la barra: verde "Cattura", giallo "Conteso", rosso "Perdiamo la presa"; la radio dice quando si comincia a
  prenderlo e quando è conteso (js/systems/camps.js, chiavi `cap_*`, `camp_destroy_frac`, `camp_cap_k`,
  `camp_destroy_k`). Le fortezze dell'Orda restano come sono (il boss).
- Attacco e scelta dei bersagli (iterazione 124; il direttore: "il comando attacca su una unità specifica funziona
  molto male; ho provato a darlo a un cecchino appostato in un edificio, il cecchino ha abbandonato l'edificio, ha
  raggiunto una posizione illogica e non ha attaccato il bersaglio", "il cecchino ha tentato continuamente di colpire
  un veicolo corazzato, ignorando bersagli a cui avrebbe fatto danni"). Attacco da un edificio: se qualcuno dentro
  può colpire il bersaglio da una delle finestre (a portata della sua arma, linea di tiro libera da uno dei posti),
  la squadra resta dentro, si sposta alle finestre verso di lui e gli spara; altrimenti esce e attacca come prima. Il
  cecchino con un ordine d'attacco: se il bersaglio è già a portata e in vista resta dov'è e spara; altrimenti cerca
  la postazione che vede il bersaglio, non il nemico più vicino. Scelta dei bersagli (i nostri): un mezzo che le
  pallottole non scalfiscono (meno di `ai_min_hurt`, 5% del danno, sul fianco) non è un bersaglio; un mezzo leggero
  viene dopo la fanteria (`ai_light_veh_k`); mitraglieri, razzieri, cecchini, mortaisti, lanciafiamme e kamikaze
  vengono prima (`ai_threat_k`); il cecchino preferisce gli uomini (`ai_sniper_inf_k`); chi scappa viene per ultimo
  (`ai_broken_k`). Ordinando di attaccare un mezzo che le armi della squadra non scalfiscono la radio lo dice, e
  ci provano lo stesso. Le armi anticarro continuano a cercare prima i mezzi.
- AI di tutti i soldati e fuoco amico (iterazione 125; il direttore: "controlla la logica dell'AI per tutti i soldati,
  non solo per i cecchini!", "introduci anche il fuoco amico; le unità amiche prendono danno sempre, non solo dal
  fuoco indiretto"). Scelta dei bersagli: il peso dell'iterazione 124 vale ora per ogni arma (prima un errore lo
  saltava per fucili e mitragliatrici). I predoni hanno la loro regola: prima il nostro mitragliere, il cecchino,
  l'anticarro e il radiofonista (`ai_threat_k`); il lanciafiamme lascia stare gli scafi; il razziere tiene i razzi per
  i mezzi (`ai_foe_rocket_men`). L'anticarro contro un uomo usa la pistola e si avvicina alla sua portata; il
  cannone del cacciacarri non spara alla fanteria. Ordini: con un attacco o una soppressione "resta qui" la squadra
  non si rimette in copertura da sola; chi è a bordo resta a bordo; salire su un mezzo o entrare in un edificio ha un
  tempo massimo (`order_walk_max`, 40 s), poi la radio lo dice e la squadra si ferma. Una squadra che segue il carro
  o tiene un settore non occupa edifici da sola. Il razziere nemico senza scafi vicini usa le coperture; il cecchino
  nemico cambia postazione quando il bersaglio è fuori portata; chi arriva su un camion entra nel gioco del gruppo.
  Fuoco amico: chi spara (fanti e mezzi) non tira se un amico è sulla linea, oltre `ff_safe` (2,5 m) da lui ed entro
  `ff_lane` (0,6 m; un mezzo con la sua sagoma). Un colpo mancato prosegue fino a dove si ferma: il primo uomo o mezzo
  di qualunque lato sulla sua strada viene colpito con probabilità `ff_stray` (35%), e la radio avvisa ("Fuoco
  amico!"). Proiettili, razzi, granate e proiettili da carro colpiscono anche gli amici oltre `ff_safe` dalla bocca;
  la coassiale e il lanciafiamme del carro, il lanciafiamme nemico e le armi pesanti colpiscono chiunque. Un colpo
  amico non fa rispondere al fuoco contro chi l'ha sparato.
- Mirino e coassiale (iterazione 126; il direttore: "il cursore copre troppo la vista di quello contro cui si sta
  sparando; il giocatore deve poter vedere il punto di impatto della mitragliatrice e dell'arma principale, pur
  potendo leggere l'anello di ricarica e l'anello di surriscaldamento", scelta la proposta A, "parentesi"; "i colpi
  della mitragliatrice coassiale devono provenire dalla bocca o bocche della mitragliatrice, non dall'arma
  principale"). Il centro del mirino resta libero (`cursor_gap`, 13 px): quattro tacche corte, nessun punto. La
  ricarica è la parentesi a sinistra, che si riempie dal basso; il calore della coassiale la parentesi a destra
  (`cursor_bracket_r` 30 px, `cursor_bracket_deg` 110°); colori come prima. L'ellisse del cannone e il cerchio della
  coassiale a terra sono solo contorno (`aim_fill` 0). La coassiale spara dalla bocca della sua mitragliatrice, letta
  dal modello del livello montato; la binata alterna le due canne. Linea di tiro, lampo, tracciante e fumo della
  canna calda partono da lì.
- Nemici: livelli, dottrine e capisquadra (iterazione 127; il direttore: "ripensare alle composizioni di tipo di truppe
  e qualità dei nemici, composizione delle squadre nemiche, comportamenti (sbandati fino a truppe d'élite)", scelta la
  proposta C). Ogni gruppo nemico ha una qualità da 1 a 5: il livello del campo, +1 nelle ultime due colonne della
  campagna, ±1 a caso (`foe_q_up`, `foe_q_down`), spostata e limitata dalla dottrina di chi tiene il settore. Dottrine:
  l'Orda 1-5; i Ratti di Ferro 1-3, un gradino sotto, più straccioni e cani; il Culto della Ruggine 2-5, fanatici, con
  kamikaze (fino alla milizia) e lanciafiamme (dalla milizia in su); i Disertori 3-5, un gradino sopra; la milizia
  (Mercanti e Coloni ostili) 2-3. Nei settori dei Mercanti e dei Coloni i campi sono dell'Orda. La qualità decide la
  squadra (il caposquadra per primo), l'addestramento (sbandati 40, predoni 55, milizia e veterani 65, élite 75) e i
  gradi (sbandati 0, predoni 0-1, milizia 1, veterani 2, élite 3). Comportamenti: gli sbandati vengono vicino (metà
  distanza), non aggirano, non entrano negli edifici e si disperdono al 30% di perdite (`q1_scatter`); i predoni come
  prima; la milizia avanza a coppie, metà ferma a sparare e metà in movimento, a turni di `bound_time` (5 s), e il
  razziere spara a un mezzo solo mentre la mitragliatrice del gruppo tiene giù le teste; i veterani in più sparano
  prima ai nostri mitraglieri, cecchini, anticarro e radiofonisti, ripiegano più tardi e in ordine, metà a coprire;
  l'élite non ripiega mai, chiama rinforzi ogni 30 s, combatte più vicino (`q5_band`) e i fucilieri lanciano granate
  (`foe_nade_cd`, 9 s). Il caposquadra ha una stella dorata sopra i gradi, un grado in più e il 30% di salute in più
  (`lead_hp`); i nostri soldati lo scelgono prima. Quando cade i suoi perdono morale (`lead_mor` 40: ×1,6 sbandati,
  ×1 predoni, ×0,7 milizia, ×0,4 veterani, ×0,25 élite) e chi aggirava torna a inchiodare; gli sbandati scappano; i
  predoni restano senza capo; milizia, veterani ed élite ne nominano uno nuovo, il più esperto, dopo 12, 6 e 3 s
  (`lead_repl_3/4/5`); intanto niente avanzata a coppie. Al primo contatto la radio dice chi sono ("Milizia: si
  muovono a coppie, coprendosi").
- Comandi più precisi e armi logiche (iterazione 128; il direttore: "rimangono disegnati tutti i comandi
  sovrascritti", "il punto di partenza della freccia si sposta e la squadra esce o si sposta prima di prendere
  posizione", "è assurdo che il carro di supporto spari proiettili di cannone contro la fanteria", "i soldati anticarro
  devono ingaggiare veicoli e corazzati, possibilmente dai lati o da dietro o dall'alto", "linee di tiro, coni di tiro e
  overlay dei comandi devono essere visibili nella modalità comando, non carro"). Percorsi, settori e linee degli
  ordini si disegnano solo in modalità comando (o mentre si dà un ordine). Il vecchio ventaglio piatto
  dell'iterazione 70 è tolto: resta un solo cono per settore, quello con la gittata della squadra sul terreno, più
  visibile (`sector_alpha`). La freccia parte sempre da dove si è premuto il tasto, anche su un tetto (prima saltava
  al centro dell'edificio). Una direzione trascinata dove la squadra già sta (entro `turn_r`, 4 m) la fa solo girare:
  si fermano e tengono il settore da lì, senza cercare altre coperture; nel proprio edificio chi è dentro resta alle
  finestre di quel lato e chi è fuori entra (prima uscivano tutti e rientravano). Il carro di supporto ha una
  coassiale: sugli uomini allo scoperto spara solo con quella (fino alla sua portata), il cannone resta per i mezzi e
  per chi è in un edificio. L'anticarro cerca una posizione sul fianco o dietro il mezzo (`at_flank_ang`, 120° dal
  fronte), preferisce l'altezza, e la posizione dietro vale più di quella di lato.
- L'interfaccia che sparisce con F o Spazio (iterazione 196). Dal regista: "capita molto spesso che premendo F o barra
  spaziatrice, l'interfaccia scompaia (rimangono le icone delle unità e gli spazi della formazione del carro)". Un
  errore a metà di `drawHUD` fermava tutto il disegno che veniva dopo (i pannelli, la minimappa, le carte delle
  squadre) e finiva solo nella console. La causa non l'ho riprodotta: radio e pausa, ogni formazione del carro, il
  mouse su tutto lo schermo, squadre al seguito, ferme o scelte, e una partita di 2.400 passi non danno errori. Quindi:
  - i segni sopra il mondo (in `drawHUD`) e le quattro parti del disegno (`drawHUD`, `drawMapHUD`, `drawMenu`,
    `drawCursor`) sono protetti uno per uno: se uno fallisce, gli altri si disegnano; dopo l'errore la tela torna allo
    stato di base (`ctxReset` in index.html);
  - l'errore si vede **sullo schermo**, in basso a sinistra, per 20 s: messaggio, file e riga, e quante volte è
    successo; nella console una volta sola per messaggio;
  - prova: un errore forzato nel disegno dei posti attorno al carro, in pausa: i pannelli restano e la riga rossa
    dice dove (`i196_errore_a_schermo`). La causa vera si corregge quando il regista legge la riga rossa.
- I danni a componenti del nostro carro, più gentili e sempre in vista (iterazione 195). Dal regista, provando il JS:
  "il sistema di danni a zone separate per il carro del giocatore è punitivo e non divertente [...] non si capisce
  che danno abbia subito"; tra tre strade ha scelto la **B**. I mezzi dell'Orda restano alla regola intera
  dell'iterazione 193 (`design/armour-model.md`); cambia solo il nostro carro, con le chiavi `arm_own_*` in config.js:
  - un colpo che **non perfora** non rompe più cingoli né cannone (`arm_own_ext` 0; prima AP 15%, HE 30%);
  - il **cingolo rotto rallenta** al 40% (`arm_own_track_k`) invece di fermare, e torna a posto in 8 s
    (`arm_own_track_fix_s`; i mezzi dell'Orda: fermi per 20 s);
  - il **cannone** si inceppa per 5 s (`arm_own_gun_jam_s`, prima 10); motore e cannone non si distruggono più
    (`arm_own_wreck` 0): un secondo colpo li lascia danneggiati;
  - il pannello **STATO CARRO**, sempre in vista accanto all'integrità, prende il posto della vecchia CORAZZA (che si
    vedeva 4 s dopo un colpo e mostrava ancora i moltiplicatori di prima del 193): la sagoma dall'alto con cingoli,
    motore e cannone colorati (verde intatto, giallo danneggiato o inceppato, rosso rotto), il lato colpito che
    lampeggia, i mm della piastra davanti e dietro, e una riga per parte con il guasto e i secondi alla riparazione;
    pilota, cannoniere e capocarro ok, feriti o gravi; il fuoco con i suoi secondi; il pezzo appena colpito lampeggia
    in bianco;
  - prove: 400 colpi AP e 400 HE che non perforano sul nostro carro, 0 componenti rotti (sul buggy dell'Orda, 71);
    cingolo rotto: velocità al 40%, con il motore colpito al 16%; due colpi al cannone e due al motore restano a
    livello 1; una corsa di 1.500 passi senza errori. `i195_stato_carro`, `i195_stato_carro_zoom` (i danni dati a mano
    per la foto).
- L'IA dell'Orda di `design/enemy-ai.md` nel JS (iterazione 194). Dal regista: "voglio testare sul JS anche le
  logiche dell'AI nemica che abbiamo discusso prima, puoi aggiungerle?". È la terza eccezione al congelamento: il
  JS fa da banco di prova e Rust la porta da qui. Tutto in `js/systems/bandai.js`; con `ai_band` a 0 tornano le
  regole vecchie.
  - **Vedere e sentire** (§4):
    - la banda vede `ai_sight` 32 m qualunque sia la gittata (cecchino 55, mezzi 38, +2 m per grado, fino a +12 m
      dall'alto);
    - tranquilla guarda un cono di 140°, in combattimento tutto intorno;
    - un nemico quieto (carro a passo lento, esploratore fermo, uomo strisciante) lo nota solo entro 0,65 della vista;
      oltre, la banda è solo sospettosa;
    - sente il cannone a 90 m, la mitragliatrice a 55 e il motore veloce a 35, in un punto sbagliato di 12, 8 o 6 m:
      un sospetto, mai un contatto;
    - un uomo colpito da chi nessuno vede fa combattere la banda, ma il punto è sbagliato di 12 m.
  - **Gli stati**: tranquilla, sospettosa (`?` giallo: si ferma e manda 1-2 uomini a guardare), ingaggio (`!` rosso),
    ricerca (`?` rosso: dopo 8 s senza vederlo, all'ultimo punto, per 20 s, poi torna tutta la banda), ripiegamento
    (freccia). Un solo guinzaglio per tipo: campo 30, forte 15, imboscata 18, pattuglia 40 dal punto più vicino
    della rotta, caccia e rinforzi nessuno. La caccia non sa più dov'è il carro: va all'ultimo rapporto della
    lavagna dell'Orda o a una voce (±25 m ogni 15 s).
  - **Trova, inchioda, aggira, finisci** (§6), per qualità 3+ con almeno 4 uomini:
    - base di fuoco (mitragliatrice, cecchino, mortaio, metà dei fucili) e manovra (gli altri, razzo, fiamme, cani);
    - la base spara alla cieca sull'ultimo punto noto (per `ai_suppress_s`, 14 s); la manovra aspetta al coperto;
    - parte quando il bersaglio è soppresso o dopo 6 s, verso il miglior punto su un arco a 70-130° (copertura,
      strada, angolo dal fronte, distanza da altri aggiramenti);
    - arrivata, spara dal fianco; se il bersaglio si sposta di 15 m si ricomincia;
    - la qualità 1-2 inchioda e poi carica ("Caricano!").
  - **La soppressione** (§7), uguale per i due lati: un contatore 0-100 per uomo. Fucile 4, mitragliatrice 7,
    scheggia 25 e cannone 40 per vicinanza; la copertura pesante dimezza, la leggera toglie un quarto, il grado il 10 %;
    cala di 12 al secondo dopo 1,5 s. Soppresso a 35 (mira e passo peggiori, cerca riparo), inchiodato a 75 (a terra,
    striscia al riparo se è allo scoperto, spara solo entro 10 m, morale −5/s). Sulle nostre squadre: "soppresso" e
    "inchiodato" sopra la squadra, la casella rossa sulla scheda, una barra sotto l'uomo, e alla radio "Mitragliatrice
    nemica ci inchioda!". Il vecchio timer resta per le fonti non ancora convertite (fuoco, crolli, fumogeni).
  - **Il morale di banda** (§8): la media dei vivi, il capo conta doppio. Sotto 50 niente aggiramenti, sotto 30 al
    punto di raccolta, sotto 15 in rotta. Al punto di raccolta, 15 s senza colpi e si riorganizza e difende lì. Una
    rotta toglie 10 alle bande entro 25 m, al massimo ogni 10 s.
  - **Ciò che si vede** (§9): il simbolo sopra il capo; la freccia tratteggiata della manovra e il ventaglio arancione
    della base solo quando li si vede; "Ci aggirano a destra/sinistra!", "L'Orda ci ha trovati!", "Ripiegano!".
    **F3** mostra, per le tre bande più vicine al centro della vista: vista, notare, cono, guinzaglio, contatto,
    suono sentito, punto d'aggiramento, morale, compito e la soppressione di ogni uomo; attorno al carro i tre
    cerchi dell'udito.
  - Prova:
    - una pattuglia sente il cannone a 58 m: sospettosa, torna tranquilla dopo 10 s; la squadra vicina la fa entrare
      in ingaggio; tolta la squadra, cerca dopo 8 s e torna tranquilla dopo altri 20;
    - una banda di qualità 3-4: la manovra aspetta, parte dopo 6 s, "Ci aggirano a destra!" (il lato è giusto dal
      punto di vista della squadra);
    - una banda di qualità 1: inchioda, poi carica; la nostra squadra arriva a 79-100 di soppressione e perde un uomo;
    - nessun errore in due partite da 1200 passi, 0,5 ms per passo di simulazione;
    - prove: `i194_sospetto_f3`, `i194_aggira`, `i194_aggira_f3`, `i194_inchiodati`. Nell'ultima i colpi sulla
      squadra sono dati a mano con la funzione della soppressione, per mostrare le scritte.
  - Non ancora: la mappa d'esposizione per i percorsi (§6.2), il Capo dell'Orda per settore (§5.1), il fumo e il
    mortaio a richiesta della banda inchiodata (§7.3).
  - Da regolare giocando: i raider partono con morale 55-63, vicino alla soglia di 50, quindi le bande "raider" si
    scuotono presto e aggirano di rado.
- Le corazze nuove e il poligono di tiro (iterazione 193). Il modello è in `design/armour-model.md`, approvato con le
  armi leggere secondo la (b). Dal regista: "Approvo, (b), ma voglio provare il nuovo sistema di danni in JS, prima
  di girarlo su rust!" e "voglio una "shooting gallery" per testare tutte le armi contro tutti i nemici".
  - **Una regola sola** per tutti i mezzi, il nostro compreso (`js/armour.js`). Uno scafo e una torretta, ciascuno
    con le sue piastre (mm e inclinazione). Il punto dove il colpo entra sceglie la piastra, e l'angolo d'impatto
    dà lo spessore effettivo.
    - Rimbalzo per angolo: AP dai 70°, HEAT dagli 80°; mai se il calibro è almeno 3 volte la piastra.
    - La penetrazione varia di ±8 % (`arm_pen_var`).
    - Se perfora, fa tra il 60 e il 100 % del danno, secondo il margine.
    - Se non perfora: AP 5 %, HEAT 8 %, HE il 30 % della sua penetrazione sullo spessore.
    - Ogni colpo fa almeno il graffio `arm_graze` (5 %): sono la (b), le armi leggere sul nostro carro.
  - **I componenti** dietro la piastra perforata: cingoli (immobile per 20 s), motore (lento, può bruciare), cannone
    (inceppato 10 s, poi distrutto), munizioni (esplosione: 20 % per l'Orda, 5 % per noi), pilota, cannoniere e
    capocarro. Sul nostro carro il capocarro ferito accorcia il raggio radio.
  - **I moduli del nostro carro** diventano millimetri: livelli di corazza, lama, minigonne, corazza reattiva a
    blocchetti; la gabbia ferma il 45 % dei razzi.
    - Lo scafo coperto manda il colpo sulla torretta. Il vecchio dimezzamento resta solo per i mezzi senza torretta.
    - I moltiplicatori per faccia (`armor_front` e gli altri) e `small_arms_vs_tank` non si usano più.
  - Il cannone del carro rottame (e del carro leggero alleato) spara perforante contro i mezzi (`pen_r_gun`, 75).
  - **Il mirino** sul mezzo puntato dice faccia, mm, mm effettivi e la probabilità di perforare (verde, giallo,
    rosso), tenendo conto dello scafo coperto. Le scritte nuove sono "NON PERFORA", "GABBIA" e il componente colpito.
  - **Il poligono** (G dal titolo):
    - tutti i mezzi e gli uomini dell'Orda in fila, fermi; abbattuti, tornano in piedi dopo 3 s;
    - I li gira (di fronte, a 45°, di fianco, di spalle), O cambia la distanza (15-200 m);
    - sopra ogni bersaglio: colpi, perforati, non perforati, rimbalzi, danno medio, colpi per abbatterlo;
    - U apre la tabella di 27 armi (carro, alleati, Orda) contro i 16 bersagli: probabilità di perforare e colpi per
      abbattere.
  - Prova:
    - Di fronte a 50 m il carro rottame lo bucano solo il 105 AP, il lanciarazzi, il bazooka (29 %) e il railgun. Di
      fianco lo buca anche il 75 AP, in 3 colpi.
    - Sul nostro APC l'RPG passa dal fronte (70 mm effettivi) e rompe pilota o cingoli; dal retro motore e serbatoio.
    - Nessun errore in console in due partite da 900 passi e nel poligono.
    - Prove: `i193_gallery_table`, `i193_reticle`, `i193_hits`.
  - Da regolare giocando: il nostro carro prende più danni di prima dai razzi (prima il fronte valeva 0,5).
- I colpi si vedono: traccianti luminosi, colori per tipo e per lato, impatti per materiale (iterazione 192). Dal
  regista: "al momento è difficile vedere i colpi propri e dei nemici", con tre richieste: i traccianti alla
  mitragliatrice, un codice di colore per tipo di proiettile (HE, AP, frag...), e modelli ed effetti dei colpi
  "non abbastanza sexy". La sua scelta: "Eccezione nel JS". Il congelamento del JS ha un'eccezione: cambia solo
  l'aspetto, nessuna regola.
  - I traccianti sono strisce luminose oltre il bianco, quindi fanno bloom. Prima erano linee da 1 pixel che duravano
    0,14 s.
    - La striscia vola dalla bocca al bersaglio e ha un nucleo chiaro dentro un alone colorato.
    - Non scende mai sotto `fx_tracer_px` pixel (3,5), a qualunque distanza.
    - Dura `fx_tracer_life` (0,24 s), è lunga `fx_tracer_len` (0,22 della tratta, almeno `fx_tracer_min_m`, 1,4 m) e
      brilla `fx_tracer_hdr` (2,6).
    - I colori sono elevati al quadrato, così il bloom non li sbianca.
  - Colore per lato: i nostri ambra, l'Orda rosso, chiunque altro verde (`sideCol`). Vale per fanteria, settori e
    fuoco alla cieca.
    - La coassiale mostra un tracciante più spesso: ogni 3 colpi al livello 0 (prima 4), ogni 2 al livello 1 (prima 3).
  - Colore per tipo di proietto, sul corpo e sulla striscia: HE rosso-arancio, AP azzurro (e più lungo), frag giallo.
    - Il proietto non scende sotto `fx_round_px` pixel (5) e brilla `fx_round_glow` (2,4).
  - Razzi:
    - una scia densa e lunga (`fx_rocket_smoke`, 1,8 s) con scintille dal motore;
    - la fiamma brilla;
    - quelli dell'Orda ondeggiano un poco in volo.
  - Gli anelli di arrivo del mortaio e della salva sono rossi per i colpi dell'Orda, arancio per i nostri.
  - Dove colpisce un proiettile, con probabilità `fx_bullet_puff` (0,75):
    - pietra, cemento e metallo: due scintille e polvere grigia;
    - terra e sabbia: uno sbuffo del loro colore;
    - legno e sacchi: uno sbuffo piccolo.
  - L'HE apre un anello di polvere del colore del terreno (`fx_he_ring`, 1) e dà un lampo arancio.
  - Prove: `i192_mg_a` e `i192_mg_zoom` (traccianti nostri e dell'Orda), `i192_rounds_a` (HE, AP, frag e razzi in volo),
    `i192_he_strip` (impatto HE in tre tempi).
  - Nessun errore in console in due partite da 900 passi. Gli errori di `raiderThink` visti durante la prova venivano
    dai predoni creati a mano.
  - Il Rust non lo ha ancora. Lì i traccianti sono linee gizmo, i proietti sfere luminose e non c'è bloom: va nel
    porting della presentazione.
- Il calo a 10 fps: le ricerche di percorso verso una meta irraggiungibile (iterazione 191). Dal regista: "ecco uno
  screen di un calo del framerate pazzesco; analizza e trova il problema" (F2: "soldati, nemici e mezzi" 94.8 ms per
  frame, 4 passi per frame, il passo più caro 30 ms; fiume, nebbia, cani e predoni sulla riva).
  - Il meccanismo: una meta che non si raggiunge (un'isola, la riva opposta, il carro in acqua) fa girare l'A* fino al
    suo tetto di nodi (12000 per un soldato, 9000 e poi 40000 per un mezzo): 7-25 ms a ricerca. La via che torna
    finisce alla cella raggiungibile più vicina, quindi l'unità arriva subito "in fondo" e al pensiero dopo (0,4-0,9 s)
    chiede un'altra ricerca. Chi vede il bersaglio smette (si ferma e spara); con la nebbia nessuno lo vede, e ognuno
    ricomincia. Una dozzina di unità così fa circa 24 ms a passo.
  - La correzione: `findPath` dice se ha raggiunto la meta (`PF.found`). `setDest` ricorda una meta mancata
    (`m.noWay`) e per `path_fail_wait` secondi (4) non la cerca di nuovo, se la nuova meta sta entro `path_fail_r`
    metri (8, o 0,3 della distanza) da quella mancata. Una ricerca riuscita cancella il ricordo. Una meta che si
    sposta davvero (il carro esce dall'acqua) si cerca subito.
  - Il pannello F2 ha due righe nuove: "↳ di cui ricerche di percorso" e "↳ di cui ricerche senza meta". Sono già
    contate dentro le voci sopra di loro.
  - Non riprodotto alla lettera. Nelle mie scene di prova (un anello d'acqua intorno a un'isola, 12-16 predoni in caccia)
    le ricerche fallite c'erano, ma i predoni vedevano il bersaglio e smettevano. Il costo restava 1,5-4 ms a passo,
    con e senza la correzione. La correzione toglie la ripetizione (una ricerca fallita ogni 4 s per unità al posto
    di una a ogni pensiero), ma non è misurata sulla scena dello screenshot.
  - Prova: `i191_f2_ricerche_percorso`.
- Il cecchino, il mortaista e lo straccione dell'Orda dai loro concept; il deposito è un edificio (iterazione 190).
  Dal regista: "ho caricato straccione, cecchino e mortarista; lavoraci. il deposito è un edificio, dovremo generarlo
  in voxel come qualunque altro edificio!"
  - La procedura è quella dei soldati (`design/soldier-procedure.md`). Per ciascuno: concept scelto, specifica,
    Blender, confronto, LOD. Sono vestiti nei rossi dell'Orda (iterazione 187).
  - Predone cecchino, concept v02.
    - Cappuccio e mantello laceri sopra camicia e pantaloni rossi.
    - Il mantello copre dietro e i fianchi e resta aperto davanti, come nel concept: si vedono sciarpa, cinghia e
      cinturone.
    - In mano il fucile a otturatore con l'ottica e il bipiede (`r_scoped`).
    - 1466 / 645 / 224 triangoli; sagome 0,77 davanti, 0,71 di lato, 0,78 dietro.
  - Predone mortaista, concept v03.
    - Elmo saldato a secchio con la feritoia, sciarpa rossa, grembiule di cuoio fino alle ginocchia con le
      bandoliere incrociate sopra, sacco di bombe sulla schiena.
    - Il mortaio, che nel concept sta sulla schiena, è in mano (`r_mortar`): il mortaista del gioco spara.
    - Lo porta in spalla come il lanciarazzi, e mira e spara allo stesso modo. Un'animazione da mortaio vero (piazzare
      la piastra, calare la bomba) è ancora da fare: la fase Animazione della scheda resta aperta.
    - 1313 / 575 / 222 triangoli; sagome 0,76 / 0,76 / 0,72.
  - Predone straccione, concept v01.
    - Magro (corpo 0,94), capelli arruffati, braccia nude.
    - Le maniche diventano pelle (`bare_arms`): la tunica non ne ha.
    - Tunica di sacco lacera sotto l'inguine, due cinghie incrociate, fascia rossa al braccio sinistro, fondina.
    - In mano un vecchio revolver (`r_revolver`).
    - 1371 / 590 / 224 triangoli; sagome 0,75 / 0,69 / 0,76.
  - Le sagome stanno sotto 0,8 per le ragioni già viste: armi a tracolla e posa d'azione accanto alla vista dietro.
    Il giudizio è sulla tavola.
  - Nel gioco `SOLDIER_ROLE` lega `r_sniper`, `r_mortar` e `r_rabble` ai nuovi modelli; le figure a cubi restano per
    `soldier_models: 0`. `pack.py` impacchetta 34 modelli e `check.py` passa.
  - Provato in partita: i tre accanto a un fuciliere vicino al carro, ognuno con il suo modello. Il cecchino il gioco
    lo teneva nascosto (non ancora avvistato): per la foto l'ho reso visibile a mano.
  - Il deposito di carburante è un edificio: si genera in voxel come gli altri, non con un modello Blender.
    - Nello Studio passa nel gruppo nuovo "Edifici", stato "voxel".
    - La sua tavola kit dà i pezzi da cui ricavare la specifica voxel, come per i ponti.
    - Nel gioco è ancora il bersaglio fatto in codice del Sabotaggio: farlo edificio voxel è un lavoro a sé.
  - Prove: `i190_raider_sniper_board`, `i190_raider_mortar_board`, `i190_raider_rabble_board`,
    `i190_predoni_in_gioco`.
- Lo Studio ripulito: gruppi che si chiudono, filtri che funzionano, le schede mancanti (iterazione 189). Dal regista:
  "voglio che ripulisci l'artefatto Studio, e aggiungi la possibilità di collassare i gruppi; il sistema di filtri non
  funziona; mancano diversi modelli - per esempio il mortarista dei predoni, il profugo ecc."
  - Il guasto dei filtri. Toccando una fase in alto la lista teneva solo le schede *ferme* a quella fase (la prima
    non fatta), quasi sempre nessuna: "Kit a nodi" dava una lista vuota. Il filtro restava acceso senza dirlo e si
    sommava ai gruppi, quindi anche i gruppi sembravano rotti.
  - Ora una fase toccata tiene chi deve *ancora farla*; si tocca di nuovo per toglierla.
    - Sopra la lista una riga dice quante schede si vedono e quali filtri sono accesi, con "Togli i filtri".
    - I gruppi non sono più pulsanti-filtro. Al loro posto ci sono cinque filtri: Tutti, Da fare, In gioco,
      Problemi aperti, Proposte. Ognuno conta le schede che tiene.
    - La ricerca guarda anche il nome del gruppo.
  - I gruppi si chiudono: si tocca l'intestazione, e c'è "Chiudi tutti / Apri tutti". Ogni intestazione mostra
    quante schede ha, quante sono finite in tutte le fasi, e una barra.
    - La scelta resta sul dispositivo. La prima volta "Moduli superati" e "Riferimenti" sono già chiusi.
    - Con un filtro acceso i gruppi si riaprono, così quello che si cerca è in vista.
  - Sul telefono le otto fasi stanno su una riga che scorre, invece di due righe di nomi tagliati.
  - I gruppi nuovi:
    - "Soldati" sono solo i nostri.
    - "Predoni · fanteria": i sei predoni, il motociclista e il cane, ora "Cane dell'Orda".
    - "Predoni · mezzi": i sette mezzi più il deposito.
    - "Civili": il Profugo, che c'era già come "Civile".
  - Le schede mancanti, prese dai nemici costruiti solo in codice (`HORDE_SPECIAL` in `enemies.js`):
    - Predone mortaista, Predone cecchino, Predone straccione (tavola `soldier`, 600 triangoli);
    - il Deposito di carburante, bersaglio del Sabotaggio (tavola `kit`, 3000 triangoli).
    - Tutte sono in fase Catalogo, con il soggetto pronto per Gemini.
  - Le schede stanno anche in `seed.py`: `SOLDIER_GROUP` e `DEPOTS`.
  - Nel database dello Studio:
    - 15 schede hanno cambiato gruppo o nome;
    - 4 schede sono nuove;
    - nessun concept, modello o problema è stato toccato.
  - Provato su una copia della pagina con i dati veri: filtri, ricerca "mort", chiudi e apri, la fase "Concept" da
    fare, il telefono a 375 px.
  - Prove: `i189_studio_gruppi`, `i189_studio_filtro_fase`, `i189_studio_telefono`.
- Il selettore della crescita con lo zoom (iterazione 188). Dal regista: "voglio testare la crescita con lo zoom,
  aggiungi un selettore in gioco".
  - Sotto la minimappa c'è un pulsante "Figure con lo zoom".
    - A ogni clic `fig_scale_far` fa un passo: fisse 1,3x, poi fino a 1,65x, 1,99x, 2,34x, poi di nuovo fisse. I
      passi sono `fig_scale_far_steps` (4, nuovo in `config.js`), uguali fra 1 e il massimo di `fig_scale_far`
      (1,8).
    - La riga radio dice la scelta ("Grafica: ...").
    - Il clic lo legge `cardInput` (`cycleFigFar` in `squads.js`), come il pulsante della formazione col carro.
  - Le icone sopra le teste, le nostre e i gradi dei nemici, salgono con la grandezza della figura (0,7 o 0,5 m più
    1,8 m per `figScale`): con le figure grandi non finiscono più addosso.
  - Provato in partita: i quattro passi e il ritorno; a 140 m le figure crescono e il pulsante si accende.
  - Prove: `i188_selettore_zoom`.
- Il carro del capo dal concept, l'Orda in rosso, figure più grandi (iterazione 187). Dal regista: "ho caricato i
  concept per il carro del capo predoni. lavoraci"; "i modelli dell'Orda non sono sufficientemente distinguibili;
  sarebe meglio dare loro una palette di texture virata al rosso per i vestiti"; "le figure umane sono molto piccole;
  vorrei provassi ad aumentare la dimensione a 1,3/1,5 - inclusa la motocicletta intera [...] oppure possiamo optare
  per uno "zoom intelligente" come nel videogioco Homeworld [...] Potremmo anche aggiungere delle icone".
  - Il carro del capo (`raider_boss`, `unit_specs.py`), dalla tavola v01 (`references/concepts/carro-boss/`):
    - le quote sono lette su una griglia di mezzo metro sulle viste;
    - è lungo 7,6 m dalla lama al retro: la misura del gioco, perché l'uomo della tavola lo farebbe di 9,3 m;
    - scafo a sponson largo 4 m, cingoli larghi 0,8 m su cinque grandi ruote, la ruota dentata davanti e il tendicingolo
      dietro;
    - lama da ruspa curva larga 4,25 m (`blade_strip`: una lamiera piegata in strisce), teschio dipinto sul glacis;
    - torretta ottagonale con le strisce gialle e nere, cupola con la mitragliatrice, cesto dietro con casse,
      taniche e gomma; il cannone lungo col freno di bocca, la bocca a 5,35 m davanti e 2,38 m d'altezza;
    - due scarichi con le griglie forate; casse, sacchetti e lamiere sui fianchi;
    - il cannone e le ruote nei colori della tavola: il kit li dava verdi e arancioni;
    - 9234 triangoli, budget 12000 come gli altri carri; la scheda dello Studio diceva 3500.
    - Sovrapposizione 0,91: lato 0,88, fronte 0,92, retro 0,84, alto 0,95. Nella vista da dietro non si conta la lama
      fra i cingoli, che la tavola non disegna.
    - In gioco `RAIDER_ROLE` porta `boss` sul modello, al posto di quello disegnato in codice. La bocca del cannone del
      simulatore passa da [6,2, 2,4] a [5,4, 2,38], cioè quella del modello. Il carro compare anche nella pagina dei
      mezzi.
  - L'Orda in rosso: i predoni vestivano `uniform` e `uniform2`, lo stesso verde dei nostri.
    - Nuove chiavi in `palette.json`: `hshirt` #8f3b2c, `hpants` #6b2c24 e, per la giacca del pilota, `hleather`
      #5a2a20.
    - I sei predoni sono ricostruiti con questi colori: stessi triangoli, stessa sovrapposizione.
    - I predoni disegnati in codice (stracci, cecchino, mortaio) avevano già la camicia rossa.
  - Le figure: `fig_scale` (1,3) disegna più grandi gli uomini a piedi, i cani e la moto col suo pilota.
    - `fig_scale_far` (1 = spento) le fa crescere ancora allontanando la camera: è lo "zoom intelligente".
    - Cambia solo il disegno: simulazione, raggi e coperture restano in metri veri.
    - Le molle della moto tengono conto della scala (`SW` in `rigUpdate`).
    - Provate a 1,0, 1,3 e 1,5 alla camera di gioco (84 m) e a 150 m, fisse e con lo zoom.
    - La ricerca su Homeworld ha trovato poco di verificabile: lo zoom con la camera che segue un'unità, il Sensors
      Manager (la mappa con le navi come punti), nessun numero sui LOD.
    - Altri giochi:
      - Steel Division ha un'opzione "Unit Scaling" che ingrandisce le unità;
      - Supreme Commander passa alle icone con lo zoom strategico.
    - A 150 m anche a 1,95x gli uomini sono puntini: lontano servono le icone, come per le unità del giocatore. Restano
      da fare.
  - Prove: `i187_capo_concept_board`, `i187_capo_confronto`, `i187_scala_figure`, `i187_capo_orda_zoom`.
- Il pilota della moto dei predoni, seduto e col lancio con la sinistra (iterazione 186). Dal regista: "manca un
  modello, ovvero il "pilota" delle moto dei predoni [...] che si adatti perfettamente alla guida della moto, e che
  abbia un'animazione per cui lancia la granata incendiaria con la mano sinistra"; "concept caricati, procedi".
  - La tavola: Gemini ridisegnava la moto (cross, chopper) e lanciava all'indietro. La tavola `rider` v3 non ha moto
    né allegato: il pilota sta su un cavalletto grigio alle misure della nostra moto, in una chat nuova. Delle due
    caricate è scelta la v04 (`references/concepts/predone-motociclista/`).
  - Il modello (`tools/asset-pipeline/soldiers/raider_rider.py`):
    - giacca di pelle, pantaloni ruggine, cresta, occhiali sulla fronte, sciarpa;
    - spallacci con le punte, bracciali di pelle;
    - cartucciera dalla spalla destra al fianco sinistro con tre bottiglie e gli stracci, fondina sulla coscia
      destra;
    - mani vuote: l'arma `r_none`.
    - 1343 triangoli, LOD 574 e 180; `check.py` passato.
  - Seduto sulla moto costruita: la specifica porta `rider`, cioè sella, manopole e pedane di `raider_bike` nel suo
    riferimento. `soldier.py` (`rider_anims`) lo anima in quel riferimento:
    - il bacino sulla sella;
    - i polsi alle manopole (`handW`, una mano su un punto fisso);
    - i piedi sulle pedane.
  - Le animazioni: `ride`, `throw_l`, `hit`, `death_1`.
    - `ride` (anche `idle`): un piccolo dondolio.
    - `throw_l`, 30 fotogrammi: la sinistra prende la bottiglia dalla cartucciera, carica dietro la testa, lancia in
      avanti al 45% (`release`) e torna al manubrio; la destra resta sull'acceleratore.
    - `hit`.
    - `death_1`: cade dalla moto.
    - `check.py` chiede al pilota queste e non quelle del fante.
  - Sul cavalletto di Gemini la sella è più indietro e il manubrio più vicino che sulla nostra moto. Per questo il
    confronto di lato dà 0,23 (davanti 0,69, dietro 0,67) e il pilota è più chino in avanti del concept: per arrivare
    alle manopole a 0,86 m davanti alla sella deve piegarsi.
  - In gioco:
    - `makeAssetVehicle` monta il pilota sul telaio di ogni moto (`riderMount`), così piega con lei in curva;
    - `rigUpdate` lo anima (`riderUpdate`).
    - Quando la moto tira, `molotovFire` segna l'inizio del lancio (`e.throwT`, che la vista recita) e mette la
      bottiglia in `state.throws`.
    - Dopo `rider_throw_delay` (nuovo in `config.js`, 0,55 s) `throwRelease` la lancia dalla mano sinistra: 0,24 m a
      sinistra, 1,62 m d'altezza, 0,55 m avanti. Se la moto muore prima, la bottiglia non parte.
    - Il clip è accelerato o rallentato perché il rilascio cada proprio lì.
    - La bottiglia con lo straccio acceso è in mano dal 30% del ritardo al rilascio.
    - Provato in partita: la bottiglia parte 0,57 s dopo l'inizio, dalla mano sinistra, ed è un proiettile incendiario.
  - Lo Studio:
    - la scheda `soldier:raider_rider` ha la tavola scelta, la specifica, i triangoli, le fasi e le regole aggiornate;
    - tre immagini: il concept col modello, le pose sulla moto, la pagina dei mezzi.
  - `soldier.py` è cambiato, quindi gli altri 13 soldati sono stati ricostruiti: modelli identici, stessa
    sovrapposizione.
  - Prove: `i186_pilota_concept_board`, `i186_pilota_confronto`, `i186_pilota_pose`, `i186_mezzi_scala`.
- I cinque predoni dai concept, e la scheda del pilota della moto (iterazione 185). Dal regista: "ho caricato i
  concept per i soldati dei predoni; lavoraci con il solito processo"; "manca un modello, ovvero il "pilota" delle moto
  dei predoni [...] che si adatti perfettamente alla guida della moto, e che abbia un'animazione per cui lancia la
  granata incendiaria con la mano sinistra. aggiungi il prompt e la gestione del modello all'artefatto Studio".
  - Procedura dei soldati (`design/soldier-procedure.md`), un concept per predone:
    - fuciliere (`soldiers/raider.py`), kamikaze (`raider_bomb`), lanciafiamme (`raider_flame`), mitragliere
      (`raider_mg`), lanciarazzi (`raider_rpg`);
    - i pezzi comuni in `tools/asset-pipeline/raider_kit.py`: cresta, sciarpa, spallacci, bracciali, piastra, cartucciere,
      cinturone, toppe, pantaloni larghi, zaino con tanica, cariche; le armi `r_bolt`, `r_switch`, `r_flamer`, `r_mg`,
      `r_rpg`;
    - solo colori della palette (le chiavi `r*` dei predoni, `plate`, `leather`, `rubber`).
  - Misure: tutti i concept alla stessa scala, circa 354 px per metro. Con la cresta il fuciliere, il kamikaze e il
    lanciafiamme sono alti 1,84 m in punta; il mitragliere (elmo saldato) e il lanciarazzi (berretto) 1,80 m.
  - Il confronto lascia fuori l'arma e piega le braccia solo di lato: per chi impugna l'arma davanti al corpo le
    braccia stanno quasi lungo i fianchi e arma e mani del concept sono mascherate.
  - Risultato:
    - sovrapposizione 0,77-0,81;
    - LOD0 1373-1495 triangoli, LOD1 594-674, LOD2 212-224 (budget 1500, 675, 225);
    - `check.py` passato.
  - In gioco: `SOLDIER_ROLE` porta `r_rifle`, `r_bomber`, `r_flame`, `r_mg`, `r_rpg` sui modelli. Stracci, cecchino e
    mortaio predoni restano disegnati in codice finché non hanno un concept. Il banco modelli li elenca tra i Soldati.
  - Studio:
    - le cinque schede hanno concept scelto, specifica, triangoli, fasi e le immagini Blender e in gioco;
    - nuova tavola "Pilota sul suo mezzo" (`rider`): si allega la tavola della moto. In alto il pilota sulla moto, mani
      alle manopole e piedi alle pedane; al centro lo stesso da solo nella stessa posa, da misurare; in basso le quattro
      pose del lancio della bottiglia incendiaria con la SINISTRA, la destra sempre sull'acceleratore;
    - nuova scheda `soldier:raider_rider` (Predone motociclista), con le regole: animazioni (guida, piega, lancio con
      la sinistra di circa 1,2 s, colpito, caduta) e come si aggancia alla moto (la posa di guida è il riposo dello
      scheletro, mani e piedi legati a manopole e pedane);
    - alla moto `raider:bike` mancava la tavola scelta: è stata impostata sull'unica caricata, così la nuova tavola la
      mostra da allegare.
  - Prossimo passo: il concept del pilota dal regista, poi il modello col suo scheletro seduto e il clip `throw_l`.
  - Prove: `i185_predoni_concept_modello`, `i185_board_raider*`, `i185_banco_raider*`, `i185_predoni_in_gioco`.
- Pianificazione chiara, posti assegnabili, formazioni del carro riparate (iterazione 184). Dalla prova a mano del
  regista: "tenendo premuto il V, il cursore dovrebbe cambiare [...] la visualizzazione dei comandi dovrebbe essere
  diversa, magari mutata"; "non si capisce come assegnare le squadre alle posizioni attorno al carro [...] più di una
  squadra" per posizione; "le altre formazioni (colonna, riga, cuneo ecc.) [...] non funzionano più".
  - Con V tenuto il puntatore diventa grigio con "PIANIFICA · V".
    - Gli aiuti dell'ordine (coperture, sagome, settore) si disegnano in grigio e trasparenti.
    - Anche il lampo a terra del clic è grigio.
  - Gli ordini pianificati sono una lista per squadra: con Maiusc si aggiungono tappe (dal menu della tappa).
    - Fino al via si vedono come percorso grigio tratteggiato con rombi numerati, e "ASPETTA V" sopra la squadra.
    - Al via la squadra parte con la prima tappa e accoda le altre.
  - Assegnare i posti attorno al carro:
    - trascinando la scheda della squadra su un posto (il posto sotto il mouse si accende, la scheda trascinata dice
      "→ posto"), oppure col clic destro sull'anello del posto;
    - la squadra assegnata passa a Seguimi; le altre restano sui posti che tenevano;
    - più squadre sullo stesso posto: la seconda sta più fuori di `escort_stack` metri (3,4).
    - Con gli ordini aperti si vedono tutti i posti, i vuoti in grigio con un "+".
  - Le formazioni del carro usano lo stesso sistema dei posti.
    - Libera si chiama Protezione: i cinque posti attorno allo scafo.
    - Colonna, Riga, Cuneo e Scaglioni danno i loro posti, uno per squadra possibile: la squadra j sta nel posto
      j+1 della formazione, distanziato entro la radio come prima.
    - In marcia ogni squadra tiene la forma della formazione del carro (in fila nella colonna); col carro fermo si
      ripara vicino al suo posto.
    - Prima quelle formazioni usavano il vecchio `followInForm`, che ricalcolava i posti ogni 2 s: le squadre
      restavano 10-15 m indietro e non si riparavano mai.
  - Non fatto: le formazioni proprie di ogni squadra (Colonna, Riga...) restano senza comando, perché la postura le
    rimette su Libera dall'iterazione 115.
  - Prove: `i184_pianifica_v`, `i184_pianifica_via`, `i184_trascina_scheda`, `i184_due_su_un_posto`,
    `i184_colonna_marcia`.
- Squadre come un corpo solo, scorta al carro, coperture leggibili (iterazione 183). Il regista: "Il Port rust mi
  sembra ancora acerbo. Introduci nel prototipo [...] SUBITO". Sono i punti B, D e F dell'artifact "Mirino e comando".
  - Il corpo solo (`squad_body`).
    - Su un ordine di movimento, una squadra su Libera cammina sul percorso del capo. Gli altri tengono un cuneo
      attorno a lui dove il terreno è aperto.
    - Un posto che il capo non raggiunge dritto non vale (un muro, un salto oltre `body_step_h`, l'altro lato di un
      varco). Quel soldato si mette in fila sui passi del capo, a `body_file_gap` metri l'uno dall'altro.
    - Il capo rallenta se qualcuno resta indietro. Vicino alla meta il cuneo si scioglie e ognuno va alla sua
      copertura.
    - Prima ogni soldato aveva il suo percorso, e gli arrivi erano sparsi.
  - La scorta (`escort_posts`). Con la formazione del carro su Libera, Seguimi dà a ogni squadra un posto attorno
    al carro, ruotato con lo scafo:
    - 1 avanti sinistra, 2 avanti destra, 3 dietro, 4 fianco sinistro, 5 fianco destro;
    - distanza dallo scafo `escort_off` (2,4 m).
    - In marcia la squadra tiene un piccolo cuneo sul suo posto.
    - Con il carro fermo da `escort_settle` secondi (1,2) prendono la copertura più vicina al posto, entro
      `escort_cover_r` (6 m), rivolti al nemico più vicino visto o, se non ce n'è, dove punta il cannone.
    - Senza coperture si mettono in riga davanti a quella direzione.
    - In modalità ordini e con la radio, i posti si vedono come anelli tratteggiati col numero, nel colore della
      squadra.
  - Coperture leggibili (`cover_shields`).
    - Guidando, uno scudo sopra ogni squadra mostra la copertura che ha almeno la maggioranza dei suoi uomini
      contro il nemico più vicino visto. Un'asta indica da che parte.
    - In modalità ordini e con la radio, uno scudo per soldato accanto alla sua icona.
    - Se il muro, la roccia o l'albero davanti a un soldato fermo cede, lo scudo lampeggia con un anello rosso per
      `cover_blink` secondi. Un mezzo che si sposta non conta.
    - La mappa colorata delle coperture si accende solo mentre si dà un ordine.
    - Nei posti di copertura che prenderanno compaiono le sagome dei soldati, ognuna col suo scudo.
  - Un mezzo amico fa da copertura pesante fino a `veh_cover_reach` (2,2 m) oltre il suo raggio; prima era 1,5,
    fisso nel codice. Chi si accosta al carro da dietro ora risulta coperto.
  - Non fatti: il fronte dato dalla lunghezza del trascinamento (oggi il trascinamento dà la direzione), il posto
    scelto trascinando la scheda, il campo di flusso (va nel motore nuovo).
  - Prove: `i183_corpo_marcia`, `i183_scorta_marcia`, `i183_scorta_sosta`, `i183_scudi_squadra`,
    `i183_copertura_prima`, `i183_copertura_crollata`.
- Ordini senza fermarsi: la radio (iterazione 182). Dallo studio su Company of Heroes, Iron Harvest e Ground Control
  (artifact "Mirino e comando").
  - F tenuto mentre si guida è la radio. Il mouse dà gli ordini come nella pausa: click destro, trascina per il
    settore, tieni premuto per il menu, Maiusc per le tappe. Click sinistro e riquadro scelgono, e le carte delle
    squadre si cliccano.
  - F+1-4 sceglie la squadra. I numeri tenuti da soli non andavano: 1-6 attivano già i sistemi del carro.
  - WASD guida ancora. La torretta tiene il suo rilevamento e il cannone non spara. La vista non insegue il puntatore.
  - Il tempo scorre al 40% (`radio_slow`). `radio_hold` 0 toglie il tasto.
  - La fascia in alto e la cornice ciano dicono che la radio è aperta.
  - "Al mio via": un ordine dato con V tenuto non parte. Sopra la squadra compare ASPETTA V, con una linea
    tratteggiata fino alla meta. Un tocco di V senza ordini fa partire insieme tutte le squadre in attesa.
    - Vale per gli ordini che passano da `issueOrder`: vai, copertura, attacca, entra. Sali, seguimi, appostati e
      assalta l'edificio partono subito.
  - Backspace è l'alt: la squadra si ferma dove sta, e il percorso e l'attesa del via si cancellano. Vale per le
    squadre scelte (radio o pausa), o per tutte mentre si guida.
  - Prove: `i182_radio_aspetta`, `i182_radio_via`, `i182_aiuto`.
- Il mirino a convergenza (iterazione 181), dallo studio su Brigador e War Thunder.
  - Anello, croce e linee si disegnano sull'HUD in 2D, non più con linee 3D da 1 px. L'ellisse di dispersione resta
    sulla superficie che il colpo incontra, proiettata a schermo. `reticle_style` 0 torna al vecchio.
  - Colori dell'anello:
    - bianco con alone quando il cannone è in linea e carico, con un clic all'aggancio e un tono alla ricarica;
    - ambra mentre gira o ricarica, con l'arco della ricarica attorno;
    - rosso con una X se qualcosa blocca il colpo;
    - grigio fuori gittata.
  - Oltre 30° da girare (`ret_traverse_deg`), un arco va dalla canna al mouse, con un filo fino alla croce.
  - Armi a tiro curvo: la parabola tratteggiata con il punto più alto. La gittata minima compare solo quando il mouse
    ci si avvicina: un tratto verso il mouse, rosso se ci è dentro.
  - Un mezzo nemico sotto l'anello, o il primo che la linea di tiro attraversa, mostra le sue quattro facce. Quella
    colpita è accesa col risultato della regola della corazza (`armourHit`): "FIANCO · penetra / danno parziale /
    rimbalza".
  - Coassiale: con il destro tenuto ha il suo anello e l'arco del calore, mentre quello del cannone si attenua.
  - Il cannoniere usa la coassiale da solo sulla fanteria allo scoperto, vista e con linea libera:
    - in modalità comando sempre, girando la torretta sul bersaglio (`coax_auto_cmd`);
    - guidando, dal livello 2 della Coassiale (`coax_auto_level`), entro 15° dalla canna (`coax_auto_deg`).
    - Un segno indica l'uomo su cui spara.
  - Prove: `i181_mirino_lato`, `i181_mirino_ricarica`, `i181_mirino_brandeggio`, `i181_mirino_curvo`,
    `i181_mirino_curvo_minima`, `i181_coassiale`, `i181_coassiale_auto`.
- I tre scafi di comando misurati sulle loro tavole (iterazione 180).
  - Le specifiche sono scritte a mano, quindi le viste sulla tavola (`concept_views`) stanno nel JSON stesso:
    - APC v01, con la vista di lato disegnata al contrario;
    - carro leggero v02;
    - carro pesante v10.
  - `vehicle_views.py` lasciava nelle viste tutti i livelli dei potenziamenti (corazze, motore, maniglie, cingoli),
    che allungavano il modello e falsavano la scala. Ora nasconde quelli che in gioco si comprano (`UPG.<sis>.n` con
    n > 0) e le armi diverse da quella montata. Restano i livelli 0, che sono parti di base.
  - Le viste hanno mostrato un difetto vecchio: nel kit `TurretCast` il corpo della torretta usciva H/2 sopra
    l'anello (il cono di Blender 5 sta sulla sua base). Su APC e carro leggero la torretta galleggiava e il cannone
    usciva da sotto.
    - Nuovo ingresso `Seat`: abbassa solo il corpo, sotto la cupola.
    - APC: `Seat` 0,21. Carro leggero: `Seat` 0,26.
    - Il Carro predoni resta a 0: è costruito attorno alla vecchia posizione.
  - Carro leggero:
    - torretta più alta, 0,52 m (prima 0,46), con cupola, periscopio e prese sul tetto alzati con lei;
    - rotoli sui parafanghi più grossi, come sulla tavola;
    - il collare dell'anello abbassato tra le griglie e il corpo.
    - Sovrapposizione da 0,76 a 0,78 (lato 0,84, fronte 0,76, retro 0,76, alto 0,75).
    - Fronte e alto restano bassi: la tavola li disegna più grandi del lato (l'alto 1,13 volte). La larghezza del
      giocatore e le prese dei moduli non cambiano.
  - APC: torretta appoggiata, da 0,82 a 0,83 (lato 0,86, fronte 0,83, retro 0,82, alto 0,81).
  - Carro pesante: 0,86 (lato 0,84, fronte 0,76, retro 0,80, alto 0,92), non toccato. La sua vista di fronte è
    disegnata più larga di quella dall'alto, che coincide.
  - Le zone libere delle torrette, le prese dei moduli e i livelli restano dove erano. La costruzione non dà avvisi.
  - Prove: `i180_carro_comando_*`, `i180_apc_comando_*`, `i180_carro_pesante_comando_*`. Per ognuno: `tavola`,
    `confronto`, `prima_dopo`, `vicino`, `rts`.
- La Jeep misurata sulla sua tavola v02 (iterazione 179).
  - Sulla tavola è più lunga e alta di quanto era:
    - 3,9 x 1,75 m, passo 2,24 m;
    - gomme di raggio 0,35, larghe (tassello 0,36 m), a z +1,25 e -0,99;
    - cofano e vasca fino a 1,16 m (prima 1,02);
    - parabrezza fino a 1,64 m, inclinato indietro;
    - specchietti larghi, a x 0,88.
  - Rifatto sulle quote:
    - carico dietro più alto (casse, sacchi, corde);
    - la ruota di scorta sulla coda, con le sue staffe;
    - schienali più bassi, così che dal lato non coprano la vasca aperta;
    - la mitragliatrice sul suo palo a z -0,62.
  - Sovrapposizione da 0,78 a 0,82 (lato 0,77, fronte 0,84, retro 0,83, alto 0,83). Circa 6800 triangoli.
  - Prove: `i179_jeep_tavola.jpg`, `i179_jeep_confronto.jpg`, `i179_jeep_prima_dopo.jpg`, `i179_jeep_vicino.jpg`,
    `i179_jeep_rts.jpg`.
- Il Semicingolato misurato sulla sua tavola v02 (iterazione 178).
  - `vehicle_views.py` disegna già il cingolo dei semicingolati: la sua catena parte da ruota dentata e
    tendicingolo, che il treno `tracked()` con le gomme davanti ha; le gomme stanno nel modello.
  - Sulla tavola:
    - gomme davanti di raggio 0,52 a z +2,12 (prima 0,46 a +1,95);
    - cofano corazzato fino a 1,56 m;
    - cabina e cassone alti fino a 2,2 e 2,15 m (prima 2,02);
    - il cingolo con la ruota dentata alta davanti, a z -0,3;
    - la mitragliatrice sull'anello sopra il retro della cabina, a z 0,1 (prima 0,7).
  - Rifatto sulle quote:
    - parafanghi con l'arco tagliato sulle gomme;
    - il rullo davanti sui suoi bracci;
    - portelli a feritoia;
    - rastrelliere delle taniche e casse legate sui fianchi, carico legato sopra.
  - Una giunta delle porte dietro era una scatola lunga 0,9 m che sporgeva dal retro: corretta. La `Size` di `box()`
    è (x, lunghezza, altezza).
  - La vista dall'alto della tavola è più corta e stretta di quella di lato, quindi la larghezza è una via di mezzo
    (±1,12 il cassone).
  - Sovrapposizione da 0,79 a 0,82 (lato 0,82, fronte 0,82, retro 0,81, alto 0,81). Circa 9800 triangoli.
  - Prove: `i178_semicingolato_tavola.jpg`, `i178_semicingolato_confronto.jpg`, `i178_semicingolato_prima_dopo.jpg`,
    `i178_semicingolato_vicino.jpg`, `i178_semicingolato_rts.jpg`.
- Il Carro leggero alleato misurato sulla sua tavola v03 (iterazione 177).
  - Su questa tavola è la vista dall'alto a essere disegnata al contrario (muso a destra): `"flip": true`.
  - Sulla tavola:
    - scafo più alto, col ponte a 1,62 m (prima 1,4);
    - largo 2,9 m sui parafanghi;
    - torretta fino a 2,5 m;
    - quattro ruote grandi di raggio 0,44, cingoli larghi 0,5.
  - Lo scafo è rifatto a gusci, senza il kit: scafo basso, scafo sopra i cingoli col glacis lungo, bordi dei
    parafanghi.
  - La torretta resta il kit `TurretWedge`, più larga (1,9) e più alta (0,86), con le sue parti in proporzione:
    maschera, piastre sulle guance, cupola, portello, cassa sul retro.
  - Il carico è alzato sul ponte e sui parafanghi; fari in gabbia sugli angoli del muso.
  - La vista dall'alto della tavola è più piccola di quella di lato (4,75 m invece di 5,4 di scafo): allargare i
    parafanghi abbassa il totale, quindi la larghezza resta quella della vista di fronte.
  - Sovrapposizione da 0,74 a 0,82 (lato 0,84, fronte 0,86, retro 0,85, alto 0,78). 7462 triangoli.
  - Prove: `i177_carro_leggero_tavola.jpg`, `i177_carro_leggero_confronto.jpg`,
    `i177_carro_leggero_prima_dopo.jpg`, `i177_carro_leggero_vicino.jpg`, `i177_carro_leggero_rts.jpg`.
- Il Cacciacarri misurato sulla sua tavola (iterazione 176), il primo dei mezzi alleati.
  - La vista di lato di questa tavola è disegnata al contrario, col muso a destra. `vehicle_measure.py` ha un'opzione
    nuova per vista, `"flip": true`: la scatola e i poligoni si scrivono come sulla tavola, e la vista è letta
    specchiata.
  - Sulla tavola il mezzo è più largo e più alto del modello di prima: 3,7 m sui parafanghi (prima 2,95) e casamatta
    a 2,75 m (prima 2,12).
  - Rifatto a gusci, senza il kit `HullTracked`:
    - scafo basso fra i cingoli e scafo sopra fino a 1,62 m;
    - cingoli larghi 0,68 su sei ruote, ruota dentata davanti e tendicingolo dietro;
    - casamatta inclinata su ogni lato fino al tetto piatto a 2,75 m, con quattro portelli tondi e lamiere saldate
      sui fianchi;
    - ponte motore rialzato a 1,94 m col carico legato (ruote di scorta, casse, taniche, sacchetti);
    - casse lungo i parafanghi e i fari doppi sui parafanghi;
    - la maschera a testa di maiale a sinistra del centro, come la mostra la vista di fronte.
  - Sovrapposizione da 0,71 a 0,90 (lato 0,91, fronte 0,87, retro 0,87, alto 0,91). 10038 triangoli (budget
    12000).
  - Prove: `i176_cacciacarri_tavola.jpg`, `i176_cacciacarri_confronto.jpg`, `i176_cacciacarri_prima_dopo.jpg`,
    `i176_cacciacarri_vicino.jpg`, `i176_cacciacarri_rts.jpg`.
- La Moto predoni misurata sulla sua tavola (iterazione 175). Sulla tavola c'è il pilota: lo si toglie dal
  confronto con un poligono `ignore` per vista:
  - di lato il busto, il braccio e la gamba;
  - di fronte il busto e le due gambe;
  - dietro il busto e lo stivale.
  La vista dall'alto della tavola ha un alone d'ombra largo quanto la moto che il colore non separa, quindi la moto
  si misura su tre viste. Il modello rifatto sulle quote della tavola:
  - gomme di raggio 0,335 col battistrada largo 0,22 (prima 0,07);
  - manubrio largo 0,96 m a 1,17;
  - serbatoio più basso e largo (0,74-0,99 m, ±0,22);
  - il bicilindrico più grosso con la protezione davanti;
  - le borse laterali a ±0,39 e il rotolo legato sul portapacchi;
  - lo scarico sul lato giusto (la vista di dietro lo vuole a destra).
  Sovrapposizione da 0,68 a 0,81 (lato 0,81, fronte 0,89, retro 0,77). 2900 triangoli circa (budget 4000).
  In partita, per fotografarla: un predone non avvistato è nascosto, si forza `seen`/`revealed`. Prove:
  `i175_moto_tavola.jpg`, `i175_moto_confronto.jpg`, `i175_moto_prima_dopo.jpg`, `i175_moto_vicino.jpg`,
  `i175_moto_rts.jpg`.
- Il Buggy predoni misurato sulla sua tavola (iterazione 174). La tavola non ha la vista dall'alto, quindi si
  misura su tre viste (`vgrid.py` salta quelle che mancano). Sulla tavola:
  - passo di 3 m (prima 2,4), gomme di raggio 0,46-0,48 larghe 0,4 a 0,95 m dall'asse;
  - vasca alta fino a 1,15 m;
  - roll-bar lungo, da z +0,4 a -0,7 a 1,72 m, che scende fino al portapacchi dietro;
  - mitragliatrice sopra il roll-bar a 2 m;
  - dietro i sedili carico alto: casse, taniche, sacchetti e due gomme di scorta inclinate.
  `vehicle_measure.py` adesso riempie i buchi anche nella sagoma del modello, come già faceva per quella del concept.
  Prima un roll-bar aperto contava come concept mancante dentro i tubi; ora si confrontano due sagome piene.
  Con la misura nuova:
  - Buggy da 0,76 a 0,86 (lato 0,85, fronte 0,89, retro 0,87); con la misura vecchia da 0,60 a 0,80;
  - gli altri predoni: Carro 0,91, Semovente 0,89 (lato da 0,85 a 0,91: il vuoto tra i cingoli e lo scafo), Camion
    0,86, Tecnica 0,84.
  6654 triangoli (budget 8500). Prove: `i174_buggy_tavola.jpg`, `i174_buggy_confronto.jpg`,
  `i174_buggy_prima_dopo.jpg`, `i174_buggy_vicino.jpg`, `i174_buggy_rts.jpg`.
- Il Camion predoni misurato sulla sua tavola (iterazione 173). Quello di prima era basso per la tavola:
  - tetto della cabina a 2,78 m, sponde a 1,95, gomme di raggio 0,56;
  - sulla tavola: tetto a 3,1 m, sponde del cassone a 2,94, carico fino a 3,4, gomme di raggio 0,7 larghe 0,6.
  Rifatto a gusci:
  - cofano lungo fino a 2,25 m;
  - parafanghi piatti con l'arco tagliato sulle ruote davanti (helper nuovo `arch()` in `unit_specs.py`, i punti
    dell'arco per un `prof()`);
  - cabina corazzata con la grata sul parabrezza e sui finestrini, i telai degli specchi;
  - il tubo di scarico alto 3,6 m col paracalore e il serbatoio sotto;
  - cassone largo 2,9 m con le feritoie, le porte dietro e il telaio sotto, carico legato sopra le sponde.
  Sovrapposizione da 0,69 a 0,85 (lato 0,88, fronte 0,82, retro 0,83, alto 0,85). 7480 triangoli (budget 9500).
  Trovato misurando: nel ruotato del tornio (`wheel()` di `build.py`) il battistrada è largo metà del `w` della
  specifica (il profilo arriva a ±0,25·w). Le gomme di tutti i mezzi a ruote erano larghe la metà di quanto scritto.
  Alla Tecnica le gomme vanno a `w` 1,1 (battistrada 0,55 come sulla tavola), da 0,825 a 0,838 (fronte 0,89, retro
  0,88). Prove: `i173_camion_tavola.jpg`, `i173_camion_confronto.jpg`, `i173_camion_prima_dopo.jpg`,
  `i173_camion_vicino.jpg`, `i173_camion_rts.jpg`.
- La Tecnica predoni misurata sulla sua tavola (iterazione 172; il direttore: "continua e finisci tutti i modelli
  rimanenti"). Il pickup di prima era basso e stretto: 5,2 m su gomme da 0,42, tetto a 1,9. Sulla tavola è un pickup
  rialzato su gomme grosse (raggio 0,52, larghe 0,55, a 1,12 m dall'asse), largo 2,5 m sui parafanghi e alto
  2,3 m alla cabina. Rifatto a gusci:
  - cofano lungo fino a 1,84 m;
  - cabina corazzata più larga, coi finestrini a feritoia, piastre rivettate, il tetto con la botola e i predellini;
  - parafanghi davanti con l'arco tagliato sulla ruota;
  - fiancate del cassone con gli archi dietro;
  - griglia, bull bar coi fari in gabbia e la lama a punte bassa davanti;
  - la mitragliatrice sul palo alto a 2,56 m dietro due scudi inclinati indietro, con la cassa delle munizioni;
  - nel cassone taniche su una cassa, sacchetti, casse, una gomma di scorta in piedi e una distesa.
  La vista dall'alto della tavola è più larga di quella di fronte, quindi la larghezza è una via di mezzo.
  Allungare il cassone sposta la scala di tutte le viste e abbassa il totale; resta lungo com'era. Sovrapposizione
  da 0,64 a 0,83 (lato 0,81, fronte 0,86, retro 0,85, alto 0,81). 7116 triangoli (budget 9000). Prove:
  `i172_tecnica_tavola.jpg`, `i172_tecnica_confronto.jpg`, `i172_tecnica_prima_dopo.jpg`, `i172_tecnica_vicino.jpg`,
  `i172_tecnica_rts.jpg`.
- Il Semovente predoni misurato sulla sua tavola (iterazione 171; il direttore: "ridisegna i modelli rimasti con la
  nuova procedura", primo dei dodici mezzi rimasti, partendo dai nemici). Le quote sono lette sulla griglia della
  tavola nel riferimento del modello. Le viste della tavola non concordano: la casamatta comincia a z +1,1 di lato e
  +0,3 dall'alto, la lama a +3,0 e +2,6. Dall'alto la casamatta sta comunque dentro lo scafo, quindi la si mette dove
  la dice la vista di lato; per la lama si prende la media. Rifatto senza il kit dello scafo, a gusci come il Carro
  predoni:
  - scafo di 5,6 m col muso fuso arrotondato, tetto a 1,6 m (prima 1,85);
  - cingoli larghi 0,6 su sei ruote in tre carrelli, la ruota dentata davanti a 0,62 m;
  - casamatta aperta dietro, alta 2,9 m (prima 3,15), con le pareti che si aprono fino a 1,47 m e lamiere rivettate;
  - l'obice grosso col freno di bocca a 2,45 m e due cilindri di rinculo;
  - lama da 1,7 m (prima 2,84) su bracci di spinta, vomere di rinculo incernierato dietro;
  - attrezzi, casse e taniche sui parafanghi, due gomme inclinate, casse e sacchetti sul ponte motore.
  Lo scafo prende un colore nuovo della tavolozza dei predoni, `rolive` (#7a7360, oliva sbiadito: il concept
  misurato fa #7e7764); la casamatta resta grigia. Sovrapposizione da 0,81 a 0,88 (lato 0,85, fronte 0,91, retro
  0,92, alto 0,86). 10020 triangoli (budget 12000). Prove: `i171_semovente_tavola.jpg`,
  `i171_semovente_confronto.jpg`, `i171_semovente_prima_dopo.jpg`, `i171_semovente_vicino.jpg`,
  `i171_semovente_rts.jpg`.
- Niente fuoco amico, la mira vera e il razzo che non esce dal muro (iterazione 170; il direttore: "togli il fuoco
  amico. É fin troppo punitivo"; "quando mirano girano il tronco come una trottola sui fianchi. Inoltre non allineano
  l'arma in modo corretto, la tengono bassa"; "il soldato anticarro ha tentato di sparare a un carro nemico dal piano
  alto senza tenere conto dell'ostacolo che rappresentava l'edificio in cui erano"). **Fuoco amico**: `friendly_fire: 0`
  in `config.js`. Nessuno è colpito dalla propria parte, né dai colpi né dagli scoppi né dal fuoco né dal ritorno della
  salva (`dmgTo` scarta i danni di una sorgente della stessa squadra, compreso lui stesso), e nessuno trattiene più il
  fuoco per un compagno sulla linea di tiro. Con 1 torna quello dell'iterazione 125. **La trottola**: three.js riscrive
  un osso solo quando il valore della clip cambia; nella mira la colonna sta ferma, così la torsione verso il bersaglio
  si sommava a ogni fotogramma e il busto girava sui fianchi (misurati 65° fra bacino e colonna in un mitragliere fermo).
  Ora prima di ogni passo dell'animazione si rimette la posa pulita (`soldierAnimate`, e lo stesso nel banco). La
  torsione e l'inclinazione si avvicinano a quanto serve a `soldier_twist_rate` (5 rad/s), senza scatti. Il bersaglio
  resta tenuto 1,5 s dopo che sparisce fra due colpi, così la posa non salta fra mira e riposo. **La mira**: il fucile va
  alla spalla, l'impugnatura 8 cm più su e la canna alzata di 11°. C'è una clip nuova `crouch_aim`, in ginocchio con
  l'arma in mira: prima, al riparo con un nemico, tenevano l'arma bassa a -30° e la volata a 50 cm da terra. Il busto
  mira anche correndo, se il bersaglio è entro 100° dal suo verso (oltre non mira, invece di girarsi da un fianco
  all'altro). Il petto si inclina verso l'altezza del bersaglio, e si toglie la pendenza del bacino della clip delle
  gambe (`hips_pitch` nei metadati delle clip, `soldier_tilt_lean`). Misure in partita, lungo la canna: il cecchino in
  piedi ha 1° di errore in direzione e 1° in altezza, il mitragliere 1° (prima 55°). Correndo, su 42 campioni, l'errore
  medio in altezza è di +1° (prima da +10 a +15°). **Il razzo**: chi è in un edificio vede attraverso i muri del proprio
  (`lineClearPast`, le finestre), il razzo no. Prima di lanciarlo (`blastClear`) si segue il suo percorso dritto dalla
  bocca al punto dove andrà, ogni 10 cm (i muri delle strutture sono spessi 25 cm, a 30 cm passavano). Se tocca
  qualcosa prima degli ultimi 2 m (`rocket_clear_end`), non tira. Dentro un edificio spara solo quando è alla sua
  finestra, non mentre la raggiunge. L'edificio gli dà una finestra da cui il razzo esce (`rocket_window`, +6), non
  solo una da cui vede. Se non ce n'è, trattiene il razzo e la radio lo dice: "Anticarro: da qui il razzo prende il
  muro, non tiro. Spostateci." Vale anche per i predoni col razzo; i mezzi non cambiano. Provato in partita: dal piano
  alto il razzo resta trattenuto, poi lui va a un'altra finestra, e tre razzi su tre colpiscono il carro, nessuno vicino
  a chi spara. Prove: `i170_at_trattiene.jpg`, `i170_at_spara.jpg`, `i170_mira_prima.jpg`, `i170_mira_ginocchio.jpg`,
  `i170_mira_corsa.jpg`, `i170_posa_mira.png` (prima e dopo, di lato), `i170_posa_ginocchio.png`.
- Il banco modelli (iterazione 169; il direttore: "aggiungi al 'inspector' dei soldati tutti i soldati e anche tutti i
  modelli del gioco - carri, camion, moto ecc."). Il banco fanteria (titolo, F) diventa il banco modelli
  (`js/content/base/inflab.js`), con un pannello a tre schede. Soldati (8): uno qualunque degli otto soldati Blender
  diventa quello che si comanda, con le sue animazioni e i suoi LOD. Fanteria (11): operatore radio, i predoni, il
  cane, il profugo. Mezzi (15): i tre scafi di comando e tutti i mezzi alleati e nemici. I modelli di Fanteria e Mezzi
  vanno in mostra accanto a lui, costruiti come li costruisce il gioco (`modelFor`, `makeAssetVehicle`), con la fonte
  (Blender o disegnato in codice), i triangoli (i cingoli a parte, come nel budget) e le misure; la camera li
  inquadra di tre quarti, G la riporta su di lui o sul modello, muoversi la riporta su di lui. Provati tutti i 34
  modelli: nessun errore. Prove: `i169_banco_modelli.jpg` (le quattro), `i169_banco_mezzi.jpg`,
  `i169_banco_fanteria.jpg`, `i169_banco_soldati.jpg`, `i169_banco_moto.jpg`.
- Il Carro predoni misurato sulla sua tavola (iterazione 168; il direttore, sul nuovo flusso di lavoro per i mezzi:
  "parti dai mezzi nemici"). Due strumenti nuovi in `tools/asset-pipeline/`: `vehicle_views.py` (Blender) disegna il
  modello di lato, di fronte, dietro e dall'alto, coi cingoli che il gioco stende a parte; `vehicle_measure.py` mette le
  quattro viste del concept nello stesso riferimento (scala dalla lunghezza senza cannone, appoggio sul retro e sul
  suolo) e scrive la sovrapposizione, le righe e la tavola. Procedura in `design/vehicle-procedure.md`; `build_all.sh`
  rifà il confronto per ogni mezzo con `concept_views`. Il Carro predoni di prima stava a 0,72 (uno scafo a cassone alto
  con una torretta ottagonale piccola); quello nuovo, rifatto sulle quote lette sulla tavola, a 0,89 (lato 0,83, fronte
  0,88, retro 0,89, alto 0,94): scafo a sponson largo 3,7 m sui parafanghi con le fiancate che rientrano, glacis con
  piastre saldate e fari in gabbia, cingoli larghi 0,62 su sei ruote in tre carrelli con la ruota dentata alta davanti,
  torretta fusa tonda di 2,1 m, cannone corto in asse, piastre di recupero appese sui cingoli, catene, carico sui
  parafanghi e sul ponte motore. 10864 triangoli (budget 12000). Il kit `TurretCast` mette il corpo mezzo `Height` sopra
  l'anello: per questo carro la torretta è abbassata di 0,42; gli scafi del giocatore che lo usano non sono toccati.
  Prove: `i168_carro_predoni_tavola.jpg`, `i168_carro_predoni_confronto.jpg`, `i168_carro_predoni_prima_dopo.jpg`,
  `i168_carro_predoni_vicino.jpg`, `i168_carro_predoni_rts.jpg`.
- La camminata furtiva col passo lungo (iterazione 167; il direttore: "fai un'animazione col passo più lungo"). In
  andatura furtiva i soldati vanno da 2,8 a 4,3 m/s, e la clip accovacciata copriva 0,64 m/s: le gambe dovevano girare
  da 4 a 7 volte più veloci, e anche a 2,5 i piedi scivolavano. Ora `crouch_walk` (`soldier.py`) è una corsetta
  accovacciata: 2 m per ciclo in 16 fotogrammi, 3 m/s, il piede a terra il 42% del ciclo, il busto chino di 22°. In
  partita le gambe vanno a 0,83 (mitragliere), 0,98 (fuciliere) e 1,22 (esploratore) volte la clip. Ricostruiti gli otto
  soldati, `check.py` passa. Prove: `i167_passo_furtivo.jpg` (di lato, sopra la furtiva e sotto la corsa),
  `i167_furtivo_in_gioco.jpg`.
- Il cacciacarri punta con lo scafo (iterazione 166; il direttore: "la canna del cannone del cacciacarri si muove in
  tutte le direzioni in modo innaturale; dovrebbe invece ruotare verso l'alto e il basso, non a destra/sinistra; il
  cacciacarri non brandeggia orizontalmente, ma ruota su se stesso per acquisire i bersagli"). Il cannone sta fisso
  nella casamatta: la casamatta segue sempre lo scafo (`tdLay` in `js/systems/unitstep.js`) e la canna si muove solo
  in alzo, verso l'altezza del bersaglio, alla velocità `td_elev_speed` (12°/s). Per mirare ruota lo scafo, anche se
  ha un ordine di fronte, e spara quando lo scafo è entro `td_aim_tol` (3°) dal bersaglio. `td_traverse` (il
  brandeggio, che lasciava la casamatta girare) è tolto. Provato in partita: con il bersaglio a 90° di lato lo scafo
  ruota da 0° a 90° e la casamatta resta a 0,0° dallo scafo per tutta la rotazione; con un bersaglio 12° più in alto,
  a 33 m, la canna si alza di 12,0°. L'alzo massimo resta quello comune (`gun_elev_max`, 35°): un cacciacarri vero
  alza meno, si può dargli un limite suo. Prove: `i166_td_prima.jpg`, `i166_td_dopo.jpg`, `i166_td_alzo.jpg`.
- Gli altri sette soldati da Blender, in partita (iterazione 165; il direttore: "il modello è accettabile per ora.
  salva la procedura che hai seguito per creare questo modello, poi procedi coi prossimi; [...] Modellali tutti e
  inseriscili nel prototipo"). La procedura del Fuciliere è in `design/soldier-procedure.md`. La pipeline ora è
  divisa: in `tools/asset-pipeline/soldier_kit.py` stanno i pezzi comuni (il corpo misurato sul Fuciliere, copricapi,
  kit, cinque armi con la loro impugnatura). Ogni soldato è un file in `soldiers/`; `soldier_specs.py` scrive le
  specifiche. Il Fuciliere ricostruito così è identico (1487 triangoli, 0,843). Concept scelti nello Studio:
  Anticarro v02, Cecchino v03, Esploratore v01, Geniere v03, Medico v03, Mitragliere v02, Recluta v01. La
  specifica porta anche la posa del concept per le sagome (`stance`: braccia, gomiti, gambe), perché i concept non
  aprono le braccia tutti come il Fuciliere. Sovrapposizioni: Recluta 0,81, Medico 0,82, Mitragliere 0,77, Cecchino
  0,77, Geniere 0,76, Anticarro 0,73, Esploratore 0,72. Il numero cala dove il concept tiene l'arma davanti al corpo,
  non è in posa A o disegna il lato a un'altra scala; le tavole contano più del numero. Tutti stanno nei budget
  (LOD0 ≤ 1500, LOD1 ≤ 675, LOD2 ≤ 225) e `check.py` passa. In partita `js/soldiers.js` prende i soldati del
  giocatore dal catalogo, per tipo. Ogni soldato ha il suo scheletro e un'unica maglia per LOD; l'animazione la
  sceglie il suo stato (fermo, mira, corsa, accovacciato in copertura o furtivo, morte). Le gambe corrono alla sua
  velocità, il busto si gira verso il bersaglio e lo sparo si somma a quello che fa. Il LOD cambia con la distanza
  dalla camera (`soldier_lod1` 55 m, `soldier_lod2` 115 m). La sagoma vista attraverso i muri ora si piega con lui.
  Costo: 0,07 ms di CPU per 9 soldati. Il marconista non ha concept e resta a cubi; restano a cubi anche i predoni.
  Aperto: l'andatura furtiva va a 2,9 m/s e la clip accovacciata a 0,64, quindi anche accelerata di 2,5 volte i
  piedi scivolano. Prove: `production/qa/evidence/i165_*`.
- Il Fuciliere rifatto sul concept, con tre LOD (iterazione 164; il direttore: "Approvo, procedi. per le texture
  proviamo con colori piatti, approvo il budget 1200/1500 se non impatta le prestazioni", dopo aver scartato il primo
  modello e chiesto una strada senza servizi image-to-3D). Lo script `tools/asset-pipeline/concept_measure.py` misura le
  sagome delle viste di `fuciliere-v02.png`. Il corpo è ora una pelle continua: sezioni unite lungo le ossa, con i pesi
  sfumati alle articolazioni. L'equipaggiamento è un kit a parte: cinturone, giberne, tasche sui fianchi, bretelle,
  cinghia, taschini, zaino. Colori piatti della palette, l'usura la fa il gioco. Il modello viene reso nella posa del
  concept e confrontato pixel per pixel: sovrapposizione 0,84 (fronte 0,86, lato 0,89, dietro 0,79). Pesa 1487
  triangoli (budget 1500), più due LOD dalla stessa specifica (574 e 208) sullo stesso scheletro; nel banco il tasto L
  li alterna. Le 13 animazioni sono le stesse, sul braccio un po' più lungo del concept.
  Il benchmark (prove `production/qa/evidence/i164_*`) è girato solo nel pannello del browser dell'app, che limita a
  10 fps, quindi CPU e fps non si confrontano con l'iterazione 163. Il tempo GPU sì: con C, a 250 soldati e 372.000
  triangoli, 0,17 ms (prima 0,10); la CPU di C resta sotto 0,3 ms. Il costo resta nei disegni, non nei triangoli. La
  stessa prova in Chrome in primo piano non è partita perché la finestra non era visibile: va ripetuta con il
  direttore al computer.
- Il benchmark della fanteria (iterazione 163; il direttore: "Prima il benchmark", dopo la ricerca
  `reports/Fanteria RTS e pipeline Blender.md`). Dal banco fanteria, B apre una scena che disegna il Fuciliere da 24 a
  250 volte allo zoom di gioco, che camminano, corrono, mirano e si accovacciano, in quattro modi: A come oggi (uno
  scheletro e un mixer per soldato, una mesh per materiale, 10 disegni a soldato), A2 lo stesso con la mesh unita, B
  le animazioni cotte nei vertici (VAT) e C le ossa cotte in una texture con lo scheletro istanziato nello shader
  (scritto qui, senza scaricare librerie); B e C disegnano tutti in un colpo. "Esegui tutto" misura le 20 prove; con
  `?bench=auto` parte da sola. Misurato su GTX 1080 Ti, Chrome in primo piano senza limite di fps (prove
  `production/qa/evidence/i163_benchmark_fanteria.*`): a 250 soldati A fa 23,5 ms di CPU a frame e 41 fps, A2 3,8 ms,
  B e C 0,1 ms; la GPU sta sotto 0,1 ms con B e C anche a 148.000 triangoli. Il costo non sono i triangoli ma i
  disegni e i mixer: un soldato va fatto con una mesh e un materiale, e disegnato istanziato. C è la strada che propongo
  (196 KB di ossa per tutte le animazioni, indipendente dalla mesh; la VAT di B cresce con i vertici).
- Il Fuciliere in Blender e il banco fanteria (iterazione 162; il direttore: "inizia a lavorare sulle figure umane; ho
  caricato i concept per il Fuciliere (maschio), prova a modellarlo e animarlo. non inserilo direttamente nel gioco;
  puoi creare un piccolo ambiente di test con l'engine attuale per provarlo come movimenti e dimensioni"; scelti il
  concept B e le animazioni da script). Il primo soldato della pipeline (`design/asset-pipeline.md`, Soldati): lo
  scheletro del contratto, pezzi rigidi legati ognuno a un osso (592 triangoli, budget 600), l'AK nella mano destra,
  13 animazioni calcolate in Blender da un rig in codice (le mani restano sul fucile e i piedi a terra per cinematica
  inversa): fermo, cammina, corre, accovacciato fermo e in avanti, a terra fermo e strisciando, mira, spara, ricarica,
  colpito, due morti. Alto 1,80 m con l'elmetto, come il soldato di oggi. Non è in partita: il banco fanteria si apre
  dal titolo (F o il bottone) ed è una scena sua, terreno piano con la griglia a 1 m, aste da 1 e 2 m, muro, cassa,
  gradino, sacchi, l'APC di comando e il soldato a cubi accanto. Lo si muove con W A S D (Maiusc corre, C accovacciato,
  Z a terra), il tasto destro mira, il clic spara, R ricarica, H colpito, K muore; il pannello a destra fa girare ogni
  animazione da sola; tre camere, fino allo zoom di gioco. Le animazioni vanno in due strati, gambe e busto: cammina
  con le gambe di una e mira con il busto dell'altra, il busto girato verso il bersaglio fino a 100°, oltre cammina
  all'indietro; sparo e colpito si sommano a quello che fa. È lo schema che la fanteria userà in gioco.
- Le mappe in gioco (iterazione 161; il direttore: "aggiungerei anche un tasto nel gioco che mostra la mappa
  dall'alto del settore in cui si trova il giocatore, e la mappa globale"). Il tasto G mette il gioco in pausa e apre
  la mappa del settore dall'alto, a tutto schermo (la minimappa ingrandita: nebbia, campi trovati, uscita, squadre);
  G di nuovo apre la mappa della regione, la stessa della campagna ma da guardare (niente viaggio, niente
  salvataggio, SITREP su ogni settore al passaggio del mouse); G una terza volta, o Esc, torna al gioco. Nella lista
  F1 dei comandi.
- La politica (iterazione 160; il direttore: "Approvo"). È la terza e ultima iterazione del passo 4, in
  `js/systems/territory.js`. Orologi delle ambizioni, visibili nel riquadro a destra della mappa: Ratti il deposito
  (prendono le città vicine, forza +1), Culto la reliquia (crociata: guerra ai Ratti), Mercanti la strada (tengono la
  strada grande: pedaggio `toll_k`, sconto per i loro amici), Coloni l'acqua di tutti (i loro pozzi fioriscono),
  Disertori il passo (prendono i passi). Ogni turno l'orologio avanza con probabilità `clock_base` +
  `clock_per_str` × forza; le schede lo spingono o frenano (effetto `orologio`). Compiuta l'ambizione, l'orologio
  riparte come guerra al nemico. La regola del terzo: un cambio di reputazione dà un terzo agli alleati e un terzo
  contrario ai nemici (`AFFINITY`: Mercanti-Coloni alleati, Culto-Ratti e Disertori-Mercanti nemici), un solo passo.
  Guerre: per un orologio o tra nemici confinanti entrambi a forza 3+; a ogni turno il più forte (a sorte, pesata)
  mette in crisi un settore di confine dell'altro, ogni due turni tutti e due perdono forza, e la guerra finisce
  quando uno scende a 1. Nel settore di una fazione in guerra, vicino al nemico, la battaglia può essere già iniziata
  (`war_battle`): il nemico assalta l'insediamento, e respingerlo entro `war_hold` secondi è un incarico (il posto
  fiorisce, la reputazione sale); se l'assalto regge, il posto va in crisi. Gesta: rapine, tradimenti (un colpo di
  -20 o più a una fazione amica), insediamenti lasciati alla crisi, difesi, prigionieri liberati, profughi accolti.
  Danno un titolo al comandante (il Predone, il Difensore, ...); con 2 rapine i mercati chiudono i banchi, con 2
  tradimenti nessuno affida incarichi, con 2 difese chi cade in crisi chiama via radio. Su 200 campagne simulate di 9
  mosse: nessun errore, circa 2 ambizioni compiute per campagna (la prima verso la sesta mossa), una guerra in tre
  campagne su quattro.
- Le fazioni sul territorio (iterazione 159; il direttore: "Approvo, procedi"). È la seconda iterazione del passo 4,
  in `js/systems/territory.js`. Zone: all'inizio ogni fazione mette radici in un settore che le somiglia (Coloni ai
  pozzi, Mercanti sulla strada grande, Culto nel deserto o nelle terre bruciate, Ratti in città, Disertori su un
  passo) e cresce lungo le strade fino a 3-4 settori (`zone_min`), prima quelli simili; un quarto della regione resta
  di nessuno. Sulla mappa ogni settore ha l'anello del colore di chi lo tiene e il segno dello stato. Stati
  dell'insediamento: fiorente (prezzi -15%, `thrive_discount`; due volontari all'arrivo; regge il fronte un turno),
  tranquillo, in crisi (la scheda `ins_crisi`, per tutte le fazioni: viveri per 40 rottami o la difesa dalla
  razzia), occupato (lo tiene un'altra fazione; sulla strada i profughi della vecchia) e distrutto (rovine al posto
  dell'insediamento, superstiti sulla strada). Rapinare un insediamento lo mette in crisi; difenderlo lo fa fiorire.
  Forza 1-5 per fazione (parte da 2-4): più uomini e di grado più alto quando attaccano, un mezzo armato a 5; sale
  con gli aiuti e le difese, scende con le razzie subite, gli uomini caduti, gli insediamenti persi e ogni 2 settori
  presi dal fronte (`front_loss_str`); a 0 la fazione sparisce e i suoi settori diventano rovine. Il turno del mondo, a
  ogni mossa: il fronte rade i settori che raggiunge; una crisi che dura 2 turni (`crisis_turns`) diventa
  un'occupazione del vicino forte o un rogo; una fazione a forza 4-5 si allarga o razzia un vicino più debole
  (`expand_chance`), una a forza 1 abbandona un settore di confine (`retreat_chance`). Il settore verso cui va il
  carro resta com'era nel SITREP. Le notizie del turno stanno nel riquadro della mappa e nel SITREP d'ingresso. Su
  200 campagne simulate: nessun errore, ogni fazione nasce nel suo carattere quando quel terreno c'è, zone sempre
  contigue; a metà run, per campagna, circa 1,5 razzie, 1 occupazione e 1 espansione. Orologi, regola del terzo,
  guerre e gesta sono l'iterazione 160.
- La regione aperta e il fronte dell'Orda (iterazione 158; il direttore: "Regione aperta, ma l'avanzamento
  dell'Orda elimina opzioni; il giocatore non può tornare nei settori overrun dall'orda"). È la prima delle tre
  iterazioni del passo 4 (fazioni sul territorio). La mappa della campagna non è più a 8 colonne: è una regione con
  24 settori (`region_sectors`, più partenza ed esercito) collegati da strade percorribili nei due sensi, che non si
  incrociano e senza vicoli ciechi (ogni settore ha una strada più in profondità). Prima il terreno: cinque macchie di
  bioma, la strada grande (la via più corta da un lato all'altro), due città, tre pozzi e tre passi, che decidono
  zona e forma del settore. La profondità (1-8, dalla posizione orizzontale) prende il posto della colonna per la
  difficoltà. Il fronte dell'Orda è una linea curva che parte `front_spare` mosse (3) dietro un carro che va dritto e
  avanza di un passo a ogni mossa: i settori che raggiunge sono perduti, bruciati sulla mappa. Un settore già visitato
  si attraversa senza giocarlo (la mossa conta), ma non se il fronte ci arriva con quella mossa. Se il fronte arriva
  per primo nel settore in cui entri, i cacciatori arrivano a metà tempo (`front_caught_k`). Il SITREP e la riga sotto
  la minimappa dicono la tappa (settori giocati) e la profondità; la mappa mostra il fronte e dove arriverà alla
  prossima mossa. Il salvataggio della run passa alla versione 2: una run salvata prima non si riprende, e il titolo
  lo dice. Su 300 campagne generate: nessuna strada incrociata, tutti i settori raggiungibili, e la via diretta lascia
  2-3 mosse di margine (mai raggiunta dal fronte). Le fazioni restano tirate settore per settore: zone, stati e forza
  sono l'iterazione 159.
- Il motore delle schede (iterazione 157; il direttore: "passo 2"). È il passo 2 del documento "Quest, incontri e
  fazioni: proposte". Incontri sulla strada e finestre degli insediamenti sono ora schede di dati in
  `js/content/base/encounters.js`, lette da `js/systems/storylets.js`.
  - **Le schede sono 17:** gli 11 incontri che erano `EVENTS` in `campaign.js` e le finestre dei 5 insediamenti che
    erano `factionEvent` in `factions.js`. Il borgo derubato è una scheda a priorità più alta.
  - **Cosa dice una scheda:** dove compare, cosa richiede, la priorità, le scelte. Ogni scelta ha costo, mostra
    (nascosta) o richiede (spenta), ripeti per insediamento o per campagna, effetti, esiti con probabilità e aiuto.
  - **Vocabolario:** condizioni ed effetti sono una lista fissa, `sCond` e `sEff`. Le qualità della campagna stanno
    in `state.camp.q`.
  - **Comportamento:** in gioco succede quello che succedeva prima. Le novità sono due. Le scelte rischiose mostrano
    la parola del rischio (decisione 3: sicuro, probabile, rischioso, azzardo), salvo le trappole e i casi neutri, che
    la nascondono. Al deposito sepolto un geniere alza la riuscita da 60% a 90%: "Apri la botola · probabile · con il
    geniere: sicuro".
  - **Prova:** tutte le scelte di tutte le schede eseguite senza errori. Prezzi, sconti delle fazioni, limiti
    dell'iterazione 156 e incontri che si aprono avvicinandosi col carro come prima. Il geniere vince l'89% su 2000
    tiri.
- Gli insediamenti ricordano (iterazione 156; il direttore: "al momento alcune quest sembrano stranamente
  ripetibili - per esempio quelle della Comune (ex Pozzi); il giocatore interagisce con gli NPC, sceglie un outcome,
  si allontana, la quest torna disponibile all'infinito"). È il passo 1 del documento "Quest, incontri e fazioni:
  proposte" (https://claude.ai/artifact/HU9uKrxoNhEfTjGZE2R4MA), approvato con le altre cinque decisioni. In
  `js/factions.js` ogni scelta di un insediamento ha ora un limite:
  - **Una volta per insediamento:** le scorte ai coloni e l'offerta al Culto, che davano reputazione all'infinito, e
    il pedaggio o la forzatura del posto di blocco.
  - **Una volta per campagna:** il medico dei pozzi e la squadra di veterani della 4ª, in `state.camp.q`, che entra
    nel salvataggio della run.
  - **Sempre:** il commercio (colpi, riparazioni, fabbri, benedizione del Ferro).

  La finestra si riapre quando il carro torna solo se resta qualcosa da fare; altrimenti l'insediamento è chiuso per
  quel settore. Un borgo requisito resta sbarrato ("Le porte sono sbarrate... Nessuno esce."). La campagna ricorda le
  rapine (`coloni_rob`, `mercanti_rob`): il borgo o il mercato successivo lo sa e lo dice. Le altre proposte del
  documento (schede di dati, editor web, fazioni sul territorio) seguono in iterazioni proprie.
- La run salvata (iterazione 155; il direttore: "aggiungi l'opzione di salvare la run in corso; se ne inizio una
  nuova, la vecchia si perde"). Un solo slot nel browser (`localStorage`, chiave `rustline_run_v1`,
  `js/systems/runsave.js`). La run si salva da sola in due momenti: all'ingresso di ogni settore e sulla mappa della
  campagna. Il salvataggio tiene ciò che passa da un settore all'altro: la campagna con reputazione e piste, il
  carro, rottami, moduli e munizioni, le squadre con gradi ed esperienza, il tempo e i dadi del generatore. Un settore
  si ricostruisce identico dal suo seme, ma ciò che succede al suo interno non si salva: una run ripresa a metà
  settore riparte dall'ingresso di quel settore. Dalla pausa "Salva ed esci al menu (Q)"; dalla mappa della campagna
  "Salva ed esci al menu (Esc)". Sul titolo "Continua la run (C)" mostra settore, mezzo, rottami, uomini, data e ora.
  Invio avvia una nuova run, che sovrascrive quella salvata. La fine della run, persa o vinta, cancella il
  salvataggio. Le mappe di prova (test, prova livelli, prova mezzi) non salvano.
- La nebbia di guerra come in un RTS classico (iterazione 154; il direttore: "ho bisogno che trovi un modo di
  rappresentare la nebbia di guerra della mappa non ancora visitata più chiaro e sexy. Quello attuale é scomodo,
  brutto, poco chiaro", poi, scartata una prima prova a banchi di polvere animata con un bordo ambra: "No, é ancora
  peggio di prima. Voglio che la mappa non ancora esplorata sia completamente nera, e quella esplorata ma non
  attualmente visibile sia "grigiata", come un qualsiasi RTS tipo Warcraft 3!"). **Mai esplorata:** nero pieno
  (`fog_unknown` 1), con un bordo sfumato di una o due celle; la lastra sta su una quota liscia, 4 m (`fog_lid`) sopra
  il tronco o il tetto più alto entro 8 m, così copre anche le chiome e non forma più punte sopra alberi e case come
  prima (quando ricalcava ogni tetto a 11 m da terra); finché una zona non è del tutto esplorata la lastra resta su
  quella quota, e scende sui tetti solo dove si conosce, così la sfumatura non taglia gli edifici. **Esplorata ma non
  sorvegliata:** un velo grigio (`fog_dark` 0,72) che spegne colori e contrasto; dove qualcuno guarda, tutto a colori.
  Le sacche di una cella rimaste dietro un muro (6 vicine su 8 conosciute) contano come esplorate. **Minimappa:**
  stesso schema, nero l'inesplorato e grigio il non sorvegliato. La quota della lastra si calcola una volta per mappa;
  il disegno costa 2,5-5,7 ms per fotogramma. Codice: `js/view.js` (`updateFogMesh`, shader `FOG_VS`/`FOG_FS`),
  `js/hud.js` (minimappa), `js/loadout.js` (`exploreUpdate`). Prove: `production/qa/evidence/i154-*.jpg` (prima,
  nero, grigio, minimappa).
- La fanteria e il carro si proteggono a vicenda (iterazione 153; il direttore: "La fanteria dovrebbe proteggere il
  carro del giocatore andando in avanscoperta, il carro del giocatore dovrebbe proteggere la sua fanteria", "usare la
  mappa per aiutare il giocatore e mettersi in salvo/al sicuro (alleati)"; approvato: "L'ordine dei passi va bene",
  "NON FERMARTI FINCHE NON HAI FINITO"). **Avanti in ricognizione:** click destro sul carro, nuova riga del menu. La
  squadra va `recon_ahead` (30 m) davanti al muso del carro, di riparo in riparo e in silenzio (i predoni la vedono solo
  da vicino, come col passo furtivo, ma senza rallentare); si sposta su un nuovo punto quando il carro ha fatto
  `recon_step` (8 m). Al primo nemico che vede si ferma al coperto e lo dice: "Contatto! 8 nemici a ore 12, 65 m dal
  carro. Ci fermiamo al coperto", con un segno a terra; dopo `recon_resume` (12 s) senza contatti riparte. Sulla
  scheda: "Ricognizione" / "Contatto". **La fanteria protegge il carro:** un lanciarazzi entro `guard_tank_r` (30 m) dal
  carro pesa per i nostri come se fosse a un quarto della distanza (`guard_rocket_k`): lo prendono per primo. **Il carro
  protegge la fanteria:** una squadra con metà degli uomini inchiodati chiede fuoco su chi la inchioda ("Siamo
  inchiodati! Chiediamo fuoco su predone, ore 12, 70 m"), con un segno a terra e un anello rosso sulla minimappa per
  `callfire_keep` (20 s), al più ogni `callfire_cd` (15 s); gli altri nostri lo prendono di mira prima
  (`callfire_k`) e se il carro lo abbatte: "Colpito! Grazie, carro." **Vie di fuga:** chi ripiega gira attorno ai
  nemici che vede a `escape_r` (10 m) invece di passarci accanto (provato: 10-11 m contro 1-3 m di prima). Codice:
  `js/systems/recon.js`, `squads.js` (ordine, silenzio, fuga), `ordermenu.js`, `unitstep.js` (`targetK`). Prove:
  `production/qa/evidence/i153-*.jpg`.
- Mine e mezzi in scafo coperto (iterazione 152; approvato: "Mine e ordigni: sì" e il passo "mine e ordigni, mezzi in
  scafo coperto (nemici e alleati)"). **Mine:** mine anticarro sulle strettoie della strada e ordigni sulla strada
  accanto ai campi, una nel primo settore e due per livello dopo; l'esploratore (12 m) e il geniere (10 m) le vedono
  con la linea di vista, la radio le segnala ("Mina anticarro sulla strada a ore 8! Segnato."), restano scritte a terra
  ("✖ MINA", vicino al carro) e sulla minimappa; il geniere va a disinnescarle (3 s); un nostro mezzo su una mina la fa
  saltare (140), un uomo su un ordigno lo fa saltare (70). **Scafo coperto:** un mezzo fermo dietro una cresta, una
  roccia o un muretto alto 0,8-2,2 m a 2,5-4,5 m davanti a sé, verso chi spara, mostra solo la torretta e prende metà
  di ogni colpo diretto (`hd_taken`; "scafo coperto" sul mezzo; provato: 8 contro 17). I carri nemici arrivati alla loro
  distanza e i nostri mezzi fermi in combattimento cercano entro `hd_seek` (14 m) un posto così da cui il cannone veda
  ancora il bersaglio (c'è nella metà dei posti; 0,2 ms a ricerca); i nostri non si allontanano dal punto assegnato.
  La prima volta che il carro del giocatore è in scafo coperto sotto il fuoco la radio lo spiega. Il terreno resta
  distruttibile: in prova il carro nemico ha spianato a cannonate la cresta che copriva il nostro. Codice:
  `js/systems/hulldown.js`, `combat.js` (`dmgTo`), `enemies.js`, `intel.js` (mine). Prove: `i152-*.jpg`.
- Nemici con posture: guardia, imboscata, ritirata ordinata, rinforzi via radio (iterazione 151; il direttore: "i
  nemici si lanciano quasi sempre verso il giocatore e scappano quando in difficoltà, non reagiscono in modo tattico,
  non preparano trappole, stanno attorno alle loro roccaforti"; approvato il passo "posture (guardia preparata,
  imboscata, pattuglia), ritirata ordinata, rinforzi via radio"). **Guardia:** i fucilieri di un campo restano ai loro
  posti, cercando riparo entro `guard_r` (6 m) dal proprio posto, finché il nemico non arriva a `guard_counter` (26 m)
  dal centro; fiancheggiatori e lanciarazzi sono la riserva che esce (provato: i primi si spostano 0-5 m, la riserva
  13-27 m). **Imboscata:** dal secondo settore 1-2 gruppi (fucilieri, mitragliere, lanciarazzi) sui posti sopra le
  strettoie; finché non sparano si vedono solo entro `foe_ambush_seen` (14 m, l'esploratore 1,6 volte), si sentono
  solo dall'esploratore, e trattengono il fuoco finché il bersaglio non è a `foe_ambush_kill` (26 m): poi sparano
  tutti insieme (provato: invisibili da 50 a 23 m, aperto il fuoco a 20). **Rinforzi via radio:** con un terzo di
  perdite il caposquadra (o chi sta più indietro) chiama ("Intercettato: chiedono rinforzi via radio! Fermate il loro
  radiofonista", "radio!" sopra di lui); dopo `reinforce_delay` (8 s) arriva il gruppo calmo più vicino, ma se lui è a
  terra: "Il loro radiofonista è a terra: niente rinforzi". **Ritirata ordinata:** un campo battuto ripiega sulla sua
  seconda posizione (dietro il campo, al riparo, scelta dalla mappa tattica), che diventa la sua casa; quando metà è
  arrivata: "I predoni si sono attestati su una seconda posizione" (provato su 3 mappe su 4; i veterani tengono fino
  al 75% di perdite). Il piano del gruppo ora gira chiunque sia rimasto (cecchino, mortaio e lanciafiamme da soli non
  lo facevano girare) e chi ha l'ordine di ripiegare ripiega qualunque sia il suo mestiere. Codice: `js/tactics.js`,
  `run.js` (imboscate), `unitstep.js`, `fog.js`. Prove: `i151-imboscata.jpg`.
- Punti panoramici, depositi nascosti, movimento cauto (iterazione 150; approvato: "Punti panoramici: alture naturali",
  "Movimento cauto: basta il passo di fanteria"). Cinque alture naturali per mappa (le più rilevate, almeno 40 m l'una
  dall'altra, ▲ sulla minimappa): uno dei nostri in cima per `overlook_time` (1,5 s) scopre `overlook_reveal` (85 m),
  segna i campi e i gruppi in giro (le imboscate solo l'esploratore) e i depositi ("Ricognizione dall'altura: 1 campo, 1
  gruppo in movimento, 2 depositi nascosti segnati sulla mappa"). Due depositi nascosti fuori strada, nel bosco o in
  alto, lontani dai campi: rottami (45), munizioni, a volte una cassa. Il carro a passo di fanteria (`tankFast` spento)
  si fa notare a 0,65 della distanza, l'esploratore fermo a 0,6, finché il gruppo non è in allerta. Codice:
  `js/systems/intel.js`. Prove: `i150-altura-e-nascondigli.jpg`.
- Zone, sentiero nascosto e mappa tattica (iterazione 149; il direttore: "le mappe producono conflitto, opportunità,
  coperture, strettoie, vie di fuga, sentieri nascosti per cogliere di sorpresa il nemico o aggirarlo, ottenere
  intelligence e accedere a zone nascoste"). A fine generazione la mappa si legge a celle di 4 m: pianura, terreno
  rotto, bosco, città, altura, acqua; le strettoie della strada (meno di 12 m liberi di traverso); sopra ognuna il posto
  d'imboscata; per ogni campo una seconda posizione; un sentiero a piedi dalla partenza all'uscita lontano dalla strada
  e dai campi, nel bosco quando può, disegnato a puntini sulla minimappa dove è esplorato (se il primo tentativo non
  passa, un secondo guada l'acqua bassa e passa sui ponti: c'è su 30 mappe su 30). Codice: `js/systems/tacmap.js`.
  Prove: `i149-mappa-tattica.jpg`.
- Rilievo leggibile, strade che non passano nei campi, segni prima del contatto (iterazione 148; il direttore: "Le mappe
  sono ancora estremamente complesse, difficili da leggere, con i nemici che appaiono senza preavviso [...] la
  montagna é veramente eccessiva", "Dovremmo ispirarci a come Zelda breathe of the wild invita il giocatore a
  esplorare"; approvato: "Montagna: va bene un massimo di 15 m con 2-3 livelli"). **Rilievo:** gradoni da 4 m, 2
  livelli (`terrace_step`, `terrace_levels`), le pianure basse schiacciate (`terrace_low_k`): le alture stanno 7-9 m
  sopra la pianura (prima 13-20 m in 10-12 livelli). **Strade:** la strada va dalla partenza all'uscita passando a
  `road_camp_gap` (18 m) dal bordo di ogni campo, dal lato della via dritta, e la ricerca evita i campi; due campi
  vicini spostano il punto di passaggio; la strada principale è ora tutta la catena (prima solo il primo tratto, che
  con i campi fuori strada poteva essere lungo pochi metri e faceva cadere il posto di blocco dei Disertori). Provato:
  nessun punto della strada dentro un campo su 30 mappe, passa a 10-27 m dal centro. **Segni:** ogni campo fuma, una
  colonna visibile da lontano; il carro e i nostri in portata radio sentono i gruppi entro `intel_hear` (75 m, il campo;
  l'esploratore 1,35 volte): "Sento voci e un generatore a ore 10, circa 50 m", con un "?" sulla minimappa. Codice:
  `js/world.js`, `js/land.js`, `js/systems/intel.js`. Prove: `i148-strada-accanto-al-campo.jpg`.
- Esperienza oltre le uccisioni e la squadra iniziale dell'APC (iterazione 147; il direttore: "l'esperienza dei soldati
  dovrebbe salire anche se sopravvivono alla fine di una mappa, e dovrebbe esserci altro modo di ottenerla; per esempio
  i medici non ottengono esperienza mai, non uccidendo nessuno. Un soldato che arriva vivo alla fine delle otto fasi
  dovrebbe essere elite; ma il giocatore già dal terzo/quarto settore dovrebbe avere un buon gruppo di specialisti" e
  "giocando con l'apc, il giocatore dovrebbe iniziare con una squadra composta da un fuciliere, un mitragliere e un
  esploratore"). **Esperienza:** chi lascia il settore con il carro prende `xp_sector` 15; il medico 0,1 per ogni
  punto curato (la borsa da 100 a settore: 10) e 4 per chi salva dalla morte (`xp_heal`, `xp_save`); il geniere 0,05
  per punto riparato su un mezzo e 2 per i sacchi posati (`xp_repair`, `xp_build`); il primo dei nostri che avvista un
  nemico 2, l'esploratore o il cecchino 4, e se lo vedono in più il merito va all'esploratore (`xp_spot`); l'XP oltre
  la soglia che apre la scelta passa al nuovo incarico o alla specializzazione invece di sparire (`xp_keep`). Conti:
  recluta → incarico a 15; incarico Veterano (40) → specializzazione; Élite della specializzazione a 80. Con 15 a
  settore, 8-24 per i campi presi e i combattimenti, una recluta è specialista al terzo-quarto settore e un soldato
  vivo alla fine degli otto è Élite. **Squadra iniziale:** l'APC parte con fuciliere, mitragliere ed esploratore
  (`kit` dello scafo in `js/systems/vehicle.js`), solo all'inizio della campagna; carro leggero e MBT da decidere.
  Provati in gioco: la squadra al primo settore, 15 XP a testa all'uscita, il medico che impara curando (21 punti: 2,1),
  l'esploratore che avvista (4), la recluta con 40 XP che diventa fuciliere con 25. Prove:
  `production/qa/evidence/i147-*.jpg`. Mappe e IA: bozza da approvare, nessun codice ancora.
- Squadre da 6, tasti 1-4, il gioco che non crolla più e un'uscita da ogni incontro (iterazione 146; il direttore:
  "Sì, allinealo", "C'è un grosso calo del framerate che non riesco a capire; al secondo stage, assaltando il secondo
  campo dell'orda, il framerate si abbassa e rende il gioco ingiocabile; se passo alla modalità comando, il gioco torna
  normale" e "negli incontri non è possibile uscire dall'incontro se non si hanno soldi. serve sempre un'opzione
  'declini e te ne vai'"). **Il brief nel gioco:** una sola misura per la squadra, `squad_max_size` 6 (via
  `squad_size` 8, che valeva solo per spostare soldati con Alt); i tasti delle squadre sono uno per squadra possibile,
  1-4 (1-8 nell'ultima difesa con l'esercito), anche con Alt; aiuto F1, messaggi radio e consigli dicono 1-4.
  **Il framerate:** il gioco simula a passi di 1/60 s e prima recuperava fino a 15 passi in un frame; un momento in
  cui un passo costava più di 16 ms faceva recuperare di più a ogni frame, ogni frame più lento, fino a pochi
  fotogrammi al secondo; in modalità comando la simulazione è ferma e tornava fluido. Ora al massimo
  `max_steps_frame` passi (4) per frame: un momento pesante rallenta il gioco per un attimo e il tempo che non si
  recupera si lascia andare. Misurato su un assalto al secondo campo del settore 2: in media 1-2 ms per passo, picchi
  di 30-40 ms (predoni che cercano coperture e percorsi fino a 14 ms, muri ricostruiti dopo un colpo fino a 16 ms,
  visione fino a 12 ms); sul computer del direttore, con la sua mappa, bastano a far partire il crollo. **Il
  misuratore:** col pannello F2 aperto, un riquadro accanto dice fps, passi per frame, il passo più caro, il tempo
  lasciato andare, e i ms per frame di ogni parte (disegno, carro, ordini, soldati nemici e mezzi, proiettili,
  effetti, partita e ogni file che gira a ogni passo, per nome), i più cari in rosso: quando il gioco rallenta lo si
  apre e si vede chi è. **Gli incontri:** ogni incontro ha sempre un modo di andarsene: dove c'è già un no che non
  costa niente ("Lascia stare", "Tira dritto", "Lasciali in pace"…) resta quello; dove non c'è (la carovana dei
  mercanti, gli incontri di sola spesa) l'ultima riga è "Declini e te ne vai", sempre attiva. Prove:
  `production/qa/evidence/i146-*.jpg`.
- Mezzi rifatti sui concept e un'unica scala per uomini e mezzi (iterazione 145; il direttore: "non sono per nulla
  soddisfatto dei modelli che hai creato. serve maggior dettaglio e aderenza ai concept, superfici oblique, più
  poligoni, come hai fatto per i 3 mezzi del giocatore. rifalli" e "sarà poi necessario ridefinire le dimensioni degli
  esseri umani, le proporzioni ora sono tutte sballate (la jeep è piccolissima)"). I dieci mezzi alleati e predoni
  rifatti sulle tavole in `tools/asset-pipeline/unit_specs.py`: lamiere sagomate e smussate (il `Loft` del kit ha ora
  lo smusso, `bevel`), casematte e cofani inclinati, torretta a cuneo sul carro leggero, mantelletto fuso sul
  cacciacarri, catene, gonne di lamiere spaiate, lama da ruspa, rostro chiodato, gabbia di tubi, mitragliatrici con
  camicia e cassetta. **Seconda passata** (il direttore: "Lavora ancora sui modelli, sono ancora di qualità scadente;
  togli qualsiasi forma aumana a bordo dei modelli, li inseriremo successivamente. Voglio unaggior dettaglio e ancora
  più aderenza ai concept; se necessario ridisegna anche gli scafi del giocatore, i modelli devono essere sexy,
  coerenti nelle dimensioni e nello stile, completi, animati, dinamici, gli accessori a bordo piazzati con perizia e
  coerenza strutturale e formale."): nessuna figura umana a bordo (mitraglieri, piloti, passeggeri dei livelli
  Maniglie: al loro posto schienali, maniglioni, il sellino posteriore della moto con la cassetta di bottiglie
  incendiarie); ruote tornite (`wheel()` in `build.py`: pneumatico col battistrada a tasselli, cerchio, dadi;
  ruota portante a disco; ruota motrice dentata) su tutti i 13 mezzi, scafi del giocatore compresi, così lo stile
  è uno solo; sulle tavole: jeep con gomme più grandi, parafanghi piatti sopra, passaruota dietro, longheroni fino ai
  paraurti, verricello, mitragliatrice su palo alto; semicingolato con costole, lamiere chiodate, cinghie delle
  taniche, porte posteriori; carro leggero con lo scafo più stretto e basso dei parafanghi a ripiano; carro predoni
  con torretta bassa e larga, due portelli, griglie motore; camion a due assi col carico legato sopra le sponde;
  buggy grigio con la gabbia d'acciaio e la ruota di scorta coricata sul portapacchi; semovente grigio come la
  tavola; tecnica con la mitragliatrice alta sul palo. 2.700-11.500 triangoli (budget per famiglia: moto 4.000, ruote
  8.500, semicingolato 10.000, cingoli 12.000; scafi del giocatore 7.500). Provate le animazioni nella prova mezzi:
  ruote che girano, cingoli che scorrono, sterzo delle ruote anteriori, antenne, torretta e cannone. **Scala:** il soldato era 2,38 unità
  e i mezzi metri x 0,8, cioè un uomo di 2,97 m. Ora 1 unità = 1 m: `model_veh_scale` 1,0, `model_man_scale` 1,1
  (soldato di 1,8 m). Ingombri di gioco dei mezzi x 1,25 (jeep 1,75, semicingolato e carro leggero 2,4,
  cacciacarri, camion e carro predoni 2,5, semovente e MBT 2,75, APC 2,5, tecnica 2, buggy 1,6, moto 1,25); posti
  di jeep e semicingolato sui sedili e sul pianale dei modelli, i soldati del gioco a bordo. Provati in gioco: salita
  nell'APC, jeep e semicingolato, ingresso in un edificio, la prova mezzi con tutti e 13. Prove:
  `production/qa/evidence/i145-*.jpg`.
- Scendere da jeep e half track (iterazione 144; il direttore: "non c'è modo di far scendere i soldati da jeep e half
  track"). Un click destro rapido sul mezzo su cui la squadra viaggia (o sul suo mezzo, con uomini a bordo) li fa
  scendere: prima dava "Vai qui". Tenendo premuto, "Scendi dal mezzo" è la prima riga del menu. Le righe per uscire
  da un edificio o scendere da un mezzo vengono prima di quelle per salire, perché il menu tiene solo tre ordini
  più "Ripiega" e non devono restare fuori. Codice: `primaryOrder` e `quickMenuItems` in
  `js/systems/ordermenu.js`.
  Più mezzi verso lo stesso punto (il direttore: "un carro leggero, una jeep e un half track cercavano di raggiungere
  lo stesso punto di destinazione, intralciandosi l'un l'altro e bloccandosi ruotando su se stessi, oppure
  schiantandosi contro un albero"). Le cause e le correzioni:
  - Quando il punto non era un posto per uno scafo (vicino a una scarpata, a un muro, agli alberi), `claimSpot` non
    trovava nessun posto e dava a tutti il punto stesso: i mezzi si spingevano intorno alla stessa casella. Ora cerca
    in tre passate (tutto; senza il tragitto diritto dal punto; solo terreno e distanza dagli altri), e ogni mezzo ha
    il suo posto.
  - Partono in colonna: prima quello con la strada più corta, poi gli altri a `veh_convoy_gap` (0,9 s).
  - Chi dà la precedenza a un mezzo in movimento aspetta fermo, senza contare come incastrato. Prima ogni attesa
    finiva in retromarcia e in una strada nuova presa a caso. Se un mezzo con precedenza più bassa (id più alto) è
    fermo sulla strada di un altro, arretra lui. Dopo `veh_yield_max` (5 s) di attesa ricalcola la strada, oppure si
    ferma se è a meno di 6 m dal suo posto.
  Misurato su 6 direzioni con carro leggero, jeep e half track mandati insieme: arrivati entro 30 s 18 su 18 (prima
  12), retromarcia 0,2 s per mezzo (prima 2,2), strade ricalcolate 0,2 per mezzo (prima 2,8), distanza finale dal
  punto 6,3 m (prima 11,7). Codice: `driveAlong`, `hullBlocker` in `js/systems/unitstep.js`; `claimSpot` e
  `issueOrder` in `js/systems/squads.js`.
- Prova mezzi (iterazione 143; il direttore: "aggiungi una modalità di test in cui posso testare tutti i mezzi, anche
  quelli nemici, in modo che possa guidarli"). Sul titolo, "Prova mezzi" o V apre la mappa di test al volante di uno
  dei 13 mezzi del gioco:
  - i tre scafi di comando (APC, carro leggero, MBT);
  - i quattro alleati (jeep, half track, carro leggero, cacciacarri);
  - i sei dei predoni (moto, buggy, tecnica, camion blindato, carro rottame, semovente).
  Si guida con i tasti del carro (W A S D, il mouse punta la torretta se c'è). Virgola e punto cambiano mezzo dove
  si trova. Uno scafo di comando si guida come in un run. Gli altri mezzi hanno il loro modello Blender, la stessa
  velocità massima con cui li muove l'IA, metà di quella in retromarcia, la loro sterzata (`hull_turn_*`), la loro
  salute e il loro ingombro. L'arma resta quella scelta (Y la cambia): la prova è su come il mezzo si muove e si
  vede. L'andatura parte da "massima" (Bloc Maiusc torna al passo della fanteria, che teneva tutti a 3,8 m/s).
  Un'etichetta sotto quella della modalità e il pannello in alto a sinistra dicono che mezzo guidi. Misurato su
  un rettilineo: ogni mezzo arriva alla sua velocità, dalla moto (11 m/s) al semovente (3,2 m/s). Codice:
  `js/content/base/drivetest.js`; `modelFor` in `view.js`; `driveStats` in `tankStats`.
- L'angolo dorato riapre la scelta dell'incarico (iterazione 142; il direttore: "hai rimosso la possibilità di far
  avanzare i soldati quando hanno abbastanza XP!"). Dall'iterazione 114 l'avviso è un angolo dorato in alto a destra
  dell'icona del soldato, ma il clic si cercava ancora sopra l'icona, dove stava la vecchia freccia: la maggior parte
  dei clic sull'angolo andava a vuoto (in pausa tattica prendeva il soldato da trascinare). Ora la metà in alto a
  destra dell'icona apre le scelte, in guida come in pausa; il resto dell'icona prende e trascina il soldato come
  prima. Codice: `cardInput` in `js/systems/squads.js`.
- Rocce naturali, fuoco contenuto, reticolo sulla superficie, squadre che entrano (iterazione 141; il direttore:
  "cosa sono queste formazioni squadrate di roccia? sono assurde, non hanno nulla di naturale", "rimodula la
  propagazione degli incendi e l'entità del fuoco generato dalle granate incendiarie", "il reticolo ... è sempre
  orientato in orizzontale, non si adegua alla superficie", "un solo soldato di una squadra è entrato nell'edificio e
  gli altri sono rimasti fuori"). Rocce: il taglio dei pendii lasciava pilastri e lastre squadrate; ora un'apertura
  morfologica abbassa al livello del terreno intorno ogni roccia più stretta di `rock_min_width` (7 m). Gli
  affioramenti sono gruppi di 2-4 massi a cupola, con la cima rotta dal rumore e qualche sasso basso e largo; nessuna
  colonna supera di più di 1 m la vicina più alta. Il grigio è a chiazze ruggine, non a strisce. Fuoco: la terra e la
  sabbia bruciano poco (`fuel_dirt` 0.35, `fuel_sand` 0.12) e ogni bioma ha il suo `fuel` (ghiaccio 0.15, cenere
  0.45, deserto 0.7, foresta 1). Una chiazza accende un solo vicino ogni mezzo secondo (`fire_ground_tries`), per al
  più 3 generazioni, e un fuoco che striscia non supera 40 chiazze (`fire_ground_max`). La prova: 14 molotov in 20 s
  fanno un incendio di pochi focolai, spento in 25-40 s. Reticolo: il cerchio dell'arma principale e quello della
  coassiale stanno sul piano di ciò che il colpo tocca (un muro in verticale, un tetto, un pendio, il terreno),
  allungati lungo il tiro, con un punto pieno (`aim_dot`) dove va il colpo. Squadre: il proxy `tune` dava errore su
  una chiave mancante (`hpref_` di reclute, ex prigionieri e altri tipi), e il giro delle squadre si fermava: la
  radio diceva "Entriamo" ma nessuno si muoveva. Ora una chiave assente vale `undefined` e ricade sul fucile: tutte le
  squadre provate entrano al completo in edificio e nell'APC.
- Unità alleate e predoni in Blender, Maniglie e Vano truppe (iterazione 140; il direttore: "convertili e aggiungi i
  modelli. fai attenzione alle animazioni di cingoli, torrette, armi, sospensioni, ruote"). Dieci mezzi dalle tavole
  dello Studio, ciascuno con la sua specifica scritta da `tools/asset-pipeline/unit_specs.py`: cacciacarri (v01),
  carro leggero alleato (v03), jeep (v02), semicingolato (v02); dei predoni buggy, camion, carro, moto, semovente e
  tecnica (v01). Famiglie nuove `unit.tracked`, `unit.wheeled`, `unit.halftrack`, `unit.bike`: il mezzo intero, senza
  livelli. Le gomme sono nodi `TYRE.L/R/C.nn` con raggio e sterzo; nel gioco girano con la strada del loro lato,
  quelle davanti sterzano con la curva (passo del mezzo), la moto piega in curva, ogni ruota ha la sua molla; i
  cingolati usano gli stessi cingoli, motrici e tenditori dei carri del giocatore, le torrette e le armi girano e si
  alzano come quelle. Pezzo nuovo del kit `Loft` (un solido da un profilo: musi, cofani, parafanghi curvi). Nel gioco
  il ruolo (`unit:jeep`, `raider:buggy`...) prende il modello; senza, resta quello in codice. **Vano truppe**
  sull'APC (`UPG.BAY.n`): 1 feritoie sui fianchi, 2 due file di portelli sul tetto, 3 la rampa posteriore con i
  pistoni, che si abbassa fino a terra dopo un secondo da fermo e si richiude appena il mezzo parte. **Maniglie** sui
  carri (`UPG.HANDLES.n`, sullo stesso sistema `bay`): il cannone spazza tutto il ponte, quindi nessuno siede sopra
  la linea della canna. Leggero: 1 corrimano sul ponte dietro la torretta e sui fianchi, 2 cuscini sui parafanghi
  anteriori, 3 quattro fanti seduti lì con una lamiera di riparo. Principale: 1 corrimano sul tetto della torretta,
  2 una pedana dietro la piastra posteriore, 3 due fanti seduti sulla pedana con lo schienale. Le ricette stanno
  nella specifica di ogni scafo (`levels`), la build le monta e le controlla come gli altri livelli; si vedono in
  gioco. Prove: `production/qa/evidence/i140-*.jpg`.
- Il selettore "Prova livelli" (iterazione 139; il direttore: "aggiungi nel gioco un selettore per testare i livelli,
  simile alla modalità di test; togli dalla splash page il riquadro con il riassunto dei tasti"). Sulla schermata del
  titolo, al posto del riquadro dei comandi, un pannello sceglie la zona (lande aperte, campagna, villaggi, città
  distrutta), la geografia, il bioma e la forma della mappa ("a caso" lascia il tiro della campagna), il settore da 1
  a 7 (nemici, missione e rottami di quella colonna), Nemici sì/no (senza: niente campi, pattuglie, Orda, missione
  "raggiungi l'uscita") e Mappa nuova/la stessa (ripete il seme dell'ultima prova). "Avvia la prova" o L parte con lo
  scafo scelto; un messaggio dice il tipo e il numero della mappa; R alla fine della partita ne fa un'altra dello
  stesso tipo. È un settore vero della campagna: si prosegue ai settori dopo come in un run. Il riepilogo dei tasti
  resta in gioco (F1) e andrà in un menù dei comandi, con la rimappatura, più avanti. Codice:
  `js/content/base/leveltest.js`; `reset(edit)` in `index.html`; `nodeSpec` legge `quiet`.
- Le regole degli edifici B1-B7 e B9 (iterazione 138; il direttore: "Approvo", poi "Lavora sul resto" e "Procedi da
  solo finché non hai finito questa parte"). **B1 tessuto urbano:** la città è una griglia di isolati di 20 x 12 m,
  ciascuno cinto da un marciapiede di un metro (lastre di 25 cm, materiale PAVE, e un cordolo di cemento sul lato
  strada, qualche lastra mancante: `pave_broken`) tra carreggiate larghe `street_w` (5 m) d'asfalto rotto a chiazze
  (`asph_broken`). Un isolato che l'acqua, una strada o i livelli tagliano si costruisce a metà (due lotti di 9 m con
  un passaggio lastricato di 2 m in mezzo): così gli edifici di una città sono 34-82 (prima circa 30). I fronti sono
  continui: case a schiera affiancate con un vicolo di un metro, chiuso sulla strada da un muro in sei casi su dieci,
  e muri di cinta dove un palazzo non arriva. Nei villaggi ogni casa ha il suo lotto, a `plot_margin` (2 m) dai muri,
  cinto da un muretto (mattoni o cemento con la copertina, a tratti crollato) o da uno steccato (pali ogni 2 m, due
  traverse, assi con dei vuoti), il cancello verso la piazza; la fattoria ha lo steccato al posto della fila di cubi.
  **B2 tipologie:** casa a schiera 5-7 m di fronte e 5 di profondità, 2-4 piani, tetto a falde col colmo lungo la strada
  o piano; palazzina in muratura 3-5 piani; palazzo a telaio 3-5 piani con balconi e negozi (la torre resta rara,
  `tower_max`); capannone su capriate d'acciaio (una ogni 4 m: catena, puntoni, montanti e diagonali; senza il solaio
  in cima, il tetto poggia sulle pareti); campanile staccato di un metro dalla chiesa (3 x 3 m, `bell_h` 13 m, cella
  campanaria con quattro archi e la campana, tetto a piramide e croce); negozio con la vetrina al piano terra (due
  aperture di 2,25 m ai lati della porta, la saracinesca a metà, chiusa o sparita) e l'insegna sopra (farmacia,
  alimentari, tabacchi, ferramenta, bar, hotel, mercato). Lotti di città: `city_rows` (45%) a schiera, 30% palazzine,
  17% a telaio, il resto vuoti con le macerie. **B3 facciate:** marcapiano 25 cm in fuori a ogni solaio (di mattoni
  su un muro di mattoni, di cemento sugli altri), cornicione sotto il parapetto dei tetti piani, cantonali a blocchi
  di 50 cm alterni lunghi e corti dove l'angolo è di un'altra pietra, piano terra in un materiale suo (pietra grigia
  con le fughe ogni 50 cm, o mattoni) sotto i piani intonacati; finestre già allineate per piano (A1). Baracche,
  stalle, capannoni e capanne restano lisci. **B4 rovine a telaio:** il tamponamento manca a chiazze (interi tratti di
  un piano, `infill_loss` per la rovina; lo scheletro ne perde la maggior parte); un pilastro perimetrale saltato da un
  piano in su fa calare i solai che reggeva verso di lui (fino a un piano meno una cella, niente a 4 m: `sag_chance`);
  il palazzo a telaio di `core_floors` (3) piani o più ha il vano scala in cemento, 3 x 3 m sul retro, con le rampe a
  due tese, una porta per piano e il torrino un piano sopra il tetto: resta in piedi quando il resto se ne va (nessun
  soldato vi si sistema). **B5 danni con una causa:** ogni mappa ha la direzione da cui sparavano i cannoni; il lato
  di ogni edificio che vi guardava prende le brecce, i colpi, l'angolo crollato, il tetto se ne va da quella testata e
  i solai sono più bucati vicino a lui (`shell_bias` 70% dei colpi; `shell_stray` 25% degli edifici colpiti da
  ovunque). Misura su 45 edifici di una città: muro rimasto sul lato colpito 46%, sugli altri 75%; il lato colpito è
  il peggiore in 44 casi su 45. Le macerie restano nel margine dell'edificio, sul marciapiede: la carreggiata resta
  libera (M4). **B6 un colore per edificio:** il materiale delle pareti di ogni edificio ha una sua tinta (12 intonaci
  caldi e distinti dal cemento, 6 mattoni, 5 cementi, 4 terre); le macerie la tengono; `building_tint` 0 la spegne.
  **B7 arredo:** lampioni agli angoli e lungo i marciapiedi (`lamp_share` 60% in piedi), cassonetti verniciati accanto
  al cordolo (cavi, coperchio giù, alzato o sparito: copertura), le carcasse bruciate in strada; pali della luce di
  legno (`pole_h` 7,5 m, traversa e isolatori) lungo tutte le strade di campagne e villaggi ogni `pole_gap` (18) celle,
  con i fili tesi tra un palo e l'altro, e i conduttori tra i tralicci: fili che pendono (catenaria) e spariscono quando
  un palo o un braccio viene abbattuto. **B9 oggetti in scala vera:** tralicci di `pylon_h` 22 m (erano 13) su base di 4
  m, a traliccio con un anello ogni 4 m e una diagonale a zig-zag per faccia, due mensole di 4,5 e 3,5 m di traverso
  alla linea con le catene di isolatori; serbatoi d'acqua su gambe di `wtower_h` 9 m (erano 6,5) con tre campate di
  controventi e la scala, vasca alta 3,5 m; container di 6 x 2,5 m (erano 2 m di larghezza; il vero è 2,44);
  nell'area industriale una cisterna di 6 m di diametro e 6 di altezza. Corretto anche lo shader: acciaio e asfalto
  prendevano l'invecchiamento del legno. Misure su 9 mappe a seme fisso: tutte le basi raggiungibili, terra
  raggiungibile 0,86-0,92 (come prima); una città si genera in 1-2,5 s (prima circa 1 s, ora ha più edifici).
- Guadi al posto dei ponti (iterazione 137; il direttore, dopo i ponti in voxel: "evitiamo i ponti per ora. Fai in
  modo che le mappe abbiano dei guadi attraversabili, la resa grafica dei ponti é terribile"). Con `bridges_on` 0 una
  strada che incontra l'acqua la passa a guado: tutta la sua larghezza in acqua poggia su un fondo `ford_depth` (0,6 m)
  sotto la superficie, arrotondato al metro, all'altezza del punto più fondo dell'attraversamento; un letto più fondo
  è riempito fino lì (una secca, sempre sott'acqua: mai una diga), uno più alto è scavato; le rive scendono in rampa.
  Il carro ci passa al 60% della velocità (come in ogni acqua bassa), la fanteria lo attraversa più lenta. Ogni
  attraversamento è ridisegnato dritto lungo l'asse della griglia, dall'ultima cella asciutta a 3 celle oltre la riva
  opposta, poi ricucito al percorso sulla terra (`straightCrossings`): niente guadi a zig-zag sulle diagonali.
  Corretto anche lo spandersi dell'acqua all'avvio: un lago o uno stagno si allarga al più 3 celle oltre quelle
  previste (un fiume riempie ancora la bassura che raggiunge); prima uno stagno a 110 m allagava la base di partenza.
  Prova su 8 mappe: tutte le basi raggiungibili, terra raggiungibile 0,85-0,92, nessuna cella di strada più fonda di
  un guado (prima 1-4 su due mappe); il carro entra, attraversa circa 1 m d'acqua e risale. I ponti in voxel restano
  nel codice ma spenti: kit di tasselli (`assets/voxspecs/bridge_{wood,conc,steel}.json`, dai concept dello Studio)
  trasformati in celle da `tools/asset-pipeline/voxkit.py` in `assets/vox/voxkits.js`, scelti per luce (legno fino a
  `bridge_wood_len` 12 m, ferro oltre `bridge_steel_len` 40 m), due materiali nuovi ASPH (asfalto) e STEEL (acciaio
  da travata, sbalzo statico 12 m invece dei 4 del metallo). Da riprendere con la regola B8 quando la resa sarà giusta.
- Contrattacco dell'élite e mappe a livelli leggibili (iterazione 136; il direttore: "Élite A, mappe B", e sulle
  mappe: "i grattacieli sono fin troppo alti, così come le montagne; l'orografia del terreno è fin troppo varia e in
  alcuni casi estremi, e genera problemi di visualizzazione e lettura della mappa ... mantengano sfide tattiche e
  opzioni, ma che non generino geometrie assurde"). **Élite (A, colpo di mano sul punto debole):** un gruppo d'élite
  guidato e non in ritirata cerca, entro `ca_range` (45 m), una nostra squadra a piedi che il suo lato vede e che ha
  perso `ca_loss` (1/3) dei suoi uomini o ha `ca_down` (metà) degli uomini inchiodati, scossi o in fuga. Allora una
  granata fumogena cade a metà strada, i fucilieri hanno la granata pronta, una metà del gruppo (copertura) resta a
  tiro e spara sulla squadra, l'altra (assalto) le corre addosso da copertura a copertura. Finisce quando la squadra è
  distrutta o tutta in fuga, dopo `ca_time` (30 s) o quando è costato al gruppo `ca_cost` (30%) dei suoi uomini: poi
  tengono dove sono arrivati. Al più ogni `ca_cd` (40 s); i lanciarazzi restano a caccia di mezzi. Prova: squadra di 4
  con 2 caduti, 7 élite a 34 m: fumo dopo 6 s, l'assalto passa da 32 a 5-7 m mentre la copertura resta a 20 m, la
  squadra cade in 15 s. **Mappe (B, livelli leggibili):** il rilievo alto si posa su 3 livelli a 3 m l'uno dall'altro
  (`terrace_step`, `terrace_levels`; le pareti di una valle o di una conca uno in più). I livelli seguono la forma
  della geografia: il 40% più alto delle terre asciutte (`terrace_share`) è il primo livello, metà di quello il
  secondo, metà ancora il terzo, così creste, mese e colline restano gradoni netti. Tra due livelli una rampa dove un
  rumore lento lo dice (il carro ci sale) o un gradino netto di un livello; dove il pendio vecchio ne attraversava due
  in una cella, la cella bassa diventa una cengia: mai un muro di due livelli. Bassure, fiumi, rive e laghi tengono la
  loro forma. Abbassati anche creste 9 (era 13), altopiani 6 (10), colline ×1,3 (1,8), pareti 14 (25). Le torri: al
  più `tower_max` (2) per mappa, di 6-8 piani (`tower_floors_min/max`, 18-24 m; erano 8-15); gli edifici a telaio 3-5
  piani, la muratura 2-4. Misure su 8 mappe: suolo massimo 20-28 m (era 26-52), salti di 6 m o più 0,06-0,6% delle
  coppie di celle (quasi tutti rocce affioranti), tutte le basi raggiungibili, terra raggiungibile 0,86-0,91 (era
  0,42-0,66 con le stesse forme). Corretto anche un vecchio errore: un lago che tracimava teneva il livello del bordo
  più alto e all'avvio l'acqua scendeva ad allagare la valle sotto (con creste e valle, base di partenza sott'acqua):
  ora l'acqua sta al livello dello sbocco. Nella mappa di prova le due torri vetrina sono di 8 e 7 piani.
- Il tasto che rimbalza (iterazione 135; il direttore, con un video: "ho tenuto premuto il pulsante destro del mouse
  tutto il tempo; perché il punto di movimento e la freccia si spostano?"). Nel video, a tasto tenuto, l'ordine parte e
  una nuova freccia nasce dove si trovava il cursore un istante prima, due volte in 12 s: il browser ha ricevuto un
  rilascio e subito una nuova pressione. Il gioco non li genera mai da sé: è il tasto del mouse che, tenuto premuto a
  lungo mentre il mouse si muove, perde il contatto per qualche millisecondo. Ora un rilascio conta solo se il tasto
  resta su per `rel_grace` (0,12 s); una nuova pressione entro quel tempo continua lo stesso gesto, con il perno fermo
  dov'era. Vale anche per il menu aperto tenendo fermo il tasto. Prova: un trascinamento con due rimbalzi di 20 e 60
  ms resta un solo gesto con lo stesso perno; l'ordine parte 0,12 s dopo il rilascio vero; un click veloce dà ancora
  l'ordine.
- Tre correzioni ai nemici dall'audit (iterazione 134; il direttore: "sì, i nemici"). Gli aggiratori: chi era arrivato
  sul fianco restava a inchiodare per tutto lo scontro, anche se il bersaglio si spostava. Ora, ogni piano del gruppo,
  un ex aggiratore che si ritrova dalla parte di chi inchioda (entro `reflank_ang`, 50°, dalla loro direzione rispetto
  al bersaglio) torna ad aggirare, al massimo ogni `reflank_cd` secondi, finché il gruppo ha un capo e non ripiega. I
  cani: correvano verso il carro (che non possono mordere) e restavano fermi accanto ai cingoli, ignorando i fanti a
  40 m. Ora la loro preda è il nostro fante più vicino allo scoperto che il loro lato vede entro `dog_hunt` (60 m) o
  che fiutano entro `dog_nose` (25 m); senza prede restano a `dog_keep` (8 m) dai mezzi, e si scansano da uno scafo che
  punta su di loro. Un cane non è mai inchiodato dal fuoco (o carica o scappa), non si arrende, e in rotta trova la
  via di fuga anche aggirando un mezzo. Gli edifici: un predone che puntava una porta irraggiungibile ci provava per
  sempre. Ora dopo `foe_bld_give` (20 s) rinuncia, ripensa la posizione e per un minuto non riprova quell'edificio.
  Prove: tre cani lanciati con i fanti a 18 m dietro il carro li caricano, uno cade e due colpiti scappano, nessuno
  resta fermo accanto al carro; con i fanti a 46 m e non visti restano a 8-10 m dal carro; ex aggiratori riportati
  tra chi inchioda tornano ad aggirare, quelli ancora di lato no; un predone con una porta irraggiungibile da 25 s
  rinuncia, e in 30 s di scontro nessuno resta bloccato verso una porta.
- Tre correzioni ai nostri soldati dall'audit (iterazione 133; il direttore: "prima quelli amici"). Il medico: andava
  dal ferito, dopo 2,5 s la squadra lo richiamava al suo posto in formazione e lui ripartiva, avanti e indietro. Ora il
  ferito più grave entro `medic_seek` (a parità, il più vicino) diventa un suo compito, come se l'avesse dato il
  giocatore: gli resta accanto finché è guarito, e intanto né la formazione né il combattimento lo spostano. La
  schivata dei colpi in arrivo: portava il soldato in un punto aperto qualunque e lì lo lasciava. Ora non schiva se un
  muro sta tra lui e il punto d'impatto; altrimenti va al riparo più vicino fuori dal raggio (verso da dove arriva il
  colpo), all'aperto solo se non ce n'è; e se era fermo al suo posto, `dodge_back` secondi dopo lo scoppio ci torna
  (non se nel frattempo l'ordine è cambiato). Il posto dato: arrivati dove li ha mandati il giocatore, in combattimento
  ognuno cerca un riparo migliore solo entro `post_leash` (3 m) dal punto d'arrivo. Prove: il medico va dal ferito a
  11 m e resta finché è guarito, senza inversioni; un colpo di mortaio a 1,5 m da un fuciliere, lui si ripara a 4 m e
  torna al suo posto (0,1 m); 25 s di scontro con quattro predoni, nessuno della squadra si allontana più di 2,6 m dal
  suo punto d'arrivo.
- Perno fisso, vista dipinta, altezza per mestiere (iterazione 132; il direttore: "il punto di origine cambia", "vorrei
  fossero tridimensionali e dipinti sulle superfici che toccano", "i cecchini dovrebbero sempre raggiungere il tetto,
  gli anticarro trovare una posizione al primo/secondo piano"). La freccia parte da un perno che non si muove dalla
  pressione al rilascio: il centro del tetto dell'edificio premuto, o il punto premuto a terra; l'anello del perno
  si vede già prima che la direzione esista. Il cono piatto è sparito: al suo posto la vista vera, dipinta sul mondo
  nel colore della squadra. Da ogni occhio (dove gli uomini staranno davvero: le finestre e i piani che sceglieranno
  nell'edificio, o i ripari attorno al punto a terra; al massimo quattro) partono raggi sull'arco del settore; lungo
  ognuno, a passi di `sight_step`, è visto quello che sta sopra tutte le linee di vista precedenti. Si dipingono il
  terreno e i tetti visti (quadrati di `sight_cell`) e le facce dei muri rivolte all'occhio; dietro un ostacolo resta
  scoperto. La vernice sbiadisce a un terzo alla gittata (`sight_alpha`). Lo stesso disegno vale per il settore già
  dato, in modalità comando, dagli uomini dove stanno. Negli edifici ogni soldato sceglie posto e altezza: i livelli
  sono il piano terra, ogni solaio presente (ogni 3 m) e il tetto se è piano, letti dai voxel (un solaio crollato non
  c'è più). Ogni mestiere ha un'altezza preferita (`hpref_*`): il cecchino più in alto che può, l'anticarro 4,5 m
  (primo o secondo piano, sopra il tetto sottile dei mezzi), il mitragliere 1,5 m per il tiro radente, gli altri
  3 m, medico e geniere al piano terra; mai più in alto di `h_steep` volte la distanza dal nemico. Conta sempre la
  linea di tiro dalla finestra (una soffitta senza finestre perde con un piano che ne ha una). Prova: torre di 15 m,
  cecchino sul tetto a 15 m, anticarro al primo piano a 3 m; casa di 6 m, mitragliere al piano terra, fucilieri tra
  piano terra e tetto; il perno non si è mai mosso durante il trascinamento.
- Il gesto di trascinamento, semplificato (iterazione 131; il direttore: "il cono e la freccia vengono disegnati in
  base a dove si clicca sull'edificio, non dalla miglior posizione di tiro", "assicurati che i comandi reagiscano bene
  anche in situazioni concitate"). Provato com'era, premendo su una griglia di punti sopra un edificio: un punto su
  cinque della sua sagoma (finestre, porte, il colmo del tetto) contava come terreno, e l'ordine diventava "vai al
  riparo" accanto al muro; l'altezza del punto premuto andava da 8 a 17 m, quindi freccia e cono partivano ogni volta
  da un punto diverso; tenendo fermo il tasto 0,3 s prima di trascinare si apriva il menu e il trascinamento andava
  perso; 14 px di tremolio bastavano per una direzione a caso. Ora: il punto dell'ordine si legge una volta sola, alla
  pressione (`orderAnchor`). Con fanteria scelta, tutta la sagoma di un edificio (tetto compreso, `bld_roof`; anche il
  terreno a `bld_snap` davanti) è l'edificio. Freccia e cono partono dalla posizione di tiro: il centro del lato
  dell'edificio verso cui punta la freccia, appena fuori dal muro (`bld_facade_out`), all'altezza da cui sparano gli
  uomini (`bld_fire_h`); cambia solo quando la freccia passa a un altro lato. Lì parte anche il settore, e gli uomini
  dentro prendono i posti con linea di tiro su quel lato. Su un edificio la direzione conta solo quando il mouse è
  fuori dal tetto (prima girava attorno al centro a ogni tremolio). Un trascinamento comincia dopo `drag_px` (22 px):
  un click affrettato resta un click. Il menu aperto tenendo fermo il tasto lascia il posto al trascinamento se il
  mouse si sposta col tasto ancora premuto. In campo aperto il punto premuto resta fermo e la squadra cerca il riparo
  migliore entro `cover_tight_r`. Prova con il clic che trema: la sagoma è tutta edificio, un solo punto di partenza
  per lato, un click tremolante entra nell'edificio, tenere fermo e poi trascinare dà la direzione, i quattro uomini
  entrati stanno ai quattro posti più avanzati sul lato della freccia.
- Il gesto di trascinamento (iterazione 130; il direttore: "se il giocatore clicca e tiene premuto significa che
  sta tracciando un cono di attacco/soppressione da quel punto o edificio", "se clicca e tiene premuto su un edificio
  non voglio che tirando il mouse il cursore si sposti"). La direzione si leggeva sul piano all'altezza del punto
  premuto (il tetto), ma freccia e cono si disegnavano a terra: su un edificio alto si staccavano dal cursore e
  sembravano scivolare via. Ora il punto premuto resta fermo per tutto il gesto, la freccia va da quel punto
  esattamente al cursore (disegnata sullo schermo) e il cono del trascinamento sta sullo stesso piano, all'altezza
  del punto premuto, con l'asse sotto il mouse. Il settore piazzato, a gesto finito, segue ancora terreno ed edifici.
  Prova da un tetto: punto premuto fermo, punta della freccia a meno di 4 px dal cursore, asse del cono entro 3° dalla
  direzione del mouse.
- Interfaccia di comando, seconda passata (iterazione 129; il direttore, con un video in pausa tattica: "perché
  continua a comportarsi così l'interfaccia comando?", "i coni di attacco e i comandi nel colore della squadra a cui
  li sto dando", "i coni di attacco seguissero terreno ed edifici"). Gli anelli che segnano un ordine si accumulavano
  in pausa tattica, perché svanivano col tempo di gioco, fermo: ora svaniscono in tempo reale. Anelli, freccia, cono
  del trascinamento e segno del menu sono nel colore della squadra comandata. Il bordo di ogni cono segue terreno ed
  edifici: ogni raggio va avanti finché la linea di vista dalla punta (un occhio `cone_eye` sopra) a un uomo resta
  libera, a passi di `cone_step`, e si ferma sul primo muro, tetto o cresta; la punta è a terra o sul tetto. Il
  cecchino con "Appostati qui" e una direzione va proprio in quel punto (prima cercava il punto più alto entro 7 m) e,
  tenendo un settore o fermo sul posto, ci resta finché un nemico non gli arriva troppo vicino.
- Morale ed esperienza (iterazione 123; il direttore: "il morale massimo dovrebbe anche tenere conto del livello di
  esperienza del soldato, sia amico che nemico"; scelta la proposta C). Una sola regola per i due lati. Il morale di
  partenza e di ritorno è l'addestramento più `mor_rank_up` (8) per livello d'esperienza (0-3). Addestramento
  (`mor_train_*`): sbandati 40 (straccioni, cani), predoni 55 (anche le nostre reclute), regolari 65 (i nostri
  soldati, i disertori), élite 75, fanatici 90 (kamikaze, il culto). Ogni livello toglie il 10% a ogni perdita e
  abbassa di `mor_rally_rank` (5) la soglia per riprendersi (45, 40, 35, 30). I nemici hanno ora un livello:
  quello del campo meno 1, uno in più col 25% e uno in meno col 25% (`foe_rank_up`, `foe_rank_down`); campo 1 quasi
  tutti reclute, campo 3 per lo più veterani e un quarto élite. Il livello si vede sopra la testa del nemico avvistato.
  In rotta, per livello: la recluta scappa (il nemico si può arrendere), l'esperto ripiega sul riparo più vicino a
  `mor_fall_d` (10 m) lontano dai nemici, il veterano ripiega allo stesso modo ma sparando, e non si arrende; l'élite
  non va mai in rotta: al peggio è scossa, resta al suo posto e non si arrende. Chi ripiega va lontano da tutti i
  nemici entro 50 m, pesati per vicinanza (`fallBack`, `js/systems/morale.js`).
- Correzioni agli ordini e alla camera (iterazione 122). Camera (il direttore: "togli la telecamera a inseguimento;
  sballa i punti di vista normali (nord, sud, est, ovest). lascia comunque il punto di vista più inclinato verso
  l'orizzonte"): la vista gira solo con Q ed E a ogni zoom; da vicino si inclina soltanto verso l'orizzonte
  (`cam_pitch_near`). Tolti `cam_behind` e `cam_behind_steps`. Menu del settore (il direttore: "se una squadra sta già
  presidiando o sopprimendo un settore e cerco di dare una nuova posizione di tiro, il menu non mi propone presidia o
  sopprimi"): i propri soldati vicini al click non lo bloccano più; lo bloccano solo il carro comando e un mezzo con
  posti di un'altra squadra. Punto d'arrivo (il direttore: "cliccando un punto e tirando per definire la direzione, il
  punto si sposta più avanti nella direzione della freccia"): con una freccia trascinata la copertura si cerca solo
  entro `cover_tight_r` (3 m) dal punto e mai oltre `cover_tight_ahead` (1 m) davanti a lui lungo la freccia; prima
  arrivava a 5 m. Mezzi (il direttore: "il pathfinding di carri e veicoli lascia molto a desiderare, soprattutto se dai
  a un carro un settore da presidiare"): con un settore un mezzo non fa più il percorso in retromarcia
  (`veh_reverse_d` 0): guida in avanti e si gira una volta arrivato; prima, a 10 m dalla fine, oscillava avanti e
  indietro per sempre. Una virata in cui un angolo dello scafo entrerebbe in un muro lo lasciava fermo per sempre: ora
  avanza piano per liberare l'angolo, dopo `veh_pivot_wait` arretra, e il nuovo percorso sta a `veh_corner_r` da quella
  curva. Uno scafo incastrato in avanti e indietro si stacca dal muro (fino a `veh_unwedge`, 1,5 m). Prova in città,
  10 destinazioni dietro edifici con il settore verso il punto di partenza o di lato: prima 3-4 arrivate su 8, ora 10
  su 10, tutte girate esattamente verso la freccia.
- Ordini direzionali (iterazione 121; il direttore: "la freccia di direzione negli edifici si muove a scatti ed è
  difficile definire una linea di tiro; manca anche l'arco di azione della truppa", "cliccare su un edificio dovrebbe
  fornire assalta edificio se è pieno, se è vuoto il clicca e trascina per definire la direzione di fuoco; con
  mitraglieri dovrebbe essere possibile ordinare un attacco oppure un fuoco di soppressione", "non vedo più la velocità
  di movimento delle truppe"). La freccia trascinata segue il mouse su un piano orizzontale all'altezza del click, non
  più il punto che il mouse tocca (che saltava tra muri e tetti). Sotto la freccia si vede il cono del settore: largo
  `watch_arc` (90°; un cecchino `sector_arc_sniper`, 50°) e lungo quanto la gittata della squadra entro la vista (il
  cecchino quanto il suo fucile). Ogni ordine trascinato dà un settore: arrivata, la squadra spara solo a chi ci entra,
  mirando meglio (`watch_acc`), ma risponde a chi arriva entro `sector_close` (10 m). Il cono resta visibile, tenue,
  sulle squadre scelte. Edifici: con nemici dentro il click destro li assalta; vuoto entra, trascinato entra e tiene
  quel lato, ognuno alla finestra verso il settore (il cecchino in cima); già dentro, trascinare cambia il lato.
  Mitraglieri: trascinato sul terreno, al rilascio un menu di due voci, 1 Presidia il settore e 2 Soppressione sul
  settore (fuoco continuo sulla punta della freccia anche senza vedere nessuno; chi è entro `supp_area_r`, 5 m, resta
  inchiodato; un nemico lì diventa il bersaglio di tutti). Sulla scheda torna il tag CORSA o FURTIVA accanto alla
  postura e chi va furtivo si muove accucciato. La formazione col carro è un bottone in cima al pannello delle squadre
  (`js/systems/sectors.js`).
- Comandi, pulizia (iterazione 120; il direttore: "temo tu abbia semplificato troppo i comandi; manca 'entra nel carro'
  o 'sali su jeep/half track'" e "uniforma le rules of engagement, da comandi a tastiera risultano assegnati, ma non nel
  pannello delle squadre"). Salire: dovunque si apra il menu, le prime voci dopo l'ordine ovvio sono "Sali sul carro
  (N posti)" (se lo scafo ha posti) e "Sali su Jeep/Semicingolato (N posti)" per il mezzo della squadra; il click destro
  rapido sul carro o su un mezzo vale anche quando il cursore è sulla sagoma e non sul terreno ai suoi piedi, e sul
  mezzo della propria squadra dà "Sali su". Ingaggio: le regole d'ingaggio non si impostano più da sole; sono solo
  nella postura, che ora ha quattro voci: Prudente (risponde al fuoco, furtiva), Normale, Aggressiva e Non sparare
  (solo il bersaglio ordinato, furtiva); la scheda mostra sempre la postura vera (tag "NON SPARA"). Tolti i comandi
  rimasti senza tasto né scheda (regole e andatura separate, formazione sulla scheda).
  Tasti (il direttore: "mantieni solo i comandi seguimi e cicla postura per tutte le squadre in modalità carro; voglio
  una soluzione semplice ed ergonomica"): alle squadre restano due tasti, Z seguimi e X postura successiva (guidando
  a tutte; in pausa alle squadre scelte, o a tutte se nessuna è scelta). Tolti H, B, U, I, C, gli ordini armati
  V/F/R/T, F tenuto per attaccare, il tasto Menu e X formazione col carro: ogni altro ordine passa dal click destro
  (rapido: l'ordine ovvio; tenuto: il menu). Le voci del menu si scelgono con 1, 2, 3, 4 dall'alto, sempre gli stessi
  tasti. I sistemi attivi passano da R T F G V B a 1-6 (guidando; in pausa 1-6 sceglie le squadre), così la mano
  sinistra resta su WASD.
- Lanciamissili (iterazione 113; il direttore: "al momento lancia i missili in linea retta come se fosse il
  lanciarazzi a carica cava; i missili del lanciamissili dovrebbero seguire invece una traiettoria da MLRS, su bersagli
  multipli"): ogni razzo sale ripido fino a un culmine pari al 40% della distanza (almeno 10 m) e ricade quasi in
  verticale sul suo bersaglio, a 24 m/s sul terreno: 1,7 s a 40 m, 2,7 s a 65 m. La salva parte a raffica e si apre a
  ventaglio sui punti segnati; ogni razzo mostra l'anello di caduta. La linea di tiro e l'alzo del lanciatore seguono
  l'arco; i razzi guidati del livello 3 inseguono il mezzo anche sull'arco (`salvoArc`, `salvo_hspeed`, `salvo_loft`,
  `salvo_apex_min`).
- Coassiale (iterazione 111; il direttore: "voglio che la mitragliatrice coassiale mostri diverse animazioni a seconda
  del livello, traccianti, sbuffi di polvere quando colpisce a terra"): ogni colpo fa un lampo in volata, più grande a
  ogni livello; un tracciante ogni 4 colpi al livello 0, ogni 3 all'1, ogni 2 al 2, tutti al 3, dal giallo-arancio al
  bianco-oro, e dal livello 2 il tracciante ha una testa luminosa; dal livello 2 la torretta butta fuori i bossoli.
  Scaldandosi i traccianti virano al rosso e oltre metà calore la canna fuma. Dove colpisce: a terra uno sbuffo di
  polvere e una zolla, su un muro polvere grigia e schegge, su un mezzo due scintille, nell'acqua uno spruzzo
  (`COAX_LOOK`, `coaxFx` in js/systems/tank.js).
- Fiamma pilota: con il lanciafiamme montato una piccola fiamma resta sempre accesa in volata, anche senza sparare
  (il direttore, 2026-11-29: "assicurati che il lanciafiamme abbia un effetto fiamma pilota attivo"); si spegne
  quando il mezzo è distrutto. Grandezza e tremolio in `config.js` (`fx_pilot_size`, `fx_pilot_flicker`).

## D. Ordine di lavoro

1. Dati e gioco: tabella dei sistemi per scafo, Maniglie al posto del Vano sui carri, pesi per scafo, testi
   dell'officina, test; il brief aggiornato.
2. Agganci dei tre scafi.
3. Un sistema per iterazione (poi i sistemi avanzati, uno per iterazione, e i nuovi nel gioco), con confronto col concept e screenshot: Radio, Corazza, Coassiale e Arma (con le armi
   principali), Motore, Cingoli, Torretta e Stabilizzatore, Vano e Maniglie.
