# Collaudo della sandbox — 2026-12-10

Richiesta del direttore: «Esegui un test accurato anche tu, provando scafi, armi e nemici. Cerca qualsiasi problema come se fossi un giocatore umano».

## Come è stato fatto

È stato scritto un **giocatore automatico**, `src/systems/sandbox_qa.rs`, che si attiva con `RUSTLINE_SANDBOX_QA=<cartella>`. Gioca la sandbox con il cursore e i pulsanti, come un giocatore vero, e misura dove cadono i colpi e che danni fanno.

Per stare nei tempi ha due scorciatoie:
- sposta il carro a mano;
- azzera la ricarica prima di ogni colpo.

Le prove eseguite:

1. **Coassiale** (scafo leggero), 3 s di fuoco per ogni caso:
   - terreno vuoto;
   - cursore a metà strada verso un predone;
   - cursore 4 m di fianco a un predone;
   - cursore 10 m oltre un predone;
   - cursore su un buggy;
   - cursore dentro un edificio, dietro il muro.
2. **Cannone da 75 a terra**: AP, HEAT e FRAG, due colpi ciascuno, a 32 m e a 54 m.
3. **Ogni mezzo dell'Orda da 25 m** col 75: moto, buggy, pick-up, camion, semovente, carro, boss e deposito, con AP, HEAT e FRAG.
4. **Ogni edificio della mappa col 105 da 30 m**: FRAG, HEAT e AP sulla facciata, con foto prima e dopo.
5. **Fanteria**: FRAG del 105, poi del 25, su una squadra.
6. **Nemici attivati (F5)** per 15 s.

Il registro e le foto sono in `production/qa/evidence/collaudo/`. Per rifare il collaudo:

```
RUSTLINE_SANDBOX_QA=production/qa/evidence/collaudo cargo run --profile fast --features dev -- --sandbox
```

---

## Problemi trovati, dal più grave

### 1. La coassiale non spara dove punta il cursore — CONFERMATO (grave)

È il problema che hai visto tu. La causa è nel codice, `combat.rs`, funzione `Battle::coax`, ereditata dal prototipo JS: la coassiale **non spara proiettili veri**. A ogni colpo il gioco cerca il predone (o il mezzo) **più vicino alla linea tra carro e cursore**, entro 2,5 m da quella linea e **a qualsiasi distanza fino alla gittata**. Poi tira un dado per decidere se lo colpisce.

Cosa si è misurato:

| Caso | Dove finiscono i traccianti |
|---|---|
| Terreno vuoto, cursore a 29 m | 67 traccianti, **tutti esattamente sul punto del cursore** (0,0 m di dispersione) |
| Cursore a 12,5 m, a metà strada verso un predone | 12 su 12 finiscono **18-20 m oltre il cursore**, sul predone, a mezz'aria |
| Cursore 10 m oltre un predone | 21 su 21 si fermano **9-10 m prima del cursore**, sul predone |
| Cursore 4 m di fianco a un predone | tutti sul cursore, nessun danno |
| Cursore sul buggy a 45 m | in media a 0,9 m dal buggy (corretto) |

Il giocatore vede quindi i colpi "saltare" su un bersaglio lontano o vicino che non stava puntando, oppure fermarsi su un uomo davanti al punto mirato.

Altri difetti della stessa coassiale, letti nel codice e confermati in gioco:
- **Attraversa i muri.** Col cursore 6 m dentro un edificio, 28 traccianti su 28 finiscono dentro l'edificio, passando attraverso la facciata. Se non c'è un bersaglio, il colpo non controlla cosa incontra.
- **Nessuna dispersione e nessun impatto.** Sul terreno vuoto i colpi finiscono tutti su un punto solo e lì si fermano: non proseguono, non sollevano terra, non toccano i voxel.
- **Parte dal centro dello scafo**, non dalla torretta, e spara subito in qualsiasi direzione, anche all'indietro, senza aspettare che la torretta ruoti. Una coassiale vera è montata accanto al cannone e segue la torretta.
- **I colpi mancati cadono a ±1,5 m dal bersaglio**, sempre la stessa distanza da 5 m come da 50 m.

**Proposta**: rifare la coassiale come arma vera, con un proiettile (o un raggio) che:
- parte dalla torretta e va verso il cursore con una sua dispersione;
- si ferma sul primo ostacolo (muro, terreno, uomo o mezzo);
- continua oltre il cursore fino alla gittata, se non incontra nulla.

### 2. Il proiettile del cannone "frena e cade" dopo il punto mirato (medio)

Nel codice (`gunnery.rs`, `Shell::fly_past`, valori `overfly_m`, `overfly_keep` e `overfly_fall_m_s` di `[gun]`), quando un proiettile supera di 1,5 m la distanza del cursore:
- perde il 92 % della velocità orizzontale;
- cade quasi dritto a terra.

È un trucco del prototipo per far atterrare il colpo sul cursore. Un colpo che manca un mezzo (per esempio perché il mezzo si è mosso) non prosegue verso quello che c'è dietro, ma cade di piombo 1,5 m dopo il punto mirato. Con un cannone a tiro teso sembra un comportamento strano. È anche legato alla decisione aperta sulla velocità dei proiettili, prima del passo D.

### 3. Il 75 non può nulla contro il boss; un solo AP distrugge quasi tutto il resto (bilanciamento)

Col 75 da 25 m, un AP che perfora toglie 513 punti vita: il danno 366,7 dell'arma × 1,4 sui mezzi.

