# Regole di costruzione dei ponti (B8, seconda versione)

Il 5 dicembre 2026 il direttore ha riaperto i ponti: distruttibili, accanto ai guadi. Vedi
`reports/Mappe semi procedurali alla XCOM 2.md`, decisione 5.

Il 30 novembre la prima versione era stata giudicata "terribile". Il ponte era costruito pezzo per pezzo sulla
larghezza del fiume, con misure che cambiavano da ponte a ponte, e il risultato si leggeva come un blocco
approssimativo. Questa versione parte da tre principi:
- **moduli di misura fissa, ripetuti, mai stirati**;
- **quattro direzioni sole**;
- **una sagoma diversa per ogni tipo**, riconoscibile dall'alto.

I concept dei pezzi sono le tre tavole dello Studio asset (`bridge:wood`, `bridge:conc`, `bridge:steel`, in
`references/concepts/bridge-*/`). Le tavole voxel di queste regole sono in `design/art/ponti/`. Le genera
`tools/asset-pipeline/bridges/bridge_sheets.py` dalla stessa tabella qui sotto.

## P1. Tre tipi, scelti dalla luce

La luce è la distanza da coprire: la larghezza dell'acqua più 1 m di appoggio su ogni sponda.

| Tipo | Luce | Modulo | Numero di moduli | Sagoma dall'alto |
|---|---|---|---|---|
| Legno | fino a 12 m | campata di 4 m (16 voxel) | 1-3 | tavole di traverso, un tronco di bordo per lato, spalle a cassone |
| Cemento | da 12 a 40 m | campata di 10 m (40 voxel) | 2-4 | asfalto scuro, linea gialla, parapetti chiari, un giunto scuro ogni 10 m |
| Ferro | da 40 a 60 m | pannello di 6 m (24 voxel) | 7-10 | due correnti scuri, traversi e X dei controventi sopra la strada |

- **Oltre i 60 m:** due travate di ferro con una pila in muratura in mezzo al fiume.
- **Dentro la stessa luce** il tipo può cambiare per fazione e luogo (P7). Un ponte di legno non supera mai i 12 m.

## P2. Il numero di moduli

- Il numero di moduli è `n = ceil(luce / modulo)`. Il ponte è sempre `n × modulo`: il modulo non si allunga né si
  accorcia mai.
- Il ponte avanza quindi un poco sulle sponde. L'avanzo, al massimo un modulo meno un voxel, va alle due spalle, che
  appoggiano sulla terra.
- Ogni ponte dello stesso tipo ha giunti, pile e cavalletti alla stessa distanza. Così il ponte si riconosce anche
  quando è rotto o lungo il doppio.

## P3. La larghezza, dalla strada

La larghezza della carreggiata viene dalla classe della strada che il ponte porta:

| Classe | Legno | Cemento | Ferro |
|---|---|---|---|
| Pista (una corsia) | 4,5 m | non si fa | non si fa |
| Strada | 6 m | 7 m | 7 m |
| Statale | non si fa | 9 m | 7 m (la travatura è fissa) |

Ai bordi va aggiunto 0,5 m per lato: il tronco di bordo, il parapetto o il corrente della travatura. Il bordo non si
restringe mai: è quello che fa leggere il ponte da lontano.

## P4. Quattro direzioni

- **Asse:** il ponte segue l'asse della strada, arrotondato alla direzione più vicina fra 0°, 45°, 90° e 135°.
- **Rettilinei d'accesso:** la strada arriva al ponte con un rettilineo di almeno un modulo per parte, già
  nella direzione del ponte. Le curve stanno prima del rettilineo, mai sul ponte.
- **Angolo col fiume:** il fiume passa sotto il ponte ad angolo retto, con una tolleranza di 22,5°. Se il fiume
  è più obliquo, il generatore sposta il passaggio lungo il fiume, oppure la strada gira prima di arrivarci.
- **Misure a 45°:** restano uguali. I bordi diventano gradini di un voxel (1:1) e le misure sono quelle vere, non
  quelle in voxel: 4 m sono 4 m anche in diagonale.
