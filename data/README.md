# I dati del gioco

Tutti i numeri di Rustline Commander stanno qui (decisione: [ADR-0002](../docs/architecture/adr-0002-game-data-content.md)).
Il codice non contiene numeri di bilanciamento: li legge da questi file.

## Come si cambia un numero

- **Con l'editor:** `python tools/balance/server.py` apre http://127.0.0.1:8790. Fogli per unità, armi, colpi, corazze,
  progressione, mestieri, potenziamenti, fazioni, regole e testi; tabelle calcolate (danno al secondo, colpi per
  abbattere, perforazione); "Salva" riscrive solo le righe cambiate, "Prova" controlla tutto.
- **A mano:** si apre il file TOML e si cambia il valore. Poi `python tools/balance/validate.py`.

## Come si aggiunge

| Cosa | Dove | Serve codice? |
|---|---|---|
| un'unità, un'arma, un colpo, una corazza con capacità che esistono già | una voce nuova `[unit.<id>]` ecc. nel file giusto, più il nome in `locale/it.toml` | no |
| un campo nuovo (un numero che una regola nuova legge) | una riga in `schema/fields.toml`, poi il campo nelle voci | sì, la regola |
| una capacità nuova (`traits = ["..."]`) | il nome nella voce | sì, il comportamento legato a quel nome |
| un'espansione | una cartella `data/<nome>/` con `pack.toml` (`depends = ["base"]`) e solo i file che le servono | no, per i soli dati |

In un'espansione una voce con un nome nuovo si aggiunge; una con un nome che esiste già cambia solo i campi che scrive;
`removed = true` la toglie. Un nome pubblicato non si cambia: per rinominare, una voce nuova con `replaces = "<vecchio>"`.

## Lo stato di ogni voce

`status = "draft"` (abbozzata), `"tested"` (provata in partita), `"balanced"` (bilanciata); `source` dice da dove viene il
numero. Tutto ciò che viene dal prototipo JS è `tested` con `source = "JS @d96207a"`: le voci solo abbozzate vanno segnate
`draft` a mano. Da dove viene ogni numero, e quali il JS calcolava nel codice: [EXTRACTION.md](EXTRACTION.md).
