# Armi in gioco — tabella completa

Stato al 18 dicembre 2026, dopo la correzione del lanciafiamme e il passo D del piano armi (`production/piano-armi.md`):
25, 75 e 105 mm con i numeri del foglio. I numeri vengono dai dati del gioco
(`data/base/weapons.toml`, `data/base/rounds.toml`, `data/base/rules/tank_weapons.toml`,
`data/base/rules/upgrades.toml`) e sono letti dal codice così come scritti qui. Dove il regolamento
(`design/regolamento.md`) dice altro, vale questa tabella. Il foglio di progetto `design/armi-principali.xlsx`
resta la fonte delle intenzioni; questo file dice cosa c'è oggi.

## 1. Come si migliorano le armi del carro

Le armi del carro non hanno livelli propri. Le migliora il sistema standard **Arma principale**, che ha livelli da 0
a 3 e si compra in officina (tasto K): 50 rottami il livello 1, 100 il 2, 150 il 3.

**Su tutte le armi principali**, per ogni livello L:

| Effetto | Formula | Livello 1 | Livello 2 | Livello 3 |
|---|---|---|---|---|
| Ricarica | × (1 − 0,06 × L) | −6% | −12% | −18% |
| Danno | × (1 + 0,048 × L) | +4,8% | +9,6% | +14,4% |
| Dispersione | × (1 − 0,048 × L) | −4,8% | −9,6% | −14,4% |

La ricarica non scende mai sotto 0,3 s. Railgun, laser, obice, lanciarazzi multiplo e lanciafiamme hanno in più
**effetti propri** a ogni livello, scritti nella tabella del paragrafo 2.

**Effetti degli scafi sulle armi** (abilità uniche, caso 2.1 del regolamento):
- **Carro leggero, Torretta Robotizzata:** il cono di dispersione dell'arma principale si chiude il 25% più in fretta.
- **MBT, Torretta Fortificata:** dopo 2 s da fermo la torretta gira il 30% più in fretta.

## 2. Armi principali del carro

Danno e ricarica sono scritti al **livello 0 → livello 3** dell'Arma principale. La gittata minima è tra
parentesi. La dispersione in movimento moltiplica quella dello scafo. Il peso rallenta il carro rispetto al
cannone 75 mm.

Le gittate del foglio oltre i 40 m sono compresse nella visuale con g = 70 − 30·e^(−(s−40)/115): 100 m → 52,2,
120 → 55, 150 → 58,5, 200 → 62,5, 300 → 67. Fino a 40 m restano uguali; i raggi sul terreno restano veri. È una
decisione del direttore (2026-12-18: «Comprimi le gittate»).

