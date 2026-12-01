# Procedura: un soldato dal concept al gioco

Come è stato fatto il Fuciliere v2 (iterazione 164) e come si fanno gli altri soldati. Il direttore ha scelto una
pipeline fatta in casa, senza servizi image-to-3D: i soldati devono stare nello stile dei mezzi (low poly, colori
piatti della palette, l'usura la mette il gioco) e cambiare in fretta quando cambia il concept.

Strumenti, tutti in `tools/asset-pipeline/`:

| File | Cosa fa |
|---|---|
| `soldier_kit.py` | i pezzi comuni: `body()` (il corpo misurato sul Fuciliere), `headgear()`, i pezzi del kit (cinturone, giberne, bretelle, zaino...), le armi `WEAPONS` con le loro impugnature, `spec()` |
| `soldiers/<id>.py` | un soldato: il suo `SPEC`, fatto dai pezzi comuni più i suoi |
| `soldier_specs.py` | scrive `prototypes/rustline-commander/assets/specs/soldier_<id>.json` per ogni soldato (o per quelli nominati) |
| `soldier.py` | Blender, senza finestra: scheletro, pelle con i pesi, kit, arma in mano, 3 LOD, le 14 animazioni, il `.glb`, le anteprime, le sagome nella posa del concept |
| `concept_measure.py` | trova le viste nel concept (`--find`), ne ritaglia le sagome, le confronta col modello (`--compare`): sovrapposizione, tavola, righe |
| `check.py` | il contratto: ossa, animazioni, budget, LOD, freschezza |
| `pack.py` | impacchetta i modelli per il gioco (`assets/models/models.js`) |

Blender: `"$(ls -d "/c/Program Files/Blender Foundation"/Blender*/ | sort -V | tail -1)blender.exe" -b --factory-startup -P tools/asset-pipeline/soldier.py -- <spec.json>`.

## 1. Il concept

1. Il direttore carica i concept nello Studio (`cards/soldier:<ruolo>/concepts`). Si scaricano con `Artifact read`
   (un asset per chiamata, `path` = id dell'asset) e si salvano in `references/concepts/<nome>/<nome>-vNN.webp`.
2. Si sceglie il concept con le viste più pulite: davanti, lato, dietro in posa A (braccia aperte), senza ombre a
   terra e con l'arma che copre poco il corpo. Nello Studio il concept scelto passa a `scelto` e va nel campo
   `chosen` della scheda.

## 2. Dove stanno le viste

`python tools/asset-pipeline/concept_measure.py --find references/concepts/<nome>/<nome>-vNN.webp` stampa una prima
stima (`cx` colonna centrale, `top` cima della testa, `sole` suola, `x0`/`x1` colonne) e disegna i riquadri in
`out/concept/find_<nome>.png`. Va guardata e corretta a mano:

- la suola è la riga sotto lo scarpone, non la base o l'ombra (con una posa d'azione o una base accanto, `sole` e
  `x1` vanno ristretti alla figura in piedi);
- `ignore`: poligoni (pixel del concept) da non contare, cioè l'arma in mano o a tracolla, un pezzo della vista
  vicina che entra nelle colonne, l'ombra fra i piedi;
- l'altezza del soldato (`height`, 1,80 m con l'elmetto) va da `top` a `sole`: tutte le misure si scalano da lì.

`concept_measure.py <spec.json>` scrive le maschere in `out/concept/<id>_<vista>.png`, da guardare prima di andare
avanti (gambe separate, niente pezzi d'altre viste).

## 3. Il soldato

`soldiers/<id>.py` costruisce lo `SPEC` con `spec(id, nome, ruolo, concept, viste, arma, parti)`:

- `body(k, sleeves, head, helmet, shirt, trousers, mud)`: `k` allarga busto e braccia (il mitragliere 1,1),
  `sleeves` `'rolled'` o `'down'`, `head` `'helmet'`/`'boonie'`/`'cap'`/`'hood'`/`'bare'`, `helmet` il colore;
- il kit dai pezzi comuni (`belt`, `mag_pouches`, `hip_pouches`, `suspenders`, `sling`, `pockets`, `pack`, o
  `kit_rifleman()` intero) e i suoi pezzi, scritti nel file del soldato se sono solo suoi, in `soldier_kit.py` se
  servono a più soldati;
- l'arma da `WEAPONS` (`ak`, `carbine`, `sniper`, `mg`, `launcher`), una nuova lì: le parti nel riferimento
  dell'arma (origine al centro dell'impugnatura, +z la bocca, +y su), `grip_l` dove la prende la mano sinistra,
  `muzzle` la bocca. Le pose del rig mettono l'impugnatura dove va quella del fucile: un'arma col tubo sopra
  l'impugnatura (il lanciarazzi) finisce sulla spalla da sola.

Tipi di pezzo: `loft` (anelli: centro, larghezza, profondità, pesi; `n` lati, `sq` quanto squadrati, 0,8 è
arrotondato; `jag` spinge fuori un lato su due per un bordo sfrangiato, la ghillie; `mats` un colore per tratto),
`box`, `fbox`, `cyl`. I pesi di un anello sfumano fra due ossa (`mix(thigh_L=0.7, shin_L=0.3)`): è così che la pelle
si piega. Un pezzo del kit legato al busto prende i pesi del busto a quell'altezza (`on(pezzo, WAIST)`).
`drop(pezzo, 1)` lo toglie dal LOD1 in su (i dettagli piccoli), `drop(pezzo, 2)` dal LOD2. `cap2=True` chiude un
loft al LOD2, dove sparisce ciò in cui entrava (la mano).

Colori: solo chiavi di `assets/specs/palette.json`; una nuova si aggiunge lì.

## 4. Costruire e confrontare

