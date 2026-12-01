<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Spike voxel veri — opzione A (Rust + Bevy + wgpu)

Data: 2026-11-27 · Stato: approvato il 2026-11-27, rimandato lo stesso giorno, **SBLOCCATO il 2026-12-01: procede in parallelo alle meccaniche** · Cartella: `prototypes/rustline-voxel-spike-2026-11-27/`

## Lavoro in parallelo (dal 2026-12-01)

Il 2026-11-27 lo spike era stato rimandato finché il gioco JS non avesse avuto il verdetto e un loop «blindato». Il
2026-12-01 il direttore lo ha sbloccato: *"vorrei iniziassi il lavoro per il nuovo engine. portiamolo avanti
parallelamente allo sviluppo delle meccaniche."* Lo spike misura il rischio tecnico (rendering, distruzione, crolli),
che non dipende dai dettagli del gameplay. Intanto il design continua a maturare nel JS. Accordi approvati:

- **Dove.** Tutto in questa cartella: progetto Cargo (`Cargo.toml`, `src/`), `spike.toml`, `README.md`, `RULES-REF.md`
  ed `evidence/`. `target/` sta nel `.gitignore` locale. Niente crate nella radice del repo: se il verdetto è SÌ,
  l'engine vero si riscrive pulito altrove, come vogliono le regole dei prototipi.
- **Branch.** `main`, nella stessa cartella di lavoro della sessione delle meccaniche. Le due sessioni toccano cartelle
  diverse e ognuna fa commit solo dei propri file. Push con `git push tank main`.
- **Regole di gioco.** Il JS è il riferimento e lo spike non lo tocca mai. [RULES-REF.md](RULES-REF.md) indica i file e le
  funzioni a un commit fissato (`fc9b0d0`). All'inizio di ogni fase un `git log` controlla se sono cambiati. I valori
  copiati in `spike.toml` portano la fonte accanto.
- **Sessioni.** Una sessione nuova per fase. Fable 5.2 (effort high) solo per S1, per il solutore di S4 e per un eventuale
  debug difficile; Opus 5.5 per tutto il resto. Ogni sessione Fable si chiude con un documento scritto.

## Quando si parte (storico, 2026-11-27)

La condizione originale (verdetto PROCEED del JS dopo 2-3 run e loop «blindato») non vale più per lo spike. Resta valida
per il **porting del gameplay**, che è fuori dallo spike e si decide dopo S6.

## La domanda

> Si riesce a far girare la mappa di test di Rustline Commander (256 × 256 × 64 m) come **voxel veri da 25 cm**,
> distruttibili voxel per voxel e con crolli fisici a blocchi rigidi, a **≥ 60 fps a 1080p su questo PC**,
> con 50 unità in campo e la camera RTS?

La risposta è un insieme di numeri misurati, non un giudizio a sensazione. Se è NO, si sa prima di scrivere gameplay.

Le regole spike dello studio fissano un tetto di ~4 ore per domanda. Questa è troppo grande per una sola sessione,
quindi è divisa in **sotto-spike S0–S6**, ognuno con la propria domanda, il proprio test e il proprio sì/no.
Se uno fallisce ci si ferma e si decide (correggere, cambiare approccio, rivalutare le altre opzioni).

## Hardware di riferimento (misurato il 2026-11-27, ricontrollato il 2026-12-01)

| | |
|---|---|
| GPU | NVIDIA GeForce GTX 1080 Ti (11 GB, Pascal: niente ray tracing hardware, compute shader sì), driver 582.66 |
| CPU | AMD Ryzen 7 5800X, 8 core |
| RAM | 32 GB |
| Schermo | 1920 × 1080, 60 Hz |
| Toolchain | Rust **1.100.1** stable MSVC (rustup 1.29.3, installato il 2026-12-01); VS Build Tools 2026 (MSVC 14.51, Windows SDK 10.0.26100); git 2.51 |

## Versioni (verificate su crates.io il 2026-12-01)