| Arma | Prezzo | Danno (0 → 3) | Ricarica s (0 → 3) | Gittata m | Penetrazione mm | Colpi | Dispersione / in movimento | Peso | Effetti propri dei livelli |
|---|---|---|---|---|---|---|---|---|---|
| **Cannoncino 25 mm** (ac25) | 0 (dotazione APC) | 40 → 45,8 a proiettile | 1,0 → 0,82 | 55 | 35 | 60 (un Colpo a raffica) | 0,25 / ×0,6 | 0 | raffica di 3 ai livelli 0-1, di 5 al 2, di 7 al 3 |
| **Lanciagranate** (gl) | 180 | 90 → 103 a granata | 2,5 → 2,05 | **50,6 / 50,6 / 53,7 / 56,4** (8) | 10 | 40 (4 granate a Colpo; solo FRAG e IN) | 1,3 / ×1,0 | 0,2 | gittata ai livelli 2 e 3 |
| **Cannone 75 mm** (c75) | 280 | 180 → 205,9 | 3,0 → 2,46 | 55 (5) | 90 | 30 | 1,0 / ×0,85 | 0,7 | — |
| **Lanciarazzi** (rl) | 380 | 433,3 → 495,7 | 2,60 → 2,13 | 55 | 180 | 14 | 0,8 / ×1,1 | 0,4 | — |
| **Cannone 105 mm** (c105) | 460 | 300 → 343,2 | 5,0 → 4,10 | 55 | 120 | 20 | 1,15 / ×1,6 | 1,0 | — |
| **Super Gatling 40 mm** (gat40) | 360 | 50 → 57,2 a proiettile | da 2 a 10 colpi al secondo (12,2 al livello 3) | 52 | 45 | 30 (5 proiettili a Colpo) | 0,7 / ×0,9 | 0,6 | — |
| **Doppia canna** (twin) | 480 | 220 → 251,7 a sparo | 7,0 → 5,74 dopo la coppia | 55 | 100 | 24 (2 spari a Colpo) | 1,0 / ×1,0 | 0,9 | — |
| **Caricatore a tamburo** (drum) | 440 | 200 → 228,8 | 6 colpi a 0,5 s, poi 15 → 12,3 | 55 | 100 | 30 | 1,05 / ×1,0 | 0,9 | — |
| **Cannone 120 mm liscio** (c120) | 540 | 380 → 434,7 | 6,0 → 4,92 | 58 | 160 | 18 | 0,9 / ×1,4 | 1,1 | — |
| **Cannone ad alta velocità** (hv) | 560 | 220 → 251,7 | 4,0 → 3,28 | 62 | 140 | 24 | 0,6 / ×1,0 | 0,8 | — |
| **Lanciafiamme** (flamer) | 200 | 200 → 228,8 al secondo | continuo | **30 / 35 / 40 / 45** | — | illimitati (10 s di carburante) | — | 0,3 | +5 m di gittata a ogni livello |
| **Railgun** | 650 | da 150 a 900 con la carica (→ 1029,6 al livello 3) | **4 / 4 / 3,2 / 2,5** | 68 | da 80 a 300 con la carica | illimitati | 0,3 / ×1,0 | 1,2 | L1: carica in 2,25 s invece di 3 · L2 e L3: la ricarica del foglio |
| **Laser** | 520 | 150 → 171,6 al secondo | continuo | 45 | 10 | illimitati | — | 0,6 | L1: si surriscalda in 11,2 s invece di 8 · L2: passa il fumo al 48% invece del 30% · L3: due raggi a 0,7 m, ciascuno al 60% (in tutto 120%) |
| **Arco elettrico** (arc) | 480 | 120 → 137,3 a uomo; ai mezzi nessun danno, spenti 3 s | 5 → 4,1 | 30 | — | illimitati | — | 0,6 | 3 bersagli entro 8 m ai livelli 0-1, 5 entro 16 m al 2, 7 entro 24 m al 3 |
| **Cannone a gas** (gas) | 320 | nessuno: la nube (5 al secondo nel gas) | 5 → 4,1 | 52,2 | — | 20 Colpi della rastrelliera | come la dispersione del carro | 0,5 | — |
| **Obice** (howitzer) | 500 | 500 → 572 | 10 → 6,56 (con il caricatore del livello 1) | 67 (22) | 60 | 12 Colpi della rastrelliera | errore 4 m | 1,4 | L1: ricarica ×0,8 · L2: gittata minima 13,2 m invece di 22 · L3: spara anche dove nessuno vede |
| **Mortaio da torretta** (mortar) | 300 | 250 → 286 | 4,0 → 3,28 | 58,5 (30) | 30 | 24 Colpi della rastrelliera | come la dispersione del carro | 0,5 | — |
| **Lancia-mine** (minelayer) | 340 | 300 → 343 a mina | 12 → 9,84 | 48,8 (8) | 80 (da sotto) | 10 Colpi, 5 mine a Colpo | come la dispersione del carro | 0,6 | campo di 6 m ai livelli 0-1, 9 m al 2, 12 m al 3 |
| **Lanciarazzi multiplo** (mlrs) | 420 | 200 → 228,8 a razzo | un razzo ogni 0,16 s | 58,5 (10) | 40 | 6 a salva | errore 2,5 m a razzo | 0,8 | L1: ricarica della salva 16,25 s invece di 25 · L2: 9 razzi · L3: 12 razzi |
| **Missile filoguidato** (atgm) | 520 | 600 → 686,4 | 12 → 9,84 | 62,5 | 250 | 6 a tappa, suoi | — | 0,5 | — |
| **Missile a ricerca** (seeker) | 600 | 450 → 514,8 | 10 → 8,2 | 61 | 180 | 8 a tappa, suoi | — | 0,5 | aggancio 2,5 s ai livelli 0-1, 2,0 s al 2, 1,5 s al 3; più agile al 2 e al 3 |

### Come funziona ciascuna

