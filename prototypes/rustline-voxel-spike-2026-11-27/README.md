<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Rustline Commander: spike voxel veri (opzione A)

**Ipotesi.** La mappa di test di Rustline Commander (256 × 256 × 64 m) gira come voxel veri da 25 cm, distruttibili voxel
per voxel e con crolli fisici a blocchi rigidi, a **≥ 60 fps a 1080p** su GTX 1080 Ti / Ryzen 7 5800X / 32 GB, con 50 unità
in campo e la camera RTS. Stack: Rust, Bevy (app ed ECS), renderer voxel wgpu fatto in casa, fisica voxel propria.

**Stato.** In corso, dal 2026-12-01 in parallelo alle meccaniche del gioco JS. Fase attuale: **S0 e S1 fatti**, prossima S2.1
(mondo in memoria, sessione Opus). Il piano completo, i budget e le fasi sono in [PLAN.md](PLAN.md). Le scelte tecniche
e i passi di S2 e S3 sono in [DESIGN.md](DESIGN.md). Le regole di gioco di riferimento sono in [RULES-REF.md](RULES-REF.md).

## Come si lancia

Serve Rust stable (MSVC) con rustup e i VS Build Tools con il carico C++. Dalla cartella dello spike:

```
cargo run --release                      # finestra 1080p, misura, screenshot, poi esce
cargo run --release -- altro.toml        # stessi passi con un altro file di parametri
cargo run --release --features tracy     # con il profiler Tracy (collegare la GUI di Tracy)
```

Tutti i parametri sono in [spike.toml](spike.toml). A fine misura il programma aggiunge una riga a `evidence/perf.tsv`
e salva lo screenshot indicato. Le misure valgono solo in `--release`.

## Risultati

| Fase | Esito | Prova |
|---|---|---|
| S0 impianto | SÌ: finestra 1920×1080 senza vsync, 702,7 fps medi, peggiore 2,28 ms, p99 1,83 ms, VRAM +559 MB, RAM 375 MB (scena segnaposto, 2026-12-01) | `evidence/s0-window.png`, `evidence/perf.tsv` |

Il verdetto finale andrà in `SPIKE-NOTE.md` (S6).
