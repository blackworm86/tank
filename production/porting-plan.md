# Porting di Rustline Commander a Rust + Bevy: il piano (bozza)

Data: 2026-12-01. Decisione: strada A dello spike voxel, "Procedi col porting completo" (il direttore). Motore e
struttura: [ADR-0001](../docs/architecture/adr-0001-engine-rust-bevy.md). Prove dello spike:
[SPIKE-NOTE.md](../prototypes/rustline-voxel-spike-2026-11-27/SPIKE-NOTE.md).

## Le scelte del direttore (2026-12-01)

- **Il JS come riferimento a scatti:** `prototypes/rustline-commander/` continua nella sua sessione. Ogni fase del
  porting copia le regole da un commit fissato e lo scrive qui; si riallinea all'inizio della fase, non durante.
- **Prima una fetta verticale:** presto qualcosa di giocabile, poi si allarga.
- **Il codice nella `src/` della radice:** workspace Cargo alla radice, test in `tests/`, dati in `config/`.

## Le regole del porting

1. **Si riscrive, non si copia.** Lo spike e il JS sono riferimenti. Il codice nuovo segue gli standard dello studio:
   - commenti di documentazione sulle API pubbliche;
   - valori di gioco solo in `config/*.toml`, con la fonte accanto;
   - dipendenze iniettate, non singleton;
   - test.
2. **Ogni fase finisce con la prova.**
   - `cargo test` verde;
   - il gioco lanciato e guardato, con uno screenshot in `production/qa/evidence/`;
   - una riga di misura (frame peggiore, p99) quando la fase tocca il frame;
   - un commit che cita questa fase e un push su `tank`.
3. **I budget sono quelli dello spike** (frame ≤ 16,6 ms, con il margine misurato), e una fase che li rompe si
   ferma e chiede.
4. **Il JS non si tocca da qui.** Lo modifica solo la sua sessione.

## Le fasi

| # | Cosa | Uscita e prova |
|---|---|---|
| **P0** | Impianto: workspace Cargo alla radice (Bevy =0.20.1, bevy_rapier3d =0.37.0), plugin vuoti per strato (nucleo, mondo, sistemi, contenuti, presentazione), `config/` letto all'avvio, `project.yaml` con il motore (ADR-0001), CLAUDE.md con lo stack, `cargo test` in CI. | Finestra con fps e ms per frame; test verdi. |
| **P1** | Mondo e rendering a standard di produzione: brickmap, atlante, ray marching, ombre, acqua, camera RTS; una mappa di prova semplice dal generatore del JS (le regole a un commit fissato). | ≥ 60 fps sulla mappa; screenshot. |
| **P2** | Il carro: scafo con WASD sul rilievo voxel, con pendii e rampe (le lezioni del JS sul carro che si blocca), torretta lenta verso il mouse, cannone, linea di tiro che diventa rossa oltre l'ostacolo, colpi HE e AP con il danno di S3 dello spike. | Si guida e si spara; screenshot e test delle regole. |
| **P3** | Distruzione e crolli a standard di produzione: statica, pezzi, Rapier a piastrelle, urti, posa, macerie (S4 dello spike con le correzioni di S4.7-S4.8). | La torre di 12 piani e la casa crollano con i controlli automatici dello spike. |
| **P4** | Fanteria: una squadra, gli ordini di base (vai, copertura), la modalità comando con la pausa tattica (barra spaziatrice), il percorso sulla mappa delle altezze. | Una squadra si muove agli ordini e si ripara. |
| **P5** | Nemici e missione: un tipo di nemico con la sua IA, una missione con l'uscita, vittoria e sconfitta. **Fine della fetta verticale.** | Una partita giocabile dall'inizio alla fine; prova del direttore. |
| **P6+** | Si allarga, nell'ordine che sceglierà il direttore dopo P5: fuoco, fumo e acqua; campagna ad albero alla FTL; officina e moduli; squadre e reclutamento; nebbia di guerra e minimappa; HUD; mappe procedurali e grandi; formazioni; il resto del JS. | Una fase per sistema, con la stessa prova. |

## Stato

