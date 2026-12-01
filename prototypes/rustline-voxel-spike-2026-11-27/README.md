<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Rustline Commander: spike voxel veri (opzione A)

**Ipotesi.** La mappa di test di Rustline Commander (256 × 256 × 64 m) gira come voxel veri da 25 cm, distruttibili voxel
per voxel e con crolli fisici a blocchi rigidi, a **≥ 60 fps a 1080p** su GTX 1080 Ti / Ryzen 7 5800X / 32 GB, con 50 unità
in campo e la camera RTS. Stack: Rust, Bevy (app ed ECS), renderer voxel wgpu fatto in casa, fisica Rapier con collider voxel (DESIGN.md §5).

**Stato.** In corso, dal 2026-12-01 in parallelo alle meccaniche del gioco JS. Fase attuale: **S0, S1, S2 e S3 fatti (S3.4 non è servita), S2 e S3 sono SÌ, S3.6 (fuoco, fumo e
acqua semplice) fatta**, S4 (crolli) **SÌ** (approvato dal direttore il 2026-12-01, con la nota sulla fisica peggiore di un passo: 3,55 ms sotto carico, p99 2,34); **S5 fatto** (2 minuti a carico completo con 50 unità: frame peggiore 8,66 ms, p99 3,53-3,83 ms, 0 sopra 16,6 ms); **S6 fatto: spike CONCLUSO, verdetto SÌ** (il direttore, 2026-12-01: porting completo, strada A di [SPIKE-NOTE.md](SPIKE-NOTE.md)). Il piano completo, i budget e le fasi sono in [PLAN.md](PLAN.md). Le scelte tecniche
e i passi di S2 e S3 sono in [DESIGN.md](DESIGN.md); il risolutore dei crolli e i passi di S4 sono in [S4-SOLVER.md](S4-SOLVER.md). Le regole di gioco di riferimento sono in [RULES-REF.md](RULES-REF.md).

## Come si lancia

Serve Rust stable (MSVC) con rustup e i VS Build Tools con il carico C++. Dalla cartella dello spike:

```
cargo run --release                      # la modalità scelta in spike.toml [run] mode
cargo run --release -- altro.toml        # stessi passi con un altro file di parametri
cargo run --release -- spike.toml big/1024-flight.toml   # S3.5: spike.toml con sopra le sezioni di un altro file
cargo run --release -- spike.toml s36/load-elements.toml # S3.6: la prova di carico con fuoco, fumo e acqua
cargo run --release -- spike.toml s4/cut-wall.toml       # S4.1: la casa di mattoni tagliata, in finestra
cargo run --release -- spike.toml s4/cut-wall.toml s4/bench.toml # S4.1-S4.2: copia, analisi e statica di ogni zona, senza finestra
cargo run --release -- spike.toml s4/bench.toml s4/old-geometry.toml # S4.2: la statica con la geometria di prima
cargo run --release -- spike.toml s4/tower-base.toml     # S4.2: la torre colpita alla base, in finestra
cargo run --release -- spike.toml s4/rain.toml           # S4.4: la pioggia di 256 blocchi disegnati come voxel
cargo run --release -- spike.toml s4/water-tower.toml    # S4.5: la torre dell'acqua senza due gambe si rovescia intera
cargo run --release -- spike.toml s4/s3-again.toml       # S4.5: la prova di carico di S3.3 col commit unico
cargo run --release -- spike.toml s36/load-elements.toml s4/s3-again.toml s4/s36-again.toml # S4.5: quella di S3.6
cargo run --release -- spike.toml s4/water-tower.toml s4/water-tower-break.toml # S4.6: la torre si rovescia, si rompe dove urta, si posa
cargo run --release -- spike.toml s4/brick-house.toml    # S4.6: la casa di mattoni: AP, HE, l'angolo staccato cade, si rompe, si posa
cargo run --release -- spike.toml s4/brick-house.toml s4/brick-house-ap.toml # S4.6: l'AP da solo non fa cadere niente
cargo run --release -- spike.toml s4/tower-base.toml s4/tower-fall.toml # S4.7: la torre di 12 piani crolla con pezzi, rotture e pose
cargo run --release -- spike.toml s4/fire-collapse.toml  # S4.7: il crollo da fuoco della torre dell'acqua
cargo run --release -- spike.toml s36/load-elements.toml s4/load-tower.toml # S4.7: la prova di carico con la torre abbattuta a metà
cargo run --release -- spike.toml s5/units.toml          # S5.1: le 50 unità da sole, 20 s di camera vicina
cargo run --release -- spike.toml s36/load-elements.toml s5/full-load.toml # S5.2: 2 minuti a carico completo
# FRAME_LOG=1 davanti a una prova a colpi stampa ogni frame sopra 16,6 ms con la sua divisione (fisica, pose, fuori dall'Update)
cargo run --release -- spike.toml s4/rain.toml s4/rain-cubes.toml # S4.3-S4.4: la stessa con i cubi di Bevy
cargo run --release -- spike.toml s4/rain.toml s4/rain-bench.toml # S4.3: la stessa senza finestra, la sola fisica
cargo run --release -- spike.toml s4/rain.toml s4/rain-bench.toml s4/rain-voxels.toml # S4.3: con le forme Voxels
cargo run --release --features tracy     # con il profiler Tracy (collegare la GUI di Tracy)
cargo test --release                     # i test (brickmap, materiali, stesso seme = stesso mondo)
```

Modalità (`[run] mode` in [spike.toml](spike.toml)):
- `voxel` (S2.2-S3.1, attuale): genera la mappa, la carica sulla GPU e la disegna col ray marching, con ombre del
  sole, acqua, camera RTS e un cubo Bevy mezzo interrato. Da S3.1 il **clic sinistro spara** dove punta il mouse: tasto 1
  colpo HE, 2 perforante AP, 3 raffica di mitragliatrice pesante (`src/damage.rs`); solo le celle e i brick cambiati
  vanno sulla GPU. Da S3.6 il tasto 4 spara un incendiario (`src/fire.rs`), il tasto 5 un fumogeno (`src/smoke.rs`);
  il fiume è fatto di voxel d'acqua trasparenti che entrano nei crateri sotto il loro livello (`src/water.rs`), i
  fuochi fanno fumo e il vento lo porta. I file in `s36/` si mettono sopra `spike.toml` per le prove di S3.6. Con
  `[shots] enabled = true` spara una serie di colpi da una vista fissa, misura e salva lo screenshot. Con
  `[load] enabled = true` (attuale, S3.3) fa la prova di carico: 20 colpi al secondo a seme fisso con la camera
  che gira, poi una riga in `perf.tsv` e ogni frame in un TSV. I file in `big/` si mettono sopra `spike.toml`
  per le mappe da 512 m e 1024 m (S3.5). Con `[flight] enabled = true` la camera segue i
  fotogrammi chiave per `duration_s` secondi, registra ogni frame in `frames_tsv`, scatta gli `[[flight.shot]]` ed
  esce. Altrimenti, con le `[[view]]` di `spike.toml`, misura ogni vista
  (frame, tempo GPU del passo opaco, VRAM), salva gli screenshot ed esce. Con `measure_frames = 0` la camera è
  libera: WASD o frecce per spostarsi, rotella per lo zoom (35-160 m, inclinazione da 33° a 56°), Q/E o tasto
  destro del mouse per ruotare.
  Da S4.1 (`[collapse]`, `src/collapse.rs`) ogni modifica segna la zona dell'edificio in cui cade; il componente
  che non tocca più il terreno si trova su un thread di lavoro e, per ora, sparisce in polvere con uno sbuffo di
  fumo. Con `[cuts] enabled = true` (file `s4/cut-wall.toml`) taglia una fascia di una zona a script, fa gli
  screenshot prima e dopo e scrive una riga in `perf.tsv`.
