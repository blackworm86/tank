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

Ogni fase è una o due sedute, ognuna in una sessione nuova con questo piano come brief. Si usa Opus. Fable solo per un
progetto difficile, scritto prima in un documento come S4-SOLVER.md: per esempio il pathfinding e l'IA delle squadre
in P4-P5.

## Da decidere più avanti

- L'ordine delle fasi P6+ (dopo la prova della fetta).
- La regola dell'angolo della casa (S4-SOLVER.md §14, punto 7): tenere il JS o appendere solo a un voxel retto. Serve
  in P3.
- Il fumo sulle unità e le loro ombre (SPIKE-NOTE.md, note 2-3): in P6 con fuoco, fumo e acqua.