- **Spessore minimo:** nessun pezzo è più sottile di 2 voxel (0,5 m). A 45° un pezzo da un voxel si spezza in
  puntini staccati: si vede nelle X dei controventi del ferro, che in diagonale diventano tratteggiate. Per questo
  in gioco i controventi, i corrimano e i pali di legno sono spessi 0,5 m.

## P5. L'altezza

| Tipo | Impalcato sopra l'acqua | Sotto l'impalcato |
|---|---|---|
| Legno | 1,5 m | travi longitudinali e un cavalletto di 4-5 pali con le croci a ogni giunto |
| Cemento | 3 m | soletta su travi; una pila a due colonne con trave di testa a ogni giunto |
| Ferro | 2,5 m | impalcato fra due travature alte 5 m, inclinate sul primo e sull'ultimo pannello |

L'impalcato sta alla quota della sponda più alta, entro `bridge_high`. Le rampe d'accesso hanno la pendenza massima
delle strade.

## P6. Distruzione

- **Il modulo è l'unità che cade:** un colpo che rompe le travi o la pila sotto un giunto fa crollare le campate che
  vi poggiano.
- **Le macerie** restano nel fiume a `bridge_rubble` sotto l'acqua: un guado di rottami, mai un buco
  invalicabile, come oggi.
- **Le spalle** non crollano. Si può ricostruire su di esse: così nasce il pezzo 5 delle tavole, la campata
  rattoppata.
- **Le travature di ferro** cadono per pannello: un pannello rotto fa cadere la travata intera.

## P7. Fazione e stato di guerra

- **Chi tiene il passaggio:**
  - fazioni povere o predoni rattoppano (pezzo 5 delle tavole: tronchi di traverso, lamiere);
  - fazioni con risorse tengono il ponte intero;
  - un ponte conteso è rotto in parte (`bridge_wear`, `bridge_rebuilt`).
- **Posti di blocco:** le fazioni con fortificazione 1-2 mettono un posto di blocco a una testa del ponte, con
  sacchi, sbarra e guarnigione. Il ponte diventa così un punto chiave: tenerlo, aggirarlo dal guado, oppure farlo
  saltare.
- **Città:** in città il ponte è di cemento anche sotto i 12 m.

## P8. Peso, colpi e fuoco

Decisione del direttore del 5 dicembre 2026: **tutti i ponti reggono qualsiasi peso.** Ogni scafo passa su ogni
ponte. Fra i tre tipi cambiano due cose:
- **Resistenza ai colpi:**
  - il legno cede presto, poche cannonate o una carica;
  - il cemento resiste di più;
  - il ferro resiste ai proiettili, ma un pannello tagliato fa cadere la travata.

  I valori stanno nei dati, uno per tipo, e si fissano col playtest.
- **Fuoco:** solo il ponte di legno brucia. Lanciafiamme, molotov, colpi incendiari e laser lo accendono. Il fuoco
  si allarga da modulo a modulo, e un modulo bruciato crolla. Chi tiene un ponte di legno teme il fuoco. Chi vuole
  tagliarlo senza esplosivo può bruciarlo.

Il ponte lavora insieme ai guadi per scafo (decisione 6): il fiume divide la mappa, e guadi e ponti sono i passaggi.

## Come si costruisce (per la sessione mappe)

1. La fase 1 del piano delle mappe (rete dell'acqua) dà i fiumi. La fase delle strade sceglie dove attraversarli
   con un ponte e dove con un guado.
2. Per ogni ponte servono: luce, tipo (P1), numero di moduli (P2), larghezza dalla classe della strada (P3),
   direzione arrotondata e rettilinei d'accesso (P4), quota (P5).
3. Un kit di pezzi voxel per tipo: spalla, modulo, pila o cavalletto, bordo, modulo rattoppato. I pezzi sono
   disegnati una volta in coordinate locali e messi a terra ruotati di 0°, 45°, 90° o 135°.
4. **Verifiche:**
   - nessun pezzo più sottile di 2 voxel dopo la rotazione;
   - ogni ponte percorribile da tutti gli scafi che lo possono reggere;
   - uno screenshot dall'alto alla distanza di gioco per ogni tipo e ogni direzione.
5. Tutti i numeri di questo documento vanno nei dati (`data/base/rules/world.toml`), non nel codice.
