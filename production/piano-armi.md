# Piano d'implementazione: armi, Colpi e danno

2026-12-10. Il direttore ha detto "proviamo a implementare così, vai avanti". La fonte è `design/armi-principali.xlsx` (fogli ARMI, PARAMETRI, COLPI, SCALA), con le decisioni di `design/carro.md`. Tutti i numeri sono provvisori.

## Passi

Ogni passo si chiude con i test verdi, una prova in gioco e un commit.

| Passo | Contenuto | Fatto quando |
|---|---|---|
| **A. Scala** | Vita e corazze dei bersagli secondo il foglio SCALA: fante 100, veicoli da 250 a 3000. Danni delle armi leggere riscalati, così che i tempi degli scontri restino quelli di oggi | i test di combattimento passano con i numeri nuovi |
| **B. Modello di danno unico** | `armour::strike` semplificato: il valore della faccia è la corazza, senza inclinazione; penetrazione ≥ corazza → perfora (danno pieno), altrimenti danno minimo; angolo molto radente → rimbalzo. Vale anche per il nostro carro: i colpi dell'Orda e le armi leggere passano da lì, e i tre moltiplicatori per lato spariscono. I danni ai moduli sono momentanei; la santabarbara non fa più saltare il carro | un AP contro un carro medio perfora il fianco e non il fronte, per noi come per loro |
| **C. Colpi** | AP, HEAT, FRAG e INC, comuni a tutti i cannoni, con i moltiplicatori del foglio COLPI; il FRAG entra in gioco; Tab li fa girare | i quattro Colpi si sparano e fanno cose diverse |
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
- **D. Armi base**: da fare.
  - I numeri del foglio: 25 mm 40×3, pen 35, ricarica 1 s; 75 mm 180, pen 90, ricarica 3 s; 105 mm 300, pen 120, ricarica 5 s; gittata 120 m.
  - Le tre particolarità, che servono codice nuovo:
    - la raffica di 3 del 25 mm;
    - la ricarica di 1,5 s del 75 mm dopo un colpo a segno;
    - l'AP del 105 mm che passa oltre il primo bersaglio a metà danno.
  - Da decidere: la velocità del foglio (750-900 m/s) renderebbe il proiettile invisibile; per ora resta quella di oggi.
