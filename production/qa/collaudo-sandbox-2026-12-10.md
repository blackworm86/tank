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

---

# Seconda serie di prove — nemici fermi, nemici attivi, demolizione

Il giocatore automatico ha ora tre copioni, scelti con `RUSTLINE_SANDBOX_QA_SCENARIO=passivi|attivi|demolizione`. In tutti e tre, una volta al secondo cerca le cose visibilmente sbagliate:
- uomini o mezzi dentro un muro, sospesi o sepolti, anche morti;
- il carro sospeso o dentro un muro.

Il codice del gioco non è stato toccato. Le foto sono in `production/qa/evidence/collaudo2/{passivi,attivi,demolizione}/`.

Per la demolizione ho usato una copia della mappa sandbox con l'ufficio (cemento) e la torre (mattoni) portati a **12 piani**, il massimo che il mondo regge (64 m di altezza). Si rifà copiando `maps/sandbox` e mettendo `levels: 12` agli edifici 3 e 6 di `vectors.json`, poi lanciando con `--gis <copia>`. La mappa sandbox vera non è cambiata.

**Legno: non provabile.** Nelle mappe disegnate (`wall_of`) non esiste un edificio di legno: ci sono solo mattoni, cemento, intonaco e metallo. Il legno compare solo negli infissi, nelle assi delle finestre e nei ponti. Per provarlo serve prima un tipo di edificio "legno", per esempio baracca o fienile di legno.

## A. Nemici fermi (scafo leggero 75 mm, poi 105 e 25 mm)

| Prova | Risultato |
|---|---|
| Cannone su un singolo uomo a 31 m (mira al petto) | FRAG: 3 giù · HEAT: 1 giù · **AP: 0 giù**. Ogni colpo scoppia 2-3 m **oltre** l'uomo e 1 m più in basso: il proiettile gli passa attraverso e scoppia a terra dietro di lui |
| Coassiale fino alla morte, uomini a 31-34 m | Muoiono in 0,9-1,1 s. Uno ha retto 5 s (38/126 pv) |
| Coassiale sul cecchino a 61 m | **11 raffiche da 5 s, nessun tracciante vicino a lui, 0 danni.** La coassiale arriva solo a 46 m (`coax_range_m`): i traccianti si spengono a mezz'aria 15 m prima, senza nessun avviso. La coassiale si surriscalda e la radio ripete 5 volte di fila "Coassiale surriscaldata!" |
| Cannone in corsa a 33 m | Da 2,3 a 4 m dal punto mirato (da fermo, col 105 a 41 m: 1,5 m). Plausibile |
| Mezzi fino alla distruzione, da 25 m | Bike 1 AP · buggy 1 HEAT · technical 1 AP · truck 2 HEAT · r_spg 2 AP · r_tank 3 HEAT · deposito 4 HEAT · **boss: dopo 30 AP ancora 2230/3000** (26 pv a colpo: ne servirebbero circa 115) |
| Relitti | Tutti appoggiati al suolo, tranne il **deposito: dopo l'esplosione il relitto resta 0,75 m sopra il fondo del suo cratere** (foto `pas-relitto-depot.png`) |
| Morti per esplosione | **Il cadavere resta sospeso**: un mitragliere ucciso dal FRAG fluttua 0,8 m sopra il cratere che il colpo ha scavato sotto di lui |
| APC 25 mm FRAG a 41 m | 11-21 voxel, scarto 1-3,7 m. Coerente con la carica piccola |

## B. Nemici attivi (F5), carro fermo 40 s, poi combatte, poi avanza

Registro ogni 5 s (`attivi.log`, riassunto):

- **I mezzi dell'Orda non si muovono mai** finché il carro non arriva a circa 40 m: 0,0 m/s per 110 s, con i nemici "attivi". Bike e buggy si sono fatti distruggere da fermi. Solo quando il carro avanza, technical, truck e i due cingolati partono: il truck scarica 6 uomini, l'r_tank spara una volta (−242 pv, il 17% del carro) e l'r_spg tira l'obice.
- **I predoni attivi restano a circa 60 m e combattono poco**: in 40 s di carro fermo e bersaglio facile hanno fatto 20 pv di danno su 1400. Si spostano un po' e si coprono, ma non avanzano.
- **L'r_spg continua a sparare sullo stesso punto** (127,5; 123,3), poi su un altro fisso, per 20 s: il carro non è più lì e i colpi non fanno danno. Sembra un bersaglio vecchio mai aggiornato.
- Fra 57 e 107 s il carro ha tirato **20 colpi AP contro il technical a 75 m senza togliergli un punto**. Sulla linea di tiro c'erano i relitti di bike e buggy, a 45 m e a 1,2 m dalla linea: probabilmente i colpi finiscono sui relitti. È corretto che un relitto ripari, ma va verificato a occhio (vedi "Da guardare").
- **Sei morti per esplosione sospesi da 0,5 a 1 m sopra il suolo** (kamikaze, FRAG, obice). È sistematico: chi muore di arma da fuoco sta a terra, chi muore per scoppio resta in aria.
- **La nebbia di guerra mostra i nemici dove non dovrebbe**: oltre la zona esplorata il terreno è nero (giusto), ma i mezzi dell'Orda ci sono disegnati sopra e galleggiano sul nero (`att-077s.png`, in alto). Lo stesso succede per gli edifici (`demo-3-fine.png`). `fog_view.rs` dice che nelle zone mai viste non si disegna nulla.

