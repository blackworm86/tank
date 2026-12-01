<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Spike voxel: progetto tecnico (S1)

Data: 2026-12-01 · Fase: S1 · Piano: [PLAN.md](PLAN.md) · Regole: [RULES-REF.md](RULES-REF.md)

Questo documento fissa le scelte tecniche dello spike, con le alternative scartate e il budget di ogni sistema.
I tempi in ms sono **stime da verificare**: le misure le fanno S2, S3 e S4. Le API di Bevy citate sono state
controllate nelle sorgenti locali della 0.20.1.

Controllo delle regole: `git log fc9b0d0.. -- structs.js damage.js fire.js` non restituisce nulla (2026-12-01).
Il riferimento `fc9b0d0` vale ancora.

## 1. Sintesi delle scelte

| Sistema | Scelta | Riserva |
|---|---|---|
| Memoria voxel | Brickmap a due livelli: griglia 128×128×32 di celle da 8³ voxel, brick solo dove serve | Griglia densa (a 256 m ci sta) |
| Renderer | Ray marching in un passaggio a schermo intero (fragment shader) che scrive colore e profondità | Mesh greedy per chunk, misurate solo su CPU |
| Pezzi dinamici | Volume denso proprio + trasformazione, disegnati come scatole con ray marching dentro | Mesh per pezzo |
| Fisica | Rapier (`bevy_rapier3d 0.37.0`); pezzi = composti di scatole; mondo = piastrelle voxel su richiesta | Avian 0.8.0 |
| Pezzi staccati e statica | Analisi per zona su copia densa, su un thread di lavoro, validata con un contatore di generazione | Ricerca locale sul thread principale |
| Thread | Simulazione sul thread principale, rendering sul thread di Bevy, analisi sul pool asincrono | - |
| Versioni | Quelle di PLAN.md, confermate | - |

## 2. Memoria dei voxel

**Struttura.**
- Griglia: 128 × 128 × 32 celle, un `u32` per cella (2 MiB). I due bit alti dicono il tipo:
  - vuota: i bit bassi tengono la distanza di salto (da 1 a 7 celle fino alla più vicina cella non vuota);
  - piena uniforme: i bit bassi tengono il materiale;
  - brick: i bit bassi tengono l'indice del brick.
- Brick: 8³ voxel, 2 byte per voxel (materiale, danno) = 1 KiB. Il danno va da 0 (integro) a 255, come `S.dmg`.
- Capienza: 131.072 brick = 128 MiB. Stima all'avvio: 45-50 mila brick. Un'esplosione nel terreno pieno ne crea
  fino a ~40; la prova di S3 (600 esplosioni) resta sotto la capienza.
- Mappa delle altezze: 1024 × 1024 `u16` (2 MiB), aggiornata a ogni modifica. Serve a unità, macerie e camera.
- Un brick tornato tutto aria o tutto uniforme si libera e torna nella lista dei liberi.
- La distanza di salto resta valida quando si toglie materia (è prudente). Si ricalcola solo attorno a una cella
  che da vuota diventa occupata (15³ celle).

**Sulla GPU.** Le stesse due strutture, con gli stessi byte:
- griglia: texture 3D `R32Uint` 128×128×32 (2 MiB);
- atlante dei brick: texture 3D `Rg8Uint` 512×512×256 (128 MiB), un brick = una regione 8³.

**Alternative scartate.**
- *Griglia densa:* 512 MiB di RAM e 512 MiB di VRAM, fattibile su questo PC ed è la più semplice. Scartata perché
  non regge mappe più grandi. Resta la riserva se la brickmap dà problemi.
- *64-tree:* attraversamento più veloce, modifiche e gestione dei nodi più complesse. È una leva se il passo sulla
  griglia domina il tempo.
- *SVDAG:* lento da modificare, e il danno per voxel rompe la condivisione dei nodi.
- *Octree classico:* troppi salti di puntatore per raggio.