- `collapse` (S4.1): genera la mappa e misura il risolutore solo su CPU: copia e analisi di ogni zona (mediana e
  peggiore di 7 giri), controllo che niente sia staccato a riposo, poi i tagli di `[cuts]`. Nessuna finestra.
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
| S3.2 AP e scheggiatura | SÌ: il perforante di `structHurt` (mezzo voxel a passo, 160 passi, forza × 1,6 × quota di penetrazione rimasta, bordo del foro di 5 voxel a 0,6, scoppio finale a 0,3) e la scheggiatura di `structChip` (0,2 m, 6 × morbidezza, i vicini a metà; pesante 1,8 volte più largo e 3 volte più forte). Test: **90 mm contro due voxel di cemento ne attraversano 1,50** e si fermano dentro; un muro di un voxel lascia 30 mm; il vetro cede a 1 proiettile, il legno a 7, il cemento a nessuno di 50; il pesante morde più forte. Scarto dal JS: il percorso si decide prima sui voxel intatti, poi si applica il danno; nel JS il bordo di un voxel può svuotare il successivo prima che il colpo ci arrivi, e i 90 mm passerebbero due voxel di cemento. Nella finestra 4 perforanti (casa di mattoni e torre: 1,5-4,1 voxel di penetrazione, 1.385 voxel tolti) e 4 raffiche da 10 colpi (legno e intonaco cedono, il cemento si segna e basta, il terreno non si scheggia: `soft` 0 in DESIGN.md §9). Modifica 0,07 ms medi, 0,22 ms al peggio; caricamento 0,22 ms al peggio; 386 fps. Il buco del perforante è largo ~0,7 m, piccolo a 35 m di distanza. 3 test nuovi, 32 in tutto (2026-12-01) | `evidence/s3-2-tunnel.png`, `evidence/perf.tsv` |
| S3.3 prova di carico (sì/no di S3) | **S3 SÌ.** 600 colpi in 30 s (20 al secondo, seme 1955, 455 HE e 145 AP) sulla città e sul terreno attorno, ognuno da 40 m di altezza e 40 m di lato, la camera che fa un giro: 336.360 voxel tolti, nessun colpo a vuoto. Modifica sul thread principale nei frame con un colpo 0,27 ms medi, **p99 1,05 ms, peggiore 1,22 ms**; caricamento sul thread di rendering 0,17 ms medi, **p99 0,22, peggiore 0,25 ms** (10.282 brick scritti). Peggiore modifica + peggiore caricamento 1,47 ms: budget di 2 ms per frame rispettato. Frame: 446 fps, p99 2,98 ms, peggiore 4,19 ms, nessuno sopra 16,6 ms; GPU p99 2,58 ms. Brick vivi da 32.540 a 34.116 su 131.072. A 400 fps ogni colpo cade in un frame suo; a 60 fps 20 colpi al secondo sono uno ogni 3 frame, e due colpi nello stesso frame (1,2 ms l'uno al peggio) passerebbero i 2 ms: in quel caso si mette in coda il secondo al frame dopo. S3.4 non serve (2026-12-01) | `evidence/s3-3-after.png`, `evidence/s3-3-frames.tsv`, `evidence/perf.tsv` |
| S3.5 mappe grandi | **Regge fino a 1024 m.** Stesso generatore, densità di edifici uguale (80 e 320), file in `big/`. **512 m:** 116.800 brick (atlante da 262.144), mondo 0,65 s, volo di 60 s a 487 fps, p99 3,46 ms, GPU p99 3,07 ms (peggiore 6,5 ms nella gola), RAM 1,0 GB, avvio 1,7 s; VRAM +526 MB come a 256 m, numero da ricontrollare. **1024 m:** 440.904 brick (atlante da 524.288 = 512 MiB, 544 MiB di texture), mondo 2,5 s + dati GPU 0,2 s, **avvio 3,8 s**, volo a 407 fps, p99 4,77 ms, GPU p99 4,24 ms (peggiore 6,8), VRAM +1.040 MB, RAM 1,9 GB; un solo frame sopra 16,6 ms, lo screenshot. Estratto HE su 1024 m (200 colpi in 10 s): modifica peggiore 1,09 ms + caricamento peggiore 0,28 ms = 1,37 ms, frame peggiore 7,5 ms, brick vivi 441.827 su 524.288. **Primo budget che si rompe:** generazione + caricamento ≤ 2 s di DESIGN.md §2, a 1024 m 2,7 s (l'avvio totale resta sotto i 5 s). Leva: generazione su più thread per zone, poi lo streaming per zone se le mappe crescono ancora. Seconda soglia da tenere d'occhio: la capienza dei brick, all'84 % a 1024 m (82 mila liberi; 200 colpi ne usano ~900); leva: brick più grandi o atlante da 1 milione. Il pathfinding sulle mappe grandi resta fuori dallo spike (PLAN.md) (2026-12-01) | `evidence/s3-5-512-whole.png`, `evidence/s3-5-1024-whole.png`, `evidence/s3-5-1024-load.png`, `evidence/s3-5-*-frames.tsv`, `evidence/perf.tsv` |
| S3.6 fuoco, fumo e acqua | **SÌ, dentro tutti i budget.** Fuoco, acqua e fumo insieme: peggiore 1,12 ms di CPU (budget 1,5). Fumo che riempie lo schermo: +0,27 ms di GPU in media, +0,44 al p99 (budget 1,5). 402,8 fps, 0 frame sopra 16,6 ms. Il budget di S3 resta al limite con gli elementi accesi (1,98 e 2,33 ms in due giri, contro 2). Dettagli e limiti sotto la tabella (2026-12-01) | `evidence/s3-6-after.png`, `evidence/s3-6-close.png`, `evidence/s3-6-close-no-smoke.png`, `evidence/s3-6-no-smoke.png`, `evidence/s3-6-*frames.tsv`, `evidence/perf.tsv` |
| S4.1 zone e pezzi staccati | **SÌ.** Zone degli edifici (23, una colonna in una zona sola) e zone-macerie a piastrelle da 8 m (per ora solo nei test); segni di rimozione, danno e aggiunta registrati da `VoxelWorld::set`; copia densa con bordo; riempimento dagli ancoraggi sul pool asincrono, al più 2 analisi insieme e 2 copie per frame; il risultato si butta solo se nel frattempo c'è stata un'aggiunta. **Senza finestra, un thread, mediana di 7:** torre 266 mila celle, 70.400 pieni, copia 0,12 ms (peggiore 0,19), analisi 1,08 ms (peggiore 1,14); casa 62.832 celle, 16.762 pieni, copia 0,06, analisi 0,28; torre dell'acqua 0,03 e 0,09; edificio più grande (n. 10, 58.580 pieni) copia 0,13, analisi 0,88. Budget del §3-§4: copia ≤ 0,5 ms per 2 copie, analisi ≤ 4 ms: rispettati. Niente staccato a riposo in nessuna delle 23 strutture. **In finestra:** i muri del piano terra della casa tagliati da una fascia a 1,0-1,5 m (520 voxel): il piano di sopra e il tetto, 11.882 voxel, trovati staccati e messi in polvere 3 ms dopo il taglio (un'analisi, copia 0,03 ms, analisi 0,27 ms, applicazione + commit 1,56 ms); 405 fps, p99 3,67 ms, peggiore 8,92 ms, 0 frame sopra 16,6 ms. 13 test nuovi, 56 in tutto (2026-12-01) | `evidence/s4-1-before.png`, `evidence/s4-1-after.png`, `evidence/perf.tsv` |
| S4.2 statica | **SÌ, con la geometria del generatore corretta.** L'idea di `staticsFail` (retto, carichi, sezioni, piastre, ribaltamento, voxel incrinati, voxel appesi) sulla copia di S4.1, fino a 3 giri per analisi con un nuovo riempimento dopo ogni giro, scricchiolio di 0,7 s × (0,5-1,5) con la polvere prima di cedere (`src/statics.rs`). **Utilizzo a riposo** (sopra 1 cede): con la geometria di prima stavano in piedi 16 strutture su 23 (torre 1,10 di carico, 10.640 voxel che cedono; edifici 1, 10 e 18 con i solai oltre lo sbalzo, momento 1,10-1,17, crollo quasi intero; edifici 11, 15 e 16 con pilastrini accanto alla porta schiacciati); dopo la correzione **23 su 23**: torre 0,68, casa 0,88 (sbalzo del tetto), torre dell'acqua 0,71, il peggiore degli edifici 0,80. **Tempi senza finestra, un thread:** giro di statica sulla torre 3,48 ms (peggiore 3,52; budget 8), analisi completa 5,0 ms; peggiore di tutte le zone 3,5 ms per giro. **Torre colpita alla base** (9 colpi HE nei tre pilastri del lato sud): scricchiola dopo il primo colpo (104 voxel stanno per cedere), cede dopo 1,03 s (951 voxel per la statica, poi tutta la parte alta rimasta senza appoggio: 106.182 voxel in polvere); giro di statica in finestra medio 3,26 ms, peggiore 4,22; 315 fps, p99 3,78 ms, **peggiore 26,5 ms, 2 frame sopra 16,6** (vedi sotto). Casa tagliata come in S4.1, con la statica: 11.892 voxel. 9 test nuovi, 65 in tutto (2026-12-01) | `evidence/s4-2-before.png`, `evidence/s4-2-creak.png`, `evidence/s4-2-after.png`, `evidence/perf.tsv` |
| S4.3 Rapier e piastrelle | **SÌ per Rapier, con le piastrelle a scatole.** `bevy_rapier3d =0.37.0` (rapier3d 0.36.1, `parallel` acceso), passo fisso a 60 Hz fatto dallo spike, al più 2 per frame, CCD morbido, sonno a 0,4 m/s e 0,5 rad/s per 0,5 s (`src/physics.rs`). Il mondo diventa fisica solo dove passa un pezzo sveglio: piastrelle da 8 m copiate sul thread principale (≤ 0,17 ms per frame) e fatte sul thread di lavoro (0,16-0,20 ms l'una), le più urgenti prima, buttate dopo 2 s senza pezzi vicini; una piastrella tutta d'aria non costa niente. **Pioggia di 256 blocchi** da 2-16 voxel per lato su 48 × 48 m di città intorno alla torre: 254 svegli al picco, **fisica 0,74 ms per frame con almeno 200 svegli (p99 1,04, peggiore 1,06)** in finestra, 0,51 ms senza finestra; nessun blocco sotto la mappa, tutti addormentati; 434 fps, p99 2,77 ms, peggiore 18,1 ms (1 frame sopra 16,6). **Con le forme `Voxels` di parry, la scelta del progetto, la stessa pioggia costa 2,95 ms (p99 7,2, peggiore 12,5)**: per questo le piastrelle sono composti di scatole greedy (20 in media), con un filtro dei contatti fantasma sulle giunture. Tetto delle piastrelle vive portato da 128 a 256 (ne servono fino a 163 insieme). 5 test nuovi, 70 in tutto (2026-12-01) | `evidence/s4-3-rain.png`, `evidence/s4-3-after.png`, `evidence/perf.tsv` |
| S4.4 disegno dei pezzi | **SÌ.** Ogni pezzo ha il suo volume (materiale, danno) in un atlante 3D `Rg8Uint` 256³ (32 MiB: 16 posti da 64³, 256 da 32³, 1.024 da 16³) ed è disegnato su una scatola grande quanto il volume: il fragment shader `fragment_piece` porta il raggio nel volume con la trasformazione del pezzo (una tabella di 5 texel a posto, riscritta ogni frame), fa il DDA sui voxel, scrive colore e profondità, scarta ciò che non colpisce; il pezzo riceve l'ombra del mondo e la nebbia. **Pioggia di 256 blocchi disegnati come voxel** (con qualche voxel scheggiato e incrinato): passo opaco della GPU 2,17 ms prima dei blocchi, 2,43 ms di media con i blocchi (p99 3,10, peggiore 3,74): **i pezzi costano 0,25 ms in media** (budget 1,0, DESIGN.md §3); con i cubi di Bevy lo stesso passo resta a 2,11. Volumi caricati sul thread di rendering: 381 KiB in tutto, al più 0,15 ms per frame con la tabella (tetto 1 MiB). 360 fps, p99 3,67 ms, peggiore 4,47 ms, 0 frame sopra 16,6. 1 test nuovo, 71 in tutto (2026-12-01) | `evidence/s4-4-rain.png`, `evidence/s4-4-after.png`, `evidence/perf.tsv` |
| S4.5 nascita | **SÌ.** Un componente staccato di almeno 4 voxel non è più polvere. Il thread di lavoro che l'ha trovato ne scrive la ricetta: tagliato su una griglia da 64 voxel (origine a caso) se un lato è più lungo, i pezzi dal basso in alto, ciascuno con le sue scatole greedy e il suo peso. Il thread principale lo fa nascere: copia materiale e danno dei voxel che esistono ancora nel volume del pezzo, li toglie dal mondo, crea il corpo Rapier con le scatole e la massa dei voxel (P × 37,5 kg). Le modifiche al mondo del frame hanno un tetto unico di 4 ms e un solo commit alla fine; `commit()` è corretto come nel §10. **Torre dell'acqua:** con una gamba tolta da 0,5 a 3,0 m regge (scricchiola, 11 voxel); tolta anche la seconda dello stesso lato, la statica fa cedere 72 voxel e il resto, 2.488 voxel (volume 20 × 54 × 20, 30 scatole a un quarto di risoluzione, 35 t), **nasce come un pezzo solo in 0,08-0,11 ms e si rovescia intero**: in 4 s arriva a 90°, coricato, e si addormenta (cinque giri su cinque). Modifiche del frame peggiori 1,96 ms (commit + coda 1,85) su 4 di tetto. 405 fps, p99 3,48 ms, peggiore 4,59 ms, 0 frame sopra 16,6. **S3.3 e S3.6 rifatte non peggiorano**, a confronto alla pari con la versione di S4.4 sulla stessa mappa, due giri a testa (sotto). 6 test nuovi, 77 in tutto (2026-12-01) | `evidence/s4-5-before.png`, `evidence/s4-5-creak.png`, `evidence/s4-5-fall.png`, `evidence/s4-5-after.png`, `evidence/s4-5-s3-*-frames.tsv`, `evidence/perf.tsv` |
| S4.6 urto, rottura e posa | **SÌ, con una nota per il direttore.** Un pezzo nato dal mondo urta quando la velocità del suo punto di contatto più profondo salta di almeno 3 m/s in un passo. Si rompe solo vicino al punto: blocchi di lato 10 × √(7/v) voxel (2-16, doppio per il legno), quelli entro 0,5 s × v (almeno 2 m), al più 32; il 15 % dei voxel delle crepe e i blocchi sotto 5 voxel diventano macerie, versate a cumulo; il resto resta un pezzo. Un pezzo di almeno 32 voxel sopra 4 m/s scava un cratere (la sfera di S3.1, raggio fino a 2,5 m). Quando dorme, o è sveglio da 8 s, il pezzo diventa fisso e si posa nel mondo a fette (100 mila campioni a frame), ed esce quando le piastrelle rifatte dopo la posa lo reggono (seconda regola di passaggio); un pezzo sotto 32 voxel si versa come macerie. Regolatore e tetti fatti, mai scattati in queste prove. **Torre dell'acqua:** si rovescia, telaio e cisterna urtano a 7-11 m/s: 10 rotture (8 blocchi), 6 crateri, 6 pose (2.797 voxel scritti), 14 pezzetti versati; l'ultimo pezzo posato 1,7 s dopo l'ultimo urto, nessun voxel sospeso, 93,9 % dei voxel conservato. 404 fps, p99 3,36 ms, peggiore 4,07 ms. **Casa di mattoni:** l'AP da solo non fa cedere niente (un'analisi, 0 cedimenti). L'HE sull'angolo toglie 416 voxel e scricchiola (12 voxel), ma **l'angolo non cade, né con un colpo né con sette**: con le regole del JS un voxel non retto con un voxel sopra resta appeso, e il solaio di travi arriva retto a 4 m (sotto, per il direttore). Con l'angolo staccato da un taglio a L, il primo piano e il tetto dell'angolo (2.234 voxel, 52 t) cadono di un piano a 9 m/s, scavano il pavimento, si rompono in 2 blocchi più il resto e si posano: 79,9 % dei voxel al loro posto, 96,4 % conservato, 0 sospesi, nessun pezzo vivo dopo 1,9 s. 383 fps, peggiore 4,50 ms. Urti, rotture e pose costano al thread principale 0,58 ms al peggio in un frame; le modifiche del frame restano sotto il tetto (al peggio 1,94 e 2,00 ms su 4), la fisica al peggio 1,07 ms. 11 test nuovi, 88 in tutto (2026-12-01) | `evidence/s4-6-tower-before.png`, `evidence/s4-6-tower-fall.png`, `evidence/s4-6-tower-after.png`, `evidence/s4-6-house-before.png`, `evidence/s4-6-house-fall.png`, `evidence/s4-6-house-after.png`, `evidence/s4-6-house-ap.png`, `evidence/perf.tsv` |
| S4.7 misura | **Da decidere: tre criteri fuori.** Misurata su una macchina condivisa con altre sessioni (CPU al 22-70 % prima delle prove). **Torre di 12 piani:** nove HE nei pilastri del lato sud; scricchiola, la parte alta (due pezzi da 48 mila voxel) si schiaccia sul piano terra e si rompe urto dopo urto. Controlli tutti sì: 0 voxel sospesi, 97,3 % conservato, 0 pezzi vivi alla fine, ultima posa 4,8 s dopo l'ultimo urto. 270 fps, p99 7,5 ms; **picco 120 pezzi svegli (criterio 200)**; **fisica peggiore 5,28 ms (p99 2,40, criterio 3,0)**; **modifiche del frame peggiori 6,38 ms, 25 frame sopra il tetto di 4,0 (commit + coda 5,0 ms)**. **Crollo da fuoco:** un incendiario per gamba dei due piedi del lato ovest; la torre dell'acqua cade intera **6,9 s dopo l'accensione** (7,1 nel giro prima); controlli sì (92,1 %). Un incendiario solo brucia 173 voxel e si spegne: la torre regge su tre gambe, come deve. **Prova di carico** (S3.3 con fuoco, fumo e acqua, crolli e pezzi accesi, la torre abbattuta a metà): 260 e 266 fps, p99 9,7 e 8,7 ms; **fisica peggiore 2,76 ms (sì)**; **modifiche peggiori 12,8 ms, 76 frame sopra il tetto (commit + coda 8,7)**; picco 54 svegli (171 in un giro a macchina carica). I frame sopra 16,6 ms (6-15 a prova) sono fuori dall'Update dello spike (25-27 ms su 40, i miei sistemi 1-3 ms): macchina. Tre difetti trovati e corretti (sotto). 2 test nuovi, 90 in tutto (2026-12-01) | `evidence/s4-7-tower-*.png`, `evidence/s4-7-fire-*.png`, `evidence/s4-7-load-*.png`, `evidence/s4-7-load-frames.tsv`, `evidence/perf.tsv` |
| S4.8 leve | **S4 SÌ, approvato dal direttore (2026-12-01) con la nota sulla fisica.** Pezzi e modifiche rientrano; la fisica al peggio no, per poco. Le leve del §13, più tre difetti trovati per strada. **Torre di 12 piani** (CPU al 68 % per altre sessioni): **picco 257 pezzi svegli** (120 in S4.7), 144 nascite (il più grande 10.288 voxel, era 48.896), 272 fps, peggiore 12,1 ms, **0 frame sopra 16,6**; modifiche del frame peggiori 4,36 ms (1 frame sopra il tetto su 465; erano 25 a 6,4 ms); fisica p99 3,01, peggiore 6,30 ms; controlli tutti sì (95,9 %). **Prova di carico** (CPU al 24 %): **0 frame sopra 16,6** nella riga dei colpi (2 in quella del carico), **modifiche peggiori 3,56 ms (sì; erano 12,8)**, **picco 258 svegli (sì)**, **fisica p99 2,34, peggiore 3,55 ms (8 passi sopra 3 ms)**. **Crollo da fuoco:** 6,6 s dall'accensione, la torre dell'acqua cade intera (2.540 voxel), tutto nel budget. **Torre dell'acqua di S4.6 rifatta:** intera (2.488 voxel), 98,9 % conservato. I passi lenti rimasti sono tempo di Rapier fuori da collisione e risolutore (un passo da 6 ms con 47 svegli ne spende 0,5 in collisione): i thread di `parallel` contesi con le altre sessioni. 1 test nuovo, 91 in tutto (2026-12-01) | `evidence/s4-8-tower-*.png`, `evidence/s4-8-fire-*.png`, `evidence/s4-8-load-*.png`, `evidence/s4-8-load-frames.tsv`, `evidence/perf.tsv` |
| S5.1 unità | **SÌ.** 50 unità (10 carri, 40 soldati) come mesh Bevy disegnate dopo il passo voxel. Camminano verso punti a caso dell'area seguendo la mappa delle altezze (7 e 4,2 m/s, `tank_speed` e `inf_speed` del JS) e girano dove il terreno sale di più di 1 m in un passo; ognuna ha un'ombra analitica (un disco scuro spinto via dal sole). Un pezzo che scende a più di 1 m/s e le arriva addosso la ferisce una volta: `collapse_dmg` 80 a metro cubo del pezzo, `inf_hp` 30, `tank_hp` 300 (il JS); a zero è un relitto scuro e fermo, il soldato si corica. Da sole, 20 s con la camera vicina: 456 fps, peggiore 5,06 ms; **0,005 ms a frame sul thread principale (peggiore 0,069; budget 0,5)**. 3 test nuovi, 94 in tutto (2026-12-01) | `evidence/s5-1-units.png`, `evidence/s5-1-frames.tsv`, `evidence/perf.tsv` |
| S5.2 carico completo | **S5 SÌ.** 2 minuti di tutto insieme: 2.400 colpi (20 al secondo, HE e AP) sulla città e sul terreno, 860 mila voxel tolti; fuoco, fumo e acqua (due incendiari, due fumogeni, il colpo sulla riva); crolli e pezzi accesi, la torre di 12 piani abbattuta a 30 s; le 50 unità in marcia; la camera in orbita. **Frame peggiore 8,66 ms, p99 3,53 ms (riga del carico, 43.925 frame) e 3,83 ms (riga dei colpi, dalla torre in poi); 0 frame sopra 16,6 ms**; 366 fps. Modifiche del frame al peggio 3,04 ms (tetto 4,0), modifica nei frame con colpi p99 1,12 ms, caricamento sul thread di rendering p99 0,30 ms; fisica p99 1,88 ms (un passo a 6,1 ms), picco 182 svegli; unità 0,005 ms a frame; 6 unità schiacciate da pezzi. Fuoco, fumo e acqua insieme p99 0,80 ms, peggiore 2,70 (il budget di S3.6, 1,5 ms, si sfora in un frame di fumo). Tolti dalle due righe 20 frame dell'impalcatura di misura: gli screenshot e la chiusura della riga dei colpi, che chiama `nvidia-smi` per la VRAM (41 ms, misurati). Macchina quieta (CPU al 3-8 %) (2026-12-01) | `evidence/s5-2-fall.png`, `evidence/s5-2-after.png`, `evidence/s5-2-frames.tsv`, `evidence/perf.tsv` |

### S5 in dettaglio

- **Le unità** (`src/units.rs`, `[units]` in `spike.toml`, accese da `s5/*.toml`). Niente fisica e niente ricerca del
  percorso: puntano dritte a un punto a caso dell'area della prova e ne scelgono un altro dove la mappa delle altezze sale
  di più di 1 m in un passo (un muro, un edificio; la mappa è la cima della colonna). Con i crateri della prova girano
  molto (12-35 mila svolte in 2 minuti): è il posto dove andrà il pathfinding vero, che lo spike non progetta (PLAN.md).
  Il danno dei pezzi in caduta è la regola del JS (`collapse_dmg` a metro cubo, una volta per pezzo e unità).
- **La prova** (`s5/full-load.toml` sopra `s36/load-elements.toml`): la prova di carico di S3.3 portata a 120 s, con gli
  eventi di S3.6, la torre di S4 e le unità. Due righe: quella del carico (tutti i frame dei 2 minuti, con il file per
  frame `evidence/s5-2-frames.tsv`) e quella dei colpi (dalla torre in poi, con fisica, pezzi, modifiche).
- **L'impalcatura di misura.** Il primo giro dava un frame da 41-52 ms nella riga del carico. `FRAME_LOG=1` ora stampa
  anche il frame prima di quello lento (il delta di un frame è quasi tutto il frame prima): era la chiusura della riga
  dei colpi, che chiama `nvidia-smi` (41,1 ms misurati), più gli screenshot intermedi. Sono tolti dalla riga del carico
  come la riga dei colpi già faceva con gli screenshot (20 frame su 43.945, scritti nella riga). Anche l'uscita è
  corretta: i colpi aspettano che la prova di carico abbia salvato il suo ultimo screenshot.
- **Lacune dichiarate (per `SPIKE-NOTE.md`).** Il fumo non copre le unità (si vede nello screenshot della caduta: il
  fumo è nel passo voxel, le unità sono disegnate dopo). Le unità e i pezzi non fanno ombra sul mondo voxel (le unità
  hanno il loro disco). Nessuna animazione, nessun pathfinding, nessuna IA: le unità costano quanto 50 mesh che si
  muovono, non quanto il gioco.

### S4.8 in dettaglio

- **Le leve.**
  1. *Pezzi grandi spezzati alla nascita* (§13, "tetto a 32 voxel per lato"): un componente di più di `big_voxels` =
     8.192 voxel è tagliato sulla griglia di `big_side` = 32 invece che di 64 (`collapse.rs`, `recipes`). La cima
     della torre nasce in una trentina di pezzi invece che in due da 48 mila voxel: più pezzi svegli (120 → 257),
     meno scatole a pezzo, pose più piccole. La torre dell'acqua (2.500) e l'angolo della casa (2.200) restano interi,
     come vuole il §11 (con `max_side` a 32 per tutti la torre dell'acqua si sarebbe spezzata in due).
  2. *Posa a fette più piccole:* `set_down_samples` da 100 mila a 40 mila campioni a frame (una fetta da 100 mila
     costava fino a 3,3 ms, non 1).
  3. *Il ricalcolo delle distanze di salto rimandato:* il commit ricalcolava due scatole in coda (29³ celle, circa
     1,5 ms l'una) anche quando il frame aveva toccato una cella sola: commit da 3-4,7 ms. Ora una a commit, e nessuna
     quando il commit ha già preso 1 ms (le celle svuotate restano sicure a distanza 1). Commit + coda peggiore da 5,8 a
     2,9-3,1 ms.
  4. *Il regolatore guarda i passi:* la media era degli ultimi 30 frame, e a 280 fps quattro frame su cinque non fanno
     passi: la media stava sotto un terzo di un passo e il regolatore non scattava mai. Ora è la media degli ultimi 10
     passi, e agisce nei frame che fanno un passo. Nella torre scatta 2 volte e posa 372 pezzi.
- **Difetti trovati per strada, corretti.**
  1. *La posa scrive sulla prima superficie sotto il pezzo* (fino a 64 voxel), non solo 1-2 voxel più in basso: un pezzo
     addormentato su un altro pezzo (un corpo, non voxel) era scritto con aria sotto e rinasceva all'infinito.
  2. *Il pavimento delle zone-macerie scende:* la copia di una zona-macerie parte un voxel sotto il suo `lo.y`, fissato
     quando la zona è nata per una posa più in alto; un pezzo scritto più in basso non aveva niente sotto nella copia,
     era staccato e rinasceva. Un voxel scritto in una zona-macerie ora abbassa il pavimento della zona.
  3. Registri per la diagnosi: `FRAME_LOG=1` (frame lenti, divisi tra i sistemi dello spike e il resto),
     `EDIT_LOG=1` (commit sopra 2 ms), `PHYS_LOG=1` (passi sopra 3 ms con la divisione di Rapier).
- **Cosa resta.** La fisica peggiore di un passo: 3,55 ms nella prova di carico (8 passi su migliaia sopra 3 ms, p99
  2,34) e 6,30 ms nella torre a macchina carica (p99 3,01). Nei passi lenti collisione e risolutore prendono 0,5-1,7 ms,
  il resto è Rapier che aspetta i suoi thread (`parallel`) contesi con le altre sessioni (CPU al 24-85 % durante le
  prove). Va rimisurata a macchina scarica; se resta sopra, la leva dopo è la fisica delle piastrelle piene di macerie
  (molte scatole dopo un crollo), che il §13 non copre.

### S4.7 in dettaglio

- **Le prove.** `s4/tower-fall.toml` (sopra `s4/tower-base.toml`) aspetta che non resti nessun pezzo, poi i controlli
  di S4.6 vanno nella riga. `s4/fire-collapse.toml` accende due incendiari (uno per piede del lato ovest), nessun
  colpo, e aspetta fino a 180 s il primo pezzo di almeno 500 voxel (`wait_birth_s`, `wait_birth_voxels`): la riga
  porta i secondi dall'accensione. `s4/load-tower.toml` (sopra `s36/load-elements.toml`) è la prova di carico con i
  crolli accesi e i nove colpi della torre 3.000 frame dopo l'inizio; le due prove aspettano l'una la fine
  dell'altra prima di uscire, e danno due righe (quella del carico e quella dei colpi).
- **Tre difetti, corretti.**
  1. *Pezzi che rinascevano all'infinito.* Le scatole dei pezzi e delle piastrelle sono a 2 voxel: un pezzo
     addormentato può fermarsi un voxel sopra ciò che lo regge; scritto lì era appeso, l'analisi lo staccava, rinasceva
     dov'era e si riposava, senza fine (tre pezzetti, 25 s fino al tempo massimo). La posa ora scandisce prima il volume
     per il voxel più basso di ogni colonna e scrive tutto il pezzo fino a 2 voxel più in basso quando sotto ogni
     colonna c'è almeno tanta aria (`settle.rs`, `SetDown::drop`). Nella torre 21 pose su 55 scendono di 1-2 voxel.
  2. *La rete di sicurezza cancellava la torre.* Un pezzo sotto il "terreno" meno la sua mezza diagonale è tolto come
     caduto attraverso; il terreno era la cima della colonna nella mappa delle altezze, cioè il tetto della torre. Un
     pezzo di 48.896 voxel nato dentro la torre, sotto il tetto, spariva al passo dopo: la conservazione era al 51 %.
     Il terreno è ora la cima dei voxel naturali della colonna (`natural_top`): 96-97 %.
  3. *Velocità fuori controllo.* Una velocità non finita faceva girare all'infinito il ciclo delle piastrelle volute.
     La velocità di guida delle piastrelle è limitata a 30 m/s, l'intervallo delle piastrelle è chiuso nella mappa, e un
     pezzo con velocità non finita o sopra 150 m/s è tolto (`wild`, mai successo dopo le altre correzioni).
  Più una regola delle zone-macerie (S4-SOLVER.md §14, punto 6): le macerie si appoggiano a qualunque voxel costruito
  accanto, anche di una zona più giovane; con la regola degli edifici le due metà di un cumulo in due zone si
  tagliavano a vicenda e rinascevano (la torre faceva 1.813 nascite e 1.770 pose, ora 79-211).
- **Cosa sfora, e dove.**
  - *Pezzi svegli al picco: 120 (torre), 54-171 (carico), criterio 200.* La torre non si sbriciola: la statica del JS
    la fa nascere in pochi pezzi grandi (due da 48 mila voxel), e una rottura stacca al più 32 blocchi vicino al punto.
    Il criterio misura il carico della fisica: la pioggia di S4.3 ne tiene 254 svegli in 0,74 ms.
  - *Fisica: peggiore 5,28 ms nella torre (p99 2,40), 2,76 nel carico.* Il picco è il passo in cui i due pezzi da 101 e
    89 scatole atterrano sulle piastrelle.
  - *Modifiche del frame: peggiori 6,4 ms (torre) e 12,8 ms (carico), contro un tetto di 4,0.* Il tetto si controlla prima
    di ogni lavoro, ma un lavoro solo lo passa: il commit e la coda dopo la posa del pezzo grande (36-41 mila voxel in
    3-5 fette) arrivano a 5,0 ms, e nel carico si sommano ai colpi (8,7 ms).
  - *Frame sopra 16,6 ms: 6-15 a prova a macchina scarica, migliaia a macchina carica.* `FRAME_LOG=1` mostra che in
    quei frame lo spike usa 1-3 ms e 25-27 ms stanno fuori dall'Update (rendering, presentazione, sistema): la
    macchina condivisa. Il sì/no va rimisurato a macchina scarica.
- **Le leve (S4-SOLVER.md §13, S4.8).** Per i pezzi: rompere i pezzi grandi alla nascita sulla griglia di 64 voxel anche
  sotto i 64 (es. 32), o più blocchi per rottura. Per la fisica: meno scatole per i pezzi grandi, il regolatore a 2,5 ms
  (mai scattato) più basso. Per le modifiche: posare i pezzi grandi in fette più piccole e spezzare il commit della
  posa su più frame.

### S4.6 in dettaglio

- **L'urto** (`after_step` in `src/physics.rs`): dopo ogni passo, per ogni pezzo nato dal mondo e sveglio, il punto di
  contatto più profondo (manifold di Rapier, nel sistema del pezzo, portato nel mondo) e il salto della velocità di quel
  punto nel passo (velocità lineare più rotazione, prima e dopo). Da 3 m/s in su è un urto. Un pezzo ne ha uno al più
  ogni 15 passi, e nessuno nei 15 dopo la sua nascita. I blocchi della pioggia non ne hanno.
- **La rottura** (`break_at` in `src/settle.rs`) sul thread principale: 0,07 ms in media, 0,36-0,56 ms al peggio per
  un pezzo di 2.488 voxel. Il §8 manda al thread di lavoro i pezzi oltre 16³: finora non è servito; la torre di 12 piani
  di S4.7 dirà se serve. I blocchi di una rottura e il resto del pezzo si ignorano per 20 passi (una "famiglia" nel
  filtro dei contatti): le loro scatole a risoluzione ridotta si sovrappongono un poco e si sarebbero lanciati via.
- **La posa** (`set_down_slice`): il campione è il centro della faccia bassa del voxel, non il centro. Un pezzo
  coricato su uno spigolo lasciava un voxel d'aria sotto di sé: il risolutore lo trovava sospeso, lo faceva rinascere,
  quello si riposava uguale, e così per 25 s. Un pezzo sotto 32 voxel si versa come macerie (i "blocchi minuscoli" del
  §9). Ogni posa ha una zona-macerie sola, grande quanto la sua impronta, invece delle piastrelle da 8 m: un pezzo
  coricato su tre piastrelle era tagliato dai confini (le zone più giovani sono aria per il riempimento di quelle più
  vecchie, §3), le sue parti risultavano staccate e il ciclo ricominciava.
- **Le zone-macerie fanno il solo riempimento, senza statica.** Un pezzo posato è già fermo per la fisica. La statica
  del JS non ha mai visto un pezzo atterrato (diventava un cumulo), e sul telaio di legno coricato faceva cedere un
  terzo dei voxel: conservazione al 72 %, contro il 94 % di ora. I detriti posati su un solaio stanno nella zona
  dell'edificio, e lì la statica conta il loro peso (§9). È una scelta di S4.6 (S4-SOLVER.md §14, punto 6).
- **Le macerie** (`pour`): ogni voxel cade sulla colonna dove è versato e scivola verso la vicina più bassa finché,
  posato, non supera nessuna vicina di più di un voxel. La prima versione posava prima di guardare e lasciava scalini
  di due; l'ha trovato il test. Metà di ciò che la statica fa cedere si versa così sotto il punto dove era (§5), l'altra
  metà è polvere.
- **La seconda regola di passaggio:** ogni copia di piastrella ha un numero; un pezzo posato esce quando ogni piastrella
  viva sopra la sua scatola viene da una copia presa dopo la posa (o dopo 2 s). Nei giri finali nessun pezzo è uscito
  per il tempo.
- **Regolatore e tetti** (§10): sopra 2,5 ms di fisica in media su 30 frame, la soglia dei blocchi-macerie raddoppia e
  si posano a forza i 4 pezzi svegli più vecchi a frame; oltre 256 pezzi svegli o i posti dell'atlante, i blocchi nuovi
  sono macerie. In queste prove non sono mai scattati (fisica al peggio 1,07 ms, al più 14 pezzi svegli). Li prova la torre di 12 piani (S4.7).
- **I controlli automatici** (§11) vanno nella riga di `perf.tsv`. La prova aspetta che non resti nessun pezzo, nessuna
  nascita, nessuna posa e nessuna analisi di zona in coda (al più 25 s dopo l'ultimo urto). Poi: un riempimento di ogni
  zona toccata non deve trovare voxel sospesi; i voxel costruiti persi in tutto il mondo, tolti da quelli delle zone
  colpite, devono lasciarne almeno il 70 % (tagli esclusi); voxel ancora al loro posto; nessun pezzo vivo; l'ultima posa
  entro 20 s dall'ultimo urto.
- **La fisica non è uguale da un giro all'altro** (ordine dei thread di lavoro): la torre dava fra 15 e 108 pose e fra il
  72 e il 94 % di conservazione prima delle correzioni qui sopra. Nei giri finali tutti i controlli passano.
- **Per il direttore: la casa di mattoni e le regole del JS.** `src/statics.rs` fa come `staticsFail`
  (js/structs.js @fc9b0d0): un voxel non retto resta appeso se ha sopra un voxel qualsiasi, retto o no. S4-SOLVER.md §5
  diceva "un voxel retto sopra": ho corretto la frase. Così l'angolo della casa pende dal solaio di copertura e dal tetto,
  e il solaio di travi arriva retto a 4 m dai muri rimasti. Provato: un HE (416 voxel) scricchiola e regge; sette HE
  (oltre 2.000 voxel) fanno cedere 15 voxel; i muri del piano terra tolti su 6 × 5 o su 8 × 6,5 m, niente; i muri di
  tutti e due i piani tolti su 6 × 5 m, 90 voxel. L'attesa del §11 ("un HE su un angolo fa cadere l'angolo") non vale con
  queste regole. La prova stacca l'angolo con un taglio a L, che fa le veci dei colpi. Decisione per il direttore:
  tenere le regole del JS, oppure appendere un voxel solo a un voxel retto (come diceva il §5), così l'angolo cederebbe
  uno strato a giro.
- **Limiti:** l'evento "pezzo atterrato" per il danno alle unità (§9) non c'è ancora: lo farà S5, che lo usa. La
  spinta angolare alla nascita (§8) non è servita. La cisterna di legno si rompe in pochi blocchi grandi (lato 18-22
  voxel, legno doppio), non in molti.

### S4.5 in dettaglio

- **La ricetta** (`recipes` in `src/collapse.rs`) gira sullo stesso thread di lavoro dell'analisi, subito dopo. Le
  scatole sono greedy sul volume del pezzo, al più 12; se sono di più si dimezza la risoluzione, poi a un quarto, e lì
  il numero resta quello che è: oltre, una struttura vuota come la torre dell'acqua diventerebbe un blocco pieno (a
  1/16 era una scatola sola, e la torre cadeva dritta come un mattone). La torre dell'acqua ha 30 scatole da 1 m: le
  scatole coprono un po' più del pezzo.
- **La nascita** (`take_piece`, poi `collapse_update` in `src/main.rs`) prende solo i voxel che esistono ancora e sono
  ancora costruiti, e aspetta al più 6 frame che le piastrelle fisiche sotto il pezzo esistano. L'origine del corpo è
  il centro del volume, così la tabella di S4.4 disegna il pezzo con il suo volume vero.
- **Il tetto unico delle modifiche** (4 ms): colpi, polvere, nascite, fuoco e acqua sommano il loro tempo nel frame; le
  nascite si fermano 1 ms prima del tetto (per il commit), salvo una che aspetta da più di 0,25 s. **Un solo commit**
  per frame (`commit_world`), dopo tutte le modifiche; il suo tempo va al colpo del frame, alla riga degli elementi e
  alla riga della prova di carico. Poi la fisica e il risolutore leggono le modifiche del frame.
- **La correzione di `commit()`** (S4-SOLVER.md §10): una cella riempita abbassa subito le celle vuote entro 7 (esatto,
  senza ricalcolo; con più di 8 celle riempite vicine, come l'acqua che entra in un cratere, una scatola esatta sola);
  una cella svuotata ha distanza 1 subito e il ricalcolo vero va in coda, 2 scatole a commit.
- **Un difetto vecchio trovato e corretto:** le distanze di salto cambiate nelle celle vicine non andavano mai alla
  GPU. Una cella vuota accanto a una appena riempita poteva saltarla (in S3 succedeva solo con l'acqua). Ora va alla GPU
  ogni distanza che scende; quelle che salgono no: sulla GPU resta un valore più basso, sicuro. Mandare anche quelle
  costava migliaia di celle per esplosione.
- **Due difetti della fisica trovati e corretti.** La prima regola di passaggio vale solo per le piastrelle che toccano
  la scatola di nascita del pezzo: prima valeva per tutte quelle più vecchie, e un pezzo poteva attraversare per sempre
  una piastrella lontana. Una piastrella cambiata mentre la sua copia è già sul thread di lavoro ora si rifà appena
  quella arriva: prima restava con i voxel di prima, e la torre attraversava i suoi monconi.
- **La torre si rovescia verso est**, cioè verso le gambe rimaste: dalle immagini, il controvento della faccia ovest,
  che il taglio delle gambe non tocca, resta ancorato al suolo e la spinge. È un'osservazione, non l'ho verificata
  voxel per voxel.
- **Con un taglio basso (0,5-1,0 m) la torre non si rovescia:** cede tutto lo strato e la parte alta ricade sui quattro
  monconi. In un giro si è rovesciata per una spinta laterale: le scatole a un quarto di risoluzione toccavano i monconi
  rimasti. Per questo la prova toglie le gambe fino a 3 m, come farebbe un colpo HE (§11).
- **S3.3 e S3.6 rifatte** (`s4/s3-again.toml`, senza crolli né fisica come allora). La macchina oggi è più carica
  (Chrome, Blender e Python di altre sedute: da 280 a 360 fps contro 400-445), quindi le ho confrontate con la versione
  di S4.4 compilata a parte, sulla stessa mappa, alternando i giri:
  - S3.3, modifica nei frame con colpi: S4.4 p99 2,48 e 2,53 ms, peggiore 2,89 e 2,85; S4.5 p99 2,54 e 2,47, peggiore
    3,18 e 2,87. Caricamento p99: 0,73 e 0,64 contro 0,63 e 0,62.
  - S3.6: modifica p99 2,31 e peggiore 3,25 con S4.4, 2,45 e 2,70 con S4.5. Il commit degli elementi peggiore saliva
    a 2,63 ms (il frame dell'allagamento: ogni cella riempita abbassava le sue vicine). Con la scatola sola, giro finale
    a 364 fps: modifica p99 1,18 e peggiore 1,77, caricamento peggiore 0,33, commit degli elementi peggiore 1,45,
    elementi insieme peggiore 1,90 (il fumo da solo 1,80: non è cambiato).
  - **Non peggiorano. Ma sulla mappa di oggi e su questa macchina il budget di S3 (2 ms) non regge più neanche con
    S4.4**: le righe di S3.3 davano 1,22 ms al peggio. Va rimisurato a macchina scarica prima del sì/no di S4.7.
- **Limiti:** i pezzi restano oggetti (urto, rottura e posa sono di S4.6); nessuna spinta angolare alla nascita (§8):
  non è servita.

### S4.4 in dettaglio

- **Il materiale dei pezzi** (`PieceMaterial` in `src/render.rs`) ha gli stessi binding del mondo più l'atlante dei
  pezzi e la tabella; il suo shader è un secondo punto d'ingresso nello stesso file del mondo (`fragment_piece` in
  `assets/shaders/voxel.wgsl`), così l'ombra usa lo stesso `trace` del mondo. Ogni posto dell'atlante ha la sua scatola
  (una mesh con il numero del posto negli UV), creata la prima volta che il posto serve e poi riusata; un solo
  materiale per tutti i pezzi.
- **Il costo della GPU** si misura come differenza: il passo opaco nei 120 frame prima del primo blocco, dalla stessa
  vista, contro lo stesso passo con i blocchi. È una stima per difetto: i pezzi coprono un po' di mondo che non si
  disegna più (con i cubi di Bevy la differenza è -0,07 ms). Il p99 della differenza è 0,93 ms.
- **La profondità conservativa** (`@early_depth_test`) del progetto non è servita: senza, siamo a 0,25 ms.
- **Il frame della cattura dello screenshot** (lettura della finestra a 1080p, 18-20 ms, 5-8 frame dopo la richiesta)
  è tolto dai campioni: 10 frame dopo lo screenshot a metà pioggia. Le righe di S4.3 lo contano ancora (il loro unico
  frame sopra 16,6 ms).
- **Le lacune del progetto restano:** i pezzi non fanno ombra sul mondo né fra loro (DESIGN.md §3).
- **Una scatola grande quanto il mondo** compila la pipeline dei pezzi durante il riscaldamento e sparisce col primo
  pezzo; punta a una riga oltre la tabella e lo shader la scarta.

### S4.3 in dettaglio

- **Le API di Rapier controllate nelle sorgenti** (S4-SOLVER.md §12): `bevy_rapier3d` 0.37.0 è per Bevy 0.20 e porta
  rapier3d 0.36.1 e parry3d 0.31.1, che usano i tipi di glam. Lo spike non usa i sistemi del plugin: tiene un
  `PhysicsWorld` di rapier in una risorsa e lo fa avanzare lui, per contare i passi e misurarli.
- **Forme `Voxels` contro scatole, misurate.** La forma `Voxels` con i soli voxel di superficie (1.360 in media per
  piastrella) regge bene e, unendo gli stati dei voxel fra piastrelle vicine (`combine_voxel_states`), un blocco scivola
  sulla giuntura senza intoppi: senza unione s'impunta (da 5,75 a 0,85 m/s e un salto di 1,5 m/s, test
  `sliding_over_a_seam_does_not_jump`). Il suo costo però è nei contatti con i voxel: 2,95 ms per passo con 200 svegli,
  p99 7,2; il `parallel` di Rapier porta le collisioni da 3,3 a 0,7 ms ma il passo resta sopra i 3 ms, e circa 2 ms non
  compaiono in nessun contatore di Rapier. Le stesse piastrelle fatte di scatole greedy sui voxel pieni costano 0,51 ms.
  Le scatole hanno giunture interne su cui un blocco s'impunta (contatto "fantasma"); il filtro dei contatti toglie ogni
  contatto la cui normale esce da una faccia con un voxel pieno dietro, letto nella copia della piastrella (test
  `box_tiles_hold_a_block_and_let_it_slide_over_their_seams`: un pozzetto da un voxel spezza le scatole lungo la
  strada, il blocco ci passa sopra e sopra la giuntura fra piastrelle a 6 m/s senza mai salire).
- **I "salti" della riga** (un pezzo fermo o che scivola sulle sole piastrelle che prende più di 1,5 m/s verso l'alto in
  un passo) sono 38-40 con le scatole e 24-33 con le forme `Voxels`: sono blocchi che cadono di spigolo sui cornicioni
  e sui gradini del terreno e si ribaltano. Per le giunture fanno fede i due test.
- **Le piastrelle.** Si chiedono per l'ingombro del pezzo allargato di 0,25 s della sua velocità più 1 m (§7); quelle
  sotto l'ingombro di adesso passano davanti in coda. Una piastrella con le 64 celle vuote è subito viva e non conta nel
  tetto. Col tetto di 128 del progetto e senza precedenze, 26-244 blocchi passavano attraverso un tetto o il terreno
  prima che la piastrella arrivasse; con la coda a precedenze e il tetto a 256 nessuno.
- **Le due regole di passaggio** (§7) ci sono: un pezzo nato dal mondo ignora le piastrelle costruite prima della sua
  nascita (test `a_piece_born_from_the_world_ignores_the_older_tile`); la seconda (il pezzo posato resta fisso finché
  la piastrella nuova non lo contiene) serve alla posa di S4.6. Una modifica al mondo in una piastrella viva la rimette
  in coda; le modifiche fatte dal risolutore stesso (applicazione dei crolli) non sono ancora registrate: arrivano con
  la nascita dei pezzi in S4.5.
- **I blocchi sono cubi di Bevy** con il colore del materiale, come dice il passo; i pezzi voxel veri sono S4.4.
- **La pioggia** parte dal punto più alto sotto tutto l'ingombro del blocco (un blocco di 4 m nato accanto alla torre
  nasceva nel suo muro).

### S4.2 in dettaglio

- **La geometria del generatore** (S4-SOLVER.md §14 punto 1, deciso il 2026-12-01): pilastri della torre da 2 m;
  negli edifici a scatola con un lato sopra i 12 m una fila di pilastri di cemento da 1 m a metà del lato lungo,
  ogni 4 m. In più, due difetti trovati dalla statica e corretti nel generatore: i tiranti della torre dell'acqua
  salivano a gradini che a volte si toccavano solo per uno spigolo (32 voxel "non retti"), ora ogni gradino parte
  dall'altezza del precedente; la porta del piano terra lasciava tra sé e la finestra accanto un pilastrino di muro
  largo un voxel, schiacciato dall'architrave (edifici 10, 11, 16: carico 1,05-1,75), ora al piano terra una finestra
  a meno di 1 m dalla porta non si apre (`door_clear_m`, scelta del direttore). Le regole sono quelle del JS.
- **Il giro di statica era al limite** in finestra (8,27 ms al peggio contro 8): gli strati dove ogni voxel poggia
  su qualcosa (pilastri e muri, quasi tutta la torre) ora saltano le distanze, e le piastre si calcolano solo dove
  c'è un momento. Senza finestra la torre è passata da 4,9 a 3,5 ms per giro, in finestra il peggiore è 4,2 ms.
  La riga della geometria di prima in `perf.tsv` è misurata prima di questa correzione: i tempi sono quelli vecchi,
  gli utilizzi non cambiano.
- **Ancora da fare: due frame sopra 16,6 ms nel crollo della torre.** Togliere 106 mila voxel in un frame costa
  25,5 ms di applicazione e `commit()`, quasi tutto il commit, che oltre una certa dispersione delle celle ricalcola
  le distanze di salto su tutta la mappa (S4-SOLVER.md §2 punto 4). Lo correggono S4.5 (correzione di `commit()`,
  tetto unico di 4 ms per le modifiche, nascita a fette) e, nel crollo vero, il fatto che la parte alta non sparisce
  ma nasce come pezzi.
- **Il crollo non procede ancora piano per piano:** con la polvere al posto dei pezzi, il primo cedimento lascia
  senza appoggio tutta la parte alta, che sparisce in un colpo. Il crollo a piani viene con i pezzi che cadono e
  rompono il piano sotto (S4.5-S4.6).
- **Scarti dal JS:** il voxel non retto senza niente sopra cede (nel JS sparisce, qui per ora pure, dal S4.5 cadrà
  come pezzo); lo scricchiolio vale per ogni cedimento, come nel JS. Le regole e i valori sono quelli di
  `config.js` @fc9b0d0.

### S4.1 in dettaglio

- **La copia era il primo sforamento.** Il primo giro copiava materiale e danno in due vettori, voxel per voxel: la
  torre costava 0,50 ms (stima del §3: 0,25), cioè da sola tutto il tetto delle 2 copie. Ora la copia tiene la coppia
  (materiale, danno) come i brick, e una riga di brick è un solo `copy_from_slice`: 0,12 ms. La riga di quel primo
  giro è stata tolta da `perf.tsv`.
- **L'analisi sta sotto le stime:** torre 1,08 ms contro 1,5 stimati, casa 0,28 contro 0,3.
- **Applicazione + commit 1,56 ms** per 11.882 voxel in un frame. È un'operazione sola: il tetto unico di 4 ms per
  le modifiche e la divisione delle nascite grandi sono di S4.5. Il commit di oggi ha il difetto del §2, punto 4.
- **Ancoraggi:** terreno sotto o di fianco, mai sopra; nel bordo, il voxel costruito di una zona più vecchia.
  Togliere terreno accanto a un edificio segna anche la sua zona (un ancoraggio in meno).
- **Lo screenshot "dopo" è inquadrato più in basso** di quello "prima": la camera RTS segue la mappa delle altezze
  sotto il suo fuoco, che con la casa si è abbassata di parecchi metri. Non è un errore del risolutore.
- **Limiti di questo passo:** niente statica (S4.2): un solaio oltre lo sbalzo resta su. Niente pezzi: ciò che è
  staccato sparisce. Il registro delle modifiche è attivo anche nella prova di carico di S3.3 e S3.6, che non ho
  rifatto: lo fa S4.5 con il commit unico.

### S3.6 in dettaglio

**Cosa fa:**
- **Fuoco:** è la lista sparsa di fire.js e brucia nel byte del danno, senza campi in più. L'incendiario sulla torre dell'acqua e quello sull'erba arrivano a 127 fuochi e 274 voxel bruciati.
- **Acqua:** il fiume è fatto di 533.547 voxel d'acqua, disegnati trasparenti, ed è una riserva a livello fisso. La granata sulla riva (bordo a x 146,0 m, colpo a 144,5 m) fa entrare l'acqua nel cratere: 6.903 voxel riempiti.
- **Fumo:** è una griglia di celle da 1 m (256×64×256: 4 MiB R8 sulla GPU, 2 × 16 MiB sulla CPU), aggiornata a 10 Hz solo nella scatola dove c'è fumo, col vento di config.js. Un fumogeno ha raggio 4,5 m e dura 25 s. Ogni fuoco fa fumo. Una linea di vista attraverso la cortina somma 10,1 densità × m: bloccata (la soglia è 3).

**CPU per frame** (prova di carico S3.3 più 5 eventi):
- fuoco peggiore 0,005 ms;
- acqua peggiore 0,10 ms;
- commit degli elementi peggiore 1,12 ms (il frame dell'allagamento);
- fumo medio 0,015 ms, p99 0,65, peggiore 0,96 (scatola fino a 78.864 celle);
- **i tre insieme peggiore 1,12 ms ≤ 1,5**.

Il primo giro dava 1,54 ms per il fumo: il ciclo è stato riscritto riga per riga.

**GPU del fumo**, a differenza con un giro senza fumo:
- nella vista della prova di carico +0,03 ms;
- **da vicino** (tre fumogeni a 30 m che riempiono lo schermo): 1,75 contro 1,48 ms di media (+0,27), p99 2,81 contro 2,37 (+0,44), ≤ 1,5.

La scrittura del fumo sul thread di rendering costa al peggio 0,06 ms.

**Frame:** 402,8 fps, peggiore 4,95 ms, 0 sopra 16,6.

**Al limite:** il budget di S3 (≤ 2 ms) con gli elementi accesi. Questo giro dà modifica peggiore 1,73 + caricamento peggiore 0,25 = 1,98 ms; il primo giro dava 2,33 (caricamento peggiore 0,66). La S3.3 rifatta da sola dà 1,60.

**Limiti:**
- I mesh Bevy (unità, fiamme) davanti al voxel colpito ma dentro il fumo non vengono coperti dal fumo, perché il fumo è nel passo voxel. Per le unità serve il fumo anche su di loro (S5).
- La griglia del fumo copre tutta la mappa: a 1024 m sarebbero 64 MiB di GPU e 512 MiB di CPU. Servono scatole per nuvola o una griglia sparsa.
- Una sola scatola unisce nuvole lontane.
- L'acqua non scorre: riempie fino al livello del fiume.

Il verdetto finale andrà in `SPIKE-NOTE.md` (S6).
