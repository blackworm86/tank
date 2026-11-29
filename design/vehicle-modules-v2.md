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
2026-11-29): per ora solo concept, nel gioco non esistono ancora.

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
  Radio, Coassiale, Corazza, Motore, Stabilizzatore, Torretta e le armi 25 mm, 75 mm, 105 mm e lanciafiamme. `SHOW_UPGRADE_LOOKS` resta
  spento solo per gli aspetti ancora disegnati in codice; alla fine spariscono `HULL_DIM` e le scatole disegnate in
  codice.
- Armi (dal 2026-11-29): il 25 mm, il 75 mm, il 105 mm e il lanciafiamme sono modelli Blender sul cannone di ogni
  scafo (`UPG.WAC25.0`, `UPG.WC75.0`, `UPG.W105.0`, `UPG.WFLAM.0`; concept v01, v02 per il 75 mm). Montata quell'arma, il gioco nasconde la canna base e mostra il suo modello,
  con la volata dove la build l'ha segnata (`FX.muzzle.<tag>`); i livelli dell'Arma principale (1-3) stanno sopra.
  Le altre armi allungano ancora la canna base. I pistoni dello Stabilizzatore (livello 2) hanno una versione per la
  canna base e una per ogni arma Blender (sul castello del 25 mm, sulla canna del 105 davanti alla piastra), e il
  gioco mostra quella dell'arma montata. La piastra del 105 lascia libero il lato della coassiale.
- Fiamma pilota: con il lanciafiamme montato una piccola fiamma resta sempre accesa in volata, anche senza sparare
  (il direttore, 2026-11-29: "assicurati che il lanciafiamme abbia un effetto fiamma pilota attivo"); si spegne
  quando il mezzo è distrutto. Grandezza e tremolio in `config.js` (`fx_pilot_size`, `fx_pilot_flicker`).

## D. Ordine di lavoro

1. Dati e gioco: tabella dei sistemi per scafo, Maniglie al posto del Vano sui carri, pesi per scafo, testi
   dell'officina, test; il brief aggiornato.
2. Agganci dei tre scafi.
3. Un sistema per iterazione (poi i sistemi avanzati, uno per iterazione, e i nuovi nel gioco), con confronto col concept e screenshot: Radio, Corazza, Coassiale e Arma (con le armi
   principali), Motore, Cingoli, Torretta e Stabilizzatore, Vano e Maniglie.
