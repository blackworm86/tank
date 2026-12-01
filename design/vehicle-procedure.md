# Procedura: un mezzo misurato sulla sua tavola

Come è stato rifatto il Carro predoni (iterazione 168) e come si rifanno gli altri mezzi: la stessa idea dei soldati
(`design/soldier-procedure.md`), la sagoma del modello confrontata con quella del concept, ma misurata sulla lunghezza
del mezzo invece che sull'altezza della figura. Il gioco decide le dimensioni, il concept la forma.

Strumenti, in `tools/asset-pipeline/`:

| File | Cosa fa |
|---|---|
| `unit_specs.py` | i mezzi: parti, torretta, cingoli o ruote; `spec(..., views=...)` dice dove stanno le viste nella tavola |
| `build.py` | Blender, senza finestra: il `.glb` dalla specifica |
| `vehicle_views.py` | Blender: il modello di lato (il muso a sinistra, come nelle tavole), di fronte, dietro e dall'alto, a colori piatti, più i tre quarti; disegna anche i cingoli, che il gioco stende quando carica il mezzo |
| `vehicle_measure.py` | il confronto: le maschere del concept nel riferimento del modello, la sovrapposizione per vista, le righe, la tavola |

## 1. Dove stanno le viste

`python tools/asset-pipeline/vehicle_measure.py --find <tavola>` stampa i riquadri dei pezzi della tavola e li disegna in
`out/concept/find_<nome>.png`. Nella specifica, per ogni vista (`side`, `front`, `back`, `top`):

- `box`: [x0, y0, x1, y1] in pixel della tavola;
- `ground`: la riga sotto i cingoli o le gomme, **non l'ombra** (la si trova ingrandendo la tavola: l'ombra sta sotto,
  più chiara e sfumata);
- `ignore`: poligoni da non contare: il cannone di lato e dall'alto (la sua lunghezza si giudica sulla tavola, non col
  numero), l'ombra a terra fra i cingoli e ai lati nelle viste di fronte e dietro.

La scala: la vista di lato senza cannone è lunga quanto il modello senza cannone (`<id>.extent.json`). Il concept si
appoggia al modello con il retro e il suolo (lato), il centro e il suolo (fronte, retro), il retro e il centro (alto).

## 2. Misurare il concept