**Budget.** RAM ≤ 140 MiB per il mondo. VRAM ≤ 130 MiB. Avvio (generazione + caricamento) ≤ 2 s dei 5 totali.

## 3. Renderer

**Scelta: ray marching, prima.** Un sistema nel programma `Core3d`, nell'insieme `Core3dSystems::MainPass`, prima
del passaggio opaco di Bevy. Disegna un triangolo a schermo intero; per ogni pixel il fragment shader lancia un
raggio e scrive colore e `frag_depth`. Le unità sono mesh Bevy normali, disegnate dopo: il test di profondità le
compone da solo.

- Attraversamento a due livelli: DDA sulla griglia con salto delle celle vuote, poi DDA sui voxel del brick.
- Luce: sole con ombra netta (un secondo raggio verso il sole), cielo come luce ambiente, nebbia in distanza.
- Colore: tavolozza per materiale (`FMCOL`), variazione per voxel da hash, voxel incrinati più scuri (dal danno).
- MSAA spento sulla camera (`Msaa::Off`); se serve, FXAA dentro il budget del post.
- Tempo GPU per passaggio da `RenderDiagnosticsPlugin`; CPU da Tracy.

**Perché fragment e non compute.** La matematica è identica e su una GTX 1080 Ti costa uguale. Il compute dovrebbe
scrivere su una texture e poi copiarla con la profondità: un passaggio in più senza vantaggi per lo spike.

**Perché prima il ray marching.** È la strada che porta rischio, e lo spike serve a misurare il rischio. Le mesh
greedy sono una tecnica nota che su questa scheda regge (stima: 2-6 milioni di triangoli). Visivamente i cubi sono
gli stessi. Il ray marching dà in più: nessuna rigenerazione di mesh dopo un'esplosione, ombre esatte senza shadow
map, costo che non cresce con le macerie.

**Come si misura l'altro (b).** Passo S2.5, solo CPU: un mesher greedy conta i quad di tutta la mappa e misura i ms
per rigenerare un chunk 32³ dopo un'esplosione. Tre numeri in `perf.tsv`. Il rendering delle mesh si fa solo se (a)
fallisce.

**Leve se (a) sfora, nell'ordine.**
1. Ombre a metà risoluzione.
2. Maschere a 64 bit per sotto-blocchi 2³ dentro il brick (meno letture per raggio).
3. Prepassaggio a bassa risoluzione che dà a ogni raggio il punto di partenza.
4. Una sessione Fable di debug (prevista dal piano), poi passaggio a (b).

**Stima del carico.** 2,07 milioni di pixel. Raggio primario ~20 letture, raggio d'ombra ~15: circa 73 milioni di
letture per frame. Alla distanza massima (160 m) un voxel copre 3 pixel, alla minima 13: non serve LOD.

**Budget GPU (≤ 10 ms).**

| Voce | ms |
|---|---|
| Mondo voxel: raggi primari | ≤ 3,5 |
| Mondo voxel: ombre | ≤ 2,5 |
| Pezzi dinamici | ≤ 1,0 |
| Unità, acqua, interfaccia (Bevy) | ≤ 1,5 |
| Post (tonemapping, FXAA) | ≤ 1,0 |
| Margine | 0,5 |

**Lacune dichiarate.** Le unità e i pezzi non proiettano ombra sul mondo voxel (non stanno nella brickmap). In S5
le unità avranno un'ombra analitica semplice. Niente occlusione ambientale all'inizio: si aggiunge solo se avanza
budget. Sono costi che il motore vero avrà e che lo spike non misura: vanno scritti in `SPIKE-NOTE.md`.

## 4. Pezzi dinamici

- Ogni pezzo ha un volume denso proprio (materiale, danno) e una trasformazione.
- Tre taglie, in un atlante 3D `Rg8Uint` 256³ (32 MiB): 16 posti da 64³, 256 da 32³, 1024 da 16³.
- Un pezzo più grande di 64 voxel su un lato si spezza lungo una griglia alla nascita.
- Disegno: una scatola per pezzo (istanze); il fragment shader fa il DDA nel volume locale, scrive `frag_depth`,
  scarta i raggi che non colpiscono. Profondità conservativa (`@early_depth_test`) per non perdere il test anticipato.