- **ADR-0001 accettato** dal direttore il 2026-12-01 ("Accetto").
- **P0 fatto** (2026-12-01):
  - il workspace Cargo alla radice e i cinque plugin per strato (`src/core`, `world`, `systems`, `content`,
    `presentation`);
  - i valori in `config/game.toml`, controllati all'avvio con il nome del campo sbagliato;
  - il passo fisso a 60 Hz e il seme come in config.js;
  - l'overlay con fps, ms per frame, peggiore e p99;
  - due corse automatiche: `--smoke` e `--shot <file>`;
  - `project.yaml` con il motore, lo stack in CLAUDE.md, `docs/engine-reference/bevy/VERSION.md` e la CI
    (`.github/workflows/rust.yml`, `cargo test` su Windows).

  La prova:
  - `cargo test --release`: 40 test verdi (26 unitari, 3 di avvio, 11 di documentazione);
  - smoke: 180 frame misurati, media 1,46 ms (683 fps), p99 3,25 ms, peggiore 3,65 ms, 0 frame sopra 16,6 ms;
  - screenshot `production/qa/evidence/porting-p0-window.png`: 645 fps, peggiore 1,97 ms sulla scena di prova.

  Nota: lo studio segnala `engine.name: Bevy` come valore fuori dalla sua lista (Godot, Unity, Unreal, Web), ma lo
  legge comunque. Non serve cambiare la lista.
- **Doppio clic** (2026-12-01): il gioco cerca `config\game.toml` nella cartella di lavoro, accanto all'eseguibile e
  poi sopra di esso. Se non lo trova, spiega il motivo e aspetta Invio. `tools\dist.ps1` prepara `dist\rustline\`,
  una cartella da copiare e lanciare ovunque con un doppio clic su `rustline.exe`.
- **P1 fatto** (2026-12-01): il mondo voxel e la sua vista.
  - Il generatore delle mappe di `js/land.js` e le colonne di `js/world.js wgColumns`, alle regole del commit
    **2d9cd4d**, in metri e con voxel da 25 cm (`src/world/noise.rs`, `relief.rs`, `columns.rs`). Il rumore dà gli
    stessi numeri del JS: i test li confrontano con valori presi da node.
  - La mappa di prova è di 192 m, 768 x 192 x 768 voxel. Ha un fiume sempre presente (`river_chance = 1.0` solo per
    la prova), guadi, laghi, mesa, canyon e terrazze. Si genera in 170-250 ms: circa 47-50 mila mattoni, 48-51 MiB.
  - Brickmap a celle di 8³ con salto di smussatura (`src/world/brickmap.rs`) e materiali per nome dal file dei valori
    (`materials.rs`).
  - Ray marching nel box del mondo con ombre, acqua trasparente e nebbia (`assets/shaders/voxel_env_world.wgsl`,
    `src/presentation/voxel_render.rs`). Il disegno è la riscrittura di produzione dello shader dello spike, senza
    fumo e senza pezzi.
  - Camera RTS con il beccheggio legato allo zoom: WASD o frecce, rotella, Q/E o tasto destro (`camera.rs`).

  Non ancora portati, perché arrivano con le loro fasi (P6+): le geografie (`GS.raise`), i muri (`wallK`), i bacini e
  gli stagni (`wgBasins`), i biomi, le strade, il fiume largo.

  La prova:
  - `cargo test --release`: 100 test verdi (72 unitari, 3 di avvio, 25 di documentazione; i doc-test da soli
    impiegano circa 4 minuti);
  - smoke, due corse: 180 frame misurati, media 3,0-3,1 ms (323-329 fps), p99 6,3-6,9 ms, peggiore 8,4 ms, 0 frame
    sopra 16,6 ms;
  - screenshot `production/qa/evidence/porting-p1-map.png`: 295 fps, peggiore 5,5 ms.
- **Prossima: P2**, il carro.

Ogni fase è una o due sedute, ognuna in una sessione nuova con questo piano come brief. Si usa Opus. Fable solo per un
progetto difficile, scritto prima in un documento come S4-SOLVER.md: per esempio il pathfinding e l'IA delle squadre
in P4-P5.

## Da decidere più avanti

- L'ordine delle fasi P6+ (dopo la prova della fetta).
- La regola dell'angolo della casa (S4-SOLVER.md §14, punto 7): tenere il JS o appendere solo a un voxel retto. Serve
  in P3.
- Il fumo sulle unità e le loro ombre (SPIKE-NOTE.md, note 2-3): in P6 con fuoco, fumo e acqua.
