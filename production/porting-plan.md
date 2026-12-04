# Porting di Rustline Commander a Rust + Bevy: il piano (bozza)

Data: 2026-12-01. Decisione: strada A dello spike voxel, "Procedi col porting completo" (il direttore). Motore e
struttura: [ADR-0001](../docs/architecture/adr-0001-engine-rust-bevy.md). Prove dello spike:
[SPIKE-NOTE.md](../prototypes/rustline-voxel-spike-2026-11-27/SPIKE-NOTE.md).

## Le scelte del direttore (2026-12-01)

- **Il JS come riferimento a scatti:** `prototypes/rustline-commander/` continua nella sua sessione. Ogni fase del
  porting copia le regole da un commit fissato e lo scrive qui; si riallinea all'inizio della fase, non durante.
- **Prima una fetta verticale:** presto qualcosa di giocabile, poi si allarga.
- **Il codice nella `src/` della radice:** workspace Cargo alla radice, test in `tests/`, dati in `config/`.
- **Il JS si congela a scaglioni** (2026-12-02, "Sì, scrivila"). Lo scopo: il JS non deve allungare il porting, ma
  resta il banco di prova per ciò che Rust non ha ancora.
  1. **Congelati nel JS da subito**, perché già portati o in porting: mondo, carro, distruzione e crolli, fanteria e
     percorsi, predoni e combattimento, acqua, fuoco e fumo. Si cambiano solo in Rust. Un difetto trovato giocando
     il JS su uno di questi sistemi si corregge in Rust, non nel JS.
  2. **Ancora vivi nel JS:** i sistemi che Rust non ha (campagna, officina e moduli, fazioni e morale, reclutamento,
     formazioni, HUD e minimappa, mappe grandi). Ognuno si congela quando comincia la sua fase di porting, al commit
     fissato che la fase cita qui.
  3. **Fuori dalla regola:** i modelli Blender, lo Studio e la pipeline degli asset non dipendono dal motore.
  4. **Alla fine del porting** si sviluppa solo in Rust e `prototypes/rustline-commander/` diventa sola lettura.
  - Da portare dal JS già congelato: l'iterazione 191 (commit `3061b22`). Una meta irraggiungibile fa girare l'A*
    fino al tetto di nodi, e l'unità, arrivata al nodo più vicino, ne chiede un'altra a ogni pensiero: 10 fps con
    una dozzina di predoni sulla riva di un fiume. La correzione JS ricorda la meta mancata per `path_fail_wait`
    secondi (4) entro `path_fail_r` metri (8). `src/systems/pathing.rs` ha lo stesso ripiego sul nodo più vicino.
    Portata il 2026-12-02 (Stato, «Percorsi verso mete irraggiungibili»).