- Il pezzo riceve l'ombra del mondo (stesso raggio verso il sole).
- Quando si ferma, si riscrive nel mondo: per ogni voxel del mondo nel suo ingombro si campiona il volume del pezzo
  con la trasformazione inversa (niente buchi). Al più 2 pezzi per frame, gli altri aspettano dormendo.

**Alternative scartate.** *Resta oggetto per sempre:* i pezzi crescerebbero senza limite, e statica e colpi
successivi hanno bisogno di trovarli nella griglia. *Mesh per pezzo:* funziona, ma è un secondo renderer; resta la
riserva insieme a (b).

**Budget.** GPU ≤ 1,0 ms. VRAM 32 MiB. RAM ≤ 32 MiB. Riscrittura nel mondo ≤ 0,5 ms per frame.

## 5. Fisica

**Verifica (docs.rs, 2026-12-01).** Avian 0.8.0 e Rapier 0.36.1 usano entrambi parry3d 0.31 e la sua forma
`Voxels`: memoria a blocchi sparsi, `set_voxel` per modificarla, contatti voxel contro voxel dalla 0.21.
Avian offre `Collider::voxels(...)`, Rapier `ColliderBuilder::voxels(...)`. `bevy_rapier3d 0.37.0` dipende da
Bevy 0.20 e rapier3d 0.36.1.

**Scelta: Rapier**, con:
- *Pezzi* = corpi dinamici con collider composto da poche scatole (scomposizione greedy del volume, al più 12
  scatole; oltre, si scompone a risoluzione dimezzata).
- *Mondo* = collider statici `Voxels` a piastrelle da 8 m, costruiti su richiesta solo dove c'è un pezzo sveglio,
  con i soli voxel di superficie. Una piastrella si rifà quando una modifica la tocca e si butta quando non ha più
  pezzi vicini.
- Passo fisso a 60 Hz, gravità 12 m/s² (`collapse_g`). SIMD acceso, `parallel` spento all'inizio.
- Le 50 unità non usano la fisica: seguono la mappa delle altezze, come nel JS.

**Perché Rapier e non Avian.** La forma `Voxels` è nata per Rapier, che ha risolutore SIMD, isole e sonno collaudati
su pile grandi. Non ho misure dirette: è un giudizio. Avian è la prima alternativa da provare in S4 se Rapier delude,
e il cambio costa poco perché la geometria è la stessa.

**Alternative scartate.**
- *Contatti scritti a mano:* un risolutore con attrito e pile stabili è il classico pozzo di tempo.
- *Collider voxel contro voxel per ogni pezzo:* il costo cresce con la superficie a contatto, senza tetto. Si prova
  in S4 solo come confronto.
- *Un solo collider voxel per tutto il mondo:* costruzione lunga all'avvio e costo fisico a ogni esplosione, anche
  quando non cade niente.

**Budget.** Passo fisico ≤ 3 ms con 200 pezzi svegli. Costruzione di una piastrella ≤ 0,5 ms, fuori dal thread
principale, al più 4 per frame.

## 6. Pezzi staccati e statica

**Zone.** Ogni edificio registra alla nascita il suo ingombro (una "zona"). Le macerie fuori da un edificio creano
zone a piastrelle. Il terreno naturale non crolla e vale sempre come ancoraggio, come nel JS.

