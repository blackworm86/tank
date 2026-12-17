# Quattro blocchi agganciati ai bordi · 17 dicembre 2026

Il bozzetto del direttore (`design/interfaccia-v01/quattro-blocchi-2026-12-17.png`, `riga-carro-2026-12-17.png`):
carro in alto a sinistra, vista e mappa in alto a destra, radio a metà fra i due, squadre e ordini in basso; formazione
e andatura del carro sulla riga dei moduli (fino a sei). Regole in design/interfaccia-v01.md, «Quattro blocchi».

- `hud-1280x720.png` (16:9): come prima; formazione e andatura ora sulla terza riga, accanto ai moduli.
- `hud-1280x800.png` (16:10): la tela 1280 × 800; le squadre sul bordo in basso, niente fuori schermo.
- `hud-1680x720.png` (21:9): la tela 1680 × 720; vista e mappa sul bordo destro, la linguetta della radio a metà.
- `hud-1024x768.png` (4:3): la tela 1280 × 960; le squadre in basso.
- `trascina-1280x800.png`, `corsa-aids-1280x800.txt`: a 16:10 le prove di clic e trascinamento riescono come a
  16:9 (nuova squadra dal trascinamento, nome scritto, riquadro); esce con 1 per «scheda sul posto, non segue», il
  controllo che falliva già prima.
- Corse: `rustline --config <copia con [window] cambiata> --hud <cartella>` e `--aids <cartella>`.

## La radio si allarga (stesso giorno, la risposta del direttore «Deve allargarsi»)

- `radio-larga-1680x720.png`: a 21:9 la radio va dal blocco del carro a quello della vista; si allungano le sue
  colonne tutte uguali (6-544), angoli e linguetta come disegnati. `hud-1280x720-dopo-radio.png`: a 16:9 come prima.
- Per allungarla i pezzi del disegno riempiono ora esattamente il loro riquadro (Bevy `NodeImageMode::Stretch`; prima
  un pezzo più largo della sua immagine restava della sua misura, centrato).
- Una prima corsa `--aids` a 1680 × 720 si è fermata all'avvio per un errore del motore grafico
  (`opaque_mesh_pipeline`, «group 3, binding 7»), subito dopo il commit c35d3c1b di un'altra sessione (terreno a
  pendii); la stessa corsa ripetuta due volte è andata fino in fondo.
