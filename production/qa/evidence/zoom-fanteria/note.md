# Zoom della fanteria a due stati (17 dicembre 2026)

Richiesta del direttore: l'opzione «Figure con lo zoom» (che faceva crescere le figure fino a 2,34 volte allontanando
la telecamera) diventa una riga delle impostazioni (Esc) con due soli stati.

- **Fanteria: nessuno zoom**: le figure alla taglia di base, la stessa di ieri a opzione spenta (1,3 volte i metri
  veri, regola `world.fig_scale` in `data/base/rules/world.toml`). È lo stato di partenza.
- **Fanteria: unità grandi**: 1,4 volte la taglia di base (1,82 volte i metri veri), fissa a ogni zoom.

Valori in `[aids]` di `config/game.toml`: `fig_big` (stato di partenza) e `fig_big_scale`. Tolte `fig_far`,
`fig_far_max`, `fig_far_steps` e la crescita continua. Cambia solo il disegno: bersagli, coperture e distanze restano
quelle di prima.

## Foto

- `impostazioni.png`: la pausa con la riga nuova (1280 × 720).
- `nessuno-zoom.png`, `unita-grandi.png`: la stessa scena (`--test --seed 7`) alla distanza normale, 1920 × 1080.
- `confronto-ritaglio.png`: i soldati ingranditi, a sinistra nessuno zoom, a destra unità grandi.

Perché 1,4: è la taglia che la vecchia opzione al massimo dava più o meno alla distanza normale (1,7 volte). Provato
anche 1,6 (2,08 volte): si legge meglio ma un uomo arriva a metà del carro. Il valore è in config.

Non verificato: il clic sulla riga in partita (la foto mostra lo stato di partenza; il passaggio a «unità grandi» è
provato avviando il gioco con `fig_big = true`).