**Flusso dopo un danno.**
1. La modifica segna la zona come sporca e ne aumenta il contatore di generazione.
2. Ogni 0,3 s (`struct_settle`) la zona sporca si copia in un vettore denso (≤ 2 milioni di celle).
3. Un compito sul pool asincrono fa, sulla copia: ricerca dei componenti non ancorati (l'idea di `dropLoose`), poi
   la statica (l'idea di `staticsFail`: tenuta dal basso, carichi dall'alto, sezioni, piastre, ribaltamento).
4. Il risultato si applica solo se la generazione non è cambiata; altrimenti si rifà.
5. I componenti staccati diventano pezzi; le celle che cedono si tolgono dopo lo scricchiolio (`collapse_delay`).

**Alternative scartate.** *Riempimento su tutto il mondo:* 268 milioni di celle. *Ricerca locale sulla griglia viva:*
solo sul thread principale e con costo imprevedibile. *Connettività incrementale:* troppo complessa per uno spike.

**Budget.** Copia ≤ 0,5 ms sul thread principale. Ricerca ≤ 4 ms e statica ≤ 8 ms su un thread di lavoro (non
pesano sul frame). Al più 2 zone in analisi insieme.

**Cosa resta a S4.** S1 fissa l'architettura. La sessione Fable di S4 progetta il solutore: frattura alla nascita,
regola di posa, macerie, ribaltamento a cerniera, taratura di Rapier.

## 7. Flusso dei dati e thread

| Dove | Cosa |
|---|---|
| Thread principale (`FixedUpdate`, 60 Hz) | scenario e unità → modifiche al mondo → segno dei brick sporchi → invio e raccolta delle analisi → nascita dei pezzi → fisica → posa dei pezzi |
| Pool asincrono di Bevy | analisi delle zone, piastrelle dei collider, generazione della mappa all'avvio |
| Mondo di rendering | i brick sporchi arrivano su un canale; `write_texture` in `RenderSystems::PrepareResources`, al più 256 brick per frame |
| GPU | passaggio voxel → pezzi → opaco di Bevy → trasparente → post |

Il mondo voxel ha un solo scrittore (il thread principale): nessun lucchetto.

**Budget CPU del thread principale (obiettivo ≤ 9 ms).**

| Voce | ms |
|---|---|
| Scenario e 50 unità | ≤ 0,5 |
| Modifiche al mondo | ≤ 1,0 |
| Coda di caricamento (più ≤ 0,5 sul thread di rendering) | ≤ 0,5 |
| Copie delle zone | ≤ 0,5 |
| Nascita dei pezzi | ≤ 1,0 |
| Fisica | ≤ 3,0 |
| Posa dei pezzi | ≤ 0,5 |
| Resto di Bevy | ≤ 1,0 |

Le prime tre voci sono il budget "modifica + upload ≤ 2 ms" del piano.

**Memoria totale attesa.** RAM ~0,8 GB (375 MB di base misurati in S0) su 4. VRAM ~0,75 GB (559 MB di base) su 3.

## 8. Versioni

Confermate quelle di PLAN.md: Rust 1.100.1, Bevy `=0.20.1`, wgpu 30.0.2 (quello di Bevy).
Fisica: `bevy_rapier3d =0.37.0` (rapier3d 0.36.1, parry3d 0.31), aggiunta in S4. Alternativa: `avian3d =0.8.0`.
Niente altre dipendenze previste; se ne serve una si verifica su crates.io al momento e si fissa con `=`.
In `perf.tsv` si annota il backend grafico (Vulkan o DX12).

## 9. Tabelle a voxel da 25 cm

**La scala.** Nel JS `struct_res` vale 4 (`config.js:73`): la cella fine è già 25 cm. Quindi:
- i valori **per cella** si copiano 1:1 (non sono invarianti di scala: sono tarati a 4 celle per metro);
- le lunghezze in metri si moltiplicano per 4;
- i volumi in m³ si moltiplicano per 64.

**Materiali costruiti** (id dello spike = 16 + indice `FM`; da `structs.js` @fc9b0d0).
P peso, C carico, M momento, S sbalzo, I integrità, A mm assorbiti, T morso di proiettili e schegge, D durezza (`FMH`).

| FM | Nome | P | C | M | S m / voxel | I | A | T | D | Macerie |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | CONC | 1 | 400 | 150 | 6 / 24 | 60 | 60 | 0,05 | 0,62 | RUBC |
| 2 | BRICK | 0,9 | 250 | 60 | 1,5 / 6 | 40 | 40 | 0,1 | 0,72 | RUBB |
| 3 | PLAST | 0,85 | 200 | 50 | 1,5 / 6 | 30 | 25 | 0,35 | 0,8 | RUBC |
| 4 | ADOBE | 0,8 | 120 | 30 | 1 / 4 | 25 | 25 | 0,3 | 0,9 | ADOBE |
| 5 | WOOD | 0,35 | 80 | 130 | 3 / 12 | 30 | 12 | 0,8 | 1,1 | BEAM |
| 6 | METAL | 0,15 | 300 | 50 | 4 / 16 | 50 | 25 | 0,15 | 0,75 | RUST |
| 7 | RUST | 0,15 | 150 | 30 | 3 / 12 | 35 | 18 | 0,25 | 0,8 | RUST |
| 8 | RUBC | 0,8 | 20 | 5 | 0,5 / 2 | 15 | 20 | 0,5 | 1,05 | RUBC |
| 9 | RUBB | 0,75 | 20 | 5 | 0,5 / 2 | 15 | 20 | 0,5 | 1,05 | RUBB |
| 10 | BEAM | 0,4 | 120 | 150 | 4 / 16 | 35 | 15 | 0,6 | 0,55 | BEAM |
| 11 | TILE | 0,7 | 60 | 10 | 1 / 4 | 15 | 10 | 0,6 | 1 | RUBB |
| 12 | BAG | 0,6 | 40 | 10 | 0,5 / 2 | 40 | 30 | 0,2 | 1,15 | BAG |
| 13 | HAY | 0,2 | 15 | 5 | 0,5 / 2 | 15 | 5 | 1 | 1,3 | HAY |
| 14 | CLOTH | 0,05 | 5 | 5 | 2 / 8 | 5 | 1 | 1 | 1,4 | RUBC |
| 15 | STRIPE | 0,15 | 300 | 50 | 4 / 16 | 50 | 25 | 0,15 | 0,78 | RUST |
| 16 | RAID | 0,15 | 200 | 40 | 3 / 12 | 40 | 25 | 0,15 | 0,78 | RUST |
| 17 | JUNK | 0,3 | 30 | 15 | 2 / 8 | 20 | 15 | 0,5 | 1,15 | RUST |
| 18 | GLASS | 0,3 | 10 | 5 | 0,5 / 2 | 3 | 2 | 1,5 | 1,5 | RUBC |
| 19 | TYRE | 0,2 | 200 | 100 | 0,5 / 2 | 40 | 20 | 0,3 | 1,1 | RUBC |
| 20 | DECK | 0,4 | 300 | 150 | 4 / 16 | 35 | 15 | 0,6 | 1 | BEAM |
| 21 | ASPH | 1 | 400 | 150 | 6 / 24 | 50 | 50 | 0,05 | 0,62 | RUBC |
| 22 | STEEL | 0,3 | 500 | 300 | 12 / 48 | 70 | 40 | 0,1 | 0,7 | RUST |
| 23 | PAVE | 1 | 400 | 150 | 6 / 24 | 45 | 40 | 0,05 | 0,62 | RUBC |

Si piegano invece di frantumarsi (`FMBEND`, blocchi doppi alla posa): WOOD, METAL, RUST, BEAM, STRIPE, RAID, TYRE,
DECK, STEEL.

**Terreno naturale (id 1-6): proposta nuova, non copiata.** Nel JS il terreno è una mappa di altezze scavata da
una sfera di raggio `r × VHARD`, senza integrità. Nello spike ogni voxel ha integrità, quindi la ricavo perché il
cratere del colpo di riferimento resti uguale: `I = 215 × (1 − VHARD / 1,2)²`.

| id | Nome | VHARD | I | A (mm) | T | Cratere del cannone |
|---|---|---|---|---|---|---|
| 1 | BED | 0 | non si danneggia | ferma tutto | 0 | nessuno |
| 2 | SAND | 1 | 6 | 6 | 0 | 2,1 m = 8,4 voxel |
| 3 | DIRT | 1 | 6 | 8 | 0 | 2,1 m = 8,4 voxel |
| 4 | ROCK | 0,55 | 63 | 50 | 0 | 1,16 m = 4,6 voxel |
| 5 | RED | 0,5 | 73 | 45 | 0 | 1,05 m = 4,2 voxel |
| 6 | ROAD | 0,95 | 9 | 30 | 0 | 2,0 m = 8 voxel |

I valori A e T del terreno sono inventati per lo spike. Differenza dal JS: lo spike scava sfere vere, quindi può
fare grotte; il terreno non crolla. Se serve cambiare il design, va in `SPIKE-NOTE.md` e decidi tu.

**Danno.** Forza di un colpo: `struct_dmg × danno^struct_dmg_exp` = 8 × 110^0,7 = **215** per il cannone (danno 110).
Ogni voxel toccato accumula `255 × quota / I` nel byte di danno; a 255 sparisce.

| Regola | JS | Spike (voxel) |
|---|---|---|
| HE cannone, raggio | 2,1 m × `struct_he_r` 1,2 = 2,52 m | 10,1 voxel; ~4.300 voxel toccati, ≤ 64 brick |
| HE 105 mm, raggio | 3,59 m × 1,2 = 4,31 m | 17,2 voxel; ~21.500 voxel toccati, ≤ 216 brick |
| Decadimento HE | `(1 − d)²` con bordo irregolare (0,85-1,15) | uguale |
| Un colpo di cannone toglie | - | cemento 4,8 voxel di raggio, mattone 5,7, legno 6,3, acciaio 4,3 |
| AP: passo e corsa | mezza cella, 40 m | mezzo voxel, 160 voxel |
| AP: forza per cella | `struct_ap_k` 1,6 × quota di penetrazione rimasta | uguale |
| AP: bordo del foro | `struct_ap_hole` 0,6 × raggio, minimo 1,5 celle | 5 voxel per il cannone |
| AP: 90 mm nel cemento | 60 mm per cella | 1,5 voxel (37 cm) |
| Scheggiatura | `struct_chip` 0,2 m (pesante × 1,8) | 0,8 voxel (1,4) |
| Proiettile | `struct_bullet` 6 × T (pesante × 3); vicini a metà | uguale |
| Cella incrinata | regge `1 − struct_weak` 0,8 × danno | uguale |

**Statica e crolli.**

| Regola | JS | Spike |
|---|---|---|
| Sbalzo | `statics_span` 1 × S | colonna "voxel" della tabella |
| Carico, momento | `statics_load` 1, `statics_moment` 1; momento = peso × metri | uguale; sbalzo in voxel ÷ 4 |
| Ribaltamento | `statics_tip` 0,3 m | 1,2 voxel |
| Giri per controllo | `statics_iter` 3, ogni `struct_settle` 0,3 s | uguale |
| Scricchiolio | `collapse_delay` 0,7 s | uguale |
| Briciola → polvere | `collapse_min` 0,06 m³ | 4 voxel |
| Blocco → macerie | `collapse_block` 0,08 m³ | 5 voxel |
| Lato dei blocchi a 7 m/s | `collapse_chunk` 2,6 m | 10 voxel (doppio se si piega) |
| Celle rotte lungo le crepe | `collapse_frac` 0,15 | uguale |
| Danno a chi sta sotto | `collapse_dmg` 80 per m³, fino a 3 m³ | 1,25 per voxel, fino a 192 voxel |
| Gravità dei pezzi | `collapse_g` 12 m/s² | uguale (la fisica lavora in metri) |

Ogni valore copiato in `spike.toml` porta la fonte accanto, per esempio `# da structs.js FMHP @fc9b0d0`.

**Fuoco (S3.6).** Lo stato di combustione **non** richiede un campo per voxel. Come nel JS, i voxel che bruciano sono
pochi (al più 400): stanno in una lista a parte con posizione e scadenza, e il danno del fuoco passa dal byte di
danno che c'è già. Un byte in più per voxel costerebbe il 50 % in più di memoria dei brick (128 MiB → 192 MiB a
256 m) per servire 400 voxel alla volta.

