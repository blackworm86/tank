# Scala sempre intera · 19 dicembre 2026

Il direttore: «L'ingrandimento deve essere sempre intero (1×, 2×, 3×…), e lo spazio in più riempito dal layout» e
«io vedo ancora uno spazio vuoto grande a destra dello schermo». Regola in design/interfaccia-v01.md, «Scala sempre
intera»: il più grande intero che fa stare 1280 × 720, contato nei pixel veri dello schermo (anche con lo zoom di
Windows); sotto 1280 × 720 il disegno si rimpicciolisce.

| Finestra | Prima | Dopo | Tela dopo |
|---|---|---|---|
| 1280 × 720 | 1× | 1× | 1280 × 720 |
| 1366 × 768 | 1,07× (pixel diseguali) | 1× | 1366 × 768 |
| 1600 × 900 | 1,25× (pixel diseguali) | 1× | 1600 × 900 |
| 1920 × 1080 | 1,5× (pixel larghi 1 e 2) | 1× | 1920 × 1080 |
| 2560 × 1440 | 2× | 2× | 1280 × 720 |
| 3440 × 1440 | 2× | 2× | 1720 × 720 |

- `prima-hud-*.png`, `dopo-hud-*.png`: la corsa `--hud` (partita di prova) a ogni misura. Controllo pixel per pixel:
  la casella dei rottami a 1920 × 1080, 1366 × 768 e 3440 × 1440 (riportata a 1×) è identica a quella di 1280 × 720;
  a 2× ogni pixel del disegno è un quadrato 2 × 2 (cambia solo il testo, disegnato dal carattere alla misura vera, e
  il mondo dietro gli angoli trasparenti).
- `dopo-partita-settore-*.png`: la corsa `--campaign`, primo settore di una campagna vera: radio allungata fra i due
  blocchi in alto, squadre in basso a sinistra, niente colonne vuote.
- `dopo-schermate-1920x1080.png`: mappa grande, carro (K), officina, caserma, pausa a 1×.
- `prima-massimizzata-1920x1009.png`: prima della modifica, sandbox aperta a 1280 × 720 e poi finestra massimizzata
  (come la apre il direttore su questo PC, schermo 1920 × 1080 al 100 %): i blocchi erano già ai bordi. Lo spazio
  vuoto a destra non si è riprodotto a nessuna misura provata.
- Non toccato: la finestra degli eventi e gli schermi della campagna sono disegnati nei pixel della finestra, non
  sulla tela: a 2× restano grandi la metà dell'interfaccia.

## La radio sempre a schermo (stesso giorno, controllo del coordinamento)

- Nelle foto `--hud` di sopra la radio non c'era: chiusa, dal 15 dicembre spariva alla sola linguetta 12 s dopo
  l'ultimo messaggio, e senza messaggi non compariva mai (`radio_hide_s`, prova di leggibilità del 15). Si vedeva solo
  nelle foto di partita con messaggi (`dopo-partita-settore-*`). In alto fra carro e vista restava un vuoto: lungo la
  fascia a destra del blocco del carro, fino alla linguetta.
- Ora resta sempre, chiusa, con la linguetta ▼ (`radio_hide_s` 0; test `the_closed_radio_always_shows_between_the_top_blocks`,
  visto fallire con la regola vecchia).
- `radio-hud-*.png` (partita di prova, nessun messaggio ancora) e `radio-partita-settore-*.png` (campagna vera) a
  1920 × 1080 (1×) e 2560 × 1440 (2×).