- **Cannoncino 25 mm.** Ogni pressione spara una raffica a 0,12 s tra un colpo e l'altro, e consuma un solo Colpo: 3
  proiettili ai livelli 0 e 1 dell'Arma principale, 5 al livello 2, 7 al 3. La raffica segue il cursore, quindi i
  colpi cadono in punti diversi se lo muovi. Il proiettile vola a 225 m/s. È preciso anche in movimento ma perfora
  poco: serve contro fanteria e mezzi leggeri. È la dotazione dell'APC.
- **Lanciagranate.** Un Colpo sono 4 granate a 0,2 s, che seguono il cursore. Tira a parabola alta con una granata
  lenta (30 m/s, gravità ×3): passa sopra muri e ripari. Carica solo FRAG e incendiari: gli altri Colpi della
  rastrelliera diventano FRAG quando lo monti. Ha una gittata minima di 8 m e perfora pochissimo; ai livelli 2 e 3
  la gittata cresce (il foglio: +20 m a livello, compressi nella visuale).
- **Cannone 75 mm.** È il cannone di serie del carro leggero. Se il colpo precedente ha colpito un uomo o un mezzo,
  l'equipaggio ricarica in 1,5 s invece di 3.
- **Cannone 105 mm.** Ha il colpo più pesante e il raggio d'esplosione più largo (3,5 m); vola a 187 m/s. Il colpo AP
  attraversa il primo bersaglio e prosegue a metà danno: un uomo sempre, un mezzo solo se ne perfora la piastra che
  incontra (il fronte di un carro pesante, 160 mm, lo ferma). Il FRAG scava i buchi più grandi, e i piani che restano
  senza appoggio crollano. In movimento è il meno preciso (×1,6).
- **Lanciarazzi.** Spara un razzo a carica cava (HEAT) che perfora più di tutti i cannoni, 180 mm. Ha però solo 14
  colpi e un'esplosione piccola (0,9 m).
- **Super Gatling 40 mm.** Tenendo premuto la cadenza sale da 2 a 10 colpi al secondo in 2 s, e torna giù il doppio
  più in fretta quando lasci. Cinque proiettili consumano un Colpo. Dopo 6 s di fuoco continuo le canne si
  surriscaldano e l'arma si ferma per 4 s; a riposo si raffredda di un secondo al secondo. I livelli dell'Arma
  principale accorciano gli intervalli come la ricarica. Proiettile giallo-bianco sottile, 225 m/s.
- **Doppia canna.** Un Colpo sono due spari a 0,3 s, uno per canna (a 0,22 m a destra e a sinistra della linea),
  poi 7 s di ricarica.
- **Caricatore a tamburo.** Sei colpi a mezzo secondo, poi 15 s per ricaricare il tamburo; il tamburo si svuota anche
  a colpi singoli. Il livello accorcia la ricarica lunga, non i mezzi secondi.
- **Cannone 120 mm liscio.** La penetrazione più alta dei cannoni e il proiettile più veloce dopo l'alta velocità
  (375 m/s, tracciante bianco e lungo). Il rinculo scuote la visuale e la mira si riapre: lo sparo allarga il cerchio
  quattro volte più di un cannone normale, e il cerchio non si richiude per 1 s.
- **Cannone ad alta velocità.** Il proiettile vola a 750 m/s e non cade: va dritto al punto. Esplode poco (calibro
  60 mm, raggio 1 m). Tracciante azzurro sottilissimo.
- **Lanciafiamme.**
  - Finché tieni premuto spara un getto continuo che cade dove punti, fino alla gittata.
  - Brucia chi sta nel getto, largo al più 3 m per lato, anche dietro i ripari. I nostri si bruciano come i nemici.
    La fanteria colpita resta soppressa. Sui mezzi fa poco: il fuoco vale 0,15 sui veicoli.
  - Dove cade, il napalm si spande per 1,5 m. Se insisti sullo stesso punto, le chiazze bruciano 2 s in più a ogni
    getto, fino a 20 s, e diventano fino a 4 volte più grandi di un fuoco normale. Incendia legno, fieno e voxel
    infiammabili.
  - Fa 200 danni al secondo a chi sta nel getto.
  - Il serbatoio dura 10 s di getto. Il carburante torna a 1 s al secondo (pieno in 10 s), dopo 0,8 s di pausa. Se
    lo svuoti, riparte solo quando ne ha recuperato un quarto.