## 10. S2 in passi (una seduta Opus ciascuno)

| Passo | Lavoro | Prova |
|---|---|---|
| **S2.1** Mondo in memoria | `VoxelWorld` (griglia, brick, mappa delle altezze), tabella materiali da `spike.toml`, generatore del rilievo (cresta con gola, mesa, scarpata, colline, fiume con guado), ~20 edifici a scatola e le tre strutture di prova di S4 | `cargo test` verde (lettura e scrittura, da uniforme a brick, liberazione); immagine dall'alto `evidence/s2-1-map.png`; riga in `perf.tsv` con brick, RAM, ms di generazione |
| **S2.2** Primo passaggio voxel | Caricamento di griglia e atlante, passaggio a schermo intero in `Core3d`, solo raggi primari, colore per materiale, `frag_depth`; un cubo Bevy coperto e che copre | Screenshot `s2-2-first-pass.png`; ms GPU del passaggio e fps da una vista fissa |
| **S2.3** Camera e luce | Camera RTS (pitch 33°-56° legato allo zoom, distanza 35-160 m), ombra del sole, tavolozza, variazione per voxel, nebbia, piano d'acqua | Tre viste (vicina, media, lontana), ognuna con screenshot, fps, ms peggiore, ms GPU |
| **S2.4** Misura | Volo di camera automatico di 60 s su tutta la mappa; leve del §3 solo se servono, nell'ordine | Peggiore ≤ 16,6 ms, GPU ≤ 10 ms, VRAM ≤ 3 GB, avvio ≤ 5 s: **sì/no di S2** |
| **S2.5** Riserva misurata | Mesher greedy solo su CPU | Quad di tutta la mappa, ms per rifare un chunk 32³, triangoli stimati, in `perf.tsv` |

