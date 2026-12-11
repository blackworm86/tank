# Piano del generatore di mappe

2026-12-10. **Approvato dal direttore il 2026-12-10.** Parte dalle decisioni di `mappe.md` e dalle regole degli altri documenti (`loop.md`, `nemici.md`, `soldati.md`). Non dà per acquisito niente del generatore di oggi. `map-quality.md` e `terrain-rules.md` descrivono il generatore precedente: sono superati.

## 1. Cosa deve produrre

Una tappa è una mappa 3D da attraversare dall'ingresso all'uscita. Le regole decise:

| Regola | Da dove | Come si misura |
|---|---|---|
| Tutto procedurale, con regole tattiche esplicite | mappe 1 | ogni regola ha una misura e una soglia |
| Quasi piana, dislivello ~6-8 m, poche alture che contano | mappe 2 | dislivello max; ogni altura ha uno scopo |
| Ripari a zone: zone fitte e zone aperte | mappe 3 | riparo entro uno sbalzo nelle zone fitte; lunghezza max di una zona aperta sulle vie |
| 2-3 vie dall'ingresso all'uscita, ognuna con un carattere | mappe 4 | numero di percorsi distinti; distanza tra le vie |
| Circa 300 m, eventualmente allungata (es. 250 × 400) | mappe 5 | dimensione |
| Punti d'interesse noti, contenuto nascosto | mappe 6 | 3-5 per tappa, ognuno raggiungibile da una via |
| Tutto distruttibile, terreno incluso | mappe 7 | la mappa resta percorribile dopo i crolli |
| Biomi vari, ognuno con le sue regole | mappe 8 | ogni bioma passa le stesse misure |
| L'Orda entra dall'ingresso allo scadere del timer, il comandante presidia le vie | loop 4, nemici 2 | posizioni difensive e punti d'ingresso segnati nel piano |
| Nebbia di guerra, esploratori, cecchini | nemici 4, soldati | linee di vista misurate: niente corridoi visibili da un capo all'altro |
| Radio a 28 m, vista ~34 m | loop 10, soldati | distanza tipica tra un riparo e il successivo, ben sotto la vista |

## 2. L'idea: prima il piano tattico, poi il terreno

Il generatore di oggi costruisce prima la geografia (rilievo, acqua, siti, strade) e spera che ne esca un campo di battaglia; ne esce un paesaggio realistico ma illeggibile.

Il nuovo ordine è al contrario: **prima si disegna lo schema tattico in 2D, poi si costruisce il terreno che lo rispetta.** È lo stesso principio di FTL e Into the Breach: prima le regole del gioco, poi il paesaggio.

```
   USCITA ──────────────────────────────────────────
     │  ▲ posizione difensiva (comandante dell'Orda)
     │  ║          ║                 ║
     │ STRADA     BORGO            BOSCO/FIUME
     │ (aperta,   (fitto,          (nascosto,
     │  veloce)    lento)           guado o ponte)
     │  ║   ◆ deposito  ║   ◆ villaggio  ║
     │  ║          ═════╬═══ (traversa)  ║
     │  ║  ◆ relitto    ║          ◆ campo nemico
     │  ▼          ▼                 ▼
   INGRESSO ── da qui arriva anche l'Orda allo scadere del timer
```

## 3. Le fasi

Ogni fase ha un ingresso, un'uscita e delle misure. Se una misura fallisce, il generatore riprova con un altro seme. Il giocatore non vede mai una mappa che non passa.

| # | Fase | Produce | Misure (soglie da fissare con i numeri) |
|---|---|---|---|
| 0 | **Richiesta** | seme, bioma, forma (lato × lunghezza), numero della tappa, fazione che la controlla, punti d'interesse annunciati sulla carta del viaggio | — |
| 1 | **Schema tattico** (2D) | ingresso e uscita; 2-3 vie come curve morbide, ognuna col suo carattere; traverse tra le vie; zone fitte e aperte lungo ogni via; posizione dei punti d'interesse; posizioni difensive dell'Orda; un'altura con uno scopo, se serve | vie distinte ≥ 2; distanza tra le vie; zona aperta più lunga; ogni punto d'interesse a ≤ X m da una via |
| 2 | **Rilievo** | un terreno quasi piano che segue lo schema: le vie in piano, le alture dove lo schema le chiede, fossi e corsi d'acqua bassi dove il bioma li vuole | dislivello totale ≤ ~8 m; pendenza percorribile dal carro su tutte le vie |
| 3 | **Acqua e attraversamenti** | fiumi o canali solo se il bioma e lo schema li prevedono; una via li attraversa solo su un ponte o un guado | nessuna via interrotta; ogni attraversamento ha un guado o un ponte |
| 4 | **Rete** | strade, sentieri e piazze lungo le vie; le strade nascono dalle vie, non dal caso | nessuna strada che finisce nel nulla o nell'acqua |
| 5 | **Riempimento delle zone** | ogni zona viene riempita con il vocabolario del bioma: case, muri, siepi, boschi, rocce, rovine, relitti. Le zone fitte danno ripari ogni pochi metri, le aperte quasi nessuno | riparo entro uno sbalzo nelle zone fitte; nessun corridoio visibile da un capo all'altro |
| 6 | **Punti d'interesse** | ogni tipo ha il suo generatore (deposito, villaggio, campo nemico, relitto, ponte…) con le sue difese, i suoi accessi e il suo bottino nascosto | ogni punto d'interesse ha almeno due accessi |
| 7 | **Voxel e oggetti** | il terreno e le costruzioni diventano voxel da 25 cm; gli oggetti piccoli (barili, fieno, relitti, cavalli di frisia) sono oggetti poligonali distrutti interi | budget di voxel e di frame |
| 8 | **Verifica finale** | tutte le misure ricalcolate sulla mappa vera | una scheda numerica per mappa |