- **Railgun.**
  - Si tiene premuto per caricare: 3 s da fermo (2,25 dal livello 1), 2,3 volte di più in movimento. Si rilascia per
    sparare.
  - Il danno cresce con la carica da 150 a 900, la penetrazione da 80 a 300 mm.
  - Una carica piena si tiene al massimo 2,5 s, poi i condensatori si surriscaldano e la carica si perde.
  - Il colpo colpisce ogni unità sulla linea e buca fino a 7 m di solido; ogni veicolo attraversato consuma 2 m di
    quei 7. Dopo ogni muro o mezzo attraversato il colpo perde il 20%.
  - Ricarica 4 s, 3,2 s al livello 2, 2,5 s al livello 3.
  - Il lampo allerta i predoni entro 70 m.
- **Laser.**
  - È un raggio continuo da 150 danni al secondo; perfora solo 10 mm, quindi contro i mezzi corazzati vale poco.
  - Taglia muri, alberi e teli: 0,3 s per ogni cella. Accende fuochi dove tocca.
  - Il fumo e il fuoco lo attenuano al 30%.
  - Si surriscalda in 8 s di uso continuo e resta bloccato 10 s, finché non è freddo.
- **Arco elettrico.** Un fulmine parte verso il nemico più vicino al mirino, entro 30 m dal carro e 6 m dal mirino, e
  salta da lì al nemico più vicino: 3 bersagli entro 8 m a salto (5 entro 16 m al livello 2, 7 entro 24 m al 3). Agli
  uomini fa 120 danni; i mezzi non si rompono ma restano spenti 3 s, fermi e senza sparare. Ricarica 5 s, nessun
  colpo da comprare.
- **Cannone a gas.** Spara una granata a 37,5 m/s che dove cade apre una nube di 8 m per 20 s. Tab sceglie il
  carico: fumo, che blocca la vista come la cortina di fumo, o gas, che a ogni predone dentro dà 20 di soppressione e
  5 danni al secondo, anche al riparo. I nostri non ne soffrono. Consuma i Colpi della rastrelliera (20).
- **Obice.**
  - Tiro indiretto: il proiettile vola 4 s e cade entro 4 m dal punto scelto, dall'alto (la corazza del tetto).
  - Spara solo da fermo e solo su un punto che il carro o una squadra in contatto radio vede; al livello 3 anche
    dove nessuno vede.
  - Consuma i Colpi della rastrelliera (12); il tipo caricato ne cambia il danno.
  - Dopo ogni colpo lo scafo resta piantato 1,5 s.
  - Ha una gittata minima di 22 m; sui muri vale 1,8 volte.
- **Mortaio da torretta.** Parabola altissima: la cima è a 0,9 volte la distanza, almeno 20 m, e il colpo scende quasi
  dritto dentro cortili, trincee e piazze chiuse. Spara anche in movimento ma solo su un punto visto, mai sotto i 30 m.
  Consuma i Colpi della rastrelliera (24).
- **Lancia-mine.** Lancia un contenitore (25 m/s) che dove cade semina 5 mine nostre: una al centro e quattro in
  cerchio, in un campo di 6 m di raggio (9 m al livello 2, 12 m al livello 3). Le mine sono segnate sul terreno da un
  cerchio ambra. Le fa saltare un mezzo dell'Orda a 2 m o un predone a 0,8 m, mai il nostro carro o i nostri uomini:
  300 danni da sotto (penetrazione 80 mm, contro la pancia del mezzo) e l'esplosione sugli uomini vicini. Consuma i
  Colpi della rastrelliera (10).
- **Lanciarazzi multiplo.**
  - Con Maiusc si segnano fino a 6 punti fermi (9 al livello 2, 12 al 3); al rilascio parte la salva: un razzo per
    segno, uno ogni 0,16 s, su un arco alto, a 200 m/s. I razzi non inseguono chi si muove.
  - Ogni razzo fa 200 danni con un'esplosione di 4 m.
  - La salva si ricarica solo vuota e da fermo, in 25 s (16,25 dal livello 1).
  - Il getto all'indietro colpisce per 33 danni i nostri entro 7 m dietro il carro, solo se il fuoco amico è
    attivo.
- **Missile filoguidato.** Dopo il lancio vola dove punta il mouse, a 2 m da terra, finché non colpisce: un filo
  sottile lo lega al carro. Perfora 250 mm, più della fronte del Boss. Uno alla volta: il prossimo parte quando il
  primo è arrivato, poi la ricarica di 12 s. 6 missili per tappa, suoi, non della rastrelliera.
