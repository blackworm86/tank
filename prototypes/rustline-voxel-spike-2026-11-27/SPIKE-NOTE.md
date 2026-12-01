<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# SPIKE-NOTE: voxel veri per Rustline Commander (S6)

Data: 2026-12-01. Spike: `prototypes/rustline-voxel-spike-2026-11-27/` (Rust 1.100.1, Bevy 0.20.1, wgpu 30,
bevy_rapier3d 0.37.0). Macchina: GTX 1080 Ti, Ryzen 7 5800X, 32 GB, 1920 × 1080 a 60 Hz. Ogni numero viene da una
riga di `evidence/perf.tsv` e da uno screenshot in `evidence/`; il racconto fase per fase è in [README.md](README.md).

## La domanda

> Si riesce a far girare la mappa di test di Rustline Commander (256 × 256 × 64 m) come **voxel veri da 25 cm**,
> distruttibili voxel per voxel e con crolli fisici a blocchi rigidi, a **≥ 60 fps a 1080p su questo PC**,
> con 50 unità in campo e la camera RTS?

## Risposta breve

**Sì, con margine.** Due minuti di tutto insieme (S5.2) restano dentro il frame:
- 2.400 colpi HE e AP;
- fuoco, fumo e acqua;
- crolli e pezzi, con la torre di 12 piani abbattuta;
- 50 unità in marcia e la camera in orbita.

**Frame peggiore 8,66 ms, p99 3,53-3,83 ms, nessun frame sopra 16,6 ms, 366 fps medi.** Il budget a 60 fps è
16,6 ms: il caso peggiore ne usa la metà. Le note sotto sono sfori di un singolo frame o di un singolo passo, mai del
frame intero.

**Verdetto del direttore (2026-12-01): SÌ, strada A, porting completo** ("Procedi col porting completo"). Lo spike è concluso; il porting si pianifica fuori da questa cartella.

## Risultati per budget

| Budget (DESIGN.md, PLAN.md) | Obiettivo | Misurato | Esito | Fase |
|---|---|---|---|---|
| Frame a 1080p, mondo statico | ≥ 60 fps | volo di 60 s: 490 fps, p99 2,90 ms | SÌ | S2.4 |
| GPU, raggi primari + ombre | ≤ 6 ms | p99 2,47 ms, peggiore 4,04 | SÌ | S2.4 |
| Mondo in RAM | ≤ 140 MiB | 36,4 MiB (32.535 brick su 131.072) | SÌ | S2.1 |
| Texture del mondo in VRAM | ≤ 130 MiB | 130 MiB (VRAM totale +526 MB su ~750 previsti) | SÌ | S2.2-S2.4 |
| Avvio (generazione + caricamento) | ≤ 2 s | 1,26 s a 256 m; 2,7 s a 1024 m | SÌ (256 m) | S2.4, S3.5 |
| Modifica + caricamento a frame | ≤ 2 ms | 1,47 ms al peggio con 20 colpi al secondo; 1,98-2,33 con fuoco, fumo e acqua | SÌ, al limite con gli elementi | S3.3, S3.6 |
| Fuoco, fumo e acqua, CPU | ≤ 1,5 ms | 1,12 ms al peggio (S3.6); sotto carico completo p99 0,64-0,80, peggiore 2,48-2,70 | SÌ al p99, un frame di fumo fuori | S3.6, S5.2 |
| Fumo, GPU | ≤ 1,5 ms | +0,44 ms al p99 a schermo pieno | SÌ | S3.6 |
| Crollo: frame e pezzi | ≥ 60 fps, ≥ 200 pezzi svegli | 0 frame sopra 16,6 ms, 257-261 svegli al picco | SÌ | S4.8 |
| Modifiche del frame con i crolli | ≤ 4,0 ms | 3,04-3,56 ms al peggio | SÌ | S4.8, S5.2 |
| Fisica | ≤ 3,0 ms | p99 1,9-2,3 ms; un singolo passo fino a 3,55 ms (carico) e 6,1-6,3 ms (vedi note) | SÌ al p99, approvato con nota | S4.8, S5.2 |
| Scenario e 50 unità | ≤ 0,5 ms | 0,005 ms medi, 0,15 al peggio | SÌ | S5.1, S5.2 |
| **Carico completo, 2 minuti** | **peggiore ≤ 16,6 ms, p99 annotato** | **peggiore 8,66 ms, p99 3,53-3,83 ms** | **SÌ** | **S5.2** |