Prima di modellare si leggono le quote sulla tavola: la vista del concept nel riferimento del modello, con una griglia
ogni 0,5 m (`vehicle_measure.resample` sui colori della tavola, una griglia disegnata sopra). **Leggere le quote dalla
griglia con le sue etichette**, non a occhio: il cannone del Carro predoni è stato letto lungo un metro di troppo.
Le tavole non sono coerenti fra viste (il cannone dall'alto arriva più avanti che di lato): si prende la media.

## 3. Costruire e confrontare

```
python tools/asset-pipeline/unit_specs.py
<blender> -b --factory-startup -P tools/asset-pipeline/build.py -- prototypes/rustline-commander/assets/specs/<id>.json
<blender> -b --factory-startup -P tools/asset-pipeline/vehicle_views.py -- <id>
python tools/asset-pipeline/vehicle_measure.py <id>
```

Escono in `out/concept/`: `<id>_board.png` (sopra il concept, sotto il modello, i tre quarti: **il giudizio vero è a
occhio, qui**), `<id>_compare.png` (grigio solo il concept, rosso solo il modello, bianco entrambi, blu ignorato),
`<id>_rows_<vista>.txt` (ogni 10 cm lungo il mezzo, o 5 cm in altezza di fronte e dietro, i tratti del concept C e del
modello M in metri), `<id>.compare.json`. `build_all.sh` li rifà per ogni mezzo che ha `concept_views`.

Obiettivo: circa 0,85 in tutto. Il Carro predoni: da 0,75 a 0,89 (lato 0,83, fronte 0,88, retro 0,89, alto 0,94).

Lezioni del Carro predoni:

- `unit_specs.py` riscrive tutte le specifiche, e `check.py` le trova più nuove dei loro modelli. Per quelle che non
  sono cambiate (`git diff --quiet`) si rimette la data a prima del modello (`touch -d`), invece di ricostruirle tutte.
- Il kit `TurretCast` mette il corpo della torretta H/2 sopra l'anello (in Blender 5 il cono sta sulla sua base): la
  torretta si abbassa di H/2, l'anello finisce dentro lo scafo. Dall'iterazione 180 c'è `Seat`, che abbassa solo il
  corpo: gli scafi del giocatore `apc_cmd` e `light_cmd` usano `Seat` = H/2. Il Carro predoni resta a 0.
- Gli scafi di comando hanno la specifica scritta a mano: le viste sulla tavola (`concept_views`) vanno nel JSON. Le
  viste del modello nascondono i livelli che si comprano in gioco (`UPG.<sis>.n`, n > 0) e le armi non montate.
- Lo scafo a sponson si fa con `shell` (un profilo laterale con la sua mezza larghezza a ogni punto): le fiancate che
  rientrano in alto vengono da sole.
- Triangoli: le ruote a 10 lati costano 308 l'una (12 sono 3700), a 8 lati circa 250; le gomme di scorta circa 600; le
  catene `n` anelli per lato. Il budget del mezzo è 12000.
- I colori si giudicano sulla tavola: il concept è grigio con la ruggine a macchie, non arancione sotto.

Lezioni della Tecnica e del Camion predoni (iterazioni 172-173):

- Una gomma (`running.tyres[].w`, `spare(..., w)`) ha il battistrada largo metà di `w`: per una gomma larga 0,6 m
  sulla tavola si scrive `w` 1,2.
- L'arco del parafango si fa con `prof(contorno + arch(zc, yc, r, ycut))`: `arch()` dà i punti dal piede dietro,
  sopra la ruota, al piede davanti.
- La scatola della vista di lato si stringe sul mezzo, non sull'ombra: se resta vuota in fondo, la scala di tutte le
  viste è sbagliata.
- Una vista disegnata al contrario sulla tavola (il muso a destra di lato) prende `"flip": true`; scatola e
  poligoni restano nelle coordinate della tavola (iterazione 176).
- Le sagome si confrontano piene: i buchi del concept e del modello (roll-bar, tra i cingoli) sono riempiti
  (iterazione 174). Una tavola senza vista dall'alto si misura sulle tre che ha.
- Allungare il modello cambia la scala di tutte le viste (la lunghezza di lato è il metro): un pezzo che sporge di
  poco si verifica sul totale, non solo sulla vista di lato.

Lezioni del Semovente predoni (iterazione 171):

- Quando le viste non concordano, si guarda quale vista conta per quel pezzo: una sovrastruttura che dall'alto cade
  comunque dentro lo scafo (la casamatta) si mette dove la dice la vista di lato; un pezzo che sporge (la lama) prende
  la media.
- Per rimettere le date delle specifiche non cambiate, `touch -d "<data> - 1 minute"` sbaglia ("- 1" è letto come un
  fuso orario) e `check.py` le trova tutte più nuove: si usa `os.utime` in Python, alla data del modello meno 60 s.
- Un colore che manca si aggiunge a `palette.json` (lo legge solo `build.py`, gli altri modelli restano freschi).

## 4. Nel gioco e nello Studio

`pack.py`, poi `check.py`. Il banco modelli (titolo, F, scheda Mezzi) lo mostra accanto a un soldato, coi suoi triangoli e le sue misure. Prove in `production/qa/evidence/` e `prototypes/rustline-commander/evidence/`, `iNNN_*`: la
tavola, il confronto, il prima e dopo, il mezzo in partita da vicino e alla camera di gioco. Nello Studio la tavola e
uno scatto in partita nei `models` della scheda, `budget`, `counts` e una voce nel `log`.