- **Missile a ricerca.** Si tiene premuto il tasto sinistro con il mirino su un mezzo: dopo 2,5 s (2 al livello 2,
  1,5 al 3) è agganciato e il missile parte da solo. Insegue il mezzo, sale sopra muri e alberi e ridiscende. Al
  livello 2 e 3 vira più stretto. 8 missili per tappa.

## 3. I colpi dei cannoni

Montare un'arma senza Colpi (railgun, laser, arco, lanciafiamme, lanciarazzi multiplo, missili) lascia le
rastrelliere come sono; l'arma successiva che spara Colpi le ritrova intere. I missili sono contati per arma: il
filoguidato e il missile a ricerca tengono ciascuno i suoi fino alla tappa successiva.

Li usano le armi con colpi contati: cannoncino 25 mm, lanciagranate, 75 mm, 105 mm e lanciarazzi. Il tipo si
cambia con Tab o con un clic sulla casella; il cambio costa 0,8 s. Il danno e la penetrazione dell'arma si
moltiplicano per i valori del colpo.

| Colpo | Quota della scorta | Costo (rottami) | Danno | Penetrazione | Danno agli uomini | Esplosivo | A cosa serve |
|---|---|---|---|---|---|---|---|
| **AP** (perforante) | 30% | 7 | ×1,0 | ×1,0 (−10% ogni 100 m, mai sotto il 40%) | ×0,5 | 1% | corazze: scoppia in fondo al buco che apre |
| **HEAT** (casella «HE») | 30% | 7 | ×0,8 | ×0,9 a ogni distanza | ×0,7 | 4% | mezzi lontani |
| **FR** (frammentazione) | 20% | 7 | ×1,0 | ×0,25 | ×1,5 | 15% con schegge | fanteria: raggio largo (circa 7,4 m col 75 mm) |
| **IN** (incendiario) | 20% | 7 | ×0,5 | ×0,2 | ×1,0 | 5% | accende fuochi nel raggio |

- **Scorta piena:** 30 colpi col 75 mm (AP 9, HEAT 9, FR 6, IN 6) e 20 col 105 mm. La rastrelliera extra la moltiplica per 1,5.
- **Danno ai mezzi per tipo di colpo:** AP ×1,4, HEAT ×1,3, esplosivo ×0,6, frammenti ×0,3, fuoco ×0,15.
- **Esplosivo:** è la quota della massa del proiettile che è carica esplosiva. Il proiettile pesa 15 kg × (calibro/100)³.

## 4. Mitragliatrice coassiale del carro

Spara solo mentre tieni premuto il tasto destro; non spara mai da sola. La migliora il sistema standard
**Coassiale** (livelli 0–3, 50 / 100 / 150 rottami).

| Valore | Livello 0 | Livello 1 | Livello 2 | Livello 3 |
|---|---|---|---|---|
| Danno a colpo | 16,7 | 16,7 | 16,7 | 16,7 |
| Tempo tra i colpi | 0,090 s | 0,084 s | 0,078 s | 0,073 s |
| Fuoco continuo prima del blocco | 3,2 s | 5,1 s | 7,0 s | 9,0 s |
| Raffreddamento al secondo | 0,28 | 0,36 | 0,45 | 0,53 |

- **Gittata:** 46 m.
- **Cono:** 15 millesimi di radiante, doppio in movimento, +70% a pieno calore.
- **Raffreddamento:** comincia 0,35 s dopo l'ultimo colpo. Quando si blocca, riparte al 30% di calore.
- **Contro i mezzi:** perfora 4 mm, quindi è quasi inutile.

## 5. Armi dei nostri soldati

Il soldato nasce recluta. Ai gradi più alti spara meglio e più spesso (paragrafo 7).

| Mestiere | Arma | Gittata m | Danno | Tempo tra i colpi s | Precisione | Note |
|---|---|---|---|---|---|---|
| Recluta | fucile leggero | 19,8 | 15 | 1,32 | 0,40 | — |
| Fuciliere | fucile | 22 | 20 | 1,20 | 0,53 | — |
| Esploratore | carabina da ricognizione | 20,9 | 17 | 1,20 | 0,50 | vede a 54 m |
| Mitragliere | mitragliatrice | 25 | 13,3 | 0,16 | 0,30 | arco di tiro 40°, gira a 70°/s; sopprime |
| Cecchino | fucile di precisione | 80 | 150 | 3,4 | 0,85 | sotto i 40 m la precisione cala con la distanza |
| Medico | pistola | 14 | 13,3 | 1,40 | 0,45 | — |
| Geniere, Radiofonista | carabina | 18,7 | 16 | 1,08 | 0,475 | — |
| Anticarro | bazooka | 34 | 316,7 | 8,0 | razzo | esplosione 1,2 m; perfora 90 mm: fianco e retro del carro rottame, non il fronte |