| Pacchetto | Versione | Nota |
|---|---|---|
| Rust stable | 1.100.1 | Bevy 0.20 richiede almeno 1.97.1 |
| Bevy | **0.20.1** (fissata con `=` in `Cargo.toml`) | porta con sé wgpu 30 |
| wgpu | 30.0.2 | quello di Bevy: niente seconda copia |
| Avian3d | 0.8.0 | per Bevy 0.20 |
| bevy_rapier3d / rapier3d | 0.37.0 / 0.36.1 | per Bevy 0.20 |
| Profiler | `bevy/trace_tracy` (feature `tracy`) | tracy-client 0.19; la GUI di Tracy si scarica a parte quando serve |

S1 conferma o cambia queste scelte in `DESIGN.md`.

## Budget (i numeri che decidono il sì/no)

| Voce | Budget |
|---|---|
| Frame totale | ≤ 16,6 ms (60 fps), nel caso peggiore dello scenario di carico |
| Rendering voxel (GPU) | ≤ 10 ms |
| Una modifica (esplosione HE, foro AP) + upload su GPU | ≤ 2 ms per frame, anche con 20 esplosioni al secondo |
| Rilevamento pezzi staccati dopo un danno | ≤ 4 ms, spalmabile su più frame |
| Pezzi in caduta contemporanei | ≥ 200 senza scendere sotto i 60 fps |
| VRAM | ≤ 3 GB · RAM ≤ 4 GB |
| Avvio mappa | ≤ 5 s |

## I numeri del mondo

- 256 m / 0,25 m = **1024 × 1024 × 256 voxel = 268 milioni di celle**. Denso a 1 byte sarebbe 268 MB: si potrebbe,
  ma è quasi tutto aria o pieno uniforme, quindi va **sparso**.
