# ADR-0001: Il motore di Rustline Commander è Rust + Bevy, con voxel veri

## Status

Accepted (2026-12-01, dal direttore: "Accetto")

> **Who may move this to `Accepted`: the user, or `technical-director` on the
> user's explicit confirmation. No other agent, and no skill on its own.**

## Date

2026-12-01

## Last Verified

2026-12-01

## Decision Makers

Il direttore (l'utente). Bozza di Claude, dalla sessione dello spike voxel.

## Summary

Rustline Commander lascia il browser. Va in Rust con Bevy 0.20.1, su un mondo di voxel veri da 25 cm: brickmap e ray
marching su GPU, distruzione voxel per voxel, crolli a corpi rigidi con Rapier. È la strada A dello spike voxel, che
ha retto due minuti di carico completo con frame peggiore 8,66 ms. Il codice di produzione sta nella `src/` della radice
del repository; il prototipo JS resta il riferimento delle regole, copiato a commit fissati.

## Engine Compatibility

| | |
|---|---|
| Motore | Bevy **0.20.1** (fissato con `=`), wgpu 30 |
| Linguaggio | Rust stable **1.100.1** (MSVC), edizione 2024 |
| Fisica | bevy_rapier3d **=0.37.0** (rapier3d 0.36.1) |
| Rischio di conoscenza | Bevy 0.20 è recente: le API vanno controllate sui sorgenti in `~/.cargo/registry` e sulla documentazione di quella versione, non a memoria. Lo spike ne ha già verificate molte (README dello spike, "Scelte tecniche"). |

## Context

- Dal 2026-11-27 il direttore vuole voxel veri con prestazioni molto alte, e accetta di lasciare il web
  (memoria del progetto, "option A").
- Lo spike `prototypes/rustline-voxel-spike-2026-11-27/` ha misurato la strada S0-S5. Il verdetto è in
  [SPIKE-NOTE.md](../../prototypes/rustline-voxel-spike-2026-11-27/SPIKE-NOTE.md):
  - mappa di test intera a 490 fps;
  - 20 colpi al secondo con modifica + caricamento entro 2 ms;
  - crolli con 257 pezzi svegli;
  - 50 unità;
  - 2 minuti di tutto insieme con frame peggiore 8,66 ms e p99 3,5-3,8 ms.
- Il 2026-12-01 il direttore sceglie la strada A ("Procedi col porting completo"), e poi:
  - il JS resta "come riferimento a scatti";
  - il primo traguardo è una "fetta verticale";
  - il codice va nella "cartella src/ della radice".

## Decision

1. **Motore e versioni:** quelli della tabella sopra, fissati con `=` in `Cargo.toml`. Si aggiornano solo con un
   nuovo ADR.
2. **Dove vive il codice:** un workspace Cargo alla radice del repository.
   - Codice in `src/`, test di integrazione in `tests/`, test unitari accanto al codice (`#[cfg(test)]`).
   - Dati di gioco in `config/*.toml`: nessun valore di gioco scritto nel codice (standard dello studio). Ogni valore
     preso dal JS porta la fonte accanto (`da config.js <chiave> @<commit>`), come nello spike.
   - `project.yaml` dichiara il motore: `engine.name: Bevy`, `version 0.20.1`, `language Rust`,
     `engine.code_root: src`, `engine.test_root: tests`. I comandi sono `cargo run --release`,
     `cargo build --release` e `cargo test`. Bevy non è nella tabella dei motori dello studio
     (`.claude/engines/engines.tsv`): la configurazione lo permette senza toccare la tabella.
3. **Architettura:** gli strati del piano modulare del JS
   ([rustline-modular-plan.md](rustline-modular-plan.md)) diventano plugin Bevy:
   - *nucleo*: ciclo a passo fisso, input, seme, registri, eventi;
   - *mondo*: voxel, generazione, rilievo, percorsi;
   - *sistemi*: unità, mezzo, squadre, combattimento, crolli;
   - *contenuti*: voci di dati con i loro comportamenti;
   - *presentazione*: rendering, HUD.
   I sistemi si parlano con eventi e messaggi Bevy, e le regole "il nucleo non conosce i contenuti" e "un contenuto è
   una voce" restano.
4. **Il motore voxel si riscrive, non si copia.** Le scelte di DESIGN.md e S4-SOLVER.md dello spike fanno da progetto:
   - brickmap 8³ con atlante;
   - ray marching nel passo opaco;
   - statica del JS su copie di zona nel pool asincrono;
   - pezzi a scatole greedy;
   - Rapier con piastrelle a scatole;
   - posa a fette.
   Le correzioni e le leve di S4.7-S4.8 entrano fin dall'inizio. Il codice dello spike resta dov'è, come riferimento
   (regole dei prototipi dello studio).
5. **Il JS è il riferimento delle regole, a scatti.** Ogni fase del porting copia le regole del JS da un commit
   fissato e lo scrive nel suo piano. Il JS continua a crescere nella sua sessione; il porting si riallinea all'inizio
   di ogni fase, non durante.

## Alternatives Considered

- **Restare sul web (Three.js e voxel finti):** è il prototipo di oggi. Il direttore non era soddisfatto del terreno e
  delle prestazioni, ed è la ragione dello spike.
- **Godot, Unity, Unreal:** scartati in S1 (DESIGN.md dello spike). Un ray marcher voxel con brickmap su misura e la
  fisica voxel chiedono il controllo del passo di rendering e del mondo, e lo spike l'ha ottenuto in Bevy con poco codice.
- **Repository separato:** scartato dal direttore; codice, design e prototipi restano insieme.
- **Prima le fondamenta, poi il gameplay; oppure i sistemi nell'ordine del JS:** scartati dal direttore per la fetta
  verticale, che dà presto qualcosa da giocare.

## Consequences

- Positive: margine ampio sul frame (metà del budget nel caso peggiore misurato) e voxel distruttibili veri. Il mondo
  delle mappe grandi è già misurato fino a 1024 m.
- Negative:
  - due basi di codice finché il porting non raggiunge il JS;
  - le competenze e gli agenti dello studio coprono Godot, Unity, Unreal e Web, non Bevy: si useranno
    `lead-programmer`, `engine-programmer` e gli altri programmatori generici;
  - il pathfinding sulle mappe grandi va ripensato;
  - le lacune dichiarate dello spike (fumo sulle unità, ombre delle unità, passo fisico peggiore) diventano lavoro.
- Da tenere d'occhio: il passo peggiore di Rapier con molti pezzi svegli (SPIKE-NOTE.md, nota 1).

## Related

- `prototypes/rustline-voxel-spike-2026-11-27/`: PLAN.md, DESIGN.md, S4-SOLVER.md, SPIKE-NOTE.md, README.md
- [rustline-modular-plan.md](rustline-modular-plan.md)
- [production/porting-plan.md](../../production/porting-plan.md)