Se S2.4 dà no: sessione Fable di debug, poi eventualmente il passaggio a (b).

## 11. S3 in passi (una seduta Opus ciascuno)

| Passo | Lavoro | Prova |
|---|---|---|
| **S3.1** Sfera HE | Danno a sfera con decadimento e integrità, voxel tolti, brick creati e liberati, mappa delle altezze e distanze di salto, coda dei brick sporchi verso la GPU; clic = colpo di cannone | Test: muro di cemento, raggio tolto 4,8 ± 1 voxel; terra, cratere 8,4 ± 1 voxel. Screenshot del cratere; ms di modifica e di caricamento |
| **S3.2** AP e scheggiatura | Tunnel con penetrazione spesa per materiale, bordo del foro, scoppio finale; scheggiatura dei proiettili | Test: 90 mm contro due voxel di cemento (ne passa 1,5); vetro e legno cedono ai proiettili, il cemento no. Screenshot del tunnel in una casa |
| **S3.3** Prova di carico | 20 esplosioni al secondo per 30 s, a seme fisso, su edifici e terreno, camera in movimento | Modifica + caricamento ≤ 2 ms per frame (peggiore e 99° percentile), brick usati, VRAM, frame ≤ 16,6 ms: **sì/no di S3** |
| **S3.4** (solo se serve) | Ottimizzazione di ciò che sfora | Ripetizione di S3.3 |
| **S3.5** Mappe grandi | `[world] size_m` e `[map]` scalati a 512 m e 1024 m. L'atlante cresce con i brick: a 256 m ne servono 32.535, a 512 m circa 130.000 (al limite dei 131.072, quindi atlante da 262.144 = 256 MiB), a 1024 m circa 520.000 (atlante da 524.288 = 512 MiB, 128 strati di brick: la texture è 512×512×1024, sotto il limite di 2048 delle texture 3D). `max_cell_steps` cresce con la griglia. | Volo di 60 s su 512 m e su 1024 m; estratto HE di S3.3 su 1024 m. Righe in `perf.tsv` con brick, VRAM, RAM, avvio; il primo budget che si rompe e la leva scelta |
| **S3.6** Fuoco, fumo e acqua semplice (due sedute: a) fuoco e acqua, b) fumo e prova insieme) | **Fuoco:** come `fire.js`. È una lista di fuochi accesi (al più `fire_max` 400), ognuno su un voxel con la sua scadenza. Ogni mezzo secondo ogni fuoco toglie `fire_burn` 0,12 dell'integrità al secondo al suo voxel, passando dal byte di danno. Poi può accendere un vicino con probabilità `fire_spread` 0,08 × quanto il materiale brucia (`FMFIRE`), il doppio verso l'alto. Il voxel bruciato sparisce, quindi alimenta i crolli di S4. Il fuoco a terra striscia sull'erba e sul terreno secco con `fire_ground_*`. **Fumo:** griglia di celle da 1 m (256 × 16 × 256 = 1 MiB, una texture `R8`) aggiornata 10 volte al secondo sulla CPU: sorgenti (fuochi, cortine), diffusione, vento, diradamento. Si caricano solo le fette cambiate. Il ray marcher accumula la densità lungo il raggio fino al primo voxel colpito. Linea di vista: `smoke_between(a, b)` somma la densità sulle celle da 1 m tra due punti, e oltre una soglia la vista è bloccata; le unità la chiamano come oggi chiamano il controllo dei muri. **Acqua:** un materiale `WATER` nei voxel, disegnato semitrasparente dal ray marcher, al posto del piano d'acqua di oggi (che allaga ogni cratere sotto gli 8 m su tutta la mappa). All'avvio il fiume si riempie di `WATER` fino al suo livello. Ogni tick un numero limitato di voxel d'acqua scende nell'aria sotto di sé o si allarga di lato verso l'aria più bassa, quindi un cratere accanto alla riva si riempie a vista. Niente onde né pressione. | Scena: un edificio di legno che brucia, due cortine fumogene, un cratere HE accanto alla riva che si allaga, il tutto con i colpi di S3.3. Righe in `perf.tsv` con ms di CPU di fuoco, fumo e acqua (separati e insieme), ms di GPU del fumo, frame peggiore e p99; screenshot; test: il legno brucia e sparisce, il cemento no; il fumo blocca la linea di vista e si dirada; il cratere si riempie fino al livello del fiume e non oltre |

