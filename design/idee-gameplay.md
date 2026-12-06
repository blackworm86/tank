# Idee di gameplay da implementare

Qui il direttore raccoglie le idee di gameplay non ancora fatte. Ogni idea ha:
- la data;
- lo stato: **da fare**, **in corso** o **fatto (commit)**;
- i sistemi che esistono già e da cui partire.

**Le idee qui sono spunti, non progetti finiti.** Prima di scrivere codice, ogni idea si sviluppa con il direttore, una
domanda alla volta: regole, numeri, casi limite, interfaccia. Il risultato va in un documento di design suo. Solo dopo
si implementa, e i numeri vanno nei dati.

## 1. I «?»: mini-eventi negli edifici e in campo aperto

*6 dicembre 2026, da fare.*

- **Dove:** alcuni edifici sono segnati da un «?». Possono averlo anche punti aperti della mappa.
- **Cosa succede quando una squadra o il carro ci arriva:** un mini-evento.
  - **Incontro casuale:** può essere un'**imboscata**, cioè compaiono nemici che attaccano.
  - **Mini-quest a scelta multipla:** testo breve e due-quattro scelte, ciascuna con un costo e una ricompensa.
- **Da decidere:**
  - quanti «?» per settore;
  - quanti sono imboscate e quante mini-quest;
  - se il «?» si vede da lontano o solo con la ricognizione.

**Da cui partire:**
- gli indizi «?» che si sentono via radio (`src/campaign/intel.rs`);
- gli eventi dei siti, che mostrano il costo di ogni opzione prima della scelta (decisione 11 del 5 dicembre);
- gli incontri con i gruppi neutrali (`src/campaign/encounters.rs`);
- le schede degli storylet (`src/campaign/storylets.rs`).

## 2. La composizione della squadra dà bonus

*6 dicembre 2026, da fare.*

I ruoli dentro una squadra danno bonus alle sue azioni. Il giocatore sceglie fra squadre **specializzate** e squadre
**miste**. Esempi del direttore:

| Composizione | Bonus |
|---|---|
| più fucilieri | più efficace negli assalti agli edifici |
| almeno un esploratore | la squadra ignora il raggio della radio |
| almeno un medico | la squadra subisce meno danni |
| *altri da definire* | per esempio: mitragliere e soppressione, anticarro e mezzi, cecchino e vista |

- **Da decidere:**
  - se il bonus cresce col numero di uomini del ruolo o scatta da una soglia;
  - se i bonus si sommano;
  - come la scheda della squadra li mostra.

**Da cui partire:**
- i ruoli e i loro ordini speciali (`design/orders.md`, tabella 3);
- oggi esploratori e cecchini sentono la radio ovunque per conto loro (`in_radio`, `src/systems/infantry.rs`). Il bonus
  la estende a tutta la squadra.

## 3. Evoluzione dei soldati: nuovo mestiere o specializzazione

*6 dicembre 2026, da fare.*

Con l'esperienza un soldato sceglie fra due strade:
- **cambiare mestiere:** diventa un altro ruolo, per esempio da fuciliere a mitragliere o a medico;
- **progredire nel suo mestiere:** salgono le statistiche di quel ruolo.

**Da decidere:**
- come si guadagna l'esperienza;
- quali mestieri si aprono da quale ruolo;
- quanti livelli ha ogni mestiere;
- dove si sceglie: nell'officina, alla Caserma, o subito sul campo.

**Da cui partire:**
- i ruoli dei soldati (`SOLDIER_ROLE`);
- la Caserma dell'officina da campo (`src/presentation/workshop.rs`, `src/campaign/field.rs`).