- **Tutto il JS congelato** (2026-12-02, "sì tutto, da qui in avanti basta pasticci su JS, portiamo tutto su rust e
  quando hai finito andiamo avanti con lo sviluppo"). Sostituisce i tre scaglioni qui sopra.
  - `prototypes/rustline-commander/` al commit `35266ce` è solo un riferimento da leggere: nessuna eccezione (finite
    quelle di i192, i193 e del banco di prova dell'IA).
  - **Traduzione quasi letterale** dal JS, non riprogettazione. Uno scarto si scrive nello Stato della fase, con il
    motivo.
  - **Fasi più leggere:** ogni sotto-fase si chiude con i test e una schermata; il direttore prova a gruppi.
  - **Quattro sessioni in parallelo**, ciascuna sulla sua area:
    - porting principale (IA, combattimento, aspetto visivo pari al JS: luci, AA, tonemapping, ombre, modelli glTF
      di Blender; poi le squadre complete della fase 6);
    - campagna e fazioni (campagna, settori, territorio, guarnigioni, storylet, missioni, morale, dottrina, economia,
      caserme, campi, partita e salvataggi, intel, ricognizione);
    - interfaccia e officina (HUD completo, nebbia, mappa tattica e minimappa, loadout, moduli, officina);
    - mappe grandi (biomi, strutture B1-B9, ponti e guadi, alberi, strade, i resti della P1) in `src/world/`.
  - **Tronco su `tank/main`:** ogni sessione lavora sul suo ramo, prima di spingere fa `git fetch tank && git rebase
    tank/main`, e spinge solo dopo "Accetto e pusha" del direttore. I file comuni (`src/lib.rs`, `src/main.rs`,
    `src/core/cli.rs`, i `mod.rs`, `data/schema/fields.toml`, `Cargo.toml`) si toccano solo aggiungendo in coda.
- **L'ordine del porting principale dopo la V3b** (2026-12-04, "A: rifiniture, poi V4"). La V3c (i modelli dei
  mezzi dei predoni e delle unità) non si fa da sola: quei mezzi non esistono ancora nella battaglia del Rust.
  1. Le rifiniture della V3 su ciò che esiste: sul carro ruote, cingoli, molle, antenna e la torretta che vola
     nello scoppio; sui soldati il colpo sopra la posa, il busto verso il bersaglio, le facce piatte.
  2. La V4: bloom, fumo, fuoco, lampi, traccianti.
  3. La **V5, l'invecchiamento degli edifici** (il direttore, 2026-12-04: "Subito dopo la V4"): lo shader di
     js/structs.js structWeatherShader (regole A4/A7) nello shader dei voxel: variazione per cella di 25 cm e colori
     spenti, intonaco che si stacca fino al mattone, ruggine a chiazze con colature sul metallo, legno ingrigito e
     tegole spaiate, colature sui muri, polvere in alto, sporco al piede, macchie larghe.
  4. I tre lavori piccoli lasciati dalla campagna (qui sotto, "In coda dopo la V4").
  5. Le squadre complete (fase 6), con i trasporti e i loro modelli.
  - La fase **P15, i mezzi dei predoni** (tabella qui sotto) è passata alla sessione della campagna (il direttore,
    2026-12-04: "Sì, alla campagna"), nel suo modulo, con piccoli agganci concordati nei file della battaglia.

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
| **P15** | I mezzi dei predoni (decisione del 2026-12-04): moto (col motociclista e la bottiglia incendiaria), buggy, technical, camion, carro, semovente, il boss. Si portano dal JS @`35266ce` con la loro IA e le loro armi, poi prendono i modelli Blender (`raider_*.glb`, js/assets.js RAIDER_ROLE, makeAssetVehicle col suo rig: ruote, sterzo, sospensioni). Dopo le squadre complete (fase 6). | I mezzi combattono in una missione; test delle regole, schermata dei modelli in gioco. |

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
- **P2 fatto** (2026-12-02): il carro, alle regole di `js/systems/tank.js`, `combat.js` e `loadout.js` al commit
  **2d9cd4d**. I numeri sono in `config/game.toml` (`[tank]`, `[gun]`, `[[shell]]`, `[damage]`), ognuno con la sua chiave
  di config.js.
  - Lo scafo è quello leggero col 75 mm (8,75 m/s, 75 gradi/s). Si guida con WASD; Bloc Maiusc libera la velocità
    piena, altrimenti va al passo della fanteria (3,8 m/s), come nel JS.
  - Viaggia sul terreno sotto l'acqua. I guadi lo rallentano; l'acqua da 1,3 m e i gradini oltre 1,5 m lo fermano;
    le rampe no.
  - Valgono le lezioni del JS sul carro che si blocca: impronta fitta 5 x 7, scivolata lungo l'ostacolo, sterzata
    sull'angolo, e dopo 0,8 s di spinta senza moto la posa libera più vicina (`src/systems/tank.rs`).
  - La torretta segue il mouse a 50 gradi/s. Il punto di mira sta lungo la torretta, alla distanza del mouse, fino a
    55 m.
  - La linea di tiro è lo stesso arco del proietto: chiara fino al primo ostacolo, poi rossa, con la X sull'ostacolo.
    Un blocco sull'ultimo punto è l'arrivo, non un ostacolo, come in `view.js`. L'ellisse di mira cambia colore:
    ricarica, bloccata, in punteria, in rotazione.
  - Dispersione, rosa ellittica, ricarica 2,2 s, Tab per HE o AP, rastrelliera 60/40.
  - I colpi usano il danno di S3 dello spike (`src/world/damage.rs`): HE scava una sfera; AP fa un tunnel coi suoi
    110 mm, che calano con la distanza. Il brickmap ora si modifica (`set`, `commit`, mattoni liberati e riusati,
    distanze di salto rifatte a scatola) e le celle cambiate salgono sulla GPU a pezzi (`upload_voxels`).
  - La camera segue il carro con lo sguardo verso il mouse; Q/E girano la vista di un quarto (iterazione 122 del JS).
  - Le corse automatiche hanno uno script che mira 30 m avanti e tiene premuto il grilletto, così misurano anche i
    colpi.

  Non ancora portati: il danno alle unità (non ce ne sono fino a P4-P5), gli ostacoli costruiti che il carro schiaccia o
  che lo fermano (con gli edifici, P3), la mitragliatrice coassiale, il rinculo della camera, gli altri scafi e cannoni.
  Il modello è fatto di scatole fino al modello Blender. L'acqua sopra un cratere resta sospesa: l'acqua che scorre
  arriva con le geografie (P6+).

  La prova:
  - `cargo test --release`: 135 test verdi (100 unitari, 3 di avvio, 2 sul carro su mappe vere in
    `tests/tank_drive.rs`, 30 di documentazione). Su tre semi un guidatore
    semplice fa 119-256 m in 30 s senza sblocchi, e il colpo cade a 0,3 m da dove dice la linea di tiro.
  - smoke (1380 frame, due colpi a segno): media 2,4 ms (424 fps), p99 3,2 ms, peggiore 5,1 ms, 0 frame sopra
    16,6 ms. Modifica dei voxel al massimo 0,21 ms per colpo, scrittura sulla GPU al massimo 0,16 ms.
  - screenshot `production/qa/evidence/porting-p2-crater.png`: il carro, la linea e il cratere, 411 fps.
  - screenshot `porting-p2-line-of-fire.png`: seme 73, mira a 48 m. Linea chiara fino al rilievo, rossa oltre, con la
    X; due crateri.

  Nota: il carro nasce nel punto asciutto più vicino al centro, rivolto a sud. Su qualche seme guarda subito una riva
  e va fatto girare in retromarcia, come nel JS.
- **P3 fatto** (2026-12-02): gli edifici, la statica e i crolli, riscritti dall'S4 dello spike (S4-SOLVER.md, con le
  correzioni S4.7-S4.8). I numeri sono in `config/game.toml`: i materiali costruiti, poi `[structures]`, `[collapse]`,
  `[physics]` e `[collapse_run]`, ognuno con la sua fonte.
  - La mappa ha i suoi edifici (`src/world/structures.rs`): la fila di prova (torre di 12 piani, casa di mattoni,
    torre dell'acqua) a ovest del centro e 20 edifici a scatola lontani dal centro, dove nasce il carro. Ogni edificio
    è una zona.
  - Il solutore (`src/world/collapse.rs`, `statics.rs`) copia la zona toccata, cerca i pezzi staccati e fa i giri di
    statica del JS (`structCheck`) su un thread di lavoro. Lo scricchiolio dura 0,35-1,05 s, poi la caduta piano per
    piano.
  - I pezzi sono corpi Rapier (`src/systems/physics.rs`) su piastrelle di 8 m fatte di scatole. Gli urti spezzano
    vicino al punto e scavano crateri; i pezzi fermi si posano nel mondo a fette e le macerie si versano a cumulo
    (`src/world/settle.rs`). Il regolatore tiene la fisica sotto i 2,5 ms.
  - `src/systems/destruction.rs` tiene insieme tutto in un passo fisso, nell'ordine dello spike. I pezzi si vedono come
    mesh dei loro voxel, illuminate come il mondo (`src/presentation/pieces_view.rs`).
  - Due correzioni rispetto allo spike, ognuna con il suo test di regressione visto fallire prima:
    - una caduta riversa come macerie la metà dei voxel schiacciati arrotondata per difetto. Prima un voxel che cedeva
      da solo tornava dov'era e cedeva di nuovo senza fine (la casa scricchiolava per sempre);
    - ciò che il solutore toglie col registro spento segna le zone accanto. Prima le macerie appoggiate a un pezzo che
      partiva restavano sospese.
  - Il comando `--collapse <cartella>` fa la prova da solo: inquadra la fila, taglia i pilastri sud della torre e
    l'angolo della casa, scatta tre screenshot, stampa i controlli ed esce con errore se uno fallisce.

  Non ancora portati: i ponti (B8, in attesa), il fuoco che fa crollare (P6+ con fuoco e fumo), la polvere visibile (i
  punti ci sono in `Destruction::puffs`, il fumo arriva in P6+). I colpi del carro scavano già gli edifici, e la statica
  li fa crollare.

  §14 punto 7 dello spike (l'angolo della casa che non cade per un solo HE) resta com'è: la regola del JS tiene appeso
  ciò che ha un voxel qualunque sopra. Il taglio a L lo fa cadere. È da rivedere col direttore quando arrivano i colpi
  sulle case in partita.

  Comportamento noto: le rovine che cadono nell'impronta del loro edificio restano sotto la statica dell'edificio
  (§14 punto 6). Si assestano di solito in 20-40 s; di rado scricchiolano fino a un minuto. I test aspettano fino a
  150 s, la corsa automatica fino a 120 s.

  La prova:
  - `cargo test --release`: 183 test verdi (139 unitari, 3 di avvio, 2 sul carro, 3 sui crolli in `tests/collapse.rs`,
    36 di documentazione). I crolli girano in linea, con la mappa vera del seme 1955 e con quella del seme
    3610694171, dove la casa scricchiolava per sempre;
  - i controlli automatici di S4-SOLVER.md §11 su torre, casa ed entrambe: 0 voxel sospesi, conservazione 91,7-99,8 %,
    0 pezzi vivi alla fine, ultima posa 1,5-8,5 s dopo l'ultimo urto;
  - `--collapse`, tre corse su tre mappe: tutti i controlli superati. Fine 21-25 s dopo i tagli, 44-66 pezzi nati,
    203-235 pose, media 2,0-2,4 ms (420-509 fps), p99 2,6-3,1 ms. Modifiche del passo al massimo 1,6-1,8 ms (tetto
    4 ms), passo di fisica al massimo 3,6-4,2 ms. Un frame per corsa supera 16,6 ms (40-55 ms): è il frame del taglio,
    dove la corsa conta i voxel di partenza (33 milioni di letture) per la conservazione. È il costo della misura, non
    del gioco;
  - smoke con i crolli attivi: media 2,5 ms (393 fps), p99 3,5 ms, peggiore 5,5 ms, 0 frame sopra 16,6 ms;
  - screenshot `production/qa/evidence/porting-p3-before.png`, `porting-p3-fall.png` (la torre si stacca in pezzi) e
    `porting-p3-after.png` (la torre a terra verso sud, macerie e pezzi posati, l'angolo della casa caduto).
- **P4 fatto** (2026-12-02): la squadra di fanteria, i suoi ordini e la pausa tattica, riscritti dal JS (squads.js,
  entities.js, unitstep.js, play.js, ordermenu.js). I numeri sono in `config/game.toml`, sezioni `[pathing]`,
  `[infantry]`, `[[role]]`, `[command]` e `[squad_run]`, ognuno con la sua chiave di config.js.
  - Il percorso (`src/systems/pathing.rs`): una griglia di celle da 1 m letta dalle colonne di voxel (cima, acqua,
    materiale), riletta solo dove il mondo cambia (un contatore per colonna in `brickmap.rs`). A* con gradino di 1 m in
    salita e 3 m in discesa, guadi più cari e più lenti, acqua profonda vietata, ripiego sul nodo più vicino.
  - La squadra (`src/systems/infantry.rs`): fuciliere, mitragliere ed esploratore nascono 6 m dietro il carro. "Vai"
    li mette in cerchio attorno al clic, ognuno sul posto libero più vicino; "al riparo" cerca i posti con copertura
    attorno al clic (un vicino più alto da 1 a 8 m, la nuda terra solo da 3 m). Ognuno cammina al passo del suo ruolo,
    gira verso dove va, ricalcola se non avanza, si tiene a distanza dagli altri; fermo, si accovaccia se ha
    copertura.
  - La modalità comando (`src/presentation/squad_view.rs`): Spazio ferma il tempo (cornice gialla, "PAUSA TATTICA"),
    WASD sposta la vista; in pausa 1 o il clic sinistro su un uomo sceglie la squadra se sente la radio (28 m dal
    carro); il clic destro la manda al riparo, Maiusc+clic destro la manda e basta. Anelli, percorsi, rombi sui posti,
    il segno dell'ordine, la riga della squadra in basso.
  - Il comando `--squad <cartella>` fa la prova da solo: pausa, sceglie la squadra, ordina il riparo 2 m a nord della
    casa di mattoni, due screenshot, stampa dove sono finiti gli uomini ed esce con errore se meno di due sono al
    coperto.

  Non ancora portati: il menu tenendo premuto il tasto, l'orientamento trascinato, le tappe in coda, le formazioni,
  la radio senza pausa (arriva con P6+); i modelli Blender dei soldati (per ora scatole del colore del ruolo).

  La prova:
  - `cargo test --release`: 197 test verdi (150 unitari, 3 sulla fanteria in `tests/infantry.rs`, gli altri come in
    P3). I test della fanteria girano sulla mappa vera del seme 1955: la squadra nasce dietro il carro e sente la radio,
    va a 20 m in meno di 15 s, si ripara dietro la casa con tre posti coperti e almeno due uomini accovacciati;
  - `--squad`: i tre uomini arrivano in 1,5-3,7 s, tutti e tre accovacciati al coperto. Media 1,4-1,8 ms (546-732 fps),
    0 frame sopra 16,6 ms;
  - screenshot `production/qa/evidence/porting-p4-orders.png` (la pausa, la squadra scelta, i percorsi e i posti) e
    `porting-p4-cover.png` (i tre al coperto contro il muro nord della casa).
- **P5 fatto** (2026-12-02): i predoni, il fuoco e la missione, riscritti dal JS (unitstep.js, combat.js, tactics.js,
  raiders.js, campaign.js, hud.js). I numeri sono in `config/game.toml`, sezioni `[[role]]` r_rifle, `[combat]`,
  `[enemy]`, `[mission]`, `[hud]` e `[mission_run]`, ognuno con la sua fonte. **Con P5 la fetta verticale è finita.**
  - Il fuoco (`src/systems/combat.rs`): ognuno spara al nemico più vicino che vede entro la gittata della sua arma. La
    probabilità di colpire è quella del JS: distanza, chi cammina, copertura pesante o leggera, ×1,7 contro un veicolo.
    La vista è una linea che passa sopra le cime della griglia del percorso.
  - Il carro ha 300 punti. I proiettili di fucile passano per lo 0,12 e per la faccia colpita: fronte 0,5, fianco 1,
    retro 1,7.
  - La coassiale spara col tasto destro fuori dalla pausa, al predone più vicino alla linea del mouse.
  - L'esplosione di un colpo ferisce i predoni entro il raggio del colpo × 1,8, l'AP meno. La squadra non viene
    colpita (nel JS non c'è fuoco amico).
  - Sopra 2 m/s il carro schiaccia i predoni sotto lo scafo.
  - L'IA dei predoni: una pattuglia di tre gira per quattro punti. Appena uno vede un nemico o viene colpito, tutto il
    gruppo è in allerta. Allora si tiene a 0,75 della gittata, si avvicina o arretra, cerca copertura ogni 3 s e si
    calma dopo 14 s senza vedere nessuno. Si butta di lato davanti al carro che gli viene addosso e scappa quando ha
    perso il 60 % degli uomini.
  - La missione (`src/systems/mission.rs`): l'uscita in diagonale dal centro, all'asciutto, con raggio 10 m; la
    pattuglia a metà strada. Con Invio all'uscita la missione è vinta; col carro distrutto è persa. La squadra
    distrutta non è una sconfitta.
  - Lo schermo (`src/presentation/hud.rs`): in alto a destra la barra del carro (rossa sotto il 35 %), la distanza
    dall'uscita o "USCITA - Invio", i predoni e la squadra. Poi i traccianti, l'anello e il palo dell'uscita, le barre
    dei feriti.
  - La schermata di fine ferma il tempo e mostra tempo, uccisi, perdite, carro e colpi. R o Invio ricominciano,
    rilanciando il gioco con gli stessi argomenti.
  - Il comando `--mission <cartella>` gioca da solo:
    - manda la squadra contro la pattuglia e la coassiale spara al predone più vicino;
    - poi posa il carro all'uscita e preme Invio;
    - poi mostra a mano la sconfitta;
    - scatta quattro screenshot ed esce con errore se non c'è vittoria o se nessun colpo va a segno.

  Decisioni prese dove il JS non bastava:
  - la vittoria è il carro nella zona d'uscita più Invio;
  - la sconfitta è solo il carro distrutto;
  - la pattuglia sta a metà strada tra il carro e l'uscita;
  - ricominciare rilancia il processo: la mappa nuova non si rigenera dentro la stessa app;
  - le parole a schermo sono senza accenti, perché il font non li ha.

  Non ancora portati: il morale (scosso, rotto), la soppressione, i colpi che scheggiano la copertura o finiscono su
  chi sta dietro, le altre armi dei predoni, la nebbia di guerra (la riga "Predoni" conta anche quelli non visti), i
  numeri del danno a schermo, i suoni, gli altri tipi di missione.

  La prova:
  - `cargo test --release`: 209 test verdi. 157 unitari (hit chance, facce dell'armatura, vista dietro un muro, dadi
    ripetibili, uscita e sconfitta). Più 5 sulla missione in `tests/mission.rs`, sulla mappa vera del seme 1955:
    - uscita e pattuglia all'asciutto e sulla strada;
    - la squadra mandata contro la pattuglia spara, colpisce e uccide;
    - un'esplosione uccide il predone e risparmia l'uomo della squadra accanto;
    - lo schiacciamento avviene solo sopra 2 m/s;
    - i predoni si buttano di lato davanti al muso e logorano il carro attraverso l'armatura, senza poterlo distruggere
      in 40 s;
  - `--mission`, tre corse su tre mappe:
    - 2 predoni uccisi su 3 (il terzo scappa), 0-1 perdite, 44-176 colpi (11-24 a segno), il carro a 299-300;
    - vittoria e sconfitta mostrate;
    - media 1,4-2,3 ms (443-708 fps), 0 frame sopra 16,6 ms;
  - smoke: media 2,9 ms (342 fps), 0 frame sopra 16,6 ms;
  - screenshot `production/qa/evidence/porting-p5-start.png`, `porting-p5-fight.png` (traccianti e barre dei
    feriti), `porting-p5-won.png` (il carro nell'anello dell'uscita, "MISSIONE COMPIUTA") e `porting-p5-lost.png`
    ("CARRO COMANDO PERDUTO").
- **Prova del direttore** (2026-12-02). Mancano:
  - l'acqua che riempie i crateri;
  - i crolli realistici: oggi i palazzi alti si aprono "a banana" in blocchi rigidi da 8 m, invece di crollare
    piano su piano come nelle demolizioni controllate;
  - fumo e fuoco;
  - i modelli veri di edifici e mezzi;
  - i detriti lanciati dai colpi.

  Ordine scelto: prima i crolli, poi il resto. Il progetto del crollo progressivo lo scrive una sessione Fable in
  `design/collapse-progressive.md`; nel frattempo vanno avanti i detriti.
- **P6, detriti dei colpi** (2026-12-02): ogni colpo che toglie voxel ne lancia fino a 48 come cubetti del colore del
  loro materiale. Le regole sono quelle di `spawnDebris` del JS (combat.js:209-260), in `src/systems/debris.rs` con
  la sezione `[debris]`:
  - i cubetti volano via dal centro del cratere a 3-9 m/s e salgono a 3-10 m/s;
  - rimbalzano sul terreno, tornano indietro contro i muri, si fermano e spariscono dopo circa 5 s;
  - al massimo 600 in giro.

  Le funzioni di danno (`hurt`, `he_sphere`, `ap_tunnel`) ora dicono quali voxel hanno tolto. Il disegno usa un
  insieme di cubi che cresce e si riusa (`src/presentation/debris_view.rs`). I detriti non fanno danno e non tornano
  voxel.

  Prova: 214 test verdi, di cui 4 unitari e 1 di documentazione nuovi (lancio verso fuori e verso l'alto, riposo a terra e scomparsa, il
  tetto dei 600, rimbalzo sul muro); il test del cratere controlla che ogni voxel tolto sia nella lista. Lo screenshot
  è `production/qa/evidence/porting-p6-debris.png`. Con `--shot`: media 2,6 ms (382 fps), 0 frame sopra 16,6 ms.
- **Crolli progressivi** (`design/collapse-progressive.md`, approvato il 2026-12-02 con le decisioni di §11 come
  scritte). Si fa per i passi di §10, uno a seduta, con il via del direttore prima di ogni commit.
  - **Passo 1** (`6c03a7b`): le zone conoscono i loro solai; `src/world/storeys.rs` legge i piani, lo strato più
    debole delle colonne, la capacità di partenza C0 e la regola della leva. La torre: 12 piani, 9 pilastri,
    C0 230.400, utilizzo intatto 0,47 (§3.2: 0,48). Ogni piano di ogni edificio sta in piedi su tre semi.
  - **Passo 2**: il controllo del piano nell'analisi. Il carico con il fattore dinamico (`dif_sudden` 2,0) si
    ripartisce con la leva; le sezioni in trazione escono, quelle schiacciate pure, al più `storey_iter` 4 giri.
    Esiti: regge, cede tutto, cerniera; con l'asimmetria `a`. `Analysis::storeys` li porta; per ora nessuno li usa
    (passo 4). C0 si registra sulle zone intatte in `Destruction::new`. Nuova sezione `[storeys]`.
    - Scarto da §3.2: le sezioni non escono da `statics::fail` con un parametro in più. Le legge `storeys::read_with`
      sulla copia della zona, prima dei giri della statica; il costo è un passaggio sui voxel della zona.
    - Prova: la torre con la fila sud tagliata cede tutta, asimmetria 0,39 verso il taglio (§4.4: 0,4), utilizzo
      dinamico 0,62; con tutti i pilastri tagliati cede tutta, asimmetria 0, solo il piano terra; un blocco sintetico
      con un muro tolto fa cerniera sul muro rimasto; ogni edificio intatto regge su tre semi. `--collapse`: i
      controlli di P3 passano e la riga «rustline piani» elenca gli esiti (dopo il primo, quelli dei resti della torre
      che crolla come oggi); media 2,1 ms (471 fps), p99 2,95 ms, 1 frame sopra 16,6 ms (quello del taglio, come al
      passo 1). Suite: 231 test verdi.
  - **Passo 3**: l'integratore del blocco, puro (`storeys::Block`), con sette valori nuovi in `[storeys]`
    (`crush_energy_k`, `bulking`, `eject_frac`, `dust_frac`, `tip_spin`, `tilt_keep`, `tilt_max_deg`, come in §7).
    - Il blocco è la lista dei piani sopra quello ceduto. A ogni contatto si schiaccia il piano con la capacità minore,
      quello sotto a parità. Verso il basso il piano entra nel blocco (urto anelastico), verso l'alto si ferma.
    - Una corsa `s = h − t` costa l'energia `crush_energy_k × F × s`; il blocco si ferma quando non gli basta. Al
      suolo, i piani impaccati sotto il blocco si fermano lì.
    - Inclinazione: `ω_0 = tip_spin × a`, poi `tilt_keep` a ogni piano schiacciato. La cerniera gira fino a
      θ_strike, lì il bordo lontano urta e la rotazione si ferma (§4.4: la casa arriva a circa 17°). Oltre
      `tilt_max_deg` il blocco si ribalta.
    - Prova sulla torre tagliata a sud (seme 1955): 9 piani su 11 schiacciati verso l'alto, i 2 in cima intatti, come
      §4.5; inclinazione 3,1° (§4.4: circa 3°); il primo piano in 0,673 s, come il conto a mano.
    - **Scarto da §4.5 sul tempo**: il modello, con le formule di §4.3, ci mette 2,55 s (1,4 volte la caduta libera)
      invece dei 2,3 s (1,2 volte) stimati. Le corse durano 0,29 s nei primi piani e 0,17-0,19 s in quelli di mezzo,
      non 0,18 s ciascuna. Sta nei limiti di §8 (1,0-2,5 volte); la taratura di `crush_energy_k` è del passo 8.
    - Test: l'ordine «mezzo» (giù fino al suolo, poi su, nessun piano saltato) e la conservazione della massa;
      l'urto anelastico (velocità × m / m'); l'arresto su un piano troppo forte; la cerniera fino a θ_strike; il
      ribaltamento di un blocco stretto; ω che cala di `tilt_keep` a piano. Il test della cerniera falliva prima della
      correzione (20,6° invece di 17°). Suite: 239 test verdi.
  - Il direttore ha chiesto di fare i passi 4-8 di fila, fermandosi solo per una decisione sua (2026-12-02).
  - **Passi 4 e 5**: il blocco nel gioco e la sua fine (`src/systems/falling.rs`, `Destruction::step_falling`).
    - Un'analisi con un piano che cede (e piani sopra) non fa più pezzi a griglia: la zona resta ferma (`held`), e se
      le colonne sono solo sovraccariche scricchiola `collapse_delay` prima. I piani escono dal mondo dal basso,
      `block_births` a passo; un piano sotto il fronte esce quando il fronte lo raggiunge.
    - A ogni passo l'integratore del passo 3 pone i piani sulla pila: il piano che si schiaccia è la sua mesh scalata
      in altezza, quelli sopra il fronte girano di θ sul bordo dal lato del taglio.
    - Ogni piano schiacciato: la gonna (`eject_frac` delle colonne) versata a terra sui quattro lati, la polvere
      (`dust_frac`), le schegge Rapier (al più `spall_max`, a `spall_v`). Le versate stanno in `pour_per_step` a
      passo.
    - La fine: i solai impaccati e le macerie sotto di loro versati come un cumulo largo al più `block_heap_r`; i piani
      intatti in cima tornano a Rapier come pezzi (con v e ω del blocco) quando il cumulo è dentro; un piano nato sotto
      e mai schiacciato torna al suo posto; oltre `tilt_max_deg` i piani sopra il fronte vanno a Rapier come un corpo
      solo. La zona tiene i soli piani rimasti in piedi; se non ne resta nessuno diventa una zona di macerie (solo il
      riempimento, come i cumuli di P3): senza, il cumulo faceva partire altri 16 blocchi.
    - **Scarti dal progetto**: ~~il blocco non ha collider~~ (fatto il 2026-12-04, vedi «Mondo, residui» sotto); i solai
      impaccati vanno nel cumulo invece che a Rapier; nessun attraversamento dei vicini (§4.4, ultimo punto).
    - Prova (`--collapse`, caso dei tagli di oggi): la torre cede al piano 0, 10 piani schiacciati (0 giù, 1-9 su),
      2,55 s, inclinazione 3,2°, cima spostata 1,4 m verso il taglio, cima da 47,8 a 27,9 m, gonna 28.750 e cumulo
      55.512 voxel, 80 schegge. Controlli di P3: nessun voxel sospeso, conservazione 95 %, nessun pezzo vivo. Modifiche
      peggiori 1,9 ms, passo di fisica peggiore 1,35 ms (P3: 3,6-4,2 ms), 424 fps, 1 frame sopra 16,6 ms (il taglio).
      Screenshot `production/qa/evidence/crollo-passo4-durante.png` e `crollo-passo4-dopo.png`.
  - **Passo 6**: i crolli parziali per piano, nelle zone con piani (`storey_cut`).
    - I pezzi si tagliano sui solai (un pezzo è un piano, i lati sulla griglia di `max_side`, niente `big_side`).
    - La piastra spezzata cede alla radice (`root_snap`): cedono i voxel a sbalzo entro 1,5 dalla sezione con il
      rapporto più alto; le sezioni restano, lo sbalzo cade intero al riempimento dopo.
    - Gli strati non si ribaltano nella statica: lo decide il controllo del piano.
    - Prova: la casa del caso «lato» perde l'angolo e resta in piedi al 95 % (≥ 40 %); test della piastra (con la
      regola cede solo la radice, senza cede la sezione) e del taglio sui solai (4 pezzi, uno a piano).
  - **Passo 7**: il carico d'impatto (§5). Un pezzo che urta il mondo sopra una zona con piani le lascia per
    `impact_load_s` (0,5 s) il carico `m (g + Δv / t_c)` con `t_c = impact_tc_s` (0,05 s), nel punto dell'urto, e la
    zona si analizza subito. Il controllo del piano somma i carichi d'impatto ai pesi dello strato. Un cedimento sotto
    un carico d'impatto non scricchiola (`impact_creak = false`).
    - Test: un solaio di 400 voxel appoggiato sul tetto di un telaio a 2 piani non lo fa cedere; lo stesso solaio
      lasciato cadere a 7 m/s (12,7 volte il suo peso) fa cedere tutto il piano di sopra.
    - **Scarto dal progetto**: i carichi d'impatto entrano solo nel controllo del piano, non nei giri di
      `statics::fail`; un urto non spezza da solo una trave o una piastra. Suite: 243 test verdi.
  - **Passo 8**: `--collapse` con i tre casi di §8.1 («lato», «pieno», «mezzo», `[[collapse_run.case]]`), ognuno in un
    processo suo su una mappa nuova (`--case <nome>` per uno solo), e i controlli della caduta di §8.2
    (`destruction::fall_checks`): dispersione, baricentro delle macerie (verso il taglio in «lato»), quota del cumulo,
    inclinazione, spostamento della cima, ordine dei piani, tempo sulla caduta libera, nessun pezzo alto.
    - **Correzione**: il cumulo del blocco si versava da un punto solo al centro e veniva un cono a 45° (12,5 m). Ora si
      versa da una griglia di punti sull'impronta, uno ogni `heap_r` colonne, a giri: il tronco di piramide di §4.5.
    - **Taratura**: `crush_energy_k` da 0,2 a 0,15. Con 0,2 la torre ci metteva 1,25-1,58 volte la caduta libera e
      restavano 2 piani intatti. Con 0,15 ci mette 1,19-1,48 volte, come le demolizioni vere (1,2-1,6), e resta la sola
      cima. `heap_max_k` da 0,35 a 0,5: il cumulo di macerie è circa 0,26 H, ma la cima intatta (3,5 m, §4.5 punto 3)
      ci sta sopra, e insieme fanno 0,27-0,45 H. Gli altri valori di §7 passano come proposti.
    - **Scarto da §8.2**: le macerie della zona sono quello che hanno le sue colonne, più quanto hanno guadagnato le
      colonne intorno più vicine a lei che a un'altra zona. Così il crollo della casa nel caso «lato» non conta nella
      torre.
    - Prova su tre mappe (semi 1955, 3610694171, 7; test `the_three_cases_pass_the_fall_checks_on_three_maps`): i 9 casi
      passano i controlli di P3 e quelli della caduta. Dispersione 95-100 %, baricentro 0,2-2,0 m, cumulo 9,8-16,5 m,
      inclinazione 3,0° in «lato» e 0 negli altri, cima spostata 1,4 m in «lato», ordine giusto, nessun pezzo alto,
      conservazione 94,5-95,9 %. Modifiche del passo peggiori 1,8-2,1 ms (tetto 4,0), passo di fisica peggiore
      0,8-2,1 ms (P3: 3,6-4,2 ms), 80-88 schegge per crollo, 0 interventi del regolatore.
    - Nel gioco (`--collapse production/qa/evidence`, tre mappe nuove) passano tutti e tre i casi:
      - «lato»: 11 piani in 2,45 s (1,28 volte la caduta libera), 3,0°, la casa perde l'angolo;
      - «pieno»: 2,28 s (1,19 volte);
      - «mezzo»: i piani 6-0 giù, poi 7-10 su, in 2,85 s (1,48 volte).
      Media 1,9-2,7 ms (369-534 fps), p99 2,3-3,6 ms, un solo frame sopra 16,6 ms per caso (quello del taglio, che
      conta i voxel per la conservazione). Screenshot `production/qa/evidence/porting-p3-pancake-{lato,pieno,mezzo}-{before,during,after}.png`.
    - Test: il test di §4.5 (`tests/storeys.rs`) segue la taratura: 10 piani su 11, fine al suolo, il primo colpo
      0,644 s rifatto a mano. Suite: 245 test verdi.
    - Non provato: la GTX 1080 Ti di §8.3 (le misure sono di questa macchina).
  - **Il crollo progressivo è finito** (passi 1-8). Report sullo stato del progetto e stima del porting completo:
    `production/stato-progetto-2026-12-02.md`.
- **P6, acqua, fuoco e fumo** (2026-12-02, "Acqua, fuoco, fumo"; regole di js/water.js, js/fire.js e
  js/particles.js @1f3bb8a):
  - **Acqua** (commit `c711cc0`, `src/world/flood.rs`, `[water]`): un cratere unito a un fiume o a un lago si riempie
    fino alla superficie, versato dalla breccia a 12 m³/s; una buca che l'acqua non tocca resta asciutta. Test
    `tests/water.rs`.
  - **Fuoco** (`src/systems/fire.rs`, `[fire]`): fuochi sui voxel che bruciano (legno, travi: `burn` dei materiali)
    e fuochi a terra a chiazze di 1,25 m (erba e terra: `fuel`). Un fuoco ogni 0,5 s consuma il suo voxel col byte di
    danno, si allarga in su il doppio e in giù la metà, brucia fanti e mezzi vicini (14 al secondo, i mezzi 0,15); i
    fanti scappano di 6 m. Il proiettile incendiario INC accende dove scoppia (`fire_k` 0,9 del raggio).
  - **Fumo e fiamme** (`src/systems/fx.rs`, `src/presentation/fx_view.rs`, `[fx]`): lampo e palla di fuoco dello
    scoppio, polvere dei crolli, fumo nero e fiamme dei fuochi, scintille; sbuffi che salgono e vanno col vento, disegnati
    come quadrati verso la camera in due strati (il fumo sopra, le fiamme sommate). Al massimo 3 000 sbuffi.
  - **Scarti dal JS**: ~~l'acqua non conserva il volume~~ (portata il 2026-12-04, vedi «Mondo, residui» sotto); l'INC è nella
    rastrelliera del carro (HE 0,5, AP 0,3, INC 0,2; nel JS le rastrelliere nuove non lo hanno); il fumo si vede ma non
    toglie la vista ai tiri; i predoni non lanciano ancora molotov; lo scoppio dell'INC sui fanti è quello dell'HE.
  - **Prova**: `--fx production/qa/evidence` fa scoppiare un HE sulla riva più vicina al centro e due INC su una gamba
    della torre dell'acqua. 201-363 voxel d'acqua nel cratere, 36-41 fuochi sui voxel, 38-44 voxel bruciati, fino a 511
    sbuffi; media 2,7-3,0 ms (337-377 fps), p99 5,8-6,0 ms. Screenshot
    `production/qa/evidence/porting-p6-fx-{blast,water,fire,burnt}.png`. Test `tests/fire.rs` (la gamba della torre
    brucia, un fuoco a terra si spegne, stesso seme stesso fuoco) e unitari di fuoco e sbuffi. Suite: 258 test verdi.
  - Da fare dopo: fiamme più vive (ora un bagliore chiaro dentro il fumo nero), il fumo che copre la vista, le molotov dei predoni, il fuoco che fa crollare una struttura bruciata
    (la statica vede già i voxel tolti, va provato), l'iterazione 191 dei percorsi.
- **Percorsi verso mete irraggiungibili** (2026-12-02, "Correzione percorsi"; iterazione 191 del JS, squads.js
  `setDest` e world.js `findPath` @3061b22): `NavGrid::search` dice se la ricerca ha raggiunto la meta. Un soldato
  che non l'ha raggiunta la ricorda per `fail_wait_s` secondi (4); se nel frattempo gli chiedono una meta entro
  `fail_r_m` metri (8, o 0,3 della strada se più lontana) tiene la nuova meta e non cerca. Una meta raggiunta cancella
  il ricordo. Senza, un predone fermo in fondo a una strada corta rifaceva a ogni pensiero una ricerca fino al tetto di
  12 000 celle.
  - **Scarto dal JS**: il pannello F2 dei tempi delle ricerche non c'è (Rust non ha ancora il pannello); il soldato
    conta le sue ricerche (`Soldier::searches`).
  - **Prova**: test `a_goal_he_could_not_reach_is_not_searched_for_again_for_a_while` (un muro chiuso: 3 s di
    richieste, una ricerca sola; un'altra meta cerca subito; dopo 4 s riprova), visto fallire senza il ricordo.
    `--mission` su quattro mappe: con il ricordo 2 predoni uccisi, 0 perdite, 73-101 colpi; senza (`fail_wait_s = 0`)
    lo stesso esito. Una quinta corsa, su un'altra mappa, ha fatto 927 colpi con 8 a segno e nessun ucciso: la mappa
    era diversa e il caso non si è ripetuto. Media 1,9 ms (535 fps). Suite: 259 test verdi.
- **IA dell'Orda, passo A1: percezione** (2026-12-02, "Approvo, A1-A3 subito"; design/enemy-ai.md §4-§5, §9, §12,
  D1-D2). Le regole sono in `src/systems/ai.rs` e `[ai]`; `combat.rs` le fa girare per ogni banda.
  - **Stati di banda** (§4.1): tranquilla, sospettosa (`?` giallo), ingaggio (`!` rosso), ricerca (`?` rosso),
    ripiegamento (freccia bianca). Il simbolo sta sopra il capo, per ora il primo uomo vivo (il capo vero arriva con A2).
  - **Vista** 32 m, non tagliata dalla gittata. Una banda tranquilla o sospettosa guarda in un cono di 140° davanti a
    ogni uomo; in ingaggio, ricerca e ripiegamento guarda tutt'intorno (D2). Un nemico quieto (il carro al passo della
    fanteria, un uomo accucciato e fermo) si nota solo entro 0,65 della vista (`quiet_k` del JS); oltre rende la banda
    sospettosa.
  - **Udito con errore**: il cannone a 90 m ±12, la coassiale a 55 ±8, il motore del carro più veloce del passo a
    35 ±6. Si sente un punto sbagliato: è un sospetto, mai un contatto.
  - **Lavagna dei contatti** (`Battle::board`, D1): ciò che le bande hanno visto o sentito, con l'errore e l'età. Nessuna
    banda sa più della lavagna; i contatti più vecchi di `lose_s + search_s` escono.
  - **Memoria**: nessuno visto per 8 s, la banda cerca l'ultimo punto noto; dopo 20 s di ricerca torna tutta al giro.
    Un sospetto senza altro svanisce dopo 12 s.
  - **Guinzagli** in una tabella (`[ai.leash_m]`: campo 30, forte 15, imboscata 18, pattuglia 40 dalla rotta): una
    banda in ingaggio o in ricerca non va oltre.
  - **Sospettosa**: si ferma, si mette al coperto verso il punto e manda 2 uomini a guardare.
  - **Difetto corretto** (§1.2): un'esplosione che ferisce un predone non gli rivela più la posizione esatta del carro.
    La banda va in ingaggio verso dove ha sentito il cannone, ±12 m.
  - **Correzione strada facendo**: finita la ricerca, gli uomini che camminavano verso il punto continuavano. Ora la
    pattuglia li richiama subito (il test della ricerca l'ha trovato).
  - **F3**: per ogni banda la vista, il raggio del notare, i tre raggi d'udito, il cono di ogni uomo, la rotta col
    guinzaglio, il contatto con il suo errore; la lavagna; dove sta davvero il carro (`src/presentation/ai_view.rs`).
  - **Scarti e proposte**: `suspect_s` 12 s e `board_merge_m` 5 m non sono nel progetto (proposte, tarabili). Gli altri
    due difetti di §1.2: la ritirata che non finisce va con A3, `claim_spot` con la lista vuota va con A2.
  - **Prova**: `tests/ai.rs` su una griglia piatta (la banda nota a 32 m e non a 33; non vede alle spalle; un uomo quieto
    lontano è solo un sospetto; sente il cannone a 89,5 m con un punto sbagliato fino a 12 m e non a 90,5; dopo 8 s
    cerca, dopo 20 s torna tutta; l'esplosione non rivela il carro) e 5 unitari in `ai.rs`. `--ai
    production/qa/evidence` porta la pattuglia per i quattro stati: sospetto subito, ingaggio quando arriva la squadra,
    ricerca 7,7-8,0 s dopo che la squadra sparisce, di nuovo tranquilla dopo 20 s. Media 2,2 ms (450 fps), p99 3,2 ms.
    Screenshot `production/qa/evidence/porting-a1-{calm,suspicious,engaged,search}.png`. Suite: 271 test verdi.
- **IA dell'Orda, passo A2: la banda** (2026-12-02, "Sì, A1 e poi A2"; design/enemy-ai.md §5.2, §10, §12).
  - **Capo e cambio del capo**: ogni banda ha un capo (`Band::leader`). Se muore, la banda tiene la posizione per il
    tempo della sua qualità (`lead_wait_s`: 12 s a qualità 1, 3 s a qualità 5, come nel JS), poi comanda il primo uomo
    vivo. Il simbolo dello stato sta sopra il capo.
  - **Due nuclei** da 4 uomini in su: la base di fuoco (la prima metà) e la manovra (il resto). Per ora sono tutti
    fucilieri; A6 metterà la mitragliatrice nella base e il razzo nella manovra.
  - **Un percorso per nucleo**: quando la banda si muove (il giro della pattuglia, la ricerca) solo la testa di ogni
    nucleo cerca la strada; gli altri la seguono (`Soldier::follow`) fino al loro posto nel cuneo (`slot_m` 2,5 m), la
    manovra a fianco della base. Un posto che non si raggiunge in linea retta dal posto della testa (il tetto di una
    casa accanto) non vale: si prende il più vicino che si raggiunge, o l'uomo cerca la sua strada.
  - **Compatta**: in viaggio la testa aspetta un uomo più di `compact_m` (6 m) dietro il suo posto.
  - **Posti esclusivi**: la banda tiene i posti dati ai suoi uomini, e `claim_spot` e le coperture scartano quelli
    presi. È il difetto di §1.2 (`claim_spot` con la lista vuota), corretto.
  - **Più bande sulla mappa**: `[[mission.band]]`. La missione ora ha la pattuglia (3 uomini, qualità 1) e una seconda
    banda di 5 (qualità 3) a destra della strada per l'uscita, al 72 %.
  - **Scarti e proposte**: `compact_m` 6 m e il cuneo a 2,5 m sono proposte; la formazione è sempre il cuneo (la
    colonna nasce da sola dove il passaggio è stretto). In combattimento ogni uomo sceglie ancora il suo posto con una
    ricerca sua: lo "spazio" dato dal capo arriva con A4.
  - **Prova**: `tests/ai.rs` su una griglia piatta: 6 uomini che vanno a 110 m fanno 2 ricerche (una per nucleo) e
    arrivano insieme (entro 4 s l'uno dall'altro, tutti attorno alla meta); 6 uomini ammassati in ingaggio prendono 6
    posti distinti (visto fallire con la lista vuota: due posti a 0,12 m); il capo morto è sostituito dopo 12 s a
    qualità 1 e 3 s a qualità 5. Unitari di nuclei, cuneo e attesa in `ai.rs`. `--ai` scatta prima
    `porting-a2-wedge.png` (la seconda banda sul suo giro, F3 acceso), poi gli stati di A1. `--mission` con le due
    bande: vittoria, 2-3 predoni uccisi, media 1,4-1,8 ms (562-703 fps), p99 2,2-2,3 ms. Suite: 278 test verdi.
- **IA dell'Orda, passo A3: soppressione, morale, ripiegamento che finisce** (2026-12-02, "Vai avanti"; design/enemy-ai.md §7,
  §8, §12; valori da `config.js` `sup_*`, `mor_*`, `ai_mor_*` @82239c9).
  - **Soppressione a contatore per i due lati** (`[ai.sup]`): ogni uomo, nostro o predone, ha un contatore 0-100. Un colpo
    che passa entro 1,5 m o lo colpisce aggiunge 4 (fucile) o 7 (mitragliatrice e coassiale); una granata aggiunge 40 ×
    la vicinanza entro il doppio del suo raggio. La copertura pesante dimezza, la leggera × 0,75. Dopo 1,5 s senza colpi
    scende di 12 al secondo. Da 35 è **soppresso** (mira × 0,6, passo × 0,7, non avanza e cerca riparo anche in marcia);
    da 75 è **inchiodato** (a terra; allo scoperto striscia a 0,3 del passo verso un riparo, al riparo resta fermo;
    spara solo entro 10 m e perde 5 di morale al secondo).
  - **Stati visibili**: una barra sopra ogni uomo sotto il fuoco (grigia, gialla soppresso, rossa inchiodato), anche
    sui nostri; la riga della squadra nel HUD dice "soppressione N, soppressa / INCHIODATA".
  - **Morale** (`[ai.morale]`): ogni uomo parte dal morale della qualità della sua banda (40-90), i nostri da 65. Perde
    per le ferite, per un compagno caduto vicino, e tutta la banda se cade il capo (× 1,6 a qualità 1, × 0,25 a
    qualità 5); guadagna per un nemico ucciso vicino e torna su dopo 4 s di calma (× 1,25 al riparo). Sotto 50 un uomo
    è scosso (mira × 0,75).
  - **Morale di banda**: la media degli uomini con il capo che conta doppio. Sotto 30 (o con le perdite di
    `retreat_losses`) la banda **ripiega** al suo punto di raccolta, il punto del suo giro più lontano dalla minaccia
    (o `retreat_m` più in là); sotto 15 è in **rotta**: corre e non spara, e una banda in rotta entro 25 m toglie 10
    di morale alle vicine (al più ogni 10 s).
  - **Il ripiegamento finisce** (difetto di §1.2 corretto): al punto di raccolta, dopo `regroup_s` (15 s) senza
    colpi, la banda si riorganizza: torna tranquilla e tiene quel punto (`Post::Camp`).
  - **Il colpo del carro** ora sopprime e scuote i predoni vicini, oltre a far sentire il cannone (A1).
  - **Scarti e proposte**: il morale "rotto" del singolo uomo, la resa e la soppressione da incendio non sono portati;
    le bande non si fondono. Il doppio raggio della granata (`cannon_r_k`) e il passo strisciando (`crawl_k` 0,3)
    sono proposte: il design non li fissa.
  - **Prova**: `tests/ai.rs`: una mitragliatrice inchioda in meno di 4 s una squadra di 3 allo scoperto a 18 m (ogni
    uomo almeno soppresso e rallentato, gli inchiodati a terra); la copertura pesante tiene metà di quello che la
    stessa raffica dà allo scoperto; una banda di 4 col morale sotto 30 ripiega al punto del giro lontano dal carro,
    non in rotta, e dopo almeno 15 s vi si riorganizza (tranquilla, `Post::Camp`, tutti attorno al punto): visto
    fallire con la riorganizzazione tolta ("the retreat ends"). Unitari della copertura, del recupero e del capo che
    conta doppio in `ai.rs`. `--ai`, dopo gli stati di A1: tre granate senza danno accanto alla pattuglia
    (`porting-a3-suppressed.png`: barre gialle e una rossa, soppressione [100, 48, 50]), poi il morale della banda
    portato a mano sotto 30 (`porting-a3-retreat.png`, la freccia del ripiegamento sopra il capo), poi la
    riorganizzazione al punto di raccolta dopo 15 s (`porting-a3-regroup.png`, il simbolo verde).
  - **Il test della missione cambia** (scelta A del direttore, 2026-12-02): la pattuglia di qualità 1 parte da morale 40
    e alla prima ferita del capo ripiega, si riorganizza fuori vista e la squadra non la insegue; in 90 s non c'è più
    un morto. Ora `the_squad_sent_at_the_patrol_trades_fire_and_kills_raiders` usa una banda regolare (qualità 3) e
    chiede che la banda abbia saputo dell'attacco in qualche momento (alla fine può essersi già riorganizzata), e un
    test nuovo prova che la pattuglia di qualità 1 ripiega dopo una ferita, non in rotta, e si riorganizza dopo
    almeno 15 s. `--mission` (pattuglia di qualità 1, il carro che spara): vittoria, 3 predoni uccisi, 0 perdite.
    Tempi per frame non misurati in questa seduta (la macchina era carica di altro). Suite: 284 test verdi, 1 ignorato.
- **Compilazione veloce** (2026-12-02, piano D0-D5 del direttore: "ogni volta che viene fatta una modifica su Rust
  bisogna ricompilare da capo tutto l'eseguibile, giusto? Questa cosa non va per nulla bene"; ADR-0002 §8).
  - **Tre modi di compilare**:
    - lavoro di ogni giorno: `cargo run --features dev` (profilo di sviluppo, Bevy come libreria condivisa con la
      feature `dev` = `bevy/dynamic_linking`; il nostro codice a opt-level 1, le dipendenze a 3);
    - prove e misure rapide: `cargo test --profile fast`, `cargo run --profile fast -- --ai <cartella>` (`[profile.fast]`:
      come release ma senza LTO, 16 unità, incrementale; collegamento statico);
    - misure finali e consegne: `--release` (LTO thin, una unità), come prima.
  - **Il linker** `rust-lld` (della toolchain) in `.cargo/config.toml`, al posto di `link.exe`.
  - **Misure** (ricompilazione dopo aver toccato `src/systems/combat.rs`, con la macchina in uso):
    - `--release` prima: 197 s; con `rust-lld`: 223 s (l'LTO domina, il linker non conta);
    - sviluppo con `dev`: 6,3 s e 5,4 s;
    - `fast`: 5,4 s e 5,3 s;
    - la suite intera in `fast`, compilazione compresa: 115 s, 284 verdi (in release era circa 8 minuti).
  - **Il gioco gira** in entrambi: `--smoke` in sviluppo con `dev` 3,1 ms per frame (322 fps), in `fast` 3,0 ms (339 fps).
- **D3, prima parte: il Rust legge `data/`** (2026-12-02, ADR-0002 §3-§5; i dati sono quelli di `0eff613`).
  - **`src/content/data.rs`**: i pacchetti di `data/` (`base` prima, poi ciascuno dopo quelli da cui dipende), sommati
    in una risorsa `Content` (voci per tipo e nome, regole per area, testi per chiave). Un nome che ritorna si fonde
    campo per campo; `removed = true` toglie la voce. Le regole di `tools/balance/validate.py`, le stesse dell'editor:
    campi sconosciuti, tipi, limiti, richiami a voci che non esistono, stato; senza stato o senza nome nella lingua è
    un avviso. Ogni errore dice file, voce e campo (`base/units.toml [unit.rifle] hp: 0 è sotto il minimo 1`).
  - **All'avvio** il gioco carica `data/` accanto a `config/` (`[data] dir`); con dati sbagliati non parte e dice perché.
    Stampa una riga: 32 unità, 39 armi, 978 regole, 237 testi, 0 avvisi, come il controllo Python.
  - **Ricaricamento a gioco aperto** con `--features dev`: ogni `[data] reload_s` (1 s) guarda se un file è cambiato;
    dati buoni sostituiscono `Content`, dati sbagliati lasciano la versione buona e stampano l'errore (risorsa
    `DataProblem`). Provato a gioco aperto: `volume = 7.5` in `rules/core.toml` → "resta la versione buona",
    `rules/core.toml volume: 7.5 è sopra il massimo 1`; il file rimesso → "ricaricati".
  - **Nessun sistema legge ancora `Content`**: i numeri del gioco vengono ancora da `config/game.toml`. Lo spostamento
    di `[[role]]`, `[[shell]]` e delle sezioni di regole è la seconda parte.
  - **Prova**: 6 unitari in `data.rs` (fusione, `removed`, ordine dei pacchetti, errori con file/voce/campo,
    pacchetto mancante e cerchio, avvisi), `tests/content.rs` carica tutta la base senza avvisi e segue un richiamo
    (`unit.r_rifle` → la sua arma). Suite in `fast`: 293 verdi, 1 ignorato.
- **D3, seconda parte: le regole del porting passano in `data/`** (2026-12-02, "A: nomi del JS").
  - **Cosa si sposta**: `[combat]`, `[enemy]`, `[ai]` (con `sup`, `morale`, `leash_m`), `[[role]]` e `[[shell]]`.
    `config/game.toml` tiene di loro solo ciò che disegna (`combat.tracer_s`) e la scelta delle voci (`enemy.role`,
    `[content] roles` e `shells`). Le altre sezioni (carro, cannone, fanteria, fuoco, acqua…) passano quando il
    porting le tocca (ADR-0002 §5).
  - **I nomi sono quelli del JS**, anche quando il JS li tiene in un'altra area: `ai.sup.near_m` ← `ai.sup_near`,
    `ai.morale.hit` ← `jobs.mor_hit`, `combat.cover_heavy_k` ← `soldiers.cover_factor`, la mitragliatrice coassiale
    dalla voce `weapon.ltcoax`. `src/content/rules_map.rs` elenca i 100 collegamenti.
  - **Il confronto**: 64 valori coincidevano; 35 chiavi che il JS non ha (A1-A3 e le costanti di P5) sono nuove in
    `data/`, con la loro riga di schema (`rules/combat.toml`, `rules/enemy.toml` nuovi, il resto in `rules/ai.toml`);
    1 valore diverso, `ai_sus_s`: il JS 10, il porting 12, vince il porting. L'elenco è in `data/EXTRACTION.md`.
  - **Ruoli e colpi sono voci**: un ruolo è `unit.<id>` con la sua arma (passo = `speed_mps` / passo della fanteria);
    un colpo è `round.<id>` con le sue regole `damage.shell_<id>_*` e `fire.fire_<id>_r`. Campi nuovi del porting:
    `unit.color`, `round.pierce`, `round.rack_share`. Nome ed etichetta vengono dalla lingua (`round.he.short` = "HE").
  - **Un posto solo**: un valore in `game.toml` e in `data/` insieme è un errore che lo nomina; uno che manca in
    `data/` anche.
  - **A gioco aperto** (`--features dev`) il ricaricamento rifà anche la configurazione: una regola cambiata a mano
    gioca subito. Provato: `tank_hp` 300 → 310 → "le regole in gioco cambiano".
  - **Prova**: `tests/content.rs`: i ruoli e i colpi costruiti da `data/` hanno gli stessi numeri che erano in
    `game.toml`; un valore nei due posti e uno mancante danno l'errore giusto. `--mission`: vittoria; `--ai`: tutti gli
    stati, soppressione, ripiegamento e riorganizzazione. L'HUD dice "colpo HE (esplosivo)" come prima. Suite in
    `fast`: 295 verdi, 1 ignorato; `tools/balance/validate.py`: 0 errori, 0 avvisi.
  - **Tempi**: oggi `--mission` misura circa 60 fps anche ad A2 (`82239c9` ricompilato a parte: 15,7 ms; ora 14,4 ms,
    entrambi in release, uno dopo l'altro), mentre `--ai` gira a 480-530 fps. Il limite viene dalla macchina in questa
    seduta, non da A3 né da D3; la misura vera della missione va rifatta a macchina libera.
- **Fase 9a, le mappe grandi: geografie, forme, bacini** (2026-12-04, sessione "porting-mappe"; regole di
  js/land.js, js/biomes.js e js/content/base/lands.js al commit **35266ce**). I resti di P1:
  - le geografie (`src/world/geography.rs`): creste con i loro passi, fiume largo con due guadi, altipiani, colline
    (solo col fiume); la più forte cambia il rilievo intorno, come `land(P)`;
  - le forme: valle tra pareti di roccia e conca tra le montagne (`wallK`, con il loro livello di terrazza in più);
  - i bacini (`src/world/basins.rs`, `wgBasins`): i laghi trovano il loro livello, gli avvallamenti larghi diventano
    stagni (al massimo `pond_max`), le buche piccole si riempiono di terra;
  - il preset del bioma e della zona (mesa, laghi, montagne, bosco) dalle voci nuove `biome.*` e `layout.*` di
    `data/base/lands.toml`, con `geo.*` e `shape.*` e i nomi italiani in `locale/it.toml`; i numeri delle regole sono
    quelli di `rules.world` (`[map]` del config, tutto da `data/`).
  - La mappa del gioco e dei test resta la mappa di prova di P1 (`MapPick::test()`, stessa terra: lo prova un test).
    Una mappa del JS si sceglie con `--biome --layout --geo --shape --size --seed`; `--map <cartella>` la fotografa
    dall'alto e dall'angolo della partenza ed esce. La campagna le passerà il settore (`MapChoice`).
  - Confronto col JS (prova livelli, deserto + creste + valle, seme 1955): pareti 14,5 m su un fondo di 9,8 m nel JS,
    13,9 su 9,7 qui. Anche nel JS le pareti della valle stanno solo 4-5 m sopra il fondo: le terrazze le schiacciano.
    La mappa non è la stessa del JS a parità di seme (il JS pesca altri numeri prima), le regole sì.
  - Prova: suite `fast` verde (il test dei crolli su tre mappe è fallito una volta sotto il carico di quattro
    sessioni e passa da solo); screenshot `production/qa/evidence/porting-mappe-a-geografie.png` e
    `porting-mappe-a-confronto-js.png`. Tempi in release (macchina carica): la valle
    da 224 m si genera in 354 ms, 61.650 mattoni, 63,3 MiB; la conca da 192 m in 295 ms, 44.890 mattoni, 46,1 MiB.
    Frame medio 3,4-4,1 ms. Attenzione: 61.650 mattoni sono il 94 % di `brick_capacity` (65.536): con gli edifici e
    gli alberi (9c, 9d) una mappa da 224 m non ci starà; servirà alzarla (128 MiB) o il direttore sceglierà.
- **Campagna (a): la regione** (porting campagna, 2026-12-04). `src/campaign/`: la regione di `campaign.js` e
  `territory.js` (settori, strade, fronte dell'Orda, fazioni con zone, ambizioni, orologi, guerre, gesta),
  la schermata "LA RITIRATA" (G la apre in gioco, 1-9 o un clic per partire), il viaggio, la corsa salvata in
  `saves/run.toml` (`--run`; ogni settore riparte con il suo seme). Missioni in `data/base/missions.toml`. Prova:
  `--campaign <dir>` gira da sola, viaggia, rilegge il salvataggio uguale e scatta
  `porting-campagna-a-regione.png` e `-a-settore.png`.
- **Interfaccia (fasi 4 e 5, 2026-12-04)**: l'interfaccia del JS a 35266ce (hud.js, fog.js, tacmap.js, loadout.js,
  tankscreen.js, workshop.js) tradotta da vicino. Prova: `cargo run --features dev -- --hud <cartella>`, cinque foto
  `production/qa/evidence/porting-interfaccia-*.png`; 2,9 ms medi, p99 4,6 ms.
  - **La scelta**: Bevy UI e non un overlay 2D. Uno strato "a pennello" (`src/presentation/paint.rs`) ripete le
    chiamate del canvas JS (riquadri arrotondati, testo, linee, bottoni) ogni frame su nodi UI tenuti in un pool e
    riscritti solo se cambiano: angoli arrotondati, testo, ritagli e clic vengono da Bevy, il codice resta riga per riga
    quello del JS. Testo in Fira Sans (OFL, `assets/fonts/`): il font di Bevy non ha le lettere accentate. Allineamento
    a destra e al centro con `UiTransform` in percentuale, perché `Justify` allinea le righe nel blocco, non nel nodo.
  - **(a) HUD**: pannello del carro (integrità, arma, colpi, Tab, andatura), STATO CARRO, schede delle squadre, tracce
    radio, testi a galla (+rottami, soppresso, inchiodato), icone e barre sulle unità, guida F1, errore in basso con
    file e riga. Il pannello di sviluppo resta, in basso, con F2.
  - **(b) Minimappa e nebbia**: minimappa ottagonale in alto a destra con il cono della vista, l'uscita e la sua
    distanza; mappa del settore con G. Nebbia a celle di 2 m vista dagli occhi del carro e degli uomini nel raggio
    radio, con la memoria dell'esplorato: i predoni non visti non si disegnano.
  - **(c) Schermata del carro (K)**: 9 sistemi standard attorno al carro visto dall'alto (lo showcase 3D arriva con i
    modelli), arma e colpi a sinistra, slot avanzati a destra, scheda del dettaglio. `src/systems/loadout.rs` (Rust
    puro, 10 test) applica livelli e sistemi ai numeri del carro in `GameConfig`.
  - **(d) Officina (O)**: scheda Mezzo (la schermata del carro che compra e monta, magazzino e due sistemi in vendita),
    scheda Riparazioni. I rottami sono `campaign::economy::Scrap`: fuori campagna partono da `start_scrap`; le
    uccisioni le paga la campagna (`pay_kills`) e il "+N" a galla compare solo in campagna. `Loadout` è serializzabile
    per il salvataggio della corsa. In campagna G resta la schermata della regione: unire mappa del settore e regione
    come nel JS (G, poi G): fatto, G apre la mappa del settore, poi la regione, poi torna in gioco.
  - **Chiusi dopo (2026-12-04)**: danni ai componenti ed equipaggio del nostro carro (per faccia, come oggi: il
    sistema di danni si ridisegna dopo il porting), calore e inceppamento della coassiale, sistemi attivi (tasti 1-6:
    fumo, nitro, saldatore, ping radar, salve), sistemi passivi (radar con i blip, infermeria, autoriparazione, gabbia),
    qualità grafica automatica (P14: ombre e bloom), coperchio 3D della nebbia (nero sull'inesplorato, velo grigio sul
    non visto), gradi (tacche d'oro sulla scheda e sopra la testa, dal carry della campagna). Posture e formazione
    c'erano già (fase 6). Prove: `porting-interfaccia-danni.png`, `-sistemi.png`, `-passivi.png`, `-nebbia-3d.png`,
    `-gradi.png`, `porting-p14-qualita-*.png`.
  - **Rinviati, con il motivo**: mestieri e barra dell'esperienza (jobs.js: è un sistema di progressione, non
    interfaccia; la campagna tiene già grado ed esperienza nel carry, manca come si guadagnano in campo); presidio
    degli edifici (un ordine delle squadre e la loro IA, non interfaccia); scheda Caserma nell'officina (la caserma
    della campagna c'è, tasto C; la scheda aspetta i mestieri); showcase 3D del carro e mirino delle armi pesanti (a1)
    (aspettano i modelli); portata radio del capocarro; il fumo non nasconde i predoni alla nostra nebbia (solo alle
    loro linee di tiro); P14 scala di rendering e antialiasing; ERA (aspetta il nuovo sistema di danni).
  - **Da sistemare a parte**: `tests/content.rs` `a_rule_in_both_places…` fallisce già su 35266ce.
- **Fase 9b, i biomi** (2026-12-04, sessione "porting-mappe"; regole di js/ground.js `groundPaint` e
  js/content/base/lands.js al commit **35266ce**). Deserto, bosco, ghiaccio e cenere colorano il terreno:
  - i colori di ogni bioma (`biome.*` in `data/base/lands.toml`: cielo, luce, acqua, tinte di erba, fango, roccia,
    strada e terra) e il calcolo delle tinte in luce lineare come il JS (`src/world/biome.rs`);
  - tre materiali nuovi in `config/game.toml`: GRASS (cuore delle chiazze d'erba), GRASS_THIN (il loro bordo, metà
    della tinta), MUD (il fondo sotto l'acqua); le chiazze vengono dallo stesso rumore del JS (`src/world/columns.rs`);
  - il colore dell'acqua e il cielo (anche la nebbia) del bioma.
  - Non ancora portati: il colore e la forza del sole e della luce del cielo (serve il renderer della sessione
    principale), la tinta per quota e l'ombra al piede e al bordo delle rupi (renderer), la neve sui tetti (con gli
    edifici di 9c), i ciuffi d'erba e le macchie di fango. La terra prende la media delle sue chiazze, quindi la sabbia
    resta un po' più arancio che nel JS.
  - Prova: suite `fast` verde, `validate.py` 0 errori; screenshot `production/qa/evidence/porting-mappe-b-biomi.png`
    (i quattro biomi, fiume largo, seme 1955) e `porting-mappe-b-confronto-js.png` (ghiaccio, JS accanto a Rust).
- **A4: la dottrina della banda** (2026-12-04, "A: A4 dell'IA"; design/enemy-ai.md §6, §7.2, §9; dal JS
  `bandai.js` bandDoctrine, bandFlankPoint, bandAreaFire @`d96207a`).
  - **Banda addestrata** (qualità 3+, almeno `core_min` uomini, il capo vivo, morale sopra `ai_mor_shaken`): la base di
    fuoco (il primo nucleo dell'A2, con la mitragliatrice) inchioda, la manovra aspetta al riparo. Parte quando il
    bersaglio è soppresso o dopo `ai_fix_wait_s`, verso il punto d'aggiramento, a balzi di `ai_bound` metri da riparo
    a riparo. Finisce quando metà della manovra è al punto o dopo `ai_flank_go_s`. Se il bersaglio si è spostato di
    `ai_replan_m` e il piano ha più di `ai_replan_s` secondi, rifà il piano.
  - **Punto d'aggiramento**: `ai_flank_tries` direzioni per lato sull'arco 70-130° dal fronte del bersaglio, alla
    distanza di combattimento della manovra, dentro il guinzaglio. Il punteggio somma riparo, cammino, angolo e la
    penalità per un'altra banda vicina; sotto `ai_flank_min` niente aggiramento, la banda inchioda e basta.
  - **Il compito "sopprimi"**: la base di fuoco, se non vede nessuno, spara alla cieca sul punto noto per al massimo
    `ai_suppress_s`, finché il bersaglio non è inchiodato; colpi sparsi di `supp_area_r` che sopprimono e non colpiscono.
  - **La marmaglia** (qualità 1-2): inchioda, poi carica il punto noto quando il bersaglio è soppresso o dopo
    `ai_fix_wait_s` × `ai_charge_k`.
  - **Radio** (nel registro radio dell'HUD della sessione interfaccia, `ai_view::relay_radio`): "Ci aggirano a sinistra/destra!" quando un uomo della
    manovra si vede muovere, "Caricano!", "Ripiegano!", "Sono in rotta!", "Siamo inchiodati!". Si parla solo di ciò
    che i nostri vedono.
  - **A schermo**: freccia rossa tratteggiata della manovra verso il suo punto (quando la radio l'ha annunciata,
    sempre con F3), ventaglio arancione del fuoco cieco, anello del punto d'aggiramento con F3.
  - **Valori** in `data/base/rules/ai.toml` coi nomi del JS (`ai_fix_wait_s`, `ai_suppress_s`, `ai_flank_*`,
    `tactics.supp_area_r`), più 12 chiavi del porting per le costanti che il JS tiene nel codice (`ai_doctrine_s`,
    `ai_charge_k`, `ai_blind_k`, `ai_flank_arc`, `ai_flank_r`, `ai_flank_len`, `ai_flank_ally_r`, `ai_flank_there`,
    `ai_bound`, `ai_wait_cells`, `ai_replan_m`, `ai_replan_s`), ognuna con la sua riga di schema.
  - **Scarti dal JS**: (1) il punto d'aggiramento deve vedere il bersaglio: nel JS una manovra dietro un muro arriva e
    non spara mai, e qui succedeva una corsa su quattro; (2) la mappa d'esposizione del design non c'è, perché il JS
    non ce l'ha: resta da fare.
  - **Prova**: 4 test in `tests/ai.rs` e 1 unitario. Fissa e aggira: colpisce dal fianco entro 40 s, a 70-130° dal
    nostro fronte, e la radio lo dice. Fuoco cieco: oltre un muro sopprime senza ferire. Marmaglia: inchioda, poi
    carica e la radio dice "Caricano!". Unitario: le direzioni coprono l'arco su entrambi i lati. I tre test di
    comportamento falliscono con la dottrina spenta. `--ai` ha le fasi A4 dopo l'A3: la nostra squadra, che non spara, a
    20 m dalla banda di qualità 3, poi dalla marmaglia. Schermate `porting-a4-flank.png`, `porting-a4-finish.png`,
    `porting-a4-charge.png`. Per ripetersi, `--ai` gira sul mondo di `[ai_run] seed` (1). Sul seme 1 colpisce dal
    fianco dopo 11,2 s; su mondi a caso l'A4 è passata sui semi 1, 2, 3 e 5 (11-33 s), mentre il seme 4 si ferma
    già nell'A3 (la banda non ripiega). Suite in `fast`: 300 verdi, 1 ignorato; `validate.py`: 0 errori.
- **Campagna (b): caserma e squadre** (porting campagna, 2026-12-04). Ogni settore si genera sulla sua terra
  (`MapChoice` dalla regione: bioma, zona, geografie, forma, lato). Le squadre portate scendono nel settore dopo:
  la prima è quella del carro, le altre dietro di lui; ognuno tiene tipo, grado e nome, e gioca il suo ruolo (o il
  fuciliere, se il porting non lo ha ancora; i mezzi restano con il carro). Sulla mappa della campagna, C apre
  l'officina da campo di `barracks.js`: rimpiazzi, jeep e half track, reclute, carro leggero e cacciacarri,
  riparazione del carro; ogni acquisto è salvato. Prova: `--campaign <dir>` due volte: compra e scatta
  `porting-campagna-b-caserma.png`, poi riprende il settore e scatta `-b-squadre.png` (squadre a terra [3, 4]).
- **Campagna (c): fazioni, dottrina, morale** (porting campagna, 2026-12-04). La reputazione di `factions.js` (`addRep`
  con la regola del terzo e i tradimenti, `repLabel`, `fprice` con insediamento fiorente e pedaggio); la dottrina di
  `doctrine.js`: chi tiene il settore decide la dottrina dei predoni e la qualità di pattuglia e bande
  (`sectorDoctrine`, `foeQuality`) prima che il settore parta, e A4 combatte di conseguenza; il morale di `morale.js`:
  ogni soldato portato parte da addestramento + grado (`moraleCap`). Entrando, il SITREP della zona; con il padrone
  ostile, dopo 8 s i suoi uomini attaccano il carro ("Aprite il fuoco!") e la loro caduta ne cala la forza. In attesa:
  i tipi di predoni (`squadKinds`) aspettano i ruoli dei predoni. Prova: `--campaign <dir>` due volte, Disertori
  ostili: bande [3, 5], 4 uomini di qualità 3, `porting-campagna-c-ostili.png`.
- **Parità visiva, V1: luce e inquadratura** (2026-12-04, "A: sì, parità visiva"; dal JS @`35266ce`: js/view.js
  22-36, 329-392 e 799, js/post.js, js/biomes.js applyBiomeView, js/world.js hash2 e vnoise). La parità visiva va in
  quattro sotto-fasi: V1 luce e inquadratura, V2 ombre dei modelli sul terreno, V3 modelli glTF di Blender (carri,
  soldati animati, mezzi dei predoni), V4 effetti (bloom, fumo, fuoco, lampi).
  - **Luce come in three.js**: il terreno a voxel è illuminato come una faccia Lambert del JS, colore × (luce
    emisferica dal cielo e dal suolo + sole × coseno × ombra) / π. Sole e cielo vengono da `[render]` (i valori di
    view.js) o dal bioma della mappa (`lands.toml`: `sun_color`, `sun_k`, `hemi_*`). Il sole sta dove lo mette il JS
    (camera + (−45, 95, −30)).
  - **Niente tonemapping** (il JS usa quello di r186: nessuno) e SMAA al posto dei 4× MSAA del JS: il passo dei voxel
    scrive una profondità per pixel.
  - **La nebbia segue la camera**: inizia a 1,3 × la distanza e piena a 3,4 × + 60 m (view.js:799). Il colore di
    base del cielo è 0xd9c9a8 del JS; una mappa con bioma usa il suo. La vista d'insieme di `--map` tiene la sua
    nebbia fissa.
  - **Le facce come le colora il JS** (buildChunkGeo): un'ombra leggera per voxel (`camera.vox_jitter`), le cime
    naturali a chiazze di 6 m, le cime del terreno più chiare in alto e più scure in basso (`camera.height_tint`),
    il bordo di una scarpata di `world.map_cliff` metri più chiaro (`cliff_rim`) e il suo piede più scuro
    (`cliff_foot`), le pareti di roccia più scure (`side_dark`), le pareti costruite più scure in basso. I valori
    vengono da `data/` coi nomi del JS.
  - **Carro e soldati** prendono la stessa luce: il sole come luce direzionale, esposizione 1. L'emisferica è
    approssimata da una luce ambiente col colore medio tra cielo e suolo, perché Bevy non ha luce emisferica.
  - **Non ancora**: il bordo scuro di 1 px per faccia dell'atlante del JS (a voxel da 25 cm diventerebbe una
    griglia fitta, da provare a parte); le ombre dei modelli sul terreno (V2); la neve sui tetti (fase 9c, mappe).
  - **Prova**: test unitari (la luce del bioma o di `[render]`, la formula Lambert / π), doctest di `fog_range`.
    Schermate `porting-v1-luce.png` (mappa di prova), `porting-v1-deserto.png` e `porting-v1-ghiaccio.png` (seme
    1955). Suite in `fast`: 390 verdi; 220-270 fps.
- **Parità visiva, V2: ombre dei modelli sul terreno** (2026-12-04, "Accetto e pusha" sulla V1; dal JS @`35266ce`:
  js/view.js 33-34 e fitSunShadow, js/quality.js).
  - **Il sole getta le ombre di Bevy**: carro, soldati ed edifici gettano l'ombra gli uni sugli altri e sul terreno a
    voxel. Lo shader dei voxel ora è WESL (`voxel_env_world.wesl`): importa da Bevy la vista, le luci e
    `fetch_directional_shadow`, e moltiplica per l'ombra la parte del sole nella luce Lambert. Le ombre dei voxel
    restano il raggio d'ombra dello shader.
  - **Mappa e cascate** da `[render]`: `mesh_shadows`, una mappa di 2048 px (`shadow_map_px`, quella del JS in
    qualità 'alta'), una cascata vicina fino a 80 m (`shadow_first_m`) e una lontana fino a 300 m (`shadow_max_m`).
    La validazione rifiuta una mappa sotto 256 px o le cascate fuori ordine.
  - **Non ancora**: i voxel non gettano ombra sui modelli (la scatola dei voxel non entra nella mappa d'ombra, per
    esempio il carro sotto una parete); le ombre morbide PCFSoft del JS (Bevy filtra a modo suo).
  - **Prova**: un test unitario sulla validazione, visto fallire senza il controllo. Schermate
    `porting-v2-ombre.png` (deserto, seme 1955: l'ombra di carro e soldati ai loro piedi, il sole è alto) e
    `porting-v2-ombre-torre.png` (la torre di `--collapse` getta la sua ombra sul terreno). Con le ombre e senza, lo
    stesso seme: 5,95 contro 7,65 ms per frame, cioè dentro il rumore della macchina. Suite in `fast`: 404 verdi.
- **Fase 9c, le strutture** (2026-12-04, sessione "porting-mappe"; regole di js/structs.js e js/biomes.js al commit
  **35266ce**). Le mappe grandi hanno i loro edifici:
  - i siti (partenza, fortezza, avamposti, campi) con le piazzole spianate (`src/world/sites.rs`);
  - il piano su griglia di 1 m che livella il terreno sotto gli edifici (`src/world/plot.rs`), le case di `structHouse`
    con le regole B1-B7 e B9 (`src/world/house.rs`), e il kit: fattorie, granai, silos, serbatoi, chiese, campanili,
    capanne di adobe nel deserto, baracche, container, tralicci, muri, isolati di città, zone industriali, rovine,
    rocce, relitti (`src/world/kit.rs`), per i quattro layout `wild`, `rural`, `villages` e `city`;
  - ogni struttura su una griglia fine di 25 cm, scritta nei voxel dopo le colonne: ogni struttura è una zona dei
    crolli, con fondazione e solai (`src/world/fine.rs`, `src/world/layout.rs`); 15 materiali nuovi in
    `config/game.toml` (ROAD, ADOBE, METAL, RUST, BAG, HAY, CLOTH, STRIPE, RAID, JUNK, GLASS, TYRE, ASPH, STEEL, PAVE).
  - Poi portati (giro dei "Non ancora", 2026-12-04): le cose lungo le strade e i guadi in 9d; i props e i fili in 9e;
    la tinta B6 con la V5; la neve sui tetti (riga «La neve» più sotto). B8 ponti resta sospeso. L'insediamento
    della fazione è della sessione campagna.
  - Prova: suite `fast` verde (test nuovi `tests/map_layout.rs`: siti, edifici e zone, stesso seme stessa mappa,
    nessun voxel costruito sospeso, solai nella zona), clippy pulito sui file nuovi. In release, a 192 m: 0,3-0,5 s di
    generazione e 46.500-49.700 mattoni su 65.536. A 224 m (forma valle): 63.600-71.700 mattoni, oltre la capacità
    in `city`. Screenshot `production/qa/evidence/porting-mappe-c-strutture.png` (i quattro layout, seme 1955) e
    `porting-mappe-c-confronto-js.png` (foresta e villaggi, JS accanto a Rust).
- **Campagna (d1): campi, missioni, cacciatori** (porting campagna, 2026-12-04). I campi dell'Orda (`camps.js`, i campi di
  `run.js`): quanti ne dice il SITREP, (4 + 2 livello) x `camp_men_k` predoni e la torretta, lungo la via; la presa
  di `campStep` (anello `cap_r`, barra che sale solo senza difensori, scende se lasciata) o la pulizia pagano
  `scrap_camp` x livello e esperienza, e chi resta scappa. Le missioni di `missions.js`: campo, prigionieri (due
  reclute si uniscono), deposito, resistere (uscita chiusa, attacchi ogni `hold_wave`), caccia al capo, uscita;
  compiute pagano `mission_scrap` e Invio lascia il settore. Scorta e sabotaggio aspettano profughi e deposito. Dopo
  l'orologio dell'Orda, un'ondata di cacciatori ogni `wave_every`. Anelli a terra, riga dell'obiettivo. Senza
  edifici del campo nel mondo, il campo non si distrugge col bunker. Prova: `--campaign <dir>` due volte, l'Orda a
  8 s: 2 campi, ondata 1, `porting-campagna-d1-settore.png`.
- **Parità visiva, V3a: il carro dal modello Blender** (2026-12-04, "Tutti, pusha" e "Move on to V3"; dal JS
  @`35266ce`: js/assets.js assetParts, assetMerge, makeAssetVehicle, rigTrackPath, rigLayTracks).
  - **Il carro leggero di comando è `light_cmd.glb`** (copiato in `assets/models/`: è lo stesso file del prototipo,
    in git non pesa). Ogni nodo del contratto (HULL, TURRET, GUN, ruote, ruota motrice e di rinvio, antenna, pezzi
    che volano via, livelli UPG) diventa una mesh sola con i colori nei vertici e le facce piatte, come la Lambert
    del JS. Su un materiale solo; le parti stanno sui telai che il gioco già muove: scafo, torretta, cannone e canna
    col rinculo.
  - **Sul cannone il 75 mm disegnato in Blender** (`UPG.WC75.0`, `[tank_model] weapon_tag`) al posto della canna
    semplice; dei livelli si vedono solo i base (`.0`). I cingoli: la linea di ogni lato intorno alle ruote come
    rigTrackPath, i pattini a un passo l'uno dall'altro come rigLayTracks.
  - **Le scatole di `[tank_model]` restano come controfigura** finché il modello non è letto, o se non si può
    leggere (come il JS). Scala da `data/` (`world.model_veh_scale`).
  - **Non ancora**:
    - V3a: le molle, le ruote che girano e i cingoli che scorrono, l'antenna che oscilla, lo scoppio con la torretta
      che vola (rigUpdate, rigBlast); la patina del materiale dei mezzi (vehMat); gli altri scafi.
    - V3b: i soldati animati con i LOD.
    - V3c: i mezzi dei predoni e le unità.
  - **Prova**: 5 test unitari (i nomi del contratto, i livelli che si vedono, l'unione di un pezzo nel telaio del
    padrone, la linea del cingolo, i pattini). Schermata `porting-v3-carro.png` (deserto, seme 1955): 137 fps.
  - **Dove va il tempo** (misura chiesta dal direttore, in release, deserto seme 1955, due corse): tutto acceso
    5,6-5,8 ms (≈ 175 fps); senza ombre 4,5-5,1; senza modello 4,7-5,0; senza SMAA 4,6-5,0; tutto spento 4,4. Ognuna
    costa 0,5-1 ms, dentro il rumore della macchina (±1 ms): nessun colpevole solo. I 137-148 fps erano in sviluppo
    (`--features dev`); i 220-270 della V1 erano un'altra mappa.
- **Il raggio dei voxel attraversa tutta la mappa** (2026-12-04, accordo con porting-mappe per le mappe da 1 km):
  i passi tra le celle sono almeno cx + cy + cz + 1 (`voxel_render::cell_steps`), `[render] max_cell_steps` resta il
  minimo. Prova: un doctest; a 1 km non ancora vista, perché il magazzino dei mattoni si riempie prima (fase mappe).
- **Parità visiva, V3b: i soldati animati** (2026-12-04, "Then the small ray-step commit, then V3b"; dal JS
  @`35266ce`: js/soldiers.js soldierKit, makeAssetSoldier, soldierLayers, soldierAnimate).
  - **Fuciliere, mitragliere, esploratore e predone sono i modelli Blender** (`[soldier_model] models`, i glb del
    prototipo copiati in `assets/models/`): la scena col suo scheletro al posto delle scatole, a model_man_scale ×
    fig_scale (1,1 × 1,3 da `data/`).
  - **Due strati d'animazione come nel JS**: ogni clip due volte nel grafo, una per le gambe e una per il busto
    (maschere sulle ossa di SOLDIER_UPPER), dissolte in 0,22 s. Dallo stato dell'uomo: morto, la morte (una delle due);
    in moto, la camminata, la corsa oltre metà tra le due velocità, o la camminata accovacciata, col passo dalla
    velocità; fermo, accovacciato o in piedi; dopo un colpo mira per 1,5 s, anche col busto mentre le gambe camminano.
  - **I tre corpi per distanza** (BODY, BODY_LOD1 oltre 55 m, BODY_LOD2 oltre 115 m, `data/`). Un uomo col modello
    resta dove cade, con la sua morte; le scatole restano per i ruoli senza modello.
  - **Non ancora**: il colpo sopra la posa (la clip additiva `fire`), il busto girato e inclinato verso il bersaglio
    (soldier_twist_rate), le facce piatte (flatShading del JS), l'animazione a frame alterni da lontano; gli altri
    ruoli (radio, medico, i predoni speciali) quando il porting li ha.
  - **Prova**: 3 test unitari (le clip dallo stato, la morte, i corpi per distanza). Schermate
    `porting-v3-soldati.png` (deserto, seme 1955: la squadra e un predone, 196-204 fps) e
    `porting-v3-soldati-riparo.png` (la corsa `--squad`: i tre al riparo, accovacciati contro il muro).
- **Campagna (d2): schede, incontri, incarichi** (porting campagna, 2026-12-04). Le 21 schede di `encounters.js` in
  `data/base/encounters.toml` (`[scheda.<id>]`), il motore di `storylets.js` in `src/campaign/storylets.rs`: condizioni,
  effetti, testi, prezzi delle fazioni, probabilità con la parola e l'aiuto, una volta per insediamento o per
  campagna, le qualità della campagna (`Camp.q`, nel salvataggio). Sulla mappa (`encounters.rs`): una o due persone
  lungo la strada, la gente dell'insediamento della fazione (chiusa se ostile, riapre finché c'è da fare), la finestra
  a gioco fermo (1-9 o clic, poi Invio). Gli incarichi: distruggi un campo, abbatti predoni, porta la cassa
  all'uscita, difendi il borgo dalla razzia. Chi si unisce fa una squadra sua; sbarra, esploratori e relitti dei
  Ratti aspettano il loro mondo (detto in console). Prova: `--campaign <dir>` due volte, "Coloni affamati",
  `porting-campagna-d2-scheda.png`. Ultima difesa, piste, intel e ricognizione: (d3).
- **Campagna (d3): ultima difesa e piste** (porting campagna, 2026-12-04). Il campo dell'esercito (`finalUpdate`):
  `final_prep` per prepararsi, `final_waves` ondate dal cancello dell'Orda (l'uscita, chiusa) ogni `final_gap` (12 s
  dopo un'ondata respinta), `wave_size` + 2 + 2 a ondata, l'ultima con il Capo (`warlord_hp`); respinta l'ultima,
  "L'Orda è respinta!" e il salvataggio si cancella. Le piste di `missions.js` in `data/base/missions.toml`
  (`[trail.<id>]`): due partono a inizio campagna, ogni passo è un obiettivo a lato (trova, esploratori, campo,
  Macellaio), poi aspetta nei settori avanti o segue il carro; l'ultimo paga (scorta del colonnello, deposito,
  taglia del Macellaio). Sabotaggio = punto da raggiungere finché non c'è il deposito; moto e buggy = uomini a
  piedi. Prova: `RUSTLINE_AUTO_FINAL=1` sulla seconda corsa automatica, `porting-campagna-d3-difesa.png`. Intel e
  ricognizione restano fuori: toccano la mappa tattica (mappe grandi) e gli ordini delle squadre (sessione principale).
- **Parità visiva, rifiniture della V3** (2026-12-04, "A: rifiniture, poi V4"; dal JS @`35266ce`: js/assets.js
  rigUpdate, rigLayTracks, rigBlast; js/soldiers.js soldierAnimate).
  - **Il carro**:
    - lo scafo si posa sulle ruote: il piano dei punti d'appoggio (sollevamento, beccheggio, rollio) con le molle di
      `travel`;
    - le ruote e le ruote dentate girano con il terreno percorso, la sinistra più piano in curva a sinistra;
    - i pattini scorrono intorno alle ruote come le molle le hanno messe;
    - l'antenna oscilla come una molla smorzata, spinta da accelerazione, curva e rinculo;
    - perso il carro, la torretta vola via (`world.veh_turret_toss`, 0,75) e i pezzi sciolti con lei: volano,
      cadono e si posano. Il caso viene da dove stava il carro.
  - **I soldati**:
    - il busto si gira e si inclina verso dove è andato il colpo (il tracciante che parte da lui), alla velocità di
      `soldier_twist_rate`, entro 1,75 rad; in moto mira solo entro 1,5 rad;
    - a ogni colpo, mirando in piedi, il busto gioca la clip `fire`;
    - le facce sono piatte, come le disegna il flatShading del JS.
  - **Scarto dal JS**: il colpo è la clip `fire` giocata sul busto, non sommata sopra la mira come clip additiva. È
    la mira col rinculo, quindi in piedi si vede uguale; in ginocchio il rinculo non c'è.
  - **Non ancora**: la patina del materiale dei mezzi (vehMat: ruggine, scrostature, fango); l'animazione a frame
    alterni da lontano.
  - **Prova**: 2 test unitari (i pattini che scorrono e tornano al loro posto dopo un passo; il busto verso il
    bersaglio entro i suoi limiti, con i fianchi della clip). Schermate:
    - `porting-v3-rifiniture-mira.png`: la corsa `--ai`, la squadra che mira alla banda che aggira;
    - `porting-v3-rifiniture-facce.png`: la corsa `--squad` da vicino;
    - `porting-v3-rifiniture-scoppio.png`: la sconfitta di `--mission` con `veh_turret_toss` a 1 in una copia dei
      dati; lo scafo resta senza torretta.
- **Campagna (d4): carico nel salvataggio, intel, mappa tattica, ricognizione** (porting campagna, 2026-12-04). Il
  carro tiene tra i settori livelli, arma, sistemi montati, colpi e integrità. Sopra i campi sale il fumo; le bande
  calme si sentono prima di vederle (ora e distanza alla radio, un anello). `src/world/tacmap.rs` (concordato con
  mappe grandi) legge alture, strettoie, sentiero, depositi e mine; strettoie e mine aspettano le strade del 9d.
  Su un'altura per `overlook_time` si esplora `overlook_reveal` e si segnano campi, gruppi e depositi; un deposito dà
  `cache_scrap` e colpi; le mine si vedono (esploratore, geniere), si disinnescano o saltano. Avanti in ricognizione
  (V sulla squadra scelta, finché il menu ordini non ha la voce: `Recon::start`) e chiamata di fuoco da una squadra
  inchiodata. Fuori: passo silenzioso e `callfire_k` (codice del combattimento), il cratere delle mine. Prova:
  `porting-campagna-d4-ricognizione.png`.
- **Campagna chiusa (P11-P12)** (porting campagna, 2026-12-04; il direttore: "Tutte e due, pusha"). In Rust da (a) a
  (d4): regione, caserma, fazioni, dottrina e morale, campi, missioni e cacciatori, schede e incarichi, ultima difesa
  e piste, il carro e le squadre tra i settori, intel, mappa tattica e ricognizione. Aspettano altre sessioni:
  - i mezzi dei predoni (P15, sessione principale): moto e buggy restano uomini a piedi;
  - il passo silenzioso in ricognizione e `callfire_k` (codice del combattimento, sessione principale);
  - il cratere delle mine (`explode` come i colpi);
  - strettoie e mine sulle strade, quando le strade del 9d (mappe grandi) passano a `TacInput` (`road`, `trees`);
  - la voce "Avanti in ricognizione" nel menu ordini (interfaccia), che chiama `Recon::start`.
- **Fase 9d, strade, guadi e alberi** (2026-12-04, sessione "porting-mappe"; regole di js/world.js `wgRoads`,
  `roadAStar`, `straightCrossings`, `carveRoad`, `relaxRoads`, `plantTrees`, js/biomes.js e js/terrain.js
  `rebuildDecor` al commit **35266ce**; il direttore: "2 GB, 9d prima", "Modelli come nel JS"):
  - **le strade** (`src/world/roads.rs`) partono dalla base, passano a `road_camp_gap` metri dai campi e arrivano alla
    fortezza. Sono scavate nel terreno con le rampe (M1) e i bordi raccordati, senza gradini sopra 1 m (M4b). Sul
    fiume corrono dritte e lo passano a guado, col fondo `ford_depth` sotto l'acqua (i ponti B8 restano sospesi).
    Le piazzole restano piane. Le conche con una strada dentro restano asciutte, laghi compresi, come nel JS;
  - lungo le strade (`src/world/kit.rs`): il distributore (raro come nel JS), i gruppi di cavalli di frisia, i pali
    della luce nelle mappe rurali e di villaggio;
  - **gli alberi**: i posti con la regola del JS (`src/world/trees.rs`, in `MapLand.trees`), disegnati come modelli
    leggeri (`src/presentation/trees_view.rs`): conifere, latifoglie e alberi secchi con i colori del bioma, con gli
    stessi hash del JS per specie, taglia e rotazione. Ogni pezzo porta `TreePart` con la sua cella, per le regole
    degli alberi (bloccano i veicoli, coprono, bruciano, cadono), che restano alla sessione principale.
  - **Rimandato**: le regole delle pendenze `wgSlopes` (terrazze, pinnacoli, gradini). Il JS le applica al rilievo in
    metri interi. Il rilievo del Rust è in metri decimali, quindi portarle cambierebbe le mappe e i loro test di
    parità; meglio farlo quando il rilievo si potrà toccare liberamente.
  - **M10, la soglia libera**: già garantita (verificato il 2026-12-04). Il JS sgombera porta e pavimento dopo aver
    piantato tutto. Qui alberi, ciuffi, sassi e ostacoli evitano già l'impronta di ogni edificio più 1 m
    (`keep_area`, `src/world/kit.rs:914`), che contiene la soglia.
  - Prova: suite `fast` verde (test nuovi in `tests/map_layout.rs`: la strada è continua dalla base alla fortezza,
    non sale più di 1 m per cella, i guadi si passano a piedi), clippy pulito sui file nuovi. Confronto col JS:
    distributori 3 su 40 mappe (JS 1 su 16), alberi 750-1.300 per mappa da 192 m (JS 950-2.900). Smoke su
    foresta/rural: media 6,2 ms, p99 12,9 ms. Screenshot `production/qa/evidence/porting-mappe-d-strade-alberi.png`
    (i quattro layout, seme 1955) e `porting-mappe-d-confronto-js.png` (foresta, JS accanto a Rust).
- **Campagna, le strade nella mappa tattica** (porting campagna, 2026-12-04). Le strade e gli alberi del 9d passano a
  `TacInput` (`intel::build_tac`): un settore ha ora 2-3 strettoie e le mine sulle strade (una mina segnata è una croce
  rossa in un anello). Prova: `porting-campagna-d4-mine.png`, la corsa automatica segna le mine entro 70 m e allarga
  la camera.
- **Parità visiva, V4a: bloom, lampi, traccianti, luci** (2026-12-04; dal JS @`35266ce`: js/post.js, js/view.js
  iterazione 192, js/systems/combat.js muzzle e sideCol, js/systems/tank.js coaxFx, js/particles.js PFX.lights).
  - **Il bloom**: con `fx_bloom` sopra 0 la camera disegna in HDR. Quel che passa `fx_bloom_threshold` si sparge
    (il bloom di Bevy, sommato sulla scena), poi una spalla morbida (`post_fx_shoulder.wesl`, i numeri di post.js)
    porta verso il bianco quel che è più chiaro del bianco invece di tagliarlo.
  - **I traccianti**: ogni colpo è un'asta luminosa. La testa percorre la traiettoria nel primo 1/2,2 di
    `fx_tracer_life`, la scia è `fx_tracer_len` della traiettoria (almeno `fx_tracer_min_m`), larga `fx_tracer_px`
    pixel a ogni distanza, poi sfuma dove ha colpito. Alone del colore del lato, nucleo bianco-caldo, entrambi più
    chiari del bianco (`fx_tracer_hdr`). Noi ambra, l'Orda rossa, la coassiale arancio e un colpo su tre. La lista
    della battaglia (`Battle::tracers`, `tracer_s`) resta com'era per chi la legge.
  - **I lampi**: il 75 mm lampeggia alla bocca (misura 1,3) con lo sbuffo chiaro; la coassiale ha il suo lampo
    piccolo. I lampi colorati prendono la loro tinta (prima era ignorata). La vecchia sfera della P2 sugli scoppi è
    tolta: resta il lampo del JS.
  - **Le luci**: fino a quattro luci arancio, i due lampi più grossi nella loro prima metà e poi un fuoco ogni 8 m
    (`fire_light`). Sui voxel le calcola lo shader come una luce puntiforme di three.js (decadimento 1,6, taglio alla
    portata); sui modelli sono luci di Bevy.
  - **Scarti dal JS**:
    - il bloom di Bevy ha otto livelli dove il JS ne ha cinque; gli ultimi si spengono (`high_pass_frequency` 0,4);
      non c'è il freno del JS sul singolo pixel molto chiaro;
    - sui modelli la luce cala col quadrato della distanza, non con la potenza 1,6;
    - la coassiale non si arrossa col calore della canna (il porting non ha ancora il calore) e parte dal centro del
      carro, come nella simulazione.
  - **Non ancora (V4b)**: il fuoco e il fumo dai flipbook di Blender (js/fxfire.js, `fx_flip`, `fx_fire_hdr` 6): oggi
    i fuochi sono gli sprite della P6, più spenti; il fumo illuminato come un volume (particles.js: la luce da sei
    lati, la pancia arancio sopra il fuoco); le scie dei proiettili, gli sbuffi dei colpi a terra, l'anello di polvere
    dell'HE.
  - **Prova**: 5 test unitari (il lampo di bocca, le luci dei lampi, l'asta che vola e sfuma, la scia più corta, il
    bloom). Schermate:
    - `porting-v4-traccianti.png`: la corsa `--fx`, una raffica dei tre colori attraverso la vista e il lampo del 75 mm
      che illumina il terreno;
    - `porting-v4-scoppio.png`: lo scoppio sulla riva, nucleo bianco e alone, il pendio illuminato;
    - `porting-v4-fuoco.png`: la gamba della torre che brucia;
    - `porting-v4-scontro.png`: la corsa `--ai`, i traccianti veri della battaglia (rossi i predoni, ambra i nostri).
- **In coda dopo la V4, prima delle squadre complete** (2026-12-04, lasciati dalla campagna a `f1a2fa2`; JS @`35266ce`
  squads.js, recon.js, intel.js): il passo silenzioso in ricognizione (`quiet_k`: chi va piano si nota meno); il peso
  in più del nemico su cui la squadra ha chiamato il fuoco (`callfire_k`); il cratere della mina che salta (`explode`
  come un colpo). **Fatti** (2026-12-04, sessione principale; il direttore: "Sì, tutto"):
  - **Il passo silenzioso**: una squadra in ricognizione, non ferma a un contatto, si muove piano come nel JS
    (squads.js `stealthy`, recon.js `onRecon`). Una banda tranquilla nota i suoi uomini solo entro `ai_notice_k`
    della vista; più in là li sospetta soltanto. Chi ha sparato da meno di `fired_seen_s` (3 s, bandai.js
    `bandQuietK`) si vede a vista piena, che sia in ricognizione o accucciato. La campagna passa al combattimento le
    squadre in ricognizione (`Battle::quiet_squads`).
  - **Il fuoco chiamato**: i nostri pesano il predone su cui una squadra inchiodata ha chiamato il fuoco come più
    vicino. Il quadrato della distanza va per `callfire_k` (0,4, unitstep.js `targetK`) finché il segno resta
    (`callfire_keep`). La campagna passa i chiamati (`Battle::called`).
  - **Il cratere della mina**: la mina o l'ordigno che salta scava il suo cratere come un colpo HE scava il suo
    (`gunnery::blast_crater`, la stessa funzione che usa `explode`). Raggio a terra 1,8 m la mina e 1,2 m l'ordigno
    (intel.js `groundR`), con la forza del suo danno; il terreno vola via in schegge.
  - **Prova**:
    - 2 test in `tests/ai.rs`: la squadra in ricognizione oltre `notice_k` solo sospettata e vista appena spara; il
      predone chiamato colpito prima di uno più vicino. Ogni asserzione vista fallire su una versione rotta.
    - 1 test in `gunnery.rs`: il cratere della mina è quello di un colpo del suo raggio, niente oltre la sua
      portata; visto fallire col raggio doppio.
    - La corsa automatica della campagna (seconda passata), con la mina messa a 10 m dal carro e un nostro sopra:
      `porting-campagna-mina-cratere.png`, le schegge del cratere attorno a lui.
  - Nota: il settore "la città" della corsa automatica non si genera con il magazzino di oggi (65 536 mattoni).
    Per la prova ho usato una copia della config col magazzino più grande; km-1 di porting-mappe lo risolve.
- **Fase 9e, la superficie degli edifici e quello che sta intorno** (2026-12-04, sessione "porting-mappe"; regole di
  js/structs.js `TINTS`, `buildingTint`, js/biomes.js `addProp`, `propModels`, `signTex`, `signboard`, `shopSign`,
  `streetFurniture`, `stringWires`, `wiresView`, js/terrain.js `terrainCells`, `rebuildDecor` al commit **35266ce**;
  il direttore, sul confronto edificio per edificio: "sono tutti integri, senza dettagli, senza erosioni", "Sì, fallo"):
  - **B6, un colore per edificio**: casa, campanile e muro di cinta tirano a sorte una tinta del loro materiale di
    muro (intonaci sbiaditi, mattoni, cementi, terra cruda), il cassonetto la sua vernice (`data/`: `tint_*`). Le
    tinte sono varianti del materiale nella tabella (`PLAST~d9a55a`), uguali al base salvo il colore; le macerie
    tornano al materiale comune come nel JS. Le estrazioni sono nello stesso ordine del JS.
  - **props** (`src/presentation/props_view.rs`): barili, pompe del distributore, lampioni delle strade di città, il
    pozzo del villaggio, il cartello BENZINA su due pali, le insegne dei negozi (le scritte con un carattere a pixel
    nei colori del JS). Un prop sparisce quando salta il voxel su cui sta. Le estrazioni di lampioni e insegne, che
    mancavano, rimettono la città sulla sequenza del JS.
  - **i fili** fra i pali lungo le strade e fra i tralicci, con la loro freccia; cadono quando salta un appoggio.
  - **ciuffi d'erba e sassi** (`src/world/decor.rs`): i pesi erba/fango/roccia/asfalto di ogni cella come nel JS, poi
    ciuffi e sassi con gli stessi hash (al massimo 30 000 e 7 000 come nel JS), disegnati come due mesh.
  - Trovati e sistemati: i pali e i cavalli di frisia fuori dai terreni livellati fluttuavano fino a mezzo metro (il
    rilievo del Rust è più fine dei metri interi del JS) e lo stampo li scartava. Nel deserto di prova sparivano tutti
    i cavalli di frisia. Ora hanno un piede di un metro nel terreno. La base di una zona resta dentro la zona.
  - Il vano scale che spunta sopra il tetto delle palazzine non è un difetto: è la testata della scala, un piano sopra
    il tetto, come nel JS (B4).
  - Poi (2026-12-04): l'invecchiamento è nella V5, il relitto bruciato (A7) e la fuliggine (A4) qui sotto. Gli
    ostacoli schiacciati dal carro sono in «Ostacoli fuori dai voxel». **Rimandati**:
    - i props dei siti (campi, officina, uscita) sono della sessione campagna, che fa i siti;
    - i props nella nebbia: verificati, vedi «Ostacoli fuori dai voxel»;
    - il terreno liscio con texture è un'opzione del JS (`smoothLook`); il Rust disegna il terreno nei voxel
      (ADR-0001), e una superficie liscia è un renderer a parte, da decidere dopo il porting.
  - Prova: suite `fast` verde (447 test; nuovi in `tests/map_layout.rs`: le tinte per edificio e le loro proprietà,
    lampioni e insegne della città sul loro voxel, i fili tenuti ai due capi e con la freccia, ciuffi e sassi su
    terreno asciutto, più fitti nella foresta che nel deserto), clippy pulito sui file toccati. Schermate
    `porting-mappe-e-confronto-{chiesa,casa,fattoria,citta}.png` (il confronto col JS che ha aperto la fase) e
    `porting-mappe-e-patina-props.png` (città: casa a schiera azzurra e lampione; villaggio: casa di mattoni con
    ciuffi e sassi; campagna: palo coi fili; palazzina coi lampioni). Lo strumento delle inquadrature da vicino è
    `RUSTLINE_CLOSEUPS="nome,..."` con `--map`.
- **P15 (a): i mezzi dell'Orda esistono e guidano** (porting campagna, 2026-12-04; il direttore: "Sì, parti da (a)").
  `src/horde/`: moto, buggy, tecnica, camion, carro rottame, semovente e Capo dai loro `unit.*` in data/ (punti vita
  per la radice del tier). Guidano come `driveAlong`: punto guida a `veh_lookahead`, accelerazione, curve, scafo che
  non entra nei muri, scivolata, retromarcia e nuova via, precedenza, spinta tra scafi, fanti spostati da sotto. La via
  è una ricerca per scafi (`horde/path.rs`): celle una per una, gradino di 1 m, niente tetti né varchi più stretti
  dello scafo. In più del JS: lo scafo non nasce su un tetto. I campi (`campExtras`), una banda di moto
  sulla strada (`patrolKinds`) e le ondate (`waveKinds`) li portano; seguono la banda, si fermano alla loro distanza.
  Scatole al posto dei modelli. Prova: `RUSTLINE_AUTO_FLEET=1`, `porting-orda-a-mezzi.png`.
- **Parità visiva, V4b: fuoco dai flipbook, fumo come un volume** (2026-12-04; dal JS @`35266ce`: js/fxfire.js FXF_FS e
  fxfDraw, js/particles.js pfxTexture e pfxLayer).
  - **Il fuoco**: le fiamme sono i flipbook delle simulazioni di fluido fatte in Blender, gli stessi atlanti del JS
    (`assets/fx/blaze_*` e `flame_*`, WebP, 64 fotogrammi). Ogni fiamma è un quadrato dritto sullo schermo che si
    piega col vento e suona il suo atlante dalla sua fase a `fx_flip_fps`. Due fotogrammi sono fusi lungo il moto fra
    loro, così 24 al secondo sembrano fluidi. Il fumo dell'atlante prende il sole da sei lati. La luce del fuoco passa
    da rosso cupo ad arancio a bianco-giallo, più chiara del bianco (`fx_fire_hdr` 6): la prende il bloom della V4a.
    Shader `spatial_fx_flipbook.wesl`, riga per riga dal JS.
  - **Le fiamme di un fuoco**: i fuochi vicini (`fire_cluster_m`) fanno un gruppo. Un gruppo grande ha una vampa
    (l'atlante `blaze`); poi fino a quattro lingue (l'atlante `flame`), ognuna con la sua fase e altezza.
  - **Il fumo come un volume**: ogni sbuffo è una palla bitorzoluta. La normale viene dalla forma tonda e dai bozzi
    dell'immagine (le 26 macchie del JS, stesso seme). La luce viene dall'alto e di lato: lo sbuffo è scuro nella sua
    ombra, e il fumo nero resta grigio dove la luce lo prende. Sopra un fuoco la pancia si accende d'arancio, è più
    denso al centro e sfuma nel colore della nebbia. Ogni sbuffo gira lento sul suo asse. I colori sono quelli del JS,
    presi grezzi.
  - **Le fiamme-sprite** (lampi, scintille, bagliore a terra): premoltiplicate come nel JS. Aggiungono luce e
    scuriscono un poco quel che sta dietro (`fx_fire_occlude` 0,35), così si leggono anche sulla sabbia chiara.
    Shader `spatial_fx_sprite.wesl`, uno per i due strati.
  - **Scarti dal JS**: la nebbia si misura con la distanza dall'occhio, non con la profondità nella vista; i pixel
    quasi trasparenti non sono scartati (non cambia il risultato); le WebP aggiungono la funzione `webp` di
    `bevy_image`.
  - **Non ancora**: le scie dei proiettili, gli sbuffi dei colpi a terra, l'anello di polvere dell'HE. Il direttore li
    mette in coda come una piccola V4c, dopo la V5.
  - **Prova**: 4 test unitari (le fiamme di un gruppo e la vampa, la fiamma in piedi che pende col vento, lo sbuffo
    denso al centro e vuoto ai bordi, il quadrato girato che porta giro e calore). Schermate:
    - `porting-v4b-fuoco.png`: la corsa `--fx`, la gamba della torre brucia con le fiamme dei flipbook e il fumo
      grigio, chiaro in alto e scuro sotto;
    - `porting-v4b-fumo.png`: la stessa, più tardi: la vampa bianco-calda e la colonna di fumo che il vento porta;
    - `porting-v4b-scoppio.png`: lo scoppio sulla riva, il lampo e il fumo che sale.
- **Parità visiva, V5: tutto quel che è costruito è vecchio** (2026-12-04; regole A4/A7, dal JS @`35266ce`: js/structs.js
  `structWeatherShader`; il direttore: "Subito dopo la V4").
  - Lo shader dei voxel invecchia ogni punto costruito in base al punto del mondo in cui sta e al materiale. È la
    stessa matematica del JS, con le stesse quantità di data/ (`struct_wear`, `struct_rust`, `struct_streak`,
    `struct_grime`, `struct_cellvar`, `struct_peel`, `struct_dull`):
    - ogni cella da 25 cm un poco più chiara o più scura, i colori sbiaditi e ingrigiti;
    - l'intonaco che si stacca fino al mattone, di più dove sale l'umido;
    - il metallo arrugginito a chiazze (la lamiera già ruggine tutta), con le colature arancio sui muri;
    - il legno grigio argento e le tegole spaiate;
    - le colature scure lungo i muri, la polvere su ciò che guarda in alto, lo sporco al piede, le macchie larghe.
  - **Il materiale**: il JS distingue intonaco, metallo, legno e tegole dall'indice del materiale fine. Qui la tavolozza
    dello shader porta lo stesso indice per ogni materiale costruito (`palette_tag`); la tinta propria di un edificio
    (B6, `PLAST~d9a55a`) prende quello della sua base.
  - **Il piede**: il JS sa dove sta il suolo di ogni struttura (`S.g`). Qui una piccola texture, un valore a metro,
    dà la cima della fondazione della zona sopra quel metro, altrove il suolo del rilievo (`foot_heights`).
  - **Scarti dal JS**: i rami per materiale del JS qui sono maschere, quindi ogni voxel costruito fa lo stesso lavoro
    (circa 110 hash a pixel, una volta per colpo del raggio). Il JS non scurisce i pezzi in caduta; qui un pezzo fuori
    da ogni zona prende il suolo del rilievo sotto di lui.
  - **Il relitto bruciato (A7)** e **la fuliggine (A4)**: fatti il 2026-12-04, vedi le righe km-3/A7 e A4 qui
    sotto.
  - **Prova**: 1 test unitario (il piede sulla fondazione nella zona e sul rilievo fuori, visto fallire su una
    versione rotta) e un doctest sui tag della tavolozza. Schermate dalla corsa `--map`, seme 1955:
    - `porting-v5-casa.png` (foresta, villaggi): l'intonaco staccato fino al mattone, le colature;
    - `porting-v5-chiesa.png`: il campanile di mattoni, ogni cella la sua tinta, gli spigoli di cemento sporchi;
    - `porting-v5-fattoria.png`: i tetti di lamiera arrugginiti a chiazze, le tegole spaiate;
    - `porting-v5-relitto.png` (deserto): il relitto tutto ruggine;
    - `porting-v5-rovina.png`: la rovina di cemento e travi, il legno ingrigito.
- **P15 (b): i mezzi dell'Orda vengono colpiti** (porting campagna, 2026-12-04; il coordinatore: "Move on to (b)").
  `src/horde/armour.rs` e `hit.rs`, da armour.js e combat.js: due scatole (scafo, torretta) con le piastre di
  `armour.<id>`, la faccia colpita, l'inclinazione, perforazione o no, rimbalzo; un componente dietro la piastra
  (cingolo: fermo `arm_track_fix_s`; motore: piano; serbatoio: brucia; munizioni: salta; cannone; equipaggio). Il
  cannone colpisce di diretto (il colpo che attraversa il corpo del mezzo) e di schegge; fucili e coassiale sparano ai
  mezzi che vedono (gancio in `combat.rs`: `Target::Hull`, `Battle.hulls`, `Battle.hull_hits`; uno in `fly_shells`).
  Distrutto: uccisione, scoppio, relitto annerito che brucia `wreck_s` (40 s), la radio del Carro del Capo. Prova:
  `--campaign` due volte con `RUSTLINE_AUTO_COL=6 RUSTLINE_AUTO_FLEET=b`, i mezzi dei campi di tier 3 e 12 colpi
  veri, `porting-orda-b-campo.png`, `porting-orda-b-relitti.png`.
- **km-1, mappe fino a 1 km: il tetto dei mattoni** (2026-12-04, sessione "porting-mappe"; il direttore: "voglio mappe
  massime di 1 km di lato", "2 GB"; l'atlante d'accordo con la sessione principale):
  - `[world] brick_capacity` è un tetto di 2 GiB (2.097.152 mattoni). Il magazzino cresce solo quando serve; dopo la
    generazione la sua capacità si stringe ai mattoni usati più `brick_margin` (25 %, almeno `brick_margin_min`) per
    quelli che la battaglia apre. L'atlante della GPU ha quella misura: a 192 m resta di ~64 MiB come prima.
  - `atlas_dims`: oltre un cubo di mattoni allarga x e y, così nessun lato supera 2048 texel (il lato 3D di molte
    schede D3D12) fino a 16 M di mattoni. Sotto 64 × 64 × 64 mattoni non cambia nulla.
  - Quando la distruzione riempie il margine: un avviso la prima volta e il conto dei voxel non cambiati nella
    sovrimpressione di sviluppo.
  - Misure (release, GTX 1080 Ti): città da 1 km, seme 1955, 1.666.724 mattoni (1,69 GiB), capacità e atlante
    2.083.430, generata in 13-15 s. Il gioco parte, disegna e gira; picco di memoria 6,3 GiB all'avvio (i mattoni,
    l'atlante costruito in RAM, la copia verso la GPU).
  - Poi (porting-mappe, 2026-12-04): l'atlante a fette (km-1b), la generazione in metà tempo e dietro la schermata
    di caricamento (km-2, scelta «c» del direttore), città e villaggi a 1 km (km-3).
  - In coda alla sessione principale (renderer): il livello di dettaglio della vista da lontano (a 1 km il colpo
    d'occhio è puntinato).
  - Prova: suite `fast` verde (458 test; nuovi: `fit_capacity`, l'atlante che si allarga, e
    `a_kilometre_city_fits_under_the_cap_and_its_atlas_is_the_maps_size`, `--ignored` in release). Schermata
    `porting-mappe-km1-citta.png`: la città da 1 km dall'angolo.
- **P15 (b2): colpito e distrutto, condiviso** (porting campagna, 2026-12-04; il direttore: "Sì, tutto"). Per la
  regola nuova (voxel solo per terreno, edifici e ripari; carcasse, barili, balle, cavalli di frisia sono oggetti
  poligonali distrutti interi), il danno della (b) passa in `src/systems/hittable.rs` e `src/systems/armour.rs`:
  `Hittable` (id, punti vita, corazza `armour.<id>`, raggio e altezza, componenti, morte), i segni per il tiro
  (`Hulls::set_marks`, ognuno i suoi), i messaggi `Burst`, `SmallHit`, `Destroyed`, la funzione pura `hit_body`.
  I mezzi dell'Orda ne tengono uno ciascuno; un ostacolo è un'entità con `Hittable` e `Transform` (il piede a terra,
  girato per il suo verso), id da `PROP_BASE` (1 << 20), e `props_take_hits` gli fa prendere colpi diretti, schegge,
  fucili e coassiale, il fuoco, e manda `Destroyed`: cosa diventa lo decide chi lo possiede (porting-mappe). Prova:
  `tests/horde.rs`, un barile distrutto da un HE, la carcassa a 30 m intatta, un colpo di fucile sulla carcassa.
- **Ostacoli fuori dai voxel** (2026-12-04, sessione "porting-mappe"; il direttore: "i voxel devono essere dedicati
  esclusivamente a terreno, edifici e ripari", "Sì, tutto"):
  - Escono dai voxel: carcasse d'auto, cavalli di frisia, balle di fieno, cassonetti. Sono modelli poligonali, e il
    piano tiene le stesse estrazioni del JS. Restano voxel: rocce, container, la pensilina del distributore, le gomme
    dei parapetti dei predoni, silos, cisterne, torri dell'acqua, tralicci, pali.
  - Ogni ostacolo è un oggetto distrutto intero: carcasse, cavalli di frisia, balle, cassonetti, e i barili, le pompe,
    i lampioni, le insegne e il pozzo della 9e. Ha un `Hittable` della (b2) e un `Obstacle`
    (`src/systems/obstacles.rs`).
  - I numeri vengono da `data/base/obstacles.toml` (bozza): punti vita, corazza (`armour.obstacle_*`), riparo 0/1/2,
    `blocks`, `crush`, e `dies` (carcassa, detriti, nulla).
  - In piedi alza le sue celle sulla griglia dei soldati (`NavGrid::stamp`). Così la via gira attorno e chi sta accanto
    ha il riparo che dice `cover`. Si ristampa quando la griglia rilegge le celle (`stamp_holds`).
  - Un ostacolo che blocca e non si schiaccia ferma il carro come un muro (`Over`, il terreno sotto lo scafo). Uno
    che si schiaccia sparisce sotto i cingoli.
  - Distrutto, toglie la sua impronta. Una carcassa resta annerita e bassa; gli altri lanciano detriti nel loro
    materiale e spariscono. Uno il cui voxel d'appoggio salta cade come distrutto.
  - **L'Orda contro gli ostacoli**: chiusa con 11665bd della sessione campagna, verificata col JS il 2026-12-04.
    Nel JS carcasse e cassonetti erano voxel alti che i mezzi incontravano come terreno; qui `Over` li alza a muro,
    e i mezzi si fermano o girano. Le balle di fieno erano voxel alti 1 m su cui i mezzi passavano; qui le
    schiacciano, con lo stesso effetto sulla guida.
  - **Il fuoco sugli ostacoli** (2026-12-04, js/fire.js `igniteArea`, `FMFIRE`): un fuoco acceso accanto a un
    ostacolo che brucia lo prende (`obstacles_catch_fire`). Il fuoco conta se l'ha acceso un incendiario, il
    lanciafiamme o il laser, non se è strisciato fin lì. Bruciano la carcassa (le gomme), il fieno e le insegne e i
    pozzi di legno, in piedi o già carcassa. Preso, una volta, arde una chiazza su ciascuno dei quattro lati; se è in
    piedi brucia (`burn_t`) e perde punti vita come uno scafo. Nel JS una carcassa ha decine di celle che bruciano e
    una ne prende quasi sempre, quindi qui prende sempre. Test in `tests/obstacles.rs`; nella corsa `--map` c'è il
    primo piano `ostacolo:<id>~`; schermata `porting-mappe-carcassa-in-fiamme.png`.
  - **Gli ostacoli nella nebbia**: verificati (2026-12-04). Il JS non ha una regola sua: il coperchio nero sta 4 m
    sopra la cima più alta entro 8 m e copre ciò che c'è sotto. Il coperchio del Rust (5b44c8e) fa lo stesso.
  - Prova: `tests/obstacles.rs` (una carcassa ferma carro e soldati finché un HE la brucia; il carro schiaccia una
    balla; un barile crivellato sparisce), test di `obstacles.rs` e di `stamp_holds`. Schermate
    `porting-mappe-ostacoli-*.png`; nella mappa i primi in vista con `RUSTLINE_CLOSEUPS=ostacolo:<id>[!]`.
- **km-1b, l'atlante caricato a fette** (2026-12-04, sessione "porting-mappe"; passato dalla sessione principale):
  - L'atlante della GPU nasce vuoto (`Image::new_uninit`). `queue_voxel_uploads` lo riempie a strati di mattoni,
    fino a 64 MiB per frame, presi dal magazzino così com'è in quel momento. `upload_voxels` li scrive prima delle
    celle cambiate. Così l'atlante non sta mai intero in RAM.
  - Misure (release, città da 1 km, seme 1955): il picco di memoria all'avvio scende da 6,3 a 2,84 GiB. La vista
    d'insieme resta uguale (circa 50 ms nella vista larga dall'angolo, come in km-1). La generazione in quella prova ha
    impiegato 20,5 s; km-2 la porterà sotto 5 s.
  - Prova: `the_atlas_layers_in_order_are_the_whole_atlas` (gli strati in fila sono l'atlante intero) e la suite
    `fast` verde. Schermate `porting-mappe-atlante-fette-1km.png` e `-192m.png`: le stesse viste di prima.
- **km-2, la generazione più rapida** (2026-12-04, sessione "porting-mappe"), prima parte. Le mappe sono identiche
  byte per byte (verificato con l'hash del contenuto di città, campagna e deserto a 192 m):
  - Il `commit` dopo gli edifici è diventato `settle`: compatta e basta, perché altezze e distanze di salto le rifà
    il `rebuild` finale. Da 3,9 s a 0,1 s.
  - `rebuild`: altezze su tutti i core e distanze di salto per assi separati, in parallelo. Da 2,1 s a 0,17 s.
    `columns::build` calcola solo le altezze.
  - Le colonne: le righe di celle calcolate su tutti i core e scritte nell'ordine di sempre.
  - Il rilievo: lo scheletro e i letti dell'acqua riga per riga su tutti i core (`par_rows`).
  - Misure (release, città da 1 km, seme 1955, macchina condivisa con altre sessioni che compilano): da 19,4 s a
    10,4-18,5 s a seconda del carico.
  - Resta sequenziale, ed è il grosso: la pianta degli edifici (2,3-3,6 s, una sola sequenza casuale come nel JS),
    l'erosione (450.000 gocce in fila) e lo stampo degli edifici (54 milioni di voxel, 3,4 s, ognuno si appoggia ai
    precedenti). Scendere sotto 5 s chiede di cambiare queste sequenze, e quindi le mappe rispetto al JS: domanda
    per il direttore.
- **km-2, la schermata di caricamento** (2026-12-04, sessione "porting-mappe"; il direttore: "c", mappe identiche al
  JS e una schermata di caricamento):
  - Una mappa con il lato da `[world] background_from_m` (400 m) in su si genera in un thread. La finestra intanto
    disegna «Generazione della mappa»: le 8 fasi (fatte in verde, quella in corso in oro, le altre in grigio), una
    barra e i secondi. Il file è `src/presentation/loading_view.rs`.
  - Ciò che sta sulla mappa (la vista dei voxel, gli alberi, i props, il carro, la distruzione) parte nello
    schedule `MapReady` quando la mappa c'è. Con una mappa piccola gira nel primo frame come prima. Durante il
    caricamento i sistemi che chiedono `Res<VoxelMap>` saltano il frame (l'handler di errore è `ignore`, poi torna
    quello di prima).
  - L'ultima fase, «Preparazione del campo», resta a schermo mentre `MapReady` lavora. Su una città da 1 km sono
    9,3 s: spawn_world_view 4,8, start_destruction 3,4 (della sessione principale) e i ciuffi 1,0 (ora in
    parallelo).
  - La corsa `--map` conta i tempi da quando la mappa c'è, e fotografa la schermata (`porting-mappe-caricamento.png`).
- **km-3, città e villaggi a 1 km** (2026-12-04, regola del direttore: le misure del JS, nessun progetto nuovo). Il
  JS fa sempre 3 villaggi e 2 cascine, 6 cascine in `rural`, 4 baracche in `wild`, e rovine, rocce e relitti in
  numero fisso, a qualunque lato. La città copre già ogni mappa con i suoi quartieri a rumore. Regola scelta, la più
  semplice: ognuno resta grande come nel JS e il numero cresce con l'area, per `(lato / layout_ref_m)²` con
  `layout_ref_m` = 192 (`data/base/rules/world.toml`). Così la densità è quella del JS. A 192 m il fattore è 1 e non
  cambia nulla. Una mappa `villages` da 1 km: 138 luoghi, 83 rovine, 680 edifici abitabili
  (`porting-mappe-km3-villaggi-1km.png`).
- **A7, il relitto bruciato** (2026-12-04): il JS annerisce a chiazze le facce di un relitto (`S.burnt` 0,45-0,95,
  `k *= 1 - burnt × (0,35 + 0,65 × hash)`, l'unico punto dove lo usa). Qui il relitto è un modello: ogni faccia del
  modello prende quel fattore, con 8 gradi di bruciatura (`Prop::variant`). Correzione di parità: il Rust non
  faceva l'ultima estrazione di `fineCar` (quella di `S.burnt`), quindi dopo il primo relitto il resto della mappa
  estraeva diverso dal JS. Ora la fa. Schermata `porting-mappe-a7-relitto-bruciato.png`.
- **A4, la fuliggine e il terreno bruciato** (2026-12-04; la sessione principale: "fallo tutto tu, comprese le righe
  nello shader dei voxel"):
  - **La mappa delle bruciature** (`src/world/scorch.rs`): un byte a metro, come `world.scorch` del JS. Ogni scoppio
    che scava (il messaggio `Blast`) aggiunge 90 × (1 − d / (r + 1,2)) + 20 alle celle entro r + 1,2 m, fino a 255.
  - **Sulla GPU**: una texture R8 a metro (binding 4). Si mandano solo le righe cambiate, dalla stessa coda dei
    voxel.
  - **Lo shader**:
    - il terreno naturale, sulle facce in alto, va verso il nero bruciato (0,05; 0,045; 0,04) fino a 0,75, per
      1,2 a unità (js/ground.js);
    - ciò che è costruito, in coda alla tinta della V5, scurisce di min(`struct_soot`, sc × `struct_soot` × 1,6),
      la metà da 6 m sopra il piede in su (js/structs.js meshStruct).
  - **Scarto**: i ciuffi d'erba non bruciano ancora. Il JS li toglie e li scurisce dove il terreno è bruciato
    (terrain.js), ma qui i ciuffi sono istanze fatte una volta alla nascita della mappa.
  - **Prova**: 3 test unitari sulla mappa e un doctest. La corsa `--map` ha un primo piano `<zona>*`, che fa
    scoppiare dieci colpi lungo il piede sud-est della zona. La schermata `porting-mappe-a4-fuliggine.png` mostra la
    fattoria pulita a sinistra e bruciata a destra.
- **La neve sui tetti** (2026-12-04, js/view.js `snowTop`): nelle terre con `snow` (il ghiaccio), una faccia
  costruita che guarda in alto diventa bianca: 0,62/0,64/0,68 più 0,3 del suo colore, come nel JS. Va solo dove
  sopra non c'è niente di solido a 1, 2, 4 e 8 m, cioè sulla cima della colonna come nel JS, non su un davanzale.
  **Scarto**: il JS la mette solo sui voxel grossi; le strutture fini (le case) disegnano le loro celle senza neve.
  Qui la neve va anche sui tetti delle case: il commento del JS dice «snow on the roofs». Schermata
  `porting-mappe-neve-tetti.png` (ghiaccio, villaggi, seme 1955).
- **P15 (c): i mezzi dell'Orda sparano** (porting campagna, 2026-12-04; il direttore: "Sì, tutto"). `src/horde/fire.rs`
  da unitstep.js `fire`, enemies.js `molotovFire`/`howitzerFire`, tank.js `launch`, combat.js `updateProjectiles`:
  ogni mezzo armato (`weapon.horde_*` in data/) sceglie il nemico più vicino che vede nella portata (il carro, i nostri
  uomini; il semovente il punto che la sua banda conosce), gira la torretta alla sua velocità e spara entro 0,2 rad.
  Mitragliatrice in torretta di buggy, tecnica e camion: colpi dei predoni dati al combattimento (`Battle.foreign`,
  atterrano in `land`: soppressione, morale, perdite). Cannone del carro rottame e del Capo: proiettile a 60 m/s,
  dispersione 3,5 %; obice del semovente: tiro curvo, `spg_scatter`, cerchio rosso dove cade, la radio
  "Artiglieria!"; molotov della moto: la bottiglia parte dopo `rider_throw_delay`, si rompe in fiamme e accende.
  Lo scoppio scava il cratere, ferisce i nostri (`Battle::blast_side`), il carro per la faccia presa, gli ostacoli;
  non i mezzi dell'Orda. La mina porta il suo danno a mezzi e ostacoli (`Burst.dmg`). Prova: `tests/horde.rs` (il buggy
  gira la mitragliatrice sul nostro uomo e lo ferisce e inchioda, il carro rottame tira al carro, lo scoppio uccide
  due dei nostri: due perdite); `--campaign` due volte con `RUSTLINE_AUTO_COL=6 RUSTLINE_AUTO_FLEET=c`:
  `porting-orda-c-fuoco.png`, `porting-orda-c-dopo.png` (carro da 244 a 209 in 30 s, 4 perdite).
  Con gli ostacoli delle mappe (b4ead31): i mezzi guidano su `obstacles::Over` (si fermano a quelli che bloccano)
  e schiacciano quelli che si schiacciano (`hit::crush_props`).
- **Fase 6, fetta 1: più squadre, scelta, postura** (2026-12-04; il direttore: "Sì, tutto", fette 1-4 in ordine; dal JS
  @`35266ce`: js/systems/squads.js `POSTURES`, `ROES`, `GAITS`, `quickSquads`, `quickFollow`, `quickPosture`,
  unitstep.js:66-68 e :704, entities.js:69, combat.js:51, play.js:89-95, hud.js:434-438).
  - **La postura** di ogni squadra: Prudente (furtiva, risponde al fuoco), Normale (di corsa, fuoco libero),
    Aggressiva (di corsa, fuoco libero), Non sparare (furtiva, non spara mai di suo). Una squadra nuova è Normale.
  - **Le regole di fuoco**: Non sparare non apre il fuoco; Prudente spara solo per `posture_memory` (8 s) dopo che un
    suo uomo è stato colpito dal nemico. Il bersaglio ordinato (Attacca) arriva con la fetta 2.
  - **L'andatura**: di corsa a `run_speed` (1,25) con la mira a `run_acc` (0,7) mentre corre; furtiva a
    `stealth_speed` (0,7), e i predoni la notano solo entro `ai_notice_k` della loro vista finché non spara, come una
    squadra in ricognizione. I quattro valori vengono da data/base/rules/sight.toml (`run_k` lascia
    config/game.toml).
  - **La scelta**: nella pausa 1-9 sceglie la squadra di quella carta, Shift aggiunge, il tasto a sinistra dell'1 le
    sceglie tutte; il clic su un uomo, con Shift, aggiunge la sua squadra. L'ordine rapido col destro va a tutte le
    squadre scelte.
  - **Z e X**, guidando e nella pausa: Z "Seguimi", X la postura seguente (uguale per tutte, dopo quella della prima).
    Vanno alle squadre scelte nella pausa, a tutte guidando; solo a quelle in portata radio.
  - **Le carte**: il nome della squadra, il tag della postura nel suo colore e quello dell'andatura (righe in hud.rs
    mostrate alla sessione interfaccia). Il menu ordini e la radio usano il nome.
  - **Non ancora** (fette 2-4): l'assalto di Aggressiva e l'agguato di Prudente ferma (con gli ordini), le
    formazioni, i trasporti; il clic sul tag della carta che cambia postura; il nome delle squadre portate dalla
    campagna (una riga di `place_squads`, da concordare con porting campagna).
  - **Prova**: 9 test nuovi, quelli sulle regole visti fallire togliendo la regola che controllano (Non sparare non
    spara, Prudente risponde solo dopo un colpo, anche lo scoppio di un mezzo dell'Orda, e per `posture_memory`, la furtiva solo intravista oltre `notice_k`, il passo per
    andatura, la scelta con Shift, Z/X alle squadre giuste). Schermata `porting-fase6-squadre.png` dalla corsa
    `--squad`: tre squadre, Normale, Prudente, Non sparare, la prima e la terza scelte.
- **Fase 6, fetta 2: menu ordini completo e ordini** (2026-12-04; il direttore: "Sì, tutti e tre", fetta 1 spinta,
  poi la 2; dal JS a 35266ce). Il compito della squadra vive in `src/systems/orders.rs` (`Task`, le tappe, il settore):
  il menu e i tasti mandano `SquadTasks`, `orders::give` lo applica, `orders::upkeep` lo tiene ogni `order_tick_s`.
  - **Il gesto**, nella pausa con una squadra scelta: destro e rilascio è l'ordine rapido (Attacca su un predone,
    Assalto se una scelta è Aggressiva, altrimenti al riparo; Segui sul carro); destro tenuto `menu_hold_s` apre il
    menu; destro trascinato oltre `drag_m` dà la direzione in cui guardare; Shift al rilascio aggiunge una tappa.
  - **Gli ordini**: Attacca (il bersaglio scelto vince la postura, anche Non sparare, e la squadra si avvicina fino a
    `attack_reach_k` della portata); Soppressione (spara anche a chi non vede, alla cieca nella sua zona); Ripiega sul
    carro (al lato lontano dai nemici, a `retreat_speed`, senza sparare); Scorta (resta `escort_back_m` dietro
    l'altra squadra); Imboscata qui (ferma e nascosta, i predoni la vedono solo entro `ambush_reveal_m`, apre il fuoco
    quando entrano in `ambush_trigger` della portata o se la colpiscono, con la mira × `ambush_bonus` per
    `ambush_bonus_s`); Presidia il settore (dopo il trascinamento: spara solo a chi entra nell'arco di `watch_arc` o
    entro `sector_close`, mira × `watch_acc`); Assalto fin qui; percorsi a tappe con Shift (vai, vai senza sparare,
    vai al riparo, assalto). Le frasi della radio sono quelle del JS.
  - **Il menu**: le righe vengono dal JS (`DESC`), in ordermenu.rs due campi e un'azione nuovi (righe mostrate alla
    sessione interfaccia). "Imboscata qui" è una riga aggiunta: nel JS c'erano l'ordine e la descrizione ma non la
    riga. I valori nuovi stanno in config/game.toml `[infantry]` e `[command]`, quelli col nome JS legati in
    rules_map.rs.
  - **Disegno**: le tappe in blu, il settore in verde, la freccia trascinata in oro.
  - **Non ancora**: le formazioni (fetta 3), i trasporti (fetta 4); gli uomini invisibili sotto il gradino delle
    fondamenta restano in lista.
  - **Prova**: 12 test nuovi (7 in tests/orders.rs, ognuno visto fallire togliendo la regola: l'attacco vince Non
    sparare, la soppressione spara dietro il muro, la ritirata non spara, la tappa silenziosa, il settore,
    l'imboscata nascosta che scatta, la scorta dietro; 2 su settore e punto di ritirata, 3 sulle righe del menu).
    Schermate `porting-fase6-ordini-menu.png` (il menu su un predone) e `porting-fase6-ordini-percorso.png` (una
    squadra al riparo col settore, l'altra in marcia sulle tappe) dalla corsa `--squad`.
- **P15 (d): il cervello dei mezzi dell'Orda** (porting campagna, 2026-12-04; il direttore: "Sì, tutti e tre", A sì,
  B come il JS). `src/horde/mod.rs` `think` da enemies.js `enemyThink`, tactics.js `circleTarget`, unitstep.js
  `raiderThink`; `src/systems/hulldown.rs` da js/systems/hulldown.js. Il bersaglio è quello che il cannoniere tiene,
  altrimenti quello che la banda conosce.
  - **Girano**: moto e buggy (`circle`), la tecnica coi predoni furbi (`circle_smart`): un punto a `circle_radius`
    (18 m) dal bersaglio, 0,8 rad di lato secondo il mezzo, nuovo ogni 3 s, mai in acqua bassa o contro un muro.
  - **Il camion blindato** (`carry`) va dritto al bersaglio; a `truck_unload` (26 m) o sotto metà dei punti vita si
    ferma e scendono `truck_men` (6, nuovo in data/) uomini 3,5 m dietro, una banda già in lotta sul suo bersaglio; la
    radio "Un camion blindato scarica fanti!" col carro entro 80 m. Poi resta e spara. I mestieri del JS (lanciarazzi,
    mitragliatrice o lanciafiamme, kamikaze) non ci sono ancora: scendono predoni normali.
  - **A distanza**: carro rottame 26 m, semovente 60; il semovente arretra di 20 m da un nemico sotto metà distanza e
    non si muove finché ha un bersaglio. Gli altri armati si fermano a `foe_veh_band` della gittata.
  - **Scafo coperto**: alla sua distanza un mezzo cerca ogni `hd_rethink` s, entro `hd_seek`, il posto dietro una
    cresta di `hd_min`-`hd_max` da cui il cannone (`hd_gun_h`) vede ancora il bersaglio, e ci va. Fermo, legge la
    cresta per 16 direzioni (`Crest`, nel `Hittable`): un colpo allo scafo da quel lato prende la torretta, o
    `hd_taken` senza torretta. Il nostro carro (A): fermo dietro una cresta, un colpo diretto dell'Orda da quel lato
    fa `hd_taken`, e la radio lo dice una volta. B: i mezzi dell'Orda non investono i nostri, li spostano (già in (a)).
  - **Scarti**: la cresta per 16 direzioni, non per la direzione esatta di ogni colpo; i fucili dei predoni sul carro
    non guardano la cresta (passano da `land`, il loro danno sul carro è minimo).
  - **Di passaggio**: le righe radio di ricognizione e intel chiamano le squadre col loro nome, non col posto
    nell'elenco (dopo una banda scesa dal camion, "Squadra 9").
  - **Prova**: `tests/horde_brain.rs`, 5 test su una piccola mappa di voxel con una sponda (il giro a 18 m, lo scarico
    a 20 m con la banda nuova e la radio, il camion lontano che va, il semovente che arretra, il carro rottame che va
    dietro la sponda dove il colpo prende la torretta e il camion senza torretta ne prende metà, il nostro carro che
    ne prende metà e la radio una volta); i due sul danno visti fallire togliendo la regola. `--campaign` due volte con
    `RUSTLINE_AUTO_COL=6 RUSTLINE_AUTO_FLEET=d`: `porting-orda-d-giro.png` (10 s, le moto girano),
    `porting-orda-d-scarico.png` (22 s, il camion fermo e i suoi uomini), `porting-orda-d-dopo.png` (40 s). Lo scafo
    coperto non è comparso nella corsa (i carri rottame lontani): solo nei test.
- **Fase 6, fetta 3: formazioni** (2026-12-04; il direttore: "A: push, poi formazioni"; dal JS a 35266ce,
  js/systems/formation.js, iterazioni 68, 183, 184). Tutto in `src/systems/formation.rs`.
  - **La squadra in marcia come un corpo solo** (`formMarch`, `squad_body`): su un ordine di movimento il primo uomo
    vivo guida e cammina un po' più piano (`form_lead_speed`); gli altri tengono un cuneo attorno a lui, un passo più
    avanti (`form_lead`), e se il loro posto non si raggiunge dritto (un muro, un gradino oltre `body_step_h`) si
    mettono in fila sui suoi passi (`body_file_gap`). Se un uomo resta indietro più di `form_wait_lag`, il capo quasi
    si ferma (`form_wait_speed`); a `form_join` dalla meta ognuno va al suo posto.
  - **La formazione del carro e i posti di Seguimi** (`escortPoint`, `escortAssign`, `escortPosts`): Protezione mette
    le squadre su cinque posti attorno allo scafo (avanti sinistra, avanti destra, dietro, i due fianchi), una seconda
    squadra sullo stesso posto più fuori (`escort_stack`); Colonna, Riga, Cuneo e gli Scaglioni le mettono sugli slot
    di quella forma col carro in testa, abbastanza stretti da restare in portata radio (`form_radio_k`). In marcia
    ogni squadra tiene un piccolo cuneo sul suo posto e chi è lontano accelera (`form_catch_*`); col carro fermo da
    `escort_settle` vanno al riparo più vicino al posto, rivolte al nemico più vicino o al cannone. Una squadra che
    ha combattuto da poco resta al riparo finché il carro non si ferma.
  - **I comandi**: il bottone "Col carro: Protezione ▸" sopra le carte passa alla formazione seguente (la radio
    "Seguendo il carro: …"); nella pausa i posti si vedono a terra (vuoti grigi, occupati nel colore della squadra);
    il destro su un posto è "Scorta: <posto>" (ordine rapido e prima riga del menu): la squadra lo prende e le altre
    tengono i loro. Qualunque altro ordine toglie il Seguimi. `follow_tank` in ordermenu.rs ora dice solo chi segue
    (righe mostrate alla sessione interfaccia, come il bottone in hud.rs); `follow_behind_m`/`follow_repath_m` escono
    da config/game.toml.
  - **Non portato**: la formazione propria della squadra. A 35266ce è sempre Libera (`setPosture` mette
    `sq.form = 'free'` e nulla la cambia), quindi la colonna più veloce, la mira della riga e del cuneo e il fianco
    della riga non si raggiungono nel JS. Il trascinamento di una carta su un posto (le carte non hanno ancora i
    clic) e i mezzi nella formazione (con la fetta 4).
  - **Corretto per strada**: un uomo mandato a un posto di marcia irraggiungibile (contro un muro) non cercava più la
    via verso il suo riparo a fine marcia (`fail_wait_s`): ora a fine marcia e al riparo dei posti la ricerca riparte
    (`go_to_anew`). Il bottone in modalità carro non fa più sparare (come `menuBlock` del JS); `want_items` si svuota
    quando il menu non si apre (segnalato dall'interfaccia); "Siamo inchiodati!" usa il nome della squadra
    (segnalato dalla campagna).
  - **Prova**: 12 test nuovi (4 in formation.rs, 8 in tests/formation.rs), ognuno visto fallire togliendo la sua
    regola: il cuneo in marcia, il capo che rallenta e aspetta, la fila dietro al muro, il ritorno al proprio posto
    dopo un posto irraggiungibile, due squadre su due posti, il posto ordinato che lascia agli altri i loro, un altro
    ordine che toglie il Seguimi, i posti della colonna. Schermate `porting-fase6-formazioni-protezione.png`,
    `-colonna.png` e `-marcia.png` dalla corsa `--squad`. Restano in lista: gli uomini in piedi sul gradino della
    fondazione con riparo 0 (in una disposizione della casa fa fallire la corsa `--squad`, anche senza formazioni) e
    un uomo della squadra Prudente nata sul tetto della casa vicina.
- **P15 (e): il Capo** (porting campagna, 2026-12-04; il direttore: "Accetto e push, e1" e "parti con la fortezza";
  i modelli Blender dopo la scelta dello stile, il Capo resta una scatola). Dal JS @`35266ce`: raiders.js `boss`,
  campaign.js `finalUpdate`, missions.js `warlord`, run.js (la fortezza), hud.js (le barre).
  - **L'ultima difesa**: l'ultima ondata porta il Carro del Capo (tier 3, 1102 pv) 5 m davanti al cancello; dalla
    terza ondata una tecnica (`sector::final_vehicles`). La difesa è vinta quando gli uomini e i mezzi delle ondate
    sono a terra (`Fleet::left_in`), il Capo compreso.
  - **Il capo predone** (la missione "Caccia al capo", Il Rasoio; il passo della pista, Il Macellaio): nel suo mezzo
    come nel JS (`sector::warlord`), un carro rottame dal tier 2 e una tecnica sotto, `warlord_hp` volte la sua vita,
    il suo nome; la scorta è 4 uomini e 2 moto. La missione finisce quando il mezzo col suo nome brucia
    (`Fleet::fallen`); il nome è scritto sopra il mezzo.
  - **La fortezza del vecchio Capo** (`horde/fortress.rs`, solo senza campagna): il Carro del Capo nel cortile col
    muso al cancello (verso la partenza), 8 predoni nel cortile, uno su ognuna delle quattro palazzine, 2 tecniche,
    tutti tier 3 e legati al forte. I mestieri del JS (lanciarazzi, mitraglieri) non ci sono: sono predoni normali.
  - **Le barre** (riga in `hud.rs`, vista dalla sessione interfaccia): sopra un mezzo dell'Orda ferito una barra di
    36 px; sopra il Carro del Capo con la banda in allarme la barra lunga, 80 px; il nome del capo predone.
  - **Come combatte**: senza modi suoi, come in (d): si ferma a 0,7 della gittata del cannone e cerca lo scafo coperto.
  - **Prova**: 4 test nuovi (le ondate e i loro mezzi, il capo che cade solo col suo mezzo e l'ondata vinta solo coi
    suoi mezzi, il capo predone nel carro rottame con la vita giusta e due moto, la fortezza: cancello e torri).
    `--campaign` con `RUSTLINE_AUTO_FINAL=1 RUSTLINE_AUTO_FLEET=e`: `porting-orda-e-capo.png` (la barra lunga del
    Capo fra gli alberi, il carro da 340 a 132). `--biome desert --layout rural --seed 1955` con `RUSTLINE_AUTO_FORT`:
    `porting-orda-e-fortezza.png`, `porting-orda-e-fortezza-fuoco.png` (i predoni sulle palazzine, il Capo con la
    barra lunga, il carro da 300 a 121 in 14 s).
  - **Visto nella corsa**: in una foresta fitta il Carro del Capo (2,8 m) può restare incastrato fra gli alberi
    finché non vede il carro; visto il carro, si ferma e spara.
- **Due difetti vecchi** (2026-12-04; il direttore: "B", prima dei trasporti).
  - **Uomini in piedi senza riparo davanti alla casa** (il "gradino della fondazione"): non era il gradino. Su 9
    mappe di prova su 40 il terreno davanti al muro nord della casa di mattoni è basso e il tetto ci sta sopra 8,5-9,25
    m, oltre `cover_max_m` (8): la regola del JS (`coverQuality`, un vicino da 1 a 8 m più alto) non dava riparo
    lungo tutto il muro e gli uomini andavano all'anello attorno al clic, in piedi. Le case del JS non arrivavano a 8
    m; ora un vicino costruito copre a qualunque altezza da `cover_min_m`, la roccia nuda solo fino a `cover_max_m`
    come nel JS (pathing.rs `cover_at`). Dopo: 40 mappe su 40 con almeno due uomini al riparo.
  - **L'uomo nato sul tetto**: `spot_near` misurava l'altezza dal centro, e un centro sul tetto dava posti sul tetto.
    Come `spotNear` del JS ("un centro su un tetto misura dal terreno"), ora per un centro su qualcosa di costruito il
    riferimento è il terreno nudo più vicino, e la ricerca si allarga fino a otto anelli come nel JS.
  - **Di passaggio**: "Ci aggirano a sinistra!" e la riga di sviluppo delle squadre chiamano la squadra col suo nome,
    non col posto nell'elenco ("Squadra 5" con tre squadre).
  - **Prova**: tre test nuovi visti fallire senza la correzione (il muro alto copre e la roccia alta no, la casa alta
    sul seme 3, la squadra chiamata sul tetto sta a terra); tre corse `--squad` riuscite, 3 uomini al coperto ognuna.
- **P15: i mestieri dell'Orda** (porting campagna, 2026-12-04; il direttore: "Sì, i mestieri, e ne aggiungeremo altri
  dopo aver finito il porting"). Dal JS @`35266ce`: enemies.js `HORDE_SPECIAL`, `enemyThink`, `bombFire`, `flameFire`,
  `biteFire`, `enemyOnKill`, `campExtras`, `waveKinds`; unitstep.js `fire` (razzo, mortaio); doctrine.js `squadKinds`.
  - **Cosa fa un mestiere** (`horde/trades.rs`): lo dicono il `kind` della sua arma e i `traits` della sua unità in
    `data/`, mai il suo nome; un mestiere nuovo con un'arma e dei tratti già noti funziona senza codice. Mitragliere,
    cecchino e straccione sparano proiettili come gli altri predoni; razzo, mortaio, carica, lanciafiamme e morso li
    spara `trades::work` dopo il combattimento. Il razziere preferisce il carro, il mortaio tira dove la banda sa che
    è il nemico anche senza vederlo (8-44 m), il kamikaze corre sul carro entro 45 m e scoppia a 2,4 m (ucciso prima,
    scoppia lo stesso a 0,6), il lanciafiamme si avvicina a 6,5 m e brucia il cono (il carro ne prende 0,3), il cane
    caccia i nostri uomini e coi soli mezzi intorno sta a 8 m. Il cecchino cerca un posto alto entro 14 m da casa, il
    mortaio resta a casa.
  - **Dove sono**: lo scarico del camion (fucili, razziere, mitragliere o dal tier 2 lanciafiamme, kamikaze); la
    fortezza (mitraglieri sulle palazzine, uno su tre del cortile razziere); la scorta del capo predone (due fucili,
    razziere, kamikaze); i campi (`squadKinds` della loro qualità e dottrina, un mitragliere dal tier 2, `campExtras`:
    cani, kamikaze, cecchino, mortaio, lanciafiamme); le ondate (`waveKinds`: cani, straccioni o lanciafiamme col
    loro sapore, lo stesso dei mezzi); difesa del punto, ultima difesa, piste, incursioni, imboscate e attacchi delle
    fazioni (Ratti con straccioni e cani, Culto con kamikaze e lanciafiamme); la missione rapida.
  - **Ai file della sessione principale**: due righe in `combat.rs` (`aim` lascia ai mestieri le armi speciali,
    `think_one` lascia muovere chi ha mosse sue), tre campi in `RoleDef` (`special`, `own_moves`, `hp_k`). La dottrina
    del §5.3 (mitragliatrice nella base, razzo nella manovra) resta alla sessione principale.
  - **Restano**: i mestieri hanno il corpo del predone col loro colore (i modelli dopo lo stile); i cani sono uomini
    colorati.
  - **Prova**: `tests/horde_trades.rs`, 8 test (dati, assegnazione e vita, dottrina/campi/ondate, kamikaze, razziere,
    mortaio, lanciafiamme, cane). Corsa `--biome desert --layout rural --seed 1955` con `RUSTLINE_AUTO_TRADES`:
    `porting-orda-mestieri.png`, `porting-orda-mestieri-fuoco.png` (una banda di ogni mestiere a 30 m: in 12 s una
    carica, 2 colpi di mortaio, un razzo, 26 fiammate, 13 morsi, la squadra a terra, il carro da 300 a 195).
- **Fase 6, fetta 4: trasporti** (2026-12-04; il direttore, via il coordinatore: "procedi finché non hai finito";
  dal JS a 35266ce, js/systems/transport.js, js/assets.js `makeAssetVehicle`, iterazioni 151-153). Le regole in
  `src/systems/transport.rs`, il disegno in `src/presentation/transport_view.rs`, i valori in `[infantry.ride]`.
  - **I mezzi**: la jeep (4 posti, 90 pv, 10,5 m/s, mitragliatrice) e l'half-track (6 posti, 200 pv, 8 m/s,
    mitragliatrice pesante) da data/ (`unit.jeep`, `unit.htrack`), coi loro modelli Blender del prototipo
    (`assets/models/unit_jeep.glb`, `unit_htrack.glb`): lo scafo inclinato col terreno, le gomme che girano, la
    torretta della mitragliatrice sul bersaglio, i cingoli dell'half-track. Guidano con la guida dell'Orda
    (`drive_along`, `hull_path`); un relitto è bruciato, affonda un poco e sparisce dopo `wreck_s`.
  - **Salire, viaggiare, scendere**: "Sali a bordo" porta la squadra alla coda del carro e la fa entrare finché ci
    sono posti nel vano truppe (gli uomini dentro non si vedono, non vedono e non sparano); "Sali sul mezzo" la porta
    al suo mezzo (o a quello cliccato) e la siede sui posti del JS (`RIDE_SEATS`); il mezzo va al punto dell'ordine o,
    con Seguimi, al posto della squadra nella formazione. "Scendi" (U o il menu) mette ognuno a terra dal lato del suo
    posto, su una cella in piano col mezzo (`spawn_max_dh_m`), libera e asciutta. Un ordine qualunque fa scendere chi
    sta sul mezzo di un'altra squadra; il proprio mezzo lo porta.
  - **Il fuoco**: chi è seduto spara con la sua arma, peggio col mezzo in moto, senza riparo; la mitragliatrice del
    mezzo segue la postura della squadra (Non sparare mai, Rispondi solo se attaccati). I predoni sparano anche ai
    mezzi (`Battle::carriers`), che prendono i colpi e le esplosioni (`hit_body`); "Abbiamo perso il mezzo!".
  - **Interfaccia** (righe in hud.rs mostrate alla sessione interfaccia): "Posti n/m" nello stato del carro; le carte
    dicono "A bordo", "Sale a bordo", "Sale sul mezzo", "Sul mezzo"; nella pausa un anello attorno ai mezzi delle
    squadre scelte, un punto per posto libero.
  - **Corretto per strada**: il carro, finito il suo modello, cancellava tutte le scatole provvisorie, anche quelle
    dei soldati senza modello Blender (gli uomini della Squadra 1 sparivano): ora solo le sue (vehicle_model.rs).
  - **Non ancora**: le gomme che sterzano, le molle, i cingoli che scorrono, l'antenna che oscilla; un mezzo che non
    raggiunge il suo punto (contro una parete) avanza e arretra di un metro. Con la campagna (sessione campagna): i
    mezzi portati da un settore all'altro (`place_squads` chiama `Transports::ask`) e il mezzo perso tolto dal
    convoglio; l'Orda che spinge via solo gli uomini a piedi da sotto i suoi scafi.
  - **Prova**: 12 test in tests/transport.rs (i mezzi del JS, salire finché ci sono posti, il vano senza posti, nel
    vano non visti e non sparano anche se un compagno fuori vede il predone, salire sul proprio mezzo e viaggiare,
    scendere dal lato del posto, scendere in piano accanto a un gradino, l'ordine che fa scendere dal mezzo altrui,
    il punto del mezzo, il seduto che spara, i predoni che sparano al mezzo); le regole chiave viste fallire
    rompendole una alla volta. Schermate `porting-fase6-trasporti-a-bordo.png`, `-in-marcia.png` (la Squadra 1 sulla
    jeep) e `-scesi.png` dalla corsa `--squad`.
- **Il Capo nel bosco** (porting campagna, 2026-12-04; il direttore: "dopo, in lista"). Le corse in cui il Carro
  del Capo pareva incastrato fra gli alberi erano due cose: (1) entro 16 m dal punto che la sua banda conosce si
  fermava e aspettava anche se il suo cannoniere non vedeva nessuno (come il JS, ma fra gli alberi e le case del
  Rust aspettava per sempre): ora un mezzo vicino al punto che non vede il nemico ci va, finché il cannoniere non lo
  vede; (2) nella prova automatica le sei ondate insieme distruggevano il carro e il gioco si fermava, Capo compreso:
  la prova ora tiene il carro a metà integrità. Di passaggio: la spinta che separa due scafi conta per il "senza
  avanzare" del mezzo spinto (chiede un'altra via). Prova: un test nuovo in `tests/horde_brain.rs`, visto fallire
  senza la correzione; tre corse `RUSTLINE_AUTO_FINAL=1 RUSTLINE_AUTO_FLEET=e`, il Capo arriva a 8-9 m e spara
  (`porting-orda-capo-bosco.png`).
- **Il sabotaggio** (porting campagna, 2026-12-04; il coordinatore: chiudere i "Non ancora" della campagna). Dal JS
  @`35266ce`: missions.js `sabotage`, il passo `sabotage` delle piste, enemies.js `enemyOnKill` (`depot`). Il deposito
  di carburante è un mezzo dell'Orda fermo (`unit.depot`, tratto `inert`, 400 pv) col nome "Deposito di carburante":
  la missione lo mette accanto all'ultimo campo, nella sua banda (senza campi, sulla via con quattro di guardia, un
  mitragliere fra loro); il passo della pista accanto al primo campo. Distrutto, salta in quattro scoppi a 2,5 m
  (`depot_burst_damage` 90, `depot_burst_blast` 3) e paga `mission_scrap`. Riga dell'obiettivo "Deposito di
  carburante - N m". Per vederlo, la corsa automatica sceglie la missione con `RUSTLINE_AUTO_MISSION=<id>`. Prova: un
  test (fermo; distrutto, quattro scoppi una volta sola, la radio), `porting-campagna-sabotaggio.png` e
  `-scoppio.png` (il deposito accanto al campo; distrutto, brucia e "+25 rottami").
- **Parità visiva, V4c: sbuffi dei proiettili, anello dell'HE, scie** (2026-12-04; il direttore: "una piccola V4c,
  dopo la V5"; dal JS @`35266ce`: js/systems/combat.js `impactFx`, `bulletPuff`, `projTrail`, iterazioni 110 e 192).
  Tutto in `src/systems/fx.rs`; i numeri sono `fx_bullet_puff`, `fx_he_ring`, `fx_rocket_smoke` di data/.
  - **Dove colpisce un proiettile** (`Fx::bullet_puff`, `struck_at`): tre volte su quattro uno sbuffo di quel che ha
    colpito. Pietra e metallo (`puff_hard` in `[fx]`) fanno due scintille chiare e un grigio di graniglia; legno, sacchi
    ed erba (`puff_soft`) un piccolo sbuffo del loro colore; terra e sabbia uno sbuffo del loro colore. Niente in aria,
    su un uomo o in acqua. Lo fanno i colpi dei soldati, non la coassiale (come `coaxFx` del JS).
  - **Lo scoppio per tipo di colpo** (`Fx::impact`, sopra il lampo e il fumo di prima): l'HE da 0,8 m in su getta un
    anello di dieci sbuffi del colore del terreno sotto lo scoppio (`ground_col`, letto prima del cratere) fra 0,9 e 1,5
    raggi, e un lampo più caldo e largo del suo colore; l'AP un lampo bianco e nove scintille bianco-azzurre che
    restano di quel colore (prima ogni scintilla prendeva i colori della fiamma); pronti per chi li spara anche le
    schegge (anello di scintille e polvere grigia) e la carica cava (getto in avanti).
  - **Le scie** (`Fx::trail`): l'incendiario da 75 mm lascia scintille in volo; per razzi, salva, fumogeni, granate,
    obice e mortai le scie del JS e la colonna di polvere dall'alto (`Fx::column`) sono pronte: le chiamano le sessioni
    che hanno quei colpi (righe proposte a interfaccia e campagna).
  - **Prova**: 5 test in tests/fx_impacts.rs (lo sbuffo sulla roccia, sul legno, sulla terra, niente in aria e in
    acqua; grigio e scintille o colore proprio, niente con probabilità 0; l'anello di dieci sbuffi del colore della
    terra e niente per AP, incendiario e scoppi piccoli; le scintille dell'AP che restano bianco-azzurre; la scia del
    razzo e le sole scintille dell'incendiario), ognuno visto fallire rompendo la sua regola. La corsa `--fx` ha due
    scatti nuovi: `porting-v4c-anello.png` (l'anello color sabbia attorno al cratere sulla riva, 0,6 s dopo) e
    `porting-v4c-sbuffi.png` (sedici colpi di fucile sulla riva: gli sbuffi chiari dove battono, niente in acqua).
  - **Non ancora**: gli spruzzi dei colpi in acqua (js/fxplus.js `waterSplash`, con l'acqua del JS).
- **Mondo, residui delle prime fasi** (porting mappe, 2026-12-04; il coordinatore, dal giro della sessione principale).
  Dal JS @`35266ce`:
  - **L'acqua conserva il volume** (js/water.js): `src/world/flood.rs` riscritto come la simulazione a tubi virtuali
    del JS su celle da 1 m (flussi per lato spinti dalla differenza di livello, smorzati di `water_damp` 0,985, mai
    più di quanto la cella tiene; 20 passi al secondo, `water_hz`). Ogni cella tiene un volume sopra le cime delle sue
    colonne da 25 cm, la più bassa riempita per prima, così un cratere di 25 cm si bagna; un fosso sotto uno sbalzo
    si riempie dal fondo. Un'acqua che tocca il bordo della mappa (il fiume) tiene il suo livello (`water_pin`), il
    bordo scola 0,6/s come nel JS. Un lago a cui si apre la riva si abbassa e riempie la buca accanto, il volume resta
    lo stesso. Si simula solo un riquadro attorno all'acqua mossa, che dorme quando è ferma; i voxel seguono
    la simulazione a `write_m3_s` 40 m³/s. Test: tre unitari in `flood.rs` (lago e buca: volume 36 → 36; il fiume
    tiene il livello e riempie; una buca lontana resta asciutta e l'acqua dorme) e `tests/water.rs` (pieno entro 5 s;
    con lo smorzamento del JS l'acqua oscilla e si ferma entro 30 s, misurato 25 s).
  - **Il fuoco fa crollare** (js/fire.js): i voxel bruciati escono per il registro delle modifiche e il solver vede
    la struttura senza appoggio. Prova `tests/fire_collapse.rs`: le quattro gambe della torre dell'acqua accese
    bruciano (101 voxel), la torre cade (2 crolli, 28 pezzi), niente resta sospeso.
  - **Il blocco della frittella ha un collider**: `Physics::block_bodies` tiene un corpo cinematico per ogni
    pezzo che cade (`src/systems/physics.rs`), mosso ogni passo con lui (`destruction.rs`, `step_falling`); spinge ciò
    che sta sotto e sparisce quando il pezzo si posa. Test unitario: un piano che scende sposta un blocco a terra.
  - **L'angolo della casa** (S4-SOLVER.md §14 punto 7): resta la regola del JS, ed è quella in uso. Il riempimento da
    terra passa per i sei vicini, in su compreso (`src/world/collapse.rs`, la funzione dei componenti), quindi un voxel
    con un voxel qualunque sopra resta appeso. `tests/collapse.rs` stacca l'angolo col taglio a L.
- **A7: l'IA dell'Orda misurata e tarata** (2026-12-04; design/enemy-ai.md §10 e §12: "60 nemici, AI ≤ 2 ms per
  passo"; la dottrina del §5.3 è passata alla sessione campagna con i mestieri).
  - **La corsa di carico** (`tests/ai_load.rs`, ignorata nella suite perché è una misura: `cargo test --profile fast
    --test ai_load -- --ignored --nocapture --test-threads=1`): sulla mappa generata col seme 1, il carro al centro,
    tre nostre squadre, dieci bande da sei in cerchio a 60 m che sentono il cannone; 30 s di battaglia, nessuno muore.
    Misura `Battle::step` (pensieri, dottrina, fuoco) a ogni passo, e la marcia accanto.
  - **Cosa si è trovato**: in media l'IA costava già 0,05 ms, ma i primi pensieri degli uomini di ogni banda cadono
    negli stessi passi (0, 0,1 s, ...): dieci ricerche di percorso in un passo, 6-7 ms. E una ricerca verso un punto
    irraggiungibile apre tutti i 12 000 nodi del JS, 2-2,5 ms.
  - **Tarato**: al massimo `ai_thinks` (3) predoni pensano in un passo, gli altri al passo dopo (i "ritmi a turno"
    del §10: 60 uomini ogni 0,35-0,5 s chiedono 2,4 pensieri a passo). La ricerca A* (pathing.rs) riusa i suoi
    buffer da una ricerca all'altra azzerando solo le celle toccate (su una mappa da 1 km erano un milione di celle
    allocate a ogni ricerca), salta le voci superate e calcola una volta i quattro passi dritti per le diagonali:
    stessi percorsi, circa metà del tempo.
  - **Misura dopo** (macchina condivisa con altre compilazioni, i numeri ballano): IA media 0,02-0,05 ms, p99
    0,2-0,4 ms, peggiore 3-6 ms; su 1800 passi da 1 a 7 sopra i 2 ms, ognuno una o due ricerche (verso
    un punto irraggiungibile, o lunghe). Marcia media 0,01-0,02 ms.
  - **Non ancora**: la ricerca fallita costa ancora fino a 2-3 ms (il limite di 12 000 nodi del JS); una mappa delle
    zone raggiungibili la fermerebbe subito, ma cambierebbe dove va chi non arriva (oggi alla cella più vicina).
  - **Prova**: un test deterministico (dieci bande allertate insieme: al massimo `ai_thinks` + 2 ricerche per passo
    nei primi 3 s; senza la regola sono 10), visto fallire togliendo la regola; i test dei percorsi cadono se il
    riuso dei buffer non azzera; la corsa di carico passa (media e p99 sotto 2 ms).
- **Il bunker dei campi** (porting campagna, 2026-12-04; il coordinatore: "il bunker che distrugge il campo"). Dal JS
  @`35266ce`: world.js `wgSites` (`P.camps`), biomes.js `buildCamp`, camps.js `campHouse` e `campStep`. La mappa di
  un settore mette tanti siti "campo" quanti ne dice il suo SITREP (`MapPick::camps`, fino a quattro, nessuno nel
  settore finale; fuori dalla campagna resta `world.camp_count`), ognuno con la sua casa di cemento in rovina. La
  campagna mette le bande su quei siti, il più vicino alla partenza per primo; senza siti le mette lungo la via, come
  prima. La casa è il bunker (`Bunker`): i voxel pieni della sua scatola, da mezzo metro sopra il piano fino a 6 m,
  contati all'inizio. Quando ne resta in piedi meno di `camp_destroy_frac` (0,45), il campo è "distrutto!" e paga
  `camp_destroy_k`. Ai file di porting-mappe: il campo `camps` di `MapPick` e il suo uso in `place_sites`. Prova:
  `tests/camp_bunker.rs`, 2 test (i campi del SITREP con la loro casa, che cade sotto la soglia; senza settore resta
  il numero di prima); la corsa `RUSTLINE_AUTO_BUNKER=1` (`porting-campagna-bunker.png`, `-bunker-distrutto.png`).
- **Il suono** (2026-12-04; giro dei "Non ancora": il Rust era muto). Dal JS @`35266ce` js/systems/sound.js e
  index.html (`tone`, il muto su M), in src/presentation/sound.rs.
  - **Come nel JS**: nessuna registrazione. Ogni suono è rumore (`hash2(i, 7, 9)`, un secondo) in un passa-basso
    (il biquad di Web Audio, Q 1 dB) il cui taglio scende in modo esponenziale fino a 50 Hz, e/o un oscillatore
    (sinusoide, quadra, triangolo); entrambi si spengono in modo esponenziale fino a un millesimo. I tredici tipi
    del JS (cannon, boom, boomS, small, sniper, mg, rpg, mortar, crunch, radio, coin, lock, ready) sono resi una
    volta all'avvio in clip mono a 44,1 kHz e suonati come `AudioPlayer` che si toglie da solo.
  - **Volume**: `1 - distanza / 110 m` dal punto guardato dalla camera, niente sotto 0,02; il volume generale è
    `core.volume` dei dati (0,5, il `tune.volume` del JS); al massimo 8 suoni avviati in un fotogramma. M toglie e
    rimette il suono.
  - **Chi suona**: si scrive un messaggio `Sfx { kind, at }`. La presentazione sente già da sola il colpo del
    cannone (`Gun.shots`), il cannone in linea (`lock`) e il colpo caricato (`ready`), ogni proiettile delle
    squadre e dei predoni (il tracciante ora sa chi ha sparato: la mitragliatrice `mg`, il cecchino `sniper`, gli
    altri `small`; il coassiale e chi spara da un mezzo `mg`), ogni esplosione (`Blast`: proiettile o colpo AP
    `boom`, razzo o granata `boomS`, il taglio del laser niente). I ruoli che suonano da mitragliatrice o da
    cecchino sono in `[sound]`.
  - **Agli altri**: i razzi e i mortai lanciati, la radio degli ordini, i rottami (`coin`), lo schiacciato e il
    costruito (`crunch`) si scrivono dove succedono, nei file delle altre sessioni; mandata a ciascuna la riga.
  - **Prova**: tests/sound.rs (il rumore è l'`hash2` del JS, valori da node; ogni suono dura la sua voce più
    lunga e si spegne; il cannone più basso della mitragliatrice; la radio alla sua nota; la distanza, il tetto di
    8, il muto; le esplosioni; il suono di ogni arma), viste fallire nove mutazioni.
- **Il passo silenzioso, controllato** (porting campagna, 2026-12-04; il coordinatore: verificare 98ebad7 sul JS).
  `callfire_k` e `callfire_keep` tornano col JS. Mancava una regola: un uomo "furtivo" (squadra in ricognizione o
  Furtiva, a piedi, che non spara da `fired_seen_s`) oltre `ambush_reveal` i predoni non lo vedono affatto. La banda
  non ha nemmeno il sospetto (bandai.js `bandLook`) e i loro fucili non lo scelgono come bersaglio (unitstep.js:466),
  come per l'imboscata. Prova: in `tests/ai.rs` un test nuovo, visto fallire senza la regola; i due test del sospetto
  oltre `notice_k` ora si aspettano la banda calma, come nel JS.
- **La dottrina dei mestieri** (porting campagna, 2026-12-04; design/enemy-ai.md §5.2-5.3, dal JS bandai.js
  `bandDoctrine`, `bandBaseKind`, `bandManKind`). Ogni ruolo ha un nucleo, `RoleDef::core`, preso dai tratti e
  dall'arma: il cecchino (`perch`) e il mortaio nella base di fuoco, insieme alla mitragliatrice (`sup_mg_roles`); il
  razziere, il lanciafiamme, i cani e i kamikaze nella manovra; i fucili a turno, il primo alla base. Il mortaio
  tira su chiamata: sul nemico più vicino nella sua gittata che un uomo della sua banda vede in quel momento
  (unitstep.js:480, arma `indirect`), non più sul punto ricordato. Il cecchino sale già al suo posto alto
  (`perch_spot`). Prova: in `tests/horde_trades.rs` tre test (i nuclei dai dati, lo split di una banda di sei, il
  mortaio dietro un muro), visti fallire senza la modifica.
- **L'Orda spara ai nostri trasporti, e le scie dei suoi colpi** (porting campagna, 2026-12-04; il main session: i
  trasporti della fase 6 e la V4c). I mezzi dell'Orda scelgono anche la jeep e il semicingolato (`Foe::Hull`, dai
  `Battle::carriers`); il razziere e il kamikaze li hanno fra i bersagli, il lanciafiamme no (brucia solo il carro).
  Un colpo in volo dell'Orda scoppia sullo scafo di un trasporto entro 1,8 m dal suo centro, e lo scoppio va a
  transport.rs con l'id del mezzo. Le scie del JS (combat.js `projTrail`, `impactFx`): il razzo lascia la scia densa
  e le scintille del motore, il mortaio e l'obice il filo grigio; allo scoppio il razzo getta la fiamma della carica
  in avanti, un colpo dall'alto di 2 m o più alza la colonna di polvere. Prova: in `tests/horde_trades.rs` un test
  (il razziere tira sul trasporto), visto fallire senza; `porting-orda-razzo-scia.png` dalla corsa
  `RUSTLINE_AUTO_TRADES`.
- **La scorta dei profughi** (porting campagna, 2026-12-04; dal JS missions.js `escort`). `escort_count` profughi
  (`unit.civ`, senz'arma, viola) partono 7 m dietro al carro: sono una squadra nostra che nessuno comanda,
  `Squad::ward`. Non hanno carta né numero (`ours()`), non si scelgono (`pick`), non prendono ordini (`orders::give`),
  e sopra le teste hanno un pallino verde. Seguono il carro poco dietro e lo aspettano quando si ferma. Tutti morti,
  la missione fallisce; tutti i vivi all'uscita, paga `escort_pay` a testa, +3 di reputazione dei coloni a testa e
  l'impresa "accolti"; con tre o più salvi, uno prende un fucile ("Profugo armato"). A fine settore non partono con
  noi. Riga dell'obiettivo "Profughi N/M - uscita D m". Ai file degli altri: `Squad::ward`, `ours`, `pick`, `give`,
  l'upkeep, il controllo dei ruoli senz'arma (config.rs), le carte, i numeri e il pallino (hud.rs). Prova: in
  `tests/orders.rs` un test (niente carta, niente scelta, niente ordini), visto fallire senza i filtri; la corsa
  `RUSTLINE_AUTO_MISSION=escort` (`porting-campagna-scorta.png`, `-scorta-uscita.png`).
- **Il presidio degli edifici** (porting mappe, 2026-12-04; il coordinatore: l'ultimo pezzo grande; il direttore all'inizio:
  "i soldati devono poter entrare negli edifici"). Dal JS @`35266ce`: js/systems/garrison.js, squads.js
  `orderGarrison`, `enterBuilding`, `exitBuilding`, `leaveBuilding`, `checkBuildings`, tactics.js `raiderRole`, world.js
  `registerBuilding`, `buildingWalls`, entities.js `lineClearPast`, ordermenu.js. Tutto in `src/systems/garrison.rs`,
  i numeri in `[infantry.garrison]` da `data/` (`squads.bld_*`, `cqb_*`, `flash_*`, `garrison_*`, `jobs.bld_*`,
  `tactics.hpref_*`, `h_off`, `h_steep`, `foe_bld_*`, `order_walk_max`).
  - **Le case**: quelle che la mappa registra (35 nei villaggi del seme 1955), con la porta, il punto fuori dalla porta
    (1,6 m), un posto per ogni cella dentro i muri, al massimo `garrison_cap` 6 uomini, i muri in piedi all'inizio. La
    griglia sa di chi è ogni cella (`NavGrid::bld`): chi sta dentro vede e spara attraverso i muri, come dalle finestre,
    e i muri nascondono lo stesso ciò che c'è dietro a chi sta fuori (`sees`).
  - **Le nostre squadre**: clic destro su una casa, o "Entra nell'edificio (n/cap)" nel menu. Vanno alla porta, entrano
    uno per uno e prendono il posto migliore: verso il nemico, con una linea di tiro, all'altezza del mestiere (il
    cecchino in alto, la mitragliatrice in basso; i piani e un tetto piano contano). Da dentro mirano meglio (`bld_acc`),
    sono più difficili da colpire (`bld_cover`) e di un proiettile prendono il 70 % (`bld_taken`); ogni 3 s cambiano
    posto. Escono con "Esci dall'edificio" (U) o con un altro ordine; "Fermi qui" li tiene dentro. Scheda: "Entra",
    "Nell'edificio".
  - **Escono da soli** se la casa brucia (2 fuochi), se i muri scendono sotto il 70 % mentre sparano; una casa sotto il
    45 % dei muri li butta fuori feriti (`garrison_hurt` 12) e non prende più nessuno.
  - **L'assalto**: su una casa del nemico "Assalta l'edificio (flashbang n)": alla porta, un flashbang dentro (storditi
    4 s, non sparano, -25 morale), poi dentro; dentro si combatte da vicino finché un lato non resta solo. 2 flashbang a
    squadra.
  - **I predoni**: un predone addestrato (qualità > 1) che inchioda o aggira, col bersaglio oltre 9 m, entra in una casa
    libera entro 18 m la cui porta ha il bersaglio a tiro; lascia una porta dopo 20 s, ed esce se il bersaglio va oltre
    1,4 volte la sua portata o la banda ripiega (quelli di campo e fortezza restano).
  - **Prova**: 4 test in `tests/garrison.rs` (la squadra entra, ognuno al suo posto, vede fuori dai due lati mentre la
    casa nasconde l'altro lato a chi è fuori, esce dalla porta; la casa senza muri li butta fuori feriti e li rifiuta;
    l'assalto: flashbang, predone stordito e ucciso, casa presa; il predone addestrato entra e poi esce), visti fallire
    togliendo la vista dalle finestre, lo stordimento e la qualità; 2 unitari in garrison.rs e uno del menu in
    squad_view.rs. Screenshot `production/qa/evidence/porting-mappe-presidio.png`: la corsa `--map` con
    `RUSTLINE_CLOSEUPS=presidio` mette la squadra nella casa più vicina (una rovina: i tre sul solaio a 3 m, dietro il
    parapetto) e la scheda dice "Nell'edificio". Il menu aperto non è fotografato: si apre solo in pausa tattica, che
    ferma la corsa; le sue righe hanno il loro test.
  - **I quattro capi chiusi** (porting mappe, 2026-12-04, dal JS @35266ce):
    - `ai_bld_level` (`garrison::sense`, js tactics.js `squadSense`): una squadra nostra che combatte per conto suo
      (ferma o arrivata, non al seguito del carro, senza settore), di livello medio ≥ 4, con predoni entro 30 m,
      entra da sola nella casa libera più vicina con la porta entro 14 m: "Prendiamo quell'edificio!", poi non prima
      di `ai_sense_cd` (20 s).
    - `rocket_window` e `blastClear` (`garrison::rocket_clear`, `rocket_muzzle`): dentro, il razziere sceglie la
      finestra da cui il razzo esce (+6 al posto); il razziere predone (horde/trades.rs) non lancia un razzo che
      prenderebbe un muro prima degli ultimi 2 m, né mentre cambia finestra, e lancia dalla bocca a 0,6 m verso il
      bersaglio come nel JS.
    - `fireFromBuilding` (`garrison::fire_from_building`): "Attacca" su un predone dato a una squadra dentro: se uno
      di loro può colpirlo da una finestra restano dentro ("Bersaglio ricevuto: lo colpiamo da qui."), il predone è il
      loro bersaglio (`Task::Garrisoned { focus }`, letto dal fuoco come quello di "Attacca") e si girano verso di lui.
    - `bldFacade` (`garrison::facade`, `order_garrison_facing`): una freccia trascinata su una casa dà il settore dal
      lato che guarda, 0,6 m fuori dal muro; sulla casa che tengono già restano alle finestre ("Ricevuto, teniamo quel
      lato.").
    - Test: 4 nuovi in tests/garrison.rs, 1 in tests/horde_trades.rs, 1 unitario in garrison.rs, visti fallire
      togliendo ognuno la sua regola.
  - Poi (2026-12-05): la metà "ritirata" è fatta, vedi «La ritirata da sola».
  - **Non ancora**: la metà "ritirata" di `squadSense` (una squadra che perde male ripiega dietro il carro: "Non
    reggiamo! Ripieghiamo sul carro!", `ai_retreat_alive`, `ai_retreat_odds`); il bazooka del nostro anticarro
    (systems/jobs.rs `at_fire`, b6367fe) non guarda ancora `blastClear` (`garrison::rocket_clear`), né dice alla radio
    che è bloccato (`rocket_block_say`).
- **I suoni dell'Orda e della campagna** (porting campagna, 2026-12-04; il main session, dopo il suono, 092372e).
  Nell'Orda: il razzo lanciato (`Rpg`, unitstep.js:728) e il colpo di mortaio (`Mortar`, :733) dove stanno il razziere
  e il mortaio; il cannone e l'obice dei mezzi (`Cannon`, enemies.js:89). Nella campagna, a volume pieno, con
  `CampaignSfx` e `play_sounds`: la moneta quando paga un campo caduto o una missione, un lavoro di una fazione, un
  passo di una pista, un deposito nascosto preso, un acquisto in caserma; la radio quando cambia la schermata della
  campagna (la mappa), quando si sceglie un evento, per il rapporto dall'altura e per un contatto della ricognizione.
  Le uccisioni non suonano la moneta, come nel JS. Prova: in `tests/horde_trades.rs` il razzo e il mortaio si
  sentono dove stanno; la corsa della campagna e quella dei mestieri senza errori.
- **Lo scossone della camera** (2026-12-04; giro dei "Non ancora": mancava, js play.js `cam.shake`, view.js @`35266ce`;
  in src/presentation/camera.rs, `[camera_shake]`). La camera e il punto che guarda si spostano insieme di
  `(hash2(f, 1, 3) - 0,5) × scossone` a ogni sessantesimo di secondo, e lo scossone cala di un decimo a ogni
  sessantesimo. Lo danno il colpo del cannone (0,6 del pieno, tank.js:265), uno scoppio vicino al carro (pieno per
  un proiettile, 0,6 per un razzo, che cala fino a niente a 60 m, combat.js:102) e il carro colpito
  (`min(1,6, danno / 30)`, combat.js:45); il pieno è `effects.shake` dei dati (0,6 m). Gli altri (l'obice e il
  cannone pesante, il crollo di un piano, il flashbang) chiamano `CamShake::kick` dai loro file. **Prova**:
  tests/camera_shake.rs, 3 test, viste fallire sei mutazioni.
- **Gli spruzzi in acqua** (2026-12-04; giro dei "Non ancora", js fxplus.js `waterSplash`, combat.js:95 e :238,
  tank.js:297). Un proiettile che scoppia nell'acqua non fa la palla di fuoco: getta una colonna di gocce
  (`6 + p × 60 × fx_water`, veloci e grosse al centro, una corona più larga e bassa; salgono e ricadono), la nebbia
  bianca al piede e, per un colpo grosso, una più alta; `p` è il raggio dello scoppio / 1,8, tra 0,4 e 2,5. Una
  pallottola che finisce nell'acqua schizza sei volte su dieci (`p` 0,1), anche quella del coassiale.
  - **Non ancora**: gli anelli sull'acqua (`ripple`) e le scie dei mezzi e degli uomini che guadano (`wadeStep`).
  - **Prova**: in tests/fx_impacts.rs 3 test (la superficie dell'acqua trovata, la colonna coi numeri del JS che
    sale e ricade, sei su dieci), viste fallire sei mutazioni. La corsa `--fx` ora tira anche nel fiume accanto alla
    riva: `production/qa/evidence/porting-spruzzi.png`.
- **Il lanciarazzi, i crolli e lo schiacciato** (2026-12-04; giro dei "Non ancora", il coordinatore: il razzo `rl`
  era senza scia). Il razzo del lanciarazzi (arma `rl`, che vola come un colpo del cannone) lascia la scia del
  razzo (`Trail::Rocket`), scoppia come HEAT, suona `rpg` e non scuote la camera al lancio (js loadout.js:185). I
  crolli suonano: un crunch dove il primo pezzo ha colpito, e un piccolo boom con lo scossone vicino al carro quando
  un piano schiaccia quello sotto (js structs.js:407, :771, :1459); al massimo uno ogni `fall_gap_s` (0,4 s), non uno
  a fotogramma. Un predone schiacciato dal carro fa crunch (unitstep.js:141).
  - **Prova**: un test sui suoni dei crolli e su quale arma tira razzi; la corsa `--collapse` col registro dei suoni
    (40 crunch e 9 piccoli boom in tutta la corsa, prima del limite erano 212).
- **Il giro dei "Non ancora"** (2026-12-04), nella mia area (IA, combattimento, squadre, V1-V5).
  - **Chiusi**: il suono, lo scossone della camera, gli spruzzi dei colpi in acqua, la scia del lanciarazzi. Le
    righe vecchie di P2-P5 (coassiale, danno alle unità, ostacoli, polvere, fuoco che fa crollare, modelli dei
    soldati, morale, soppressione, nebbia, menu e formazioni) erano già state portate dalle fasi e dalle fette dopo.
  - **Come nel JS, non da correggere**: il mezzo che non arriva al suo punto contro una parete va avanti e indietro
    di un metro e poi si ferma entro 5 m (unitstep.js:349); il porting fa lo stesso.
  - **Rimandati, con il motivo**:
    - la patina dei mezzi (vehMat: ruggine, scrostature, fango): uno shader a sé sul materiale dei mezzi, puro
      aspetto;
    - le gomme che sterzano, le molle, i cingoli e l'antenna dei trasporti: il rig del carro va costruito anche per
      jeep e semicingolato;
    - i voxel che non gettano ombra sui modelli, le ombre morbide PCFSoft, il bordo di 1 px dell'atlante: limiti del
      renderer, da provare a parte;
    - l'animazione a fotogrammi alterni da lontano: in Bevy l'animazione si valuta comunque ogni fotogramma;
    - la ricerca di percorso fallita che costa 2-3 ms: una mappa delle zone raggiungibili cambierebbe dove si ferma
      chi non arriva;
    - gli anelli sull'acqua (`ripple`) e le scie di chi guada (`wadeStep`).
  - **Di altre sessioni**: il clic sul tag della carta che cambia postura (HUD, interfaccia); i suoni dei loro colpi
    (righe `Sfx` mandate a campagna, interfaccia e mappe).
- **La ritirata da sola** (2026-12-05; il coordinatore, dalla nota di porting-mappe qui sotto; js tactics.js
  `squadSense` @`35266ce`, la prima metà; src/systems/orders.rs `retreat_sense`). Una squadra nostra per conto suo
  (ferma, arrivata, o che segue il carro), in combattimento (ha sparato o è stata colpita negli ultimi 6 s), ripiega
  da sola sul carro ("Non reggiamo! Ripieghiamo sul carro!", l'ordine Ripiega della fetta 2) quando ne resta al
  massimo `ai_retreat_alive` (0,5) e i rimasti hanno in media meno di 0,6 della vita, o quando i predoni entro 30 m
  (un mezzo conta tre) sono almeno `ai_retreat_odds` (2,5) per ogni suo uomo a piedi. Non se è già entro 8 m dallo
  scafo; al massimo una decisione ogni `ai_sense_cd` (20 s), la stessa attesa dell'edificio (`Buildings.sensed`).
  - **Prova**: tests/retreat_sense.rs, 4 test (dieci contro quattro sì, nove no; metà rimasti e feriti sì, interi
    no; fuori dal combattimento, accanto al carro, entro i 20 s no; predoni a 35 m non contano), viste fallire sei
    mutazioni.
- **La salita del cecchino** (porting campagna, 2026-12-05; js entities.js `climber`, world.js findPath `PF.climb`,
  unitstep.js `climbStep` @35266ce). Il tratto `climb` del JS è la parete di roccia naturale, non il tetto: il cecchino
  predone (`r_sniper`, l'unico col tratto) cerca la strada anche su per una parete di sola roccia sopra e sotto, alta
  fino a `climb_max` (12 m), dritta contro di essa, a `climb_cost` (1,2) metri di strada per metro salito; un muro, un
  ostacolo (un albero, un rottame) o una parete più alta lo fermano. Ai piedi della parete si mette contro di essa, un
  palmo dentro la sua cella, e sale (o scende) a `climb_rate` (1,1 m/s); finisce la salita anche se cambia strada. I
  tetti li prende già dal presidio (`slot_for`: `hpref_sniper` lo manda all'ultimo piano o al tetto piano). Valori in
  `data/base/rules/soldiers.toml`; `RoleDef.climb` dai tratti dell'unità. Prova: un unitario in infantry.rs (la parete
  di 7 m salita in 7/1,1 s, chi non scala si ferma ai piedi; il muro, la parete di 13 m e la fila d'alberi lo fermano,
  visti fallire senza il controllo sugli ostacoli); screenshot `porting-campagna-cecchino-parete.png` e
  `-cima.png` con `RUSTLINE_AUTO_CLIMB` (`--biome desert --layout wild --geo plateau,ridges --seed 1955`). Non ancora:
  la salita più lenta sotto il fuoco (`suppressed`).
- **Il cecchino battitore libero** (porting campagna, 2026-12-05; js jobs.js `setJob`:38 e `jobBlock`, squads.js
  `moveUnits` @35266ce; note di porting interfaccia). Un uomo che prende l'incarico di cecchino in una squadra di più
  di `sniper_team` uomini la lascia per una squadra sua in coda ("Squadra N", ferma dov'è): la radio dice "Squadra N:
  1 soldato." e "Il cecchino ora è un battitore libero: affiancagli un esploratore.". Nel menu dell'incarico il
  cecchino è fermato solo se le squadre sono già `campaign.max_squads` (`jobs::job_block`; prima `compo_block` lo
  fermava sempre), e la riga dice "Lascia la squadra: battitore libero, con al più un compagno.". Lo spostamento
  (`src/systems/solo.rs`): esce dall'edificio, gli uomini dopo di lui scalano di un posto anche nei registri degli
  edifici (`Buildings::shift_out`); nella campagna `SquadLink::left` segna l'uomo trasportato come uscito (`gone`) e
  scala gli indici, così a fine settore non esce con la vecchia squadra ma con la nuova, col suo incarico e livello; il
  modello di un posto rimasto vuoto non si vede più. Chi è a bordo resta. Prova: `tests/solo.rs` (2 test; quello del
  trasporto visto fallire senza lo scalare degli indici) e un unitario di `job_block`; screenshot
  `porting-campagna-cecchino-solo.png` con `RUSTLINE_AUTO_SOLO`.

Ogni fase è una o due sedute, ognuna in una sessione nuova con questo piano come brief. Si usa Opus. Fable solo per un
progetto difficile, scritto prima in un documento come S4-SOLVER.md: per esempio il pathfinding e l'IA delle squadre
in P4-P5.

## Da decidere più avanti

- L'ordine delle fasi P6+ (dopo la prova della fetta).
- ~~La regola dell'angolo della casa~~: deciso il 2026-12-04, si tiene il JS (vedi «Mondo, residui»).
- Il fumo sulle unità e le loro ombre (SPIKE-NOTE.md, note 2-3): in P6 con fuoco, fumo e acqua.