## C. Demolizione completa (105 mm FRAG, il carro gira attorno all'edificio ogni 6 colpi)

| Edificio | Muro | Piani | Colpi | Rimasto sopra 3 m | Esito |
|---|---|---|---|---|---|
| torre 10x10 m | mattoni | 12 | **1** | 0% | crolla tutta con un colpo alla base (99 voxel tolti) |
| ufficio 16x18 m | cemento | 12 | **1** | 0% | crolla tutto con un colpo (70 voxel tolti) |
| chiesa 16x21 m | mattoni | 3 | 30 | 89% | in piedi |
| "yes" 14x14 m | mattoni | 2 | 25 | 97% | in piedi |
| casa 12x13 m | intonaco | 2 | 25 | 94% | in piedi |
| condominio 16x19 m | intonaco | 5 | 30 | 76% | in piedi |
| negozio 16x15 m | cemento | 1 | 25 | 95% | in piedi |
| capannone 28x18 m | metallo | 1 | 25 | 90% | in piedi |

Ogni FRAG del 105 toglie in media 565 voxel (mediana 586, massimo 1620): circa 9 m³, un buco grande. Eppure:

1. **Incoerenza grave fra alti e bassi.** I due edifici da 12 piani crollano per intero col primo colpo. Gli edifici da 1 a 5 piani, dopo 25-30 colpi da quattro lati, sono ancora in piedi al 76-97%: sono gusci bucati che non cedono mai. Il giocatore vede un grattacielo venire giù da un solo colpo e un capannone di lamiera resistere a 25 granate.
2. **Le macerie del crollo sono piramidi a gradini**: creste regolari di mattoni o cemento, alte quasi quanto un edificio basso (`demo-6-fine.png`, `demo-3-fine.png`, `demo-5-fine.png`). Sembrano geometriche, non macerie, e restano così.
3. **Il carro viene messo sul tetto del negozio** (`demo-3-fine.png`) e su un mucchio di macerie della chiesa, sospeso 1,6 m. Conferma il problema 5 della prima serie.
4. **Buchi neri nella nebbia** dentro la zona già vista, sul tetto di un edificio (`demo-0-fine.png`, in alto): rettangoli neri sopra ciò che si vede.
5. La casa "residenziale" (intonaco, che dovrebbe avere il tetto a due falde) appare ancora come un blocco a tetto piatto con merli (`demo-0-fine.png`). Già notato nella prima serie.
6. 5 colpi su 162 non sono scoppiati entro 6 s: il proiettile è uscito dalla mappa o volato via, mirando al centro della parte in piedi.

---

## Elenco dei problemi da sistemare a prove finite

In ordine di gravità per il giocatore (1-6 vengono dalla prima serie, gli altri da questa):

1. **Coassiale**: spara su chi è vicino alla linea e non dove punta il cursore, attraversa i muri e non ha dispersione. In più si ferma a 46 m con i traccianti che si spengono in aria senza avviso. Va rifatta come arma vera, con la gittata visibile.
2. **Crolli incoerenti**: i 12 piani cadono interi al primo colpo, gli edifici bassi non cadono mai. Rivedere la statica (il carico che fa cedere i piani bucati) e la soglia dei grattacieli.
3. **Macerie a piramide a gradini**: il mucchio dopo un crollo deve essere basso e irregolare.
4. **Morti per esplosione sospesi in aria** (0,5-1 m) e relitto del deposito sospeso sul suo cratere: chi muore e i relitti devono ricadere sul suolo scavato.
5. **Nebbia di guerra**: i mezzi e gli edifici si vedono sul nero delle zone mai esplorate, e ci sono buchi neri dentro le zone viste.
6. **Mezzi dell'Orda inerti** finché il carro non è a circa 40 m; predoni attivi poco aggressivi a 60 m; l'r_spg spara su un punto vecchio.
7. **Il proiettile del cannone attraversa l'uomo mirato** e scoppia 2-3 m dietro: l'AP non colpisce mai un uomo. Anche la "frenata" dopo il punto mirato (problema 2 della prima serie).
8. **Il carro su tetti e macerie** quando lo si rimette (F7, spawn_near).
9. **Bilanciamento** (passo D): boss quasi immune al 75, un AP distrugge quasi tutto il resto.
10. **Manca il legno** come muro degli edifici: serve per provare la demolizione del legno.
11. Radio: "Coassiale surriscaldata!" ripetuto 5 volte di fila; da raggruppare.

## Da guardare tu, a occhio

1. **Grattacielo**: con la mappa a 12 piani, un FRAG alla base della torre, e guarda il crollo e la piramide di macerie.
2. **Relitti come riparo**: tira un AP al technical con il relitto della bike sulla linea, e guarda se il colpo si ferma sul relitto.
3. **Morti in aria**: un FRAG su una squadra ferma, poi avvicina la camera ai corpi.