**Mappe grandi (S3.5, senza crolli):** reggono fino a 1024 m di lato. A 1024 m: 440.904 brick, volo a 407 fps, p99
4,77 ms, VRAM +1.040 MB, RAM 1,9 GB, avvio 3,8 s. Il primo budget che si rompe è l'avvio: 2,7 s di generazione
contro 2. La leva è la generazione su più thread, poi lo streaming per zone.

## Note e lacune dichiarate

Sono i costi che il motore vero avrà e che lo spike non ha misurato, più le cose rimaste aperte.

1. **Fisica, il passo peggiore.** Con 250 pezzi svegli un singolo passo di Rapier arriva a 3,5 ms sotto carico. A
   macchina carica (altre sessioni al 60-85 % di CPU) arriva a 6,3 ms. Nei passi lenti la collisione e il
   risolutore ne prendono 0,5-1,7: il resto è Rapier che aspetta i suoi thread. S4 è approvato con questa nota. Se nel
   gioco pesa, la leva successiva è la forma fisica delle piastrelle piene di macerie dopo un crollo (molte scatole),
   che il §13 di S4-SOLVER.md non copre.
2. **Il fumo non copre le unità.** Il fumo è nel passo voxel, le unità sono mesh disegnate dopo. Lo si vede in
   `evidence/s5-2-fall.png`. Serve il fumo anche nel materiale delle unità, con un costo GPU non misurato.
3. **Ombre.** Unità e pezzi non fanno ombra sul mondo voxel. Le unità hanno un disco d'ombra analitico. Manca
   l'occlusione ambientale.
4. **Le unità sono solo 50 mesh che si muovono**: niente animazione, IA o pathfinding. Puntano dritte e girano
   davanti a un dislivello. Il pathfinding sulle mappe grandi va ripensato (richiesta del direttore, PLAN.md); lo
   spike lo annota e basta.
5. **Una decisione di S4 ancora aperta** (S4-SOLVER.md §14, punto 7). Con la regola del JS ("un voxel non retto con
   un voxel sopra resta appeso") l'angolo di una casa di mattoni non cade per un HE. Le strade sono due: tenere il JS,
   oppure appendere solo a un voxel retto.
6. **Le misure sono state prese su una macchina condivisa con altre sessioni.** I frame sopra 16,6 ms delle prove a
   macchina carica stavano fuori dall'Update dello spike, nel rendering e nel sistema. S5.2 è a macchina quieta
   (CPU al 3-8 %). L'impalcatura di misura costa a sua volta: la chiamata a `nvidia-smi` dura 41 ms, e gli screenshot
   sono tolti dalle righe e contati.
7. **Il codice dello spike non si porta.** Per le regole dei prototipi dello studio, se si procede si riscrive a
   standard di produzione. I risultati e le scelte di DESIGN.md e S4-SOLVER.md fanno da progetto.

## Cosa fare dopo (decide il direttore)

- **A. Porting completo (consigliato).** La strada tecnica regge con margine: brickmap e ray marching, distruzione
  per voxel, statica del JS, Rapier con piastrelle a scatole, unità come mesh. I passi:
  - fissare il motore del progetto (oggi `[CHOOSE]` nel CLAUDE.md dello studio) su Rust + Bevy con le versioni dello
    spike, con un ADR;
  - riscrivere i sistemi a standard di produzione;
  - portare il gameplay del JS.
  Le note 1-5 diventano le prime storie.
- **B. Prima le correzioni, poi il porting.** Chiudere nello spike le note 1, 2 e 5 (fisica delle piastrelle, fumo
  sulle unità, regola dell'angolo) e rimisurare S5 prima di decidere.
- **C. Altra strada.** Niente nelle misure la chiede; resta aperta se il costo del porting (2-3 settimane solo per lo
  spike, il gameplay intero è molto di più) non vale il gioco.
