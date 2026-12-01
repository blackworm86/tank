<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Rustline Commander: spike voxel veri (opzione A)

**Ipotesi.** La mappa di test di Rustline Commander (256 × 256 × 64 m) gira come voxel veri da 25 cm, distruttibili voxel
per voxel e con crolli fisici a blocchi rigidi, a **≥ 60 fps a 1080p** su GTX 1080 Ti / Ryzen 7 5800X / 32 GB, con 50 unità
in campo e la camera RTS. Stack: Rust, Bevy (app ed ECS), renderer voxel wgpu fatto in casa, fisica Rapier con collider voxel (DESIGN.md §5).

**Stato.** In corso, dal 2026-12-01 in parallelo alle meccaniche del gioco JS. Fase attuale: **S0, S1, S2.1, S2.2 e S2.3 fatti**, prossima S2.4
(volo di camera di 60 s su tutta la mappa: il sì/no di S2). Il piano completo, i budget e le fasi sono in [PLAN.md](PLAN.md). Le scelte tecniche
e i passi di S2 e S3 sono in [DESIGN.md](DESIGN.md). Le regole di gioco di riferimento sono in [RULES-REF.md](RULES-REF.md).

## Come si lancia

Serve Rust stable (MSVC) con rustup e i VS Build Tools con il carico C++. Dalla cartella dello spike:

```
cargo run --release                      # la modalità scelta in spike.toml [run] mode
cargo run --release -- altro.toml        # stessi passi con un altro file di parametri
cargo run --release --features tracy     # con il profiler Tracy (collegare la GUI di Tracy)
cargo test --release                     # i test (brickmap, materiali, stesso seme = stesso mondo)
```

Modalità (`[run] mode` in [spike.toml](spike.toml)):
- `voxel` (S2.2-S2.3, attuale): genera la mappa, la carica sulla GPU e la disegna col ray marching, con ombre del
  sole, acqua, camera RTS e un cubo Bevy mezzo interrato. Con le `[[view]]` di `spike.toml` misura ogni vista
  (frame, tempo GPU del passo opaco, VRAM), salva gli screenshot ed esce. Con `measure_frames = 0` la camera è
  libera: WASD o frecce per spostarsi, rotella per lo zoom (35-160 m, inclinazione da 33° a 56°), Q/E o tasto
  destro del mouse per ruotare.
- `worldgen` (S2.1): genera la mappa di test in memoria, stampa brick, memoria e tempi, salva la vista
  dall'alto, poi esce. Nessuna finestra.
- `window` (S0): finestra 1080p con il tempo per frame.

Il renderer: `src/render.rs` carica la brickmap in due texture 3D (griglia e atlante dei brick) e la disegna con un
materiale Bevy sulla scatola del mondo; lo shader è `assets/shaders/voxel.wgsl`. Va lanciato dalla cartella dello spike
(gli asset si cercano in `./assets`).

Tutti i parametri sono in [spike.toml](spike.toml). A fine misura il programma aggiunge una riga a `evidence/perf.tsv`
e salva l'immagine indicata. Le misure valgono solo in `--release`.

## Risultati

| Fase | Esito | Prova |
|---|---|---|
| S0 impianto | SÌ: finestra 1920×1080 senza vsync, 702,7 fps medi, peggiore 2,28 ms, p99 1,83 ms, VRAM +559 MB, RAM 375 MB (scena segnaposto, 2026-12-01) | `evidence/s0-window.png`, `evidence/perf.tsv` |
| S2.1 mondo in memoria | SÌ: 1024×256×1024 voxel, 32.535 brick su 131.072, mondo 36,4 MiB (budget 140), generazione + ricostruzione 165 ms (budget 2 s), RAM di picco 82 MB; 20 edifici + 3 strutture di prova, 11 test verdi (2026-12-01) | `evidence/s2-1-map.png`, `evidence/perf.tsv` |
| S2.2 primo passaggio voxel | SÌ: vista fissa a 1080p, 652 fps medi, peggiore 4,41 ms, p99 2,05 ms; GPU del passo opaco (voxel + cubo) 1,16 ms medi (budget dei raggi primari 3,5 ms); texture voxel 130 MiB, VRAM +515 MB, RAM 527 MB; il cubo Bevy mezzo interrato copre e viene coperto. Scarto da DESIGN.md §3: il passaggio è un materiale Bevy sulla scatola del mondo invece di un triangolo a schermo intero (stesso costo per pixel, molto meno codice); se S2.4 lo smentisce si torna al piano (2026-12-01) | `evidence/s2-2-first-pass.png`, `evidence/perf.tsv` |
| S2.3 camera e luce | SÌ: ombre del sole con un secondo raggio, acqua, camera RTS. Tre viste a 1080p: vicina 348 fps (p99 7,68 ms, GPU 2,29 ms), media 444 fps (p99 2,84 ms, GPU 1,89 ms), lontana 428 fps (p99 2,49 ms, GPU 1,95 ms); budget GPU raggi + ombre 6 ms. La vista vicina ha un p99 alto non spiegato (prima vista dopo il riscaldamento): da guardare in S2.4. L'acqua è un piano trasparente Bevy, più grigia che blu dopo il tonemapping (2026-12-01) | `evidence/s2-3-near.png`, `evidence/s2-3-mid.png`, `evidence/s2-3-far.png`, `evidence/perf.tsv` |

Il verdetto finale andrà in `SPIKE-NOTE.md` (S6).