## 6. Armi dei mezzi alleati

| Mezzo | Arma | Gittata m | Danno | Tempo tra i colpi s | Precisione | Note |
|---|---|---|---|---|---|---|
| Jeep | mitragliatrice | 25 | 13,3 | 0,16 | 0,55 | — |
| Semicingolato | mitragliatrice pesante | 27,5 | 21,3 | 0,16 | 0,55 | — |
| Carro leggero alleato | cannone | 38 | 200 | 4,0 | — | esplosione 1,4 m |
| Carro leggero alleato | coassiale | 30 | 16,7 | 0,23 | 0,30 | — |
| Cacciacarri | cannone anticarro (AP) | 55 | 566,7 | 6,0 | — | esplosione 0,6 m |

## 7. I gradi dei soldati

| Grado | Esperienza | Bonus sulle armi e sul soldato |
|---|---|---|
| Recluta, Base | 0, 25 | — |
| Esperto | 55 | mira +10% (al massimo 0,97); tempo tra i colpi −7%; velocità +6%; PV +10% |
| Veterano / Elite | 110 | mira +30%; tempo tra i colpi −21%; velocità +18%; PV +30% |

## 8. Armi dell'Orda

| Chi la porta | Arma | Gittata m | Danno | Tempo tra i colpi s | Precisione | Note |
|---|---|---|---|---|---|---|
| Predone fuciliere | fucile | 20,9 | 20 | 1,40 | 0,37 | — |
| Mitragliere | mitragliatrice | 25 | 13,3 | 0,176 | 0,28 | arco 40°, gira a 70°/s |
| Lanciarazzi | razzo | 24 (min. 12) | 233,3 | 6,0 | razzo | esplosione 1,5 m; perfora 120 mm |
| Cecchino | fucile di precisione | 72 | 74,7 | 4,25 | 0,72 | vede 1,7 volte più lontano |
| Mortaista | mortaio | 44 (min. 8) | 120 | 7,8 | tiro indiretto | esplosione 1,9 m |
| Lanciafiamme | fiamma | 7,5 | 36,7 | 0,30 | cono 0,45 rad | spara anche camminando |
| Marmaglia | pistola | 16 | 12 | 1,60 | 0,32 | — |
| Kamikaze | bomba | 2,4 | 400 | — | — | esplosione 2,3 m; scoppia anche se ucciso, nel 60% dei casi |
| Cane | morso | 1,8 | 30 | 0,90 | — | solo contro gli uomini |
| Moto | molotov | 15 | 86,7 | 3,2 | — | esplosione 1,7 m; incendia |
| Buggy, tecnica, camion | mitragliatrice montata | 27 | 13,3 | 0,192 | 0,30 | — |
| Carro rottame | cannone | 40 | 170 | 5,2 | — | esplosione 1,5 m; perfora 75 mm |
| Semovente | obice | 95 (min. 22) | 233,3 | 9,0 | tiro indiretto | esplosione 2,6 m |
| Carro del Capo | cannone | 48 | 283,3 | 4,5 | — | esplosione 2,3 m; perfora 90 mm |

Le armi della fanteria nemica perforano 4 mm: contro il carro fanno il 5% del danno. Al carro fanno male davvero solo
razzi, kamikaze, molotov e i cannoni dei mezzi.

## 9. Cosa manca o non torna

- **Livelli dei cannoni.** Cannoncino, lanciagranate, 75 mm, 105 mm e lanciarazzi crescono solo con le tre formule
  generali; non hanno effetti propri come le armi pesanti.
- **Ricarica minima di 0,3 s.** Fermava a raffiche il lanciafiamme, che ora non la usa più. Oggi nessun'altra arma
  ne risente.
- **Coassiale e cannoni.** La coassiale fa circa 185 danni al secondo sulla carta, più di quattro squadre di
  fucilieri insieme. Il regolamento la segna come da tarare.
- **Mitragliatrice pesante dell'APC** (37 danni, 0,13 s). È nei dati ma non è collegata: l'APC monta la stessa
  coassiale del leggero.
