# ADR-0002: I dati del gioco stanno in `data/`, a voci con un nome, in pacchetti che si sommano

## Status

Accepted (2026-12-02, dal direttore sul piano D0-D5: "Approvo e vai fino alla D5 senza fermarti. Dobbiamo passare a
Rust il più in fretta possibile.")

> **Who may move this to `Accepted`: the user, or `technical-director` on the
> user's explicit confirmation. No other agent, and no skill on its own.**

## Date

2026-12-02

## Last Verified

2026-12-02

## Decision Makers

Il direttore (l'utente). Bozza di Claude, dalla sessione del prototipo.

## Summary

Tutti i numeri del gioco (unità, armi, colpi, corazze, mezzi, progressione, mestieri, potenziamenti, fazioni, IA,
economia e le regole generali) stanno in `data/`, in file TOML leggibili a mano. Ogni contenuto è una **voce con un nome
fisso**; le voci si richiamano per nome. Un'espansione è un'altra cartella di dati che si somma alla base senza
toccarla. Uno **schema** dice per ogni campo tipo, unità, minimo, massimo e significato: lo leggono il gioco, che rifiuta
i dati sbagliati, e l'editor web `tools/balance/`. `config/game.toml` resta solo per motore, grafica e prove
automatiche.

## Engine Compatibility

| Campo | Valore |
|---|---|
| Motore | Bevy 0.20.1 (ADR-0001) |
| Dominio | Dati, contenuti, strumenti |
| Rischio di conoscenza | Basso: TOML con `serde` e `toml` 0.9, già in uso |
| Riferimenti consultati | `src/config.rs`, `config/game.toml`, `prototypes/rustline-commander/config.js`, `js/systems/units.js`, `js/armour.js`, `js/systems/jobs.js` |
| Verifica post-cutoff | Il file watcher di Bevy (`file_watcher`) e il collegamento dinamico (`dynamic_linking`) esistono in `bevy-0.20.1/Cargo.toml` del registro |

## Context

Il direttore (2026-12-02): "non c'è un database chiaro, funzionale, che racchiuda tutti i parametri del gioco, che sarebbe
poi più facile sistemare a mano quando inizieremo la parte di bilanciamento", e "il gioco deve essere comunque
espandibile anche dopo che avremo fatto l'uscita ufficiale".

Oggi i numeri stanno in tre posti che non si parlano:
- `prototypes/rustline-commander/config.js`: 1.094 valori in una lista sola, divisi da commenti;
- tabelle dentro il codice JS (unità, nemici, armi con moltiplicatori scritti nel codice, colpi, corazze, mestieri,
  moduli, scafi, dottrine, fazioni, materiali);
- `config/game.toml`: 962 righe per i sistemi già portati, con impostazioni del motore, prove automatiche e
  bilanciamento mescolati, e l'arma dentro il ruolo del soldato.

Il codice Rust è già a strati (nucleo, mondo, sistemi, contenuti, presentazione) e nomina i ruoli quasi solo per dato.
Mancano le tabelle dei contenuti, i pacchetti di espansione e la verifica dei richiami.

## Decision

### 1. La cartella

```
data/
  base/                    il gioco di base: un pacchetto come gli altri
    pack.toml              id, nome, versione, schema, dipendenze
    units.toml             [unit.<id>]     nostri soldati e mezzi, uomini e mezzi dell'Orda
    weapons.toml           [weapon.<id>]   armi di fanteria, dei mezzi, del carro, dell'Orda
    rounds.toml            [round.<id>]    colpi del carro (HE, AP, schegge, incendiari)
    armour.toml            [armour.<id>]   piastre di scafo e torretta per mezzo
    progression.toml       [rank.<n>], [training.<id>], [quality.<n>]
    jobs.toml              [job.<id>]      mestieri dei soldati e livelli
    upgrades.toml          [hull.<id>], [module.<id>], [system.<id>]
    factions.toml          [faction.<id>], [doctrine.<id>]
    rules/<area>.toml      regole generali, a sezioni: [<area>] chiave = valore
    locale/it.toml         i testi del gioco (§7)
  schema/
    fields.toml            per ogni campo: tipo, unità, minimo, massimo, passo, significato
  <espansione>/            gli stessi file, anche solo alcuni
config/game.toml           motore, finestra, grafica, misure, prove automatiche: niente bilanciamento
```

### 2. Le voci

- Ogni voce ha un **nome fisso** (minuscolo, `a_z_0_9`). Un nome pubblicato non si cambia: i salvataggi lo usano. Per
  rinominare si crea una voce nuova con `replaces = "<vecchio>"`.
- I campi hanno l'unità nel nome: `_m` metri, `_s` secondi, `_deg` gradi, `_mm` millimetri, `_mps` metri al secondo,
  `_k` moltiplicatore.
- Ogni voce porta `status` (`draft` abbozzata, `tested` provata in partita, `balanced` bilanciata) e `source` (da dove
  viene il numero: un'iterazione, un documento, un commit). Così si vede subito cosa è solo abbozzato.
- Le voci si richiamano per nome: `unit.r_rifle.weapon = "r_rifle"`, `unit.r_tank.armour = "r_tank"`,
  `job.sniper.unit = "sniper"`.
- I numeri sono espliciti: niente "il fucile della recluta è 0,9 del fucile" nascosto nel codice.

### 3. I pacchetti

- Si caricano in ordine: `base`, poi le espansioni, nell'ordine delle dipendenze (`pack.toml`: `depends`).
- Una voce con un nome nuovo si **aggiunge**. Una voce con un nome che c'è già si **fonde campo per campo**:
  un'espansione può cambiare solo il danno del fucile. `removed = true` toglie una voce.
- Un salvataggio registra i pacchetti e le loro versioni.

### 4. Lo schema e la verifica

- `data/schema/fields.toml` descrive ogni campo (`weapon.range_m`, `rules.combat.suppress_time`, ...): tipo, unità,
  minimo, massimo, passo, significato.
- Al caricamento il gioco controlla: campi sconosciuti, valori fuori dai limiti, richiami a voci che non esistono,
  pacchetti che mancano. L'errore dice file, voce e campo.
- Lo stesso schema guida l'editor: limiti, passi e descrizioni sono gli stessi.

### 5. Nel codice Rust

- Un'unica risorsa `Content` costruita dai pacchetti: mappe `id → definizione` per ogni tipo di voce.
- Il codice cerca le voci per nome solo ai confini (lo scenario, l'officina, l'IA che sceglie un'arma). Le regole
  lavorano su **capacità** dichiarate nei dati (`traits = ["climb", "rocket"]`), non sui nomi: un'unità nuova con
  capacità che esistono è solo dati; una capacità nuova è codice più un nome nello schema.
- In sviluppo i dati si **ricaricano a gioco aperto** quando cambiano. Se i dati nuovi sono sbagliati, resta la versione
  buona e il gioco mostra l'errore.
- `config/game.toml` perde il bilanciamento: `[[role]]`, `[[shell]]`, `[combat]`, `[enemy]`, `[ai]` e le altre sezioni
  di regole passano in `data/` man mano che il porting le tocca.

### 6. L'editor

`tools/balance/`: una pagina web locale servita da un piccolo server Python senza dipendenze.
- Fogli per file e per tipo di voce, ricerca, limiti dallo schema, elenco delle modifiche prima di salvare.
- Salva riscrivendo solo la riga del valore: i commenti restano.
- Tabelle calcolate: danno al secondo, colpi per abbattere ogni bersaglio, probabilità di perforare ogni corazza.
- "Prova" lancia la verifica dei dati (e, quando il Rust la avrà, il test di caricamento).

### 7. L'interfaccia e i testi

- I testi mostrati al giocatore stanno in `data/<pack>/locale/<lingua>.toml`, per chiave; il codice usa la chiave.
- La presentazione legge lo stato del gioco e manda comandi; non cambia le regole. Le disposizioni dell'interfaccia
  (posizioni, dimensioni, colori dei pannelli) stanno in `data/base/rules/ui.toml`. Si applica quando l'HUD e i menu
  vengono portati; da subito per ogni testo nuovo.

### 8. La compilazione

- Nel lavoro di ogni giorno si compila il profilo di sviluppo, con il collegamento dinamico di Bevy e `rust-lld`.
- Il profilo `release` (LTO, una sola unità) serve solo alle misure e alle consegne.

## Alternatives Considered

| Alternativa | Perché no |
|---|---|
| Un database (SQLite) | Non si legge né si confronta in git; i commenti con la fonte si perdono. |
| Un foglio di calcolo | Non si richiama per nome, non si unisce per espansioni, non si verifica al caricamento. |
| Tutto in `config/game.toml` | È la situazione di oggi: un file solo, motore e bilanciamento mescolati, niente pacchetti. |
| Un artefatto online come fonte | Due fonti di verità: i numeri andrebbero ricopiati nel codice a mano. Resta come vista in sola lettura. |

## Consequences

- Bilanciare diventa cambiare un file o una cella dell'editor; con il ricaricamento, senza ricompilare né riavviare.
- Un'espansione è una cartella. Un'unità con capacità esistenti non richiede codice.
- I dati estratti dal JS sono una fotografia al commit `d96207a`; dopo, la fonte è `data/`. Il JS non li legge (è
  congelato e diventerà sola lettura).
- Il Rust deve imparare a leggere `data/` (D3, sessione del porting); finché non lo fa, `config/game.toml` resta la fonte
  per i sistemi già portati e il rapporto di estrazione segnala dove i due non coincidono.

## ADR Dependencies

- Dipende da ADR-0001 (Rust + Bevy, valori in `config/*.toml`): ne sposta il bilanciamento in `data/`.

## GDD Requirements Addressed

- `design/game-brief.md` (modo `minimal`): il gioco si espande per iterazioni e dopo l'uscita.
- `design/armour-model.md` (corazze a piastre per voce), `design/enemy-ai.md` §11 (i valori dell'IA in un posto solo).

## Related

- ADR-0001 (motore e struttura), `production/porting-plan.md`, `design/enemy-ai.md`, `design/armour-model.md`.
- Rapporto di estrazione: `data/EXTRACTION.md`.
