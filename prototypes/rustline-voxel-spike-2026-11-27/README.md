<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Rustline Commander: spike voxel veri (opzione A)

**Ipotesi.** La mappa di test di Rustline Commander (256 × 256 × 64 m) gira come voxel veri da 25 cm, distruttibili voxel
per voxel e con crolli fisici a blocchi rigidi, a **≥ 60 fps a 1080p** su GTX 1080 Ti / Ryzen 7 5800X / 32 GB, con 50 unità
in campo e la camera RTS. Stack: Rust, Bevy (app ed ECS), renderer voxel wgpu fatto in casa, fisica Rapier con collider voxel (DESIGN.md §5).

**Stato.** In corso, dal 2026-12-01 in parallelo alle meccaniche del gioco JS. Fase attuale: **S0, S1, S2 (S2.1-S2.5) e S3.1 fatti, S2 è SÌ**, prossima S3.2
(tunnel AP e scheggiatura). Il piano completo, i budget e le fasi sono in [PLAN.md](PLAN.md). Le scelte tecniche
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
- `voxel` (S2.2-S3.1, attuale): genera la mappa, la carica sulla GPU e la disegna col ray marching, con ombre del
  sole, acqua, camera RTS e un cubo Bevy mezzo interrato. Da S3.1 il **clic sinistro spara un colpo di cannone**
  dove punta il mouse (sfera HE, `src/damage.rs`); solo le celle e i brick cambiati vanno sulla GPU. Con
  `[shots] enabled = true` spara una serie di colpi da una vista fissa, misura e salva lo screenshot. Con `[flight] enabled = true` la camera segue i
  fotogrammi chiave per `duration_s` secondi, registra ogni frame in `frames_tsv`, scatta gli `[[flight.shot]]` ed
  esce. Altrimenti, con le `[[view]]` di `spike.toml`, misura ogni vista
  (frame, tempo GPU del passo opaco, VRAM), salva gli screenshot ed esce. Con `measure_frames = 0` la camera è
  libera: WASD o frecce per spostarsi, rotella per lo zoom (35-160 m, inclinazione da 33° a 56°), Q/E o tasto
  destro del mouse per ruotare.
- `mesh` (S2.5): genera la mappa e misura la riserva (b) solo su CPU: mesh greedy di tutta la mappa a chunk di
  32³ (quad, triangoli, memoria stimata, ms) e chunk rifatti dopo le esplosioni di `[mesh]`. Nessuna finestra, nulla
  viene disegnato. Il mesher è `src/mesher.rs`.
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
| S2.4 volo di 60 s (sì/no di S2) | **S2 SÌ.** Volo di 60 s sopra tutta la mappa (fiume, città, vista d'insieme a 160 m, gola), ombre e acqua a 1080p: 490 fps medi, p99 2,90 ms, un solo frame sopra 16,6 ms (19,89 ms); GPU del passo opaco 1,68 ms medi, p99 2,47, peggiore 4,04; VRAM +526 MB, RAM 530 MB, avvio 1,26 s. Il log per frame spiega i picchi: quelli sopra 10 ms cadono esattamente sui tre screenshot (16, 32 e 40 s), con la GPU a 1,2-1,8 ms, quindi è la cattura; e nei primi 0,75 s dopo il riscaldamento c'è un transitorio di CPU (49 frame sopra 5 ms, GPU 1,6 ms), che spiega anche il p99 della vista vicina di S2.3. Volo di controllo senza screenshot e con 900 frame di riscaldamento: 498 fps, peggiore 4,54 ms, p99 2,91 ms, 0 frame sopra 16,6 ms, GPU p99 2,54 ms, avvio 1,20 s. Budget di S2 rispettati con ampio margine: frame ≤ 16,6 ms, GPU ≤ 10 ms, VRAM ≤ 3 GB, avvio ≤ 5 s (2026-12-01) | `evidence/s2-4-river.png`, `evidence/s2-4-whole-map.png`, `evidence/s2-4-gorge.png`, `evidence/s2-4-frames.tsv`, `evidence/perf.tsv` |
| S2.5 riserva misurata | Misurata, non serve: mesh greedy a chunk di 32³, solo CPU e un thread. Tutta la mappa dà 252.619 quad = **505.238 triangoli** (2.172 chunk con facce su 8.192, al massimo 1.152 quad in un chunk), circa 13 MiB di mesh a 8 B per vertice; DESIGN.md stimava 2-6 milioni, sono quattro volte meno. Tutta la mappa in 1,23 s; un chunk 0,56 ms medi, p99 0,65 ms. Cinque esplosioni di 2 m (5.888 voxel tolti): 11 chunk rifatti, mediana 0,54 ms, peggiore 0,57 ms, esplosione peggiore 2,07 ms in tutto (tocca fino a 4 chunk). La riserva quindi regge: in S3.3 (budget di 2 ms per frame) andrebbe su più thread (non ho misurato quanto pesa la copia del chunk dalla brickmap rispetto al mesher). Il danno dei voxel non entra nelle mesh (servirebbe un attributo per vertice). 6 test nuovi, 22 in tutto (2026-12-01) | `src/mesher.rs`, `evidence/perf.tsv` |
| S3.1 sfera HE | SÌ: la sfera di `structHurt` (forza 215, raggio 2,1 m × 1,2 = 10,1 voxel, decadimento `(1 − d)²`, bordo irregolare 0,85-1,15, danno accumulato sull'integrità). Test: il cemento perde 4,75 voxel di raggio (atteso 4,8 ± 1), la terra 8,38 (atteso 8,4 ± 1), il letto di roccia non si rompe, il bordo resta incrinato e cede al secondo colpo, la cella svuotata libera il suo brick. Sei colpi dalla vista vicina su mattone, cemento, intonaco e terra: 7.492 voxel toccati, 2.490 tolti. Modifica sul thread principale (sfera + commit + coda) 0,19 ms medi, 0,75 ms nel caso peggiore (il commit, quando una cella torna vuota e si ricalcolano le distanze di salto); caricamento sul thread di rendering 0,16 ms medi, 0,21 ms al peggio, solo le celle e i brick toccati (95 brick in tutto). Budget modifica + caricamento ≤ 2 ms per frame: rispettato per un colpo alla volta, il carico di 20 al secondo è S3.3. 384 fps durante i colpi. Il clic sinistro spara lo stesso colpo, ma non l'ho provato a mano. 7 test nuovi, 29 in tutto (2026-12-01) | `evidence/s3-1-craters.png`, `evidence/perf.tsv` |

Il verdetto finale andrà in `SPIKE-NOTE.md` (S6).