| Mezzo (vita) | AP | HEAT | FRAG |
|---|---|---|---|
| moto (150), buggy (≈210), pick-up (300), camion (500) | distrutti **con un colpo** | — | — |
| semovente (700) | −513 | −381 → distrutto | — |
| carro dell'Orda (1000) | −513 (fianco 60 mm) | −381 | −30 (non perfora) → restano 75 |
| **boss (3000)** | **−26** (fianco 120 mm, non perfora) | **−31** | **−15** |
| deposito (1200) | −513 | −381 | −220 |

- Col 75 il boss richiede **circa 100 colpi**: di fatto è immune.
- Il camion da 500 cade con un colpo solo.
- I numeri sono ancora quelli delle armi del prototipo JS (75: danno 366,7, penetrazione 110). Il foglio dice 180 di danno e 90 di penetrazione: col passo D cambieranno tutti.
- L'AP fa più danno sui mezzi dell'HEAT (513 contro 381), perché l'AP prende ×1,4 sui mezzi. Da decidere se è voluto: nel foglio l'HEAT è il colpo anticarro.

### 4. Gli edifici: danni molto variabili da un colpo all'altro (da verificare a occhio)

Un colpo del 105 sulla facciata, da 30 m (voxel tolti da un colpo solo):

| Edificio (muro) | FRAG | HEAT | AP |
|---|---|---|---|
| uffici (cemento) | 202 | 83 | 16 |
| negozio (cemento) | 207 | 89 | 22 |
| ospedale (cemento) | **670** | 96 | 16 |
| edificio basso (mattoni) | 118 | 51 | 22 |
| chiesa (mattoni) | 570 | 46 | 96 |
| torre (mattoni) | 132 | **176** | 96 |
| magazzino (lamiera) | 143 | 45 | 15 |
| fienile (lamiera) | **715** | 69 | 29 |

- In generale l'ordine è giusto: FRAG > HEAT > AP.
- **La dispersione però è grande**: lo stesso FRAG toglie da 118 a 715 voxel. Il motivo, visto nei dati: quando il colpo entra da una finestra o da una porta e scoppia **dentro** (fino a 2,8 m oltre la facciata), distrugge tramezzi e solai interni. Quando scoppia sulla facciata, metà dell'esplosione va nel vuoto. Fisicamente è sensato, ma per il giocatore il risultato può sembrare casuale.
- **Torre: l'HEAT ha tolto più del FRAG** (176 contro 132). L'HEAT è entrato 0,5 m nel muro prima di scoppiare, il FRAG è scoppiato sulla superficie.
- Crolli: da 0 a 3 parti dell'edificio cadono per colpo.
- Le mie foto automatiche non inquadrano bene l'edificio colpito, quindi **non posso giudicare a occhio se i crolli sono realistici**. Su questo serve il tuo occhio: tira 3-4 FRAG sulla stessa facciata e guarda se crollano i pezzi giusti, cioè il piano sopra il buco e non pezzi lontani.

### 5. Il carro può essere messo sopra un tetto (minore)

La funzione che piazza il carro (`Tank::spawn_near`, la stessa di F7 e F8) cerca un punto "piano e asciutto" e accetta anche **il tetto piatto di un edificio**. Nel collaudo, spostando il carro vicino agli edifici, è finito su un tetto; da lì i suoi colpi scoppiavano subito sul tetto stesso. Nella sandbox la partenza è libera e non capita, ma in una mappa con edifici vicini alla partenza (o con il futuro respawn in campagna) sì. Va escluso tutto ciò che non è terreno.

### 6. Il cannone da fermo è preciso (nessun problema)

A terra, carro fermo e torretta allineata:
- a 32 m il colpo cade fra 0,2 e 1,1 m dal punto mirato;
- a 54 m fra 1,4 e 2,3 m.

È coerente con la dispersione prevista. Un FRAG è scoppiato 6,3 m prima, su un rilievo lungo la traiettoria: corretto, la linea di tiro lo mostrava. Sui mezzi lo scoppio è sempre 1-3 m prima del centro del mezzo, cioè sulla sua sagoma: corretto.

### 7. Fanteria (nessun problema evidente)

- Un FRAG del 105 su una squadra a 31 m: 3 uomini giù.
- Due FRAG del 25 mm: 1 uomo giù. La carica del 25 è piccola, 0,035 kg, quindi è coerente.

### 8. Nemici attivati (inconcludente)

In 15 s, con quasi tutti i mezzi già distrutti dalle prove precedenti, si è registrato un solo evento: un kamikaze ucciso, la cui carica è scoppiata. Serve una prova dedicata con il poligono intero (F6 e poi F5).

---

## Cose da guardare tu, a occhio

1. **Coassiale**: punta il cursore a metà strada verso un predone e osserva i traccianti saltare su di lui (problema 1).
2. **Demolizioni**: 3-4 FRAG sulla stessa facciata col 105; guarda cosa crolla e se è credibile.
3. **Colpo che manca**: spara un AP poco oltre un mezzo e guarda il proiettile cadere 1,5 m dopo il cursore (problema 2).

## Proposte, in ordine

1. **Rifare la coassiale come arma vera**, con proiettili che partono dalla torretta, si fermano sul primo ostacolo e hanno una dispersione. È il difetto che il giocatore nota subito.
2. **Togliere la "frenata" del proiettile del cannone**, insieme alla decisione sulla velocità dei colpi, prima del passo D.
3. **Escludere i tetti** dai punti dove può comparire il carro.
4. **Passo D**: con i numeri del foglio, il bilanciamento contro il boss e i mezzi leggeri va rivisto.
