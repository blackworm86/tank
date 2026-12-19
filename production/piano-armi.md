# Piano d'implementazione: armi, Colpi e danno

2026-12-10. Il direttore ha detto "proviamo a implementare così, vai avanti". La fonte è `design/armi-principali.xlsx` (fogli ARMI, PARAMETRI, COLPI, SCALA), con le decisioni di `design/carro.md`. Tutti i numeri sono provvisori.

## Passi

Ogni passo si chiude con i test verdi, una prova in gioco e un commit.

| Passo | Contenuto | Fatto quando |
|---|---|---|
| **A. Scala** | Vita e corazze dei bersagli secondo il foglio SCALA: fante 100, veicoli da 250 a 3000. Danni delle armi leggere riscalati, così che i tempi degli scontri restino quelli di oggi | i test di combattimento passano con i numeri nuovi |
| **B. Modello di danno unico** | `armour::strike` semplificato: il valore della faccia è la corazza, senza inclinazione; penetrazione ≥ corazza → perfora (danno pieno), altrimenti danno minimo; angolo molto radente → rimbalzo. Vale anche per il nostro carro: i colpi dell'Orda e le armi leggere passano da lì, e i tre moltiplicatori per lato spariscono. I danni ai moduli sono momentanei; la santabarbara non fa più saltare il carro | un AP contro un carro medio perfora il fianco e non il fronte, per noi come per loro |
| **C. Colpi** | AP, HEAT, FRAG e INC, comuni a tutti i cannoni, con i moltiplicatori del foglio COLPI; il FRAG entra in gioco; Tab li fa girare | i quattro Colpi si sparano e fanno cose diverse |
| **C2. Modello di carica** | Fori, crateri e raggi d'esplosione nascono da una carica in kg e dalla resistenza del materiale (sezione «Modello di carica» sotto); spariscono i moltiplicatori del JS | FRAG > HEAT > AP sui muri, un calibro più grande fa di più, il cemento resiste più dei mattoni |
| **D. Armi base** | 25 mm (raffica di 3), 75 mm (ricarica dimezzata dopo un colpo a segno), 105 mm (l'AP sfonda il primo bersaglio, il FRAG fa crollare i piani), con i parametri del foglio | ognuno dei tre scafi spara la sua arma |
| **E. Altri cannoni** | Super Gatling, 120 liscia, doppia canna, tamburo, alta velocità | — |
| **F. Tiro curvo** | lanciagranate, obice, mortaio, lancia-mine | — |
| **G. Razzi e missili** | lanciarazzi multiplo (designazione con Shift), filoguidato, a ricerca | — |
| **H. Energia, fiamma, gas** | railgun, laser, arco elettrico, lanciafiamme, cannone a gas | — |
| **I. Livelli** | i livelli 2 e 3 dove sono definiti | — |

## Cosa si tocca

Il percorso di oggi, in ordine:

- **Sparo**: `tank_view::read_controls` → `heavy::take_trigger` → `drive_tank` (`gunnery::Gun::try_fire`).
- **Volo**: `fly_shells`, `Shell::fly_past`, `hittable::shell_meets`.
- **Danno ai veicoli**: `hittable::hit_body` → `armour::geom` / `strike`.
- **Danno al nostro carro**: `combat::armour_k`, `own_damage`.
- **Armi pesanti**: `heavy.rs`, che sceglie l'arma confrontando stringhe; passerà a una tabella di dati per arma.
- **Dati**:
  - `data/base/weapons.toml`, `rounds.toml`, `armour.toml`;
  - le regole `damage`, `combat` e `tank_weapons`;
  - `config/game.toml` `[gun]`.

## Rischi

- Molti test descrivono il modello di oggi, per esempio `the_tank_takes_least_on_its_front_and_most_on_its_rear` e i test delle piastre inclinate. Vanno riscritti sulle regole nuove: non si cancellano, si sostituiscono.
- Cambiare la scala (passo A) tocca l'equilibrio della fanteria. L'obiettivo è che i tempi degli scontri restino quelli di oggi; balistica, soppressione e morale nuovi arriveranno dopo.

## Stato (2026-12-10)

- **A. Scala**: fatto (df0a29f). I muri e i crateri prendono la stessa forza di prima.
- **B. Modello unico**: fatto (eddc9f6).
  - Il nostro carro prende i colpi sulle piastre del suo scafo: APC 30/15/10, leggero 60/30/20, pesante 160/90/40.
  - I proiettili fanno solo il graffio (5%).
  - Nessun mezzo esplode più.
- **C. Colpi**: fatto (d079289). Nella rastrelliera ci sono AP, HEAT, FRAG e INC.
  - Da sistemare: la barra in alto mostra solo due lettere, quindi HEAT compare come «HE».
  - Non fatto: l'incendio di 10 s dell'INC usa ancora la durata del fuoco di oggi.
- **C2. Modello di carica**: fatto. Fori e crateri da carica (kg) e integrità del materiale; portata sugli uomini da carica e schegge; onda d'urto sui mezzi vicini. I cannoni del carro hanno il calibro (25, 40, 75, 90, 105 mm). Orda, obice, salve e mine hanno la carica che scava il loro cratere di oggi nella terra; le loro portate sugli uomini restano quelle di prima fino ai passi E-H. `inf_k` del Colpo resta (danno sugli uomini).
- **D. Armi base**: da fare.
  - I numeri del foglio: 25 mm 40×3, pen 35, ricarica 1 s; 75 mm 180, pen 90, ricarica 3 s; 105 mm 300, pen 120, ricarica 5 s; gittata 120 m.
  - Le tre particolarità, che servono codice nuovo:
    - la raffica di 3 del 25 mm;
    - la ricarica di 1,5 s del 75 mm dopo un colpo a segno;
    - l'AP del 105 mm che passa oltre il primo bersaglio a metà danno.
  - Da decidere: la velocità del foglio (750-900 m/s) renderebbe il proiettile invisibile; per ora resta quella di oggi.

## Modello di carica (passo C2)

Il direttore, 2026-12-10: «Vorrei che il modello di danni e raggi delle esplosioni sia coerente con il tipo di proiettile, il tipo di cannone usato e i materiali contro cui vengono sparati; questo deve funzionare con tutte le armi, e facilmente aggiornabile». Prima c'erano sette moltiplicatori del JS tarati ognuno per conto suo (`shell_<id>_ground`, `_bld`, il `blast_k` del Colpo, `struct_he_r`, `combat.blast_k`, `ap_blast_k`, `ap_burst_*`): il FRAG del 105 faceva un buco più piccolo dell'HEAT.

**1. Il cannone dà la massa del proiettile**: massa = `charge_shell_k` (15 kg) × (calibro / 100)³. 25 mm 0,23 kg, 40 mm 0,96 kg, 75 mm 6,3 kg, 105 mm 17,4 kg. Ogni arma che spara Colpi dichiara `calibre_mm` in `weapons.toml`. Danno, penetrazione e ricarica restano quelli dell'arma (foglio ARMI).

**2. Il Colpo dice cosa fa quella massa** (`rounds.toml`): `fill` la parte che è esplosivo, `frag` le schegge (raddoppiano la portata sugli uomini), più il tipo di penetrazione che c'era già.

| Colpo | fill | frag | in breve |
|---|---|---|---|
| AP | 0,01 | 0 | perfora con la penetrazione cinetica e scava un tunnel, quasi nessuna esplosione |
| HEAT | 0,04 | 0 | carica cava: perfora uguale a ogni distanza, esplosione modesta |
| FRAG | 0,15 | 1 | la carica più grande e le schegge: muri, terreno e fanteria |
| INC | 0,05 | 0 | poca esplosione, appicca il fuoco |
| HE (fuori rastrelliera) | 0,15 | 0 | — |

Carica W = massa × fill (kg).

**3. Il materiale dice quanto resiste**: la sua integrità `hp` (terra 6, intonaco e legno 30, mattoni 40, cemento 60, roccia 63) e i millimetri che ferma (`armor_mm`, per i tunnel dell'AP). Nessun numero nuovo.

**4. Una sola legge per i fori** (la legge della radice cubica degli esplosivi): un voxel a d metri prende `charge_a × W / d³`; se supera la sua integrità se ne va, altrimenti si danneggia e i colpi successivi lo finiscono. Il foro in un materiale ha quindi raggio ∛(`charge_a` × W / hp). Con `charge_a` = 24,6, raggi in metri:

| | terra | mattoni | cemento |
|---|---|---|---|
| 105 FRAG | 2,2 | 1,2 | 1,0 |
| 105 HEAT | 1,4 | 0,75 | 0,65 |
| 75 FRAG | 1,6 | 0,85 | 0,7 |
| 25 FRAG | 0,5 | 0,3 | 0,25 |

**5. La stessa carica sugli uomini e sui mezzi**: portata sugli uomini = `charge_men_k` (3,8) × ∛W × (1 + frag); il danno sugli uomini resta quello dell'arma × `damage_k` × `inf_k` del Colpo, e cala con la distanza. Un mezzo colpito in pieno: penetrazione contro la piastra, come al passo B. Un mezzo vicino all'esplosione: l'onda d'urto ha penetrazione `charge_pen_k` (15 mm) × ∛W, quindi rovina jeep e camion e non scalfisce un carro.

**Le altre armi** (obice, salve, razzi, colpi e mine dell'Orda): finché i passi E-H non danno loro una carica vera, la loro carica è quella che scava nella terra il cratere di oggi, W = r³ × 6 / `charge_a`. Così obbediscono già alla legge dei materiali (meno buco nel cemento che nella terra). Le loro portate sugli uomini restano quelle di oggi fino ai loro passi.

**Aggiornare**: un'arma nuova dichiara calibro (o la carica in kg, per razzi, mortai e mine), danno, penetrazione e Colpi; un potenziamento cambia un numero con un senso (testata migliorata: fill × 1,2; camicia preframmentata: frag × 1,5). I test fissano le regole: FRAG > HEAT > AP sui muri, calibro più grande fa di più, cemento più duro dei mattoni, terra più tenera di tutti.

## Passi D-I: tutte le armi del foglio (2026-12-18)

Il direttore, 2026-12-18: «Ricordati di implementare TUTTE le armi del documento, aggiornando quelle già in gioco e facendo attenzione ai diversi livelli di upgrade!». Fonte: i fogli ARMI e PARAMETRI di `design/armi-principali.xlsx`. Le armi già in gioco prendono i numeri del foglio. Resta solo la correzione del lanciafiamme di oggi (50885eac): getto continuo, 30 m + 5 m a livello, pozze che crescono.

### Regole comuni

- **Numeri.** Danno, proiettili per Colpo, penetrazione, raggio, ricarica e scorta vengono dal foglio. Dove il foglio tace (prezzo, peso, dispersione), il valore è una proposta segnata `da tarare` nei dati.
- **Gittate.** Il foglio va da 25 a 300 m, ma la visuale più larga mostra circa 72 m (iterazione 109). Proposta: fino a 40 m la gittata resta quella del foglio; oltre, si comprime nella visuale con g = 70 − 30·e^(−(s−40)/115). Così 80 m diventano 49, 100 → 52, 120 → 55, 150 → 58,5, 180 → 61, 200 → 62,5 e 300 → 67. I raggi sul terreno (mine, nubi, salti dell'arco) restano veri. **Deciso dal direttore il 2026-12-18: «Comprimi le gittate».**
- **Velocità.** Il proiettile vola a 0,25 × la velocità del foglio: 75 mm 800 → 200 m/s, come oggi. L'alta velocità fa 750 m/s, il 120 mm 375, i missili 30-37 e il mortaio 30. Così si vedono tutti, e le differenze restano nella stessa proporzione.
- **Livelli.** Il «Livello 1» del foglio è l'arma come si compra. Il suo livello 2 è il livello 2 dell'Arma principale, il livello 3 è il 3. Le tre formule generali (ricarica, danno, dispersione) valgono sempre. Dove il foglio scrive un livello, vale il foglio; dove lo lascia vuoto, resta l'effetto proprio di oggi. Nei dati ogni numero che cambia col livello è una lista di quattro valori (`lv.<campo> = [l0, l1, l2, l3]`).
- **Colpi.** Un «Colpo» del foglio è una pressione del grilletto e consuma un Colpo della scorta, anche quando spara più proiettili (raffica del 25 mm, doppia canna, granate, Gatling). Ogni arma dichiara quali Colpi carica (`rounds`). Il lanciagranate carica solo FRAG e INC, il cannone a gas solo Fumo e Gas. Obice, mortaio e lancia-mine consumano Colpi della scorta.
- **Montaggio.** Ogni arma si compra in officina (K), si monta sul supporto standard dei tre scafi (`design/pipeline-modelli.md` §4.1) e ha il suo `weapon_tags`. Finché il suo modello non esiste, mostra il c75.

### Le armi, livello per livello

| Passo | Arma (id) | Meccanica | Lv 0-1 | Lv 2 | Lv 3 |
|---|---|---|---|---|---|
| D | 25 mm (`ac25`) | 40 × 3 proiettili, pen 35, ricarica 1 s, 60 Colpi; la raffica segue il cursore | raffica di 3 | raffica di 5 | raffica di 7 |
| D | 75 mm (`c75`) | 180, pen 90, raggio 2,5, ricarica 3 s, 30 Colpi | a segno: la successiva in 1,5 s | = | = |
| D | 105 mm (`c105`) | 300, pen 120, raggio 3,5, ricarica 5 s, 20 Colpi | l'AP passa il primo bersaglio (uomo o mezzo perforato) a metà danno; il FRAG fa crollare i piani | = | = |
| E | Super Gatling 40 mm (`gat40`) | tieni premuto: la cadenza sale da 2 a 10 proiettili al secondo; 5 proiettili consumano un Colpo; dopo 6 s si surriscalda e si ferma per 4 s. 50 danni, pen 45 | — | — | — |
| E | 120 mm liscia (`c120`) | 380, pen 160, ricarica 6 s, 375 m/s; dopo lo sparo la mira si riapre per 1 s e il carro sobbalza | — | — | — |
| E | Doppia canna (`twin`) | 2 colpi a 0,3 s, poi 7 s di ricarica; 220, pen 100 | — | — | — |
| E | Caricatore a tamburo (`drum`) | 6 colpi a 0,5 s, poi 15 s di ricarica; 200, pen 100 | — | — | — |
| E | Alta velocità (`hv`) | 220, pen 140, 750 m/s, nessuna caduta, raggio 1 | — | — | — |
| F | Lanciagranate (`gl`) | 4 granate a Colpo, 90 l'una, raggio 4, ricarica 2,5 s; tiro curvo | gittata 50,6 m | +5 m | +10 m |
| F | Obice (`howitzer`) | 500, raggio 8, ricarica 10 s, 12 Colpi, volo 4 s, da fermo, colpisce la corazza superiore; solo su punti visti | effetti di oggi al lv 1 e 2 | = | senza linea di vista: qualunque punto |
| F | Mortaio da torretta (`mortar`) | parabola altissima, 250, raggio 5, ricarica 4 s, gittata minima 30 m (sotto i 40 m resta uguale), 24 Colpi; colpisce dall'alto, anche in movimento, su un punto visto | — | — | — |
| F | Lancia-mine (`minelayer`) | un Colpo semina 5 mine (300, pen 80, dal basso) in un campo visibile sulla mappa; le mine nostre le fa saltare il nemico; ricarica 12 s, 10 Colpi | raggio 6 m | 9 m | 12 m |
| G | Lanciarazzi multiplo (`mlrs`) | Maiusc + click segna punti fermi; al rilascio partono insieme; 200, raggio 4, ricarica della salva 25 s; niente più razzi guidati | 6 razzi | 9 | 12 |
| G | Missile filoguidato (`atgm`) | dopo il lancio segue il cursore; perfora qualunque corazza; 600, ricarica 12 s, 6 a tappa | — | — | — |
| G | Missile a ricerca (`seeker`) | tieni il cursore sul bersaglio fino all'aggancio; il missile lo insegue e scavalca gli ostacoli; 450, pen 180, ricarica 10 s, 8 a tappa | aggancio 2,5 s | 2,0 s, più agile | 1,5 s, più agile |
| H | Railgun (`railgun`) | si carica da 0 a 3 s: danno da 150 a 900, penetrazione da 80 a 300; −20% per ogni ostacolo attraversato | ricarica 4 s | 3,2 s | 2,5 s |
| H | Laser (`laser`) | 150 al secondo, pen 10, incendia; dopo 8 s di fuoco si blocca e si raffredda per 10 s | effetti di oggi (radiatori, seconda lente, doppio raggio) | = | = |
| H | Arco elettrico (`arc`) | un fulmine al bersaglio più vicino al cursore che salta di nemico in nemico; 120 agli uomini, ai mezzi nessun danno ma si spengono per 3 s; ricarica 5 s, gittata 30 m | 3 bersagli entro 8 m | 5 entro 16 m | 7 entro 24 m |
| H | Lanciafiamme (`flamer`) | 200 al secondo nel getto, 10 s di carburante che torna in 10 s; il resto come oggi | 30 m (35 m al lv 1) | 40 m | 45 m, pozze di napalm come oggi |
| H | Cannone a gas (`gas`) | il colpo apre una nube di 8 m per 20 s: Fumo (blocca la vista come la granata fumogena) o Gas (+20 di soppressione e 5 danni al secondo a chi ci sta dentro); ricarica 5 s, 20 Colpi | — | — | — |

Il passo I non è un passo a parte: ogni arma entra con i suoi livelli e il suo test di livello. Alla fine I controlla la tabella intera in sandbox.

### Modelli ed effetti

- **Modelli nuovi per il supporto standard** (tavole Gemini → Blender MCP, sessione modelli-blender-mcp): `arma_gat40`, `arma_c120`, `arma_twin`, `arma_drum`, `arma_hv`, `arma_mortar`, `arma_minelayer`, `arma_atgm`, `arma_seeker`, `arma_arc`, `arma_gas`. A parte, la mina posata a terra: un oggetto poligonale piccolo.
- **Effetti**, tutti dentro i blocchi del filtro F12. Proiettili come capsule luminose del colore e della lunghezza della loro arma:
  - 25 mm giallo corto; 75 mm arancio; 105 mm arancio largo; Gatling giallo-bianco fitto; 120 mm bianco lungo; alta velocità azzurro sottilissimo; granate e mortaio verde-oliva lenti.
  - Missili e razzi: corpo chiaro e scia di fumo a pennacchi.
  - Railgun: azzurro; laser: rosso.
  - Arco: un fulmine azzurro-bianco spezzato tra i bersagli, con scintille.
  - Gas: nube giallo-verde a pennacchi; fumo grigio.
  - Fuoco, fumo e fiamme sempre a pennacchi (`plumes.rs`). Lampi di bocca di misura diversa per ogni arma.
- **Studio**: un gruppo di passi per le tavole costruttive delle armi nuove, nello stesso formato dei passi 9-19, e un gruppo per le tavole concept degli effetti di tutte le armi, nuove e vecchie.

### Stato

- D, E, F: fatti (452d3122, 308b948d).
- G: fatto (lanciarazzi 6/9/12, filoguidato, a ricerca).
- H: fatto (railgun 150→900 con la carica, laser 150/s, arco elettrico, lanciafiamme 200/s e 10 s, cannone a gas).
- I: fatto. Livelli provati in sandbox (25 mm, lanciagranate, lancia-mine, obice, salva, missile a ricerca, arco) e nei test; effetti nei blocchi F12: traccianti per arma, fulmine dell'arco, nubi di fumo e gas, lampo di bocca per calibro. Foto in production/qa/evidence/armi-d … armi-h.
- Gittate: compresse nella visuale, decisione del direttore del 2026-12-18 («Comprimi le gittate»).
- Resta: i modelli delle armi nuove (sessione modelli-blender-mcp, tavole nello Studio, fasi 8 e 9).

### Effetti delle armi rifatti (dopo l'approvazione degli scafi)

Nodi concordati con la sessione dei modelli (2026-12-19). Sono punti vuoti figli di `GUN` sull'attacco standard:
- `FX.muzzle`, al centro della bocca, con l'asse +Z lungo la canna verso fuori;
- `FX.muzzle.2`, la seconda bocca delle armi a due canne;
- `FX.launch.1…N`, uno per tubo, numerati da sinistra a destra e dall'alto in basso; il modello ha sempre il massimo dei tubi e il gioco ne usa una parte;
- `FX.exhaust`, dietro i tubi;
- `FX.wire`, l'uscita del filo del filoguidato;
- `PILOT`, la fiamma pilota del lanciafiamme;
- `FX.heat`, il radiatore del laser;
- `FX.tail`, in coda ai proiettili poligonali, con l'asse lungo il volo verso dietro.

Il fuoco non si modella mai in poligoni: lo disegnano i pennacchi di `plumes.rs`. Gli effetti seguono le tavole della fase 9 dello Studio (m32-m52), in quest'ordine: lanciafiamme, gas, laser, railgun, missili e razzi, arco, cannoni.

Fatti il 2026-12-19, foto in `production/qa/evidence/armi-fx-1` … `armi-fx-7` (filtro F12 acceso e spento, qualità «bassa»). Finché i modelli non portano i nodi, i punti restano quelli di oggi (bocca fissa davanti alla torretta, radiatore e scarico dietro); la lettura dei nodi `FX.*` subentrerà con i modelli.
1. Lanciafiamme: getto di pennacchi che rotolano, fumo nero in coda, pozze di napalm a terra, terra bruciata sotto i fuochi.
2. Gas: proiettile a capsula verde luminosa con scia verde, scoppio con lampo e scintille verdi, nube giallo-verde bassa con il bordo grigio che deriva; il fumo ha la stessa nube, grigia.
3. Laser: raggio rosso con nucleo bianco, scintille e fumo dove brucia; il radiatore si arroventa scaldandosi e fuma quando si blocca.
4. Railgun: archi blu tra le rotaie durante la carica, bagliore alla bocca, raggio spesso blu-bianco, fori che restano accesi di blu, fumo bianco lungo la linea.
5. Missili e razzi: corpo chiaro col motore acceso, scia che resta, sbuffo bianco al lancio; il filo del filoguidato ondeggia e resta a terra 6 s; anello arancione tratteggiato dell'aggancio; nube bianca al lancio della salva.
6. Arco: lampo alla bocca, scariche ramificate, uomini colpiti che si illuminano, archi che corrono sui mezzi storditi per tutta la durata dello stordimento.
7. Cannoni: bocca con due lingue di fuoco in avanti e un anello di fumo, colpo a capsula luminosa (già c'era), scoppio esplosivo con colonna nera e cratere che fuma qualche secondo.
