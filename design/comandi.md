# Comandi e tasti

Ripartenza dai fondamentali (vedi `loop.md` e `soldati.md`). Qui ci sono solo le decisioni prese con il direttore. I conflitti di oggi sono elencati in `tasti.md` e in `come-funziona-oggi.html`, sezione 7.

## Decisioni

### 1. Due stati, un significato per tasto (2026-12-10)

- **Il gioco ha due stati**:
  - la **guida**, a tempo reale: si muove il carro, si mira, si spara;
  - la **pausa tattica**, a tempo fermo: si danno ordini a squadre e mezzi.
- **Ogni tasto della tastiera ha un solo significato**, in guida come in pausa. In pausa i tasti del carro non hanno effetto, invece di fare un'altra cosa.
- **Solo i tasti del mouse cambiano significato tra i due stati.** Il cursore cambia forma e colore, così si vede sempre cosa farà il clic.

### 2. Lo schema dei tasti (2026-12-10)

Scelto dal direttore (file `comandi-tasti.csv`). I tasti segnati "—" non hanno effetto in quello stato.

**Carro (in guida)**

| Comando | Tasto |
|---|---|
| Avanti / indietro | W / S |
| Ruota lo scafo | A / D |
| Mira (la torretta segue con ritardo) | movimento del mouse |
| Spara l'arma principale | tasto sinistro del mouse |
| Coassiale, finché premuto (mai automatica) | tasto destro del mouse |
| Prossimo Colpo, a ciclo | Tab (non ci sono tasti diretti per i singoli Colpi) |
| Potenziamenti speciali, slot 1-4 (il 4 solo sull'APC) | 1 2 3 4 |
| Abilità dello scafo | nessun tasto: sono passive (vedi `carro.md`) |

**Pausa tattica e squadre**

| Comando | Tasto | Guida | Pausa |
|---|---|---|---|
| Entra / esci dalla pausa tattica | Spazio | ✓ | ✓ |
| Seleziona la squadra 1-4 | F1 F2 F3 F4 | ✓ | ✓ |
| Aggiungi una squadra alla selezione | Shift + clic sinistro | ✓ | ✓ |
| Seleziona una squadra o un mezzo | clic sinistro (serve solo a selezionare) | — | ✓ |
| Ordine secondo il bersaglio: muovi, attacca, entra nell'edificio, sali sul mezzo | clic destro | — | ✓ |
| Ordine con direzione: muovi e guarda, cono di *Sopprimi*, settore di guardia | destro + trascina | — | ✓ |
| Accoda un ordine dopo il precedente | Shift + ordine | — | ✓ |
| Sali / scendi dal carro (squadre selezionate) | Z | ✓ | ✓ |
| Segui il carro, secondo la formazione | X | ✓ | ✓ |
| Comandi speciali della squadra | tasto destro tenuto premuto: si apre il menu contestuale con i comandi disponibili per quel bersaglio | — | ✓ |

**Visuale**

| Comando | Tasto |
|---|---|
| Sposta la visuale (solo in pausa tattica) | W A S D, oppure 8 6 2 4 del tastierino |
| Ruota la visuale | Q / E |
| Zoom | rotella, oppure + / − del tastierino |
| Centra sulla squadra | doppio clic sulla scheda della squadra, oppure doppio tocco del suo tasto F |

In guida la visuale segue sempre il carro; si sposta solo in pausa tattica.

**Schermate**

| Comando | Tasto |
|---|---|
| Mappa della tappa | M |
| Schermata del carro (fuori dal combattimento; lì si cambia anche l'arma principale dal magazzino) | K |
| Annulla / chiudi; se non c'è niente da annullare, menu | Esc |

**Eccezioni volute alla regola "un tasto, un significato"**
- W A S D: in guida muovono il carro, in pausa spostano la visuale.
- Z e X: sono ordini che si danno anche in guida, senza pausa.

Non esiste un ordine "fermati".

**Il tasto destro in pausa** fa cose diverse a seconda del gesto:
- tenuto premuto, senza muovere il mouse: apre il menu contestuale dei comandi speciali;
- premuto e trascinato: traccia un settore, e al rilascio appare un menu con due voci:
  - *Presidia questo settore*: la squadra spara nel cono appena compaiono nemici;
  - *Sopprimi settore*: la squadra spara di continuo con le armi automatiche, per sopprimere chi è nel cono.

**Salire e scendere dai mezzi con il tasto destro:**
- con una squadra selezionata, un clic destro su un mezzo, carro del giocatore compreso, la fa salire;
- se la squadra è già a bordo, un clic destro (o destro e trascina) altrove la fa scendere e la manda in quel punto.
- Z e X restano scorciatoie per il carro, anche in guida.

**In pausa il sinistro seleziona e il destro ordina** (2026-12-10). Tutti gli ordini passano dal tasto destro: clic per l'ordine secondo il bersaglio, tenuto fermo per il menu dei comandi speciali, trascinato per il settore.