Il piano stimava una o due sedute per fase. Questa divisione ne prevede 5 per S2 e 4-5 per S3.

## 12. Rischi

| Rischio | Segnale | Risposta |
|---|---|---|
| Il ray marching supera i 10 ms | S2.2 già sopra i 5 ms con i soli raggi primari | Leve del §3, poi (b) |
| Le piastrelle voxel di Rapier danno urti fantasma ai bordi | pezzi che saltano sulle giunture | `combine_voxel_states` di parry, oppure Avian |
| 200 pezzi svegli superano i 3 ms | S4 | meno scatole per pezzo, `parallel`, sonno più aggressivo |
| La statica a zone è troppo lenta su un edificio grande | analisi > 8 ms | zone più piccole, analisi a strati |
| La capienza dei brick finisce | contatore al limite in S3.3 | atlante a 262.144 brick (256 MiB) |
| Su 1024 m l'avvio supera i 5 s | generazione stimata 16 × 165 ms ≈ 2,6 s più il caricamento di ~550 MiB | generazione su più thread, poi streaming per zone |
| Il pathfinding non regge mappe da 1024 m | fuori dallo spike | da ripensare nel porting del gameplay, non ora |
| Il fumo costa troppa GPU | passo opaco sopra i 6 ms con le cortine | meno passi nel volume, metà risoluzione, fumo solo entro la nebbia |
| L'acqua a voxel crea troppi brick lungo il fiume | brick vivi in forte crescita in S3.6 | livello d'acqua per colonna al posto dei voxel |
