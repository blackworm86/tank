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