```
python tools/asset-pipeline/soldier_specs.py <file del soldato senza .py>
<blender> -b --factory-startup -P tools/asset-pipeline/soldier.py -- prototypes/rustline-commander/assets/specs/<id>.json
python tools/asset-pipeline/concept_measure.py prototypes/rustline-commander/assets/specs/<id>.json --compare
```

La build stampa `BUILD {... "tris", "lods" ...}`. Il confronto stampa la sovrapposizione per vista e scrive:

- `out/concept/<id>_board.png`: sopra il concept, sotto il modello nella posa del concept, a colori piatti, con la
  vista di tre quarti: **il giudizio vero è a occhio, qui**;
- `out/concept/<id>_compare.png`: grigio solo il concept, rosso solo il modello, bianco entrambi, blu ignorato;
- `out/concept/<id>_rows_<vista>.txt`: ogni 4 cm di altezza le larghezze del concept (C) e del modello (M) in
  metri. Si corregge l'anello a quell'altezza.

Obiettivo: circa 0,85 di sovrapposizione davanti e di lato (il Fuciliere: fronte 0,86, lato 0,89, dietro 0,79).
Un concept che tiene l'arma davanti al petto o le braccia non in posa A ne fa meno: conta la tavola. Le cose che si
sono viste servire, in ordine: spalle più strette in alto e braccia più vicine al busto, braccia più grosse,
mani più lunghe (punta a 0,73 m), stinchi e piedi un po' indietro, testa ed elmetto in avanti.

Poi `out/<id>.frames/`: 4 fotogrammi per animazione, da guardare per le mani sull'arma, le gambe e i pesi
(gomiti e ginocchia non devono schiacciarsi).

Lezioni dei sette soldati dell'iterazione 165:

- **La posa del concept va nella specifica, non nel modello.** Le sagome usano la posa A del Fuciliere (braccio 18°,
  gomito 12°, gamba 5°, piede -5°). Se il concept apre le braccia di più o di meno: `spec(..., stance={'arm': 30,
  'elbow': 8})`. Allargare le braccia o le gambe spostando gli anelli fuori dalle ossa alza la sovrapposizione ma
  rompe il rig: mani, gomiti e ginocchia piegano nel punto sbagliato (Esploratore, Recluta). Gli anelli restano
  centrati sulle ossa; si cambiano larghezza e profondità.
- Un pezzo spostato si porta dietro i suoi accessori: la scatoletta del pollice con la mano, la tasca con la coscia.
  Sulla tavola un pezzo staccato si vede subito: guardarla sempre davanti e di lato.
- Zaini e casse toccano la schiena: la faccia davanti a z circa -0,12. Uno zaino staccato si vede di lato.
- Per un corpo diverso (ghillie, petto e pancia del mitragliere) si copia `body()` nel file del soldato e si cambiano
  gli anelli lì; `soldier_kit.py` resta quello misurato sul Fuciliere.
- I colori si giudicano sulla tavola: la ghillie è paglia (`canvas`, `khaki`), non l'oliva scuro; l'esploratore è kaki.
- La sovrapposizione si ferma sotto 0,8 quando il concept tiene l'arma davanti al corpo, non è in posa A, o disegna
  la vista di lato a un'altra scala: lì conta la tavola, non il numero.

## 5. Budget e LOD

LOD0 al più 1500 triangoli, LOD1 il 45% (circa 500-600), LOD2 il 15% (circa 150-200). `lod_parts()` li fa dalla
stessa specifica (meno anelli e lati, i pezzi `drop` tolti). Se il LOD0 sfora: meno lati nei pezzi piccoli,
un anello in meno dove la forma è dritta, i pezzi del kit che non si vedono dall'alto in `drop(..., 1)`.
Il LOD2 (225) è il più stretto: conta ogni pezzo senza `drop(..., 2)`, armi comprese (il paramano della carabina a 6
lati ne costa una ventina: a 4 lati rientra).

## 6. Nel gioco

1. `assets/provenance.yaml`: una voce per la specifica e una per il `.glb`.
2. `python tools/asset-pipeline/pack.py`, poi `python tools/asset-pipeline/check.py` (deve passare).
3. Il ruolo (`soldier:<ruolo>` in `use`) lega il modello al tipo di soldato in gioco: `js/assets.js` lo carica, la
   figura animata prende il posto di quella a cubi (`js/soldiers.js`, `SOLDIER_ROLE`: il tipo del gioco e il suo
   ruolo). Le animazioni le sceglie lo stato del soldato; il LOD la distanza dalla camera (`soldier_lod1`,
   `soldier_lod2` in `config.js`); `soldier_models: 0` torna alle figure a cubi. Le gambe e il busto possono
   suonare clip diverse (correndo il busto mira): il gioco gira il busto della differenza di `hips_yaw` e lo inclina
   della differenza di `hips_pitch`, che `soldier.py` scrive nei metadati di ogni clip. Quello che il gioco aggiunge
   sopra una clip va rimesso a zero prima di ogni passo: three.js non riscrive un osso fermo nella clip (iterazione 170).
4. Il banco modelli (titolo, F) per guardarlo da vicino: la scheda Soldati sceglie quale si comanda, L cambia il LOD;
   le schede Fanteria e Mezzi mettono accanto a lui ogni altro modello del gioco, per la scala.

## 7. Prove e registro

- Prove in `production/qa/evidence/` e `prototypes/rustline-commander/evidence/`, `iNNN_<nome>.ext`: la tavola, il
  confronto, i LOD, le pose nel banco o in partita.
- Nello Studio: le immagini nei `models` della scheda (Blender / in gioco), `spec`, `budget`, `phases`, `counts`.
- `design/vehicle-modules-v2.md`: la voce dell'iterazione, in cima.