## 4. I biomi come vocabolario

Ogni bioma è un file di dati, non codice. Contiene:

- **il terreno**: colori e materiali del suolo, rugosità, alture ammesse, acqua (fiume, palude, nessuna);
- **i ripari pesanti**: per esempio muri di pietra, case, rocce, carcasse;
- **i ripari leggeri**: siepi, staccionate, cespugli, dune;
- **cosa blocca la vista**: boschi, canneti, tempeste di sabbia;
- **le costruzioni**: lo stile delle case e dei borghi;
- **i punti d'interesse ammessi**;
- **le proporzioni** tra zone fitte e zone aperte.

Così un nuovo bioma si aggiunge scrivendo un file, e le misure di §3 garantiscono che resti leggibile.

## 5. Cosa si tiene del codice di oggi e cosa si rifà

**Si tiene: il motore**, già provato:
- mondo in voxel (`brickmap`, `columns`, `materials`);
- danni e crolli (`damage`, `collapse`, `settle`, `statics`, `storeys`);
- edifici (`structures`, `house`, `fine`);
- acqua (`flood`) e bruciature (`scorch`);
- misure di qualità (`quality`, da estendere).

**Si rifà: la pianificazione**, che produce le mappe illeggibili:
- rilievo a sei strati (`relief`, `geography`);
- siti e lotti (`sites`, `layout`, `lots`, `plot`, `kit`);
- strade e acqua (`roads`, `hydro`, `basins`, `drain`, `bridges`);
- controlli (`checks`).

Al loro posto arrivano lo schema tattico (fase 1) e i riempitori di zona (fase 5).

**Messo da parte**: l'importazione GIS (`gis`), che resta un'idea per dopo.

## 6. Lo strumento per vedere le mappe

Prima di andare in 3D, un **atlante**: un comando che genera N mappe per bioma e produce, per ciascuna, una tavola con:

1. lo schema tattico (vie, zone, punti d'interesse, posizioni dell'Orda);
2. la mappa dei ripari, come mappa di calore;
3. le linee di vista dai punti chiave;
4. la scheda delle misure, verde o rossa.

Il direttore giudica le mappe dalle tavole, senza dover giocare ogni seme. Si gioca solo quello che passa.

## 7. Le tappe di lavoro

Ogni tappa di lavoro finisce con qualcosa da guardare o da giocare.

| Passo | Contenuto | Cosa vede il direttore |
|---|---|---|
| **G1** | Schema tattico (fase 1) e atlante 2D con le misure | 10 tavole di schemi: vie, zone, punti d'interesse |
| **G2** | Rilievo quasi piano e acqua (fasi 2-3) | le stesse tavole con il rilievo e i corsi d'acqua |
| **G3** | Rete e riempimento delle zone per **un** bioma (fasi 4-5), voxel nel gioco (fase 7) | una tappa giocabile in un solo bioma, senza punti d'interesse |
| **G4** | 2-3 tipi di punto d'interesse (fase 6) | la tappa giocabile con i punti d'interesse |
| **G5** | Secondo bioma, solo come file di dati | lo stesso generatore in un ambiente diverso |
| **G6** | Integrazione con l'Orda: posizioni difensive, ingresso a ondate, tappa invasa | la tappa giocata col timer |
| **G7** | Verifica della distruzione: mappe percorribili dopo una battaglia lunga | una partita di prova con il report delle misure prima e dopo |

## 8. Decisi prima di partire (2026-12-11)

Le quattro decisioni, prese con il direttore una alla volta. Le regole che ne nascono sono in
[regole-mappe.md](regole-mappe.md).

1. **Primo bioma:** la campagna temperata (borghi, fattorie, siepi, boschi, un fiume o un fosso).
2. **Forma della tappa:** entrambe, con misure variabili da una tappa all'altra. Quadrata (circa 260-320 m di lato) o
   allungata nel senso del viaggio (circa 220-280 × 360-440 m).
3. **Primi punti d'interesse:** deposito, relitto, campo nemico.
4. **Soglie provvisorie:**
   - dislivello ≤ 8 m;
   - 0-2 alture di 4-5 m, ognuna su un incrocio o su un punto d'interesse;
   - pendenza lungo le vie ≤ 10%;
   - 2-3 vie distanti ≥ 60 m;
   - zona aperta ≤ 40 m senza riparo;
   - nelle zone fitte un riparo ogni ≤ 8 m;
   - vista lungo una via ≤ 120 m;
   - campagna circa 40% fitta e 60% aperta lungo le vie;
   - 3-5 punti d'interesse a < 40 m da una via, con ≥ 2 accessi;
   - al massimo un corso d'acqua, che non blocca mai una via.