- Per voxel: 1 byte materiale (fino a 256 materiali) + 1 byte integrità (come l'attuale `S.dmg` da 0 a 255),
  solo nei blocchi non uniformi.
- Ipotesi di partenza (da confermare in S1): **brickmap a due livelli**, griglia grossa di brick 8³
  (128 × 128 × 32 = 524 mila puntatori, ~2 MB) e brick pieni solo dove c'è superficie.
  Modificare = riscrivere pochi brick e caricare solo quelli.

## Le scelte tecniche (da fissare in S1, la sessione Fable)

1. **Memoria dei voxel:** brickmap contro 64-tree contro SVDAG. L'SVDAG comprime molto ma è lento da modificare,
   male per un gioco distruttibile. La brickmap è semplice e veloce da modificare.
2. **Rendering:**
   - (a) ray marching in compute shader attraverso i brick, scritto in una texture con profondità,
     più le unità a basso numero di poligoni rasterizzate e composte con quella profondità;
   - (b) piano di riserva: mesh greedy per chunk, rasterizzate.

   Va scelto quale fare per primo e come misurare l'altro.
3. **Pezzi dinamici (crolli):** alla Teardown, ogni pezzo staccato ha un proprio piccolo volume di voxel più una
   trasformazione (posizione e rotazione), disegnato con ray marching nel suo box orientato. Quando si ferma, si
   riscrive nel mondo oppure resta oggetto.
4. **Fisica:** corpi rigidi con libreria (Rapier o Avian, da verificare cosa offrono oggi per collider voxel)
   oppure contatti voxel-contro-mondo scritti a mano. Più il rilevamento dei pezzi staccati, con un flood fill
   per componenti connesse limitato alla zona colpita, e la statica di sostegno (l'idea di `staticsFail`
   di oggi: carichi, momenti, ribaltamento).
5. **Flusso dati e thread:** cosa gira in parallelo (sistemi ECS di Bevy, task pool), cosa va su GPU e quando.
6. **Versioni fissate:** Bevy, wgpu, libreria fisica, scritte nel `Cargo.toml` e motivate.

Uscita di S1: `DESIGN.md` nella cartella dello spike, con le scelte, le alternative scartate e i budget per sistema.

## Le fasi

| # | Domanda / lavoro | Modello · sforzo | Uscita e sì/no |
|---|---|---|---|
| **S0** | Impianto: installare rustup (stable, MSVC), `cargo new`, Bevy con versione fissata, finestra, contatore fps e frame time, profiler (Tracy), `spike.toml` per i parametri. | Opus 5.5 · medium | La finestra si apre e mostra i ms per frame. **Fatto il 2026-12-01**: vedi `evidence/`. |
| **S1** | Progetto tecnico: le scelte sopra. | **Fable 5.2 · high**, sessione nuova | `DESIGN.md` approvato da te. **Fatto il 2026-12-01**: vedi [DESIGN.md](DESIGN.md), che divide S2 in 5 passi e S3 in 3-4. |
| **S2** | Mondo statico: rilievo procedurale come la mappa di test (cresta con gola, mesa, scarpata, colline, fiume con guado) + una ventina di edifici a scatola. Renderer voxel. Camera RTS con pitch da 33° a 56° legato allo zoom. | Opus 5.5 · high | ≥ 60 fps con tutta la mappa e VRAM a budget. Altrimenti sessione Fable di debug. |
| **S3** | Distruzione: sfera HE con decadimento, tunnel AP per penetrazione, scheggiatura, integrità per voxel, upload solo dei brick toccati. Prova: 20 esplosioni al secondo per 30 s. | Opus 5.5 · high | Modifica + upload ≤ 2 ms per frame. |
| **S3.5** | Mappe grandi: stesso generatore scalato a 512 m e a 1024 m di lato (griglia da 128×128×32 a 256×256×32 e 512×512×32 celle). Volo di 60 s di S2.4 su entrambe; su 1024 m un estratto della prova HE di S3.3. | Opus 5.5 · high | fps, frame peggiore, GPU p99, RAM, VRAM, brick usati, avvio (generazione + caricamento). In `perf.tsv` e nel README: quale budget si rompe per primo e con quale leva si rimedia (brick più grandi, streaming per zone, livelli di dettaglio). |
| **S3.6** | Fuoco, fumo e acqua semplice: il fuoco passa da voxel a voxel su legno ed erba (regole di `fire.js`, capite e riscritte), il voxel che brucia perde integrità e sparisce; il fumo è un volume a celle di 1 m disegnato dal ray marcher come mezzo semitrasparente, che si sparge, si dirada, segue il vento e blocca la linea di vista; l'acqua scende e riempie le cavità vicine al fiume, senza onde né pressione. Prova: incendio di un edificio di legno, due cortine fumogene e un cratere che si allaga, durante le esplosioni di S3.3. | Opus 5.5 · high, due sedute | Fuoco, fumo e acqua ≤ 1,5 ms di CPU in tutto e fumo ≤ 1,5 ms di GPU, frame ≤ 16,6 ms. |
| **S4** | Crolli: rilevamento dei pezzi staccati, pezzi come corpi rigidi voxel, caduta, urto, rottura in blocchi, assestamento. Prova: torre di 12 piani colpita alla base, casa di mattoni, torre dell'acqua in legno. | **Fable 5.2 · high** per il solutore, poi Opus 5.5 per il resto | ≥ 60 fps durante il crollo e ≥ 200 pezzi in caduta. Progetto del solutore in [S4-SOLVER.md](S4-SOLVER.md) (fatto il 2026-12-01), diviso in 7 passi S4.1-S4.7 più uno di riserva. **SÌ il 2026-12-01** dopo S4.8 (257 pezzi svegli, modifiche ≤ 4 ms, 0 frame sopra 16,6 ms; nota: fisica peggiore di un passo 3,55 ms sotto carico, p99 2,34): vedi README.md. |
| **S5** | Carico completo: 50 unità che si muovono, esplosioni continue, un crollo, camera in movimento. 2 minuti registrati. | Opus 5.5 · high | Caso peggiore ≤ 16,6 ms e il 99° percentile annotato. **SÌ il 2026-12-01**: peggiore 8,66 ms, p99 3,53-3,83 ms, 0 frame sopra 16,6 ms su 2 minuti (README.md, S5). |
| **S6** | Verdetto: `SPIKE-NOTE.md` con domanda, risultati per budget, SÌ / NO / PARZIALE e cosa fare dopo. | Opus 5.5 · medium | Decidi tu: porting completo, correzioni o altra strada. **Fatto il 2026-12-01**: [SPIKE-NOTE.md](SPIKE-NOTE.md), verdetto SÌ del direttore, porting completo. |

Ogni fase è una o due sedute. Stima complessiva come detto: 2–3 settimane di sedute normali.

Fable si usa in **S1**, in **S4 (solutore)** e solo se serve in **una sessione di debug** (S2 o S3).
Sono 2–4 sessioni in tutto. Ogni sessione Fable si chiude con un documento scritto. Poi l'implementazione la fa Opus.

## Cosa NON è nello spike

Gameplay, IA, HUD, negozio, run, suoni, salvataggi, il porting del codice JavaScript. Il codice JS resta lì come
riferimento delle regole (danni, statica, fuoco). Lo spike **non** lo traduce: riscrive da zero solo quello che serve
alla misura.

Il pathfinding sulle mappe grandi (512-1024 m): con mappe così va ripensato (richiesta del direttore, 2026-12-01).
Lo spike lo annota e basta, non lo progetta.

## Prove e risultati

- Ogni fase lascia nella cartella `evidence/` almeno uno screenshot e una riga in `evidence/perf.tsv`
  (fase, scenario, fps medio, ms caso peggiore, 99° percentile, VRAM, RAM, note).
- I parametri stanno in `spike.toml`, mai scritti nel codice (regola dello studio).
- Le misure si fanno in build `--release`, con le stesse impostazioni ogni volta.
- `target/` (la cartella dei build di Rust, molto grande) va in `.gitignore`.

## Regole di lavoro (le stesse di Rustline)

- Risposte in italiano. Dopo ogni fase accettata: commit, poi `git push tank main`, **mai** su `origin`.
  Niente righe di attribuzione nei commit; `.claude/launch.json` resta fuori.
- Domanda di accettazione: "Accetti la fase SN come checkpoint?" con le scelte **Accetto e pusha** / **Annullala**.
- Commit in formato Conventional Commits, con nel corpo `Design: prototypes/rustline-voxel-spike-2026-11-27/PLAN.md`.

## Brief per la sessione Fable di S1 (da incollare, aggiornato il 2026-12-01)

Sessione nuova, modello **Fable 5.2, effort high**, nella cartella del repo `C:\Users\ricca\Desktop\tank`, su `main`.

> Rispondi in italiano e segui il protocollo dello studio: domanda, opzioni, decisione, bozza, approvazione. Chiedi prima
> di scrivere un file.
>
> Leggi `prototypes/rustline-voxel-spike-2026-11-27/PLAN.md` (per intero), `README.md` e `RULES-REF.md` nella stessa
> cartella. S0 è fatto: c'è uno scheletro Bevy 0.20.1 in `src/main.rs`, con i parametri in `spike.toml` e le misure in
> `evidence/perf.tsv`. Sei nella fase **S1**: progetta il motore voxel dello spike e scrivi `DESIGN.md` nella stessa
> cartella.
>
> Fissa, ognuno con le alternative scartate e il budget in ms e MB rispetto all'hardware e ai budget del piano:
> memoria dei voxel, renderer (ray marching in compute shader contro mesh greedy: quale prima e come misurare l'altro),
> pezzi dinamici, fisica (Avian 0.8, Rapier 0.37 o contatti a mano), rilevamento dei pezzi staccati e statica, flusso
> dati e thread, versioni.
>
> Riscala a voxel da 25 cm le tabelle di materiali, danno e statica elencate in `RULES-REF.md` (le regole JS non vanno
> tradotte, solo capite). Prima controlla con il `git log` di `RULES-REF.md` se sono cambiate dal commit `fc9b0d0`.
> Le versioni le ho verificate il 2026-12-01 (tabella in `PLAN.md`): ricontrollale solo se proponi di cambiarle.
>
> Dividi S2 e S3 in passi da una seduta Opus ciascuno, con la prova di ogni passo. Non scrivere codice e non toccare
> `prototypes/rustline-commander/`, dove un'altra sessione continua le meccaniche. Mostrami il documento prima di
> salvarlo. Dopo la mia approvazione fai il commit (Conventional Commits, corpo
> `Design: prototypes/rustline-voxel-spike-2026-11-27/PLAN.md, S1`, senza righe di attribuzione) e
> `git push tank main`. Mai su `origin`; non committare `.claude/launch.json` né `waveletNoiseTile.bin`.
>
> Un hook GateGuard nega la prima Write o Edit di ogni file: dichiara i fatti (chi lo usa, nessun doppione, lo schema
> dei dati, la mia istruzione testuale) e riprova con lo stesso contenuto.
