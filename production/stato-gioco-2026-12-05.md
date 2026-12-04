# Rustline Commander: lo stato del gioco a fine porting (5 dicembre 2026)

## In breve

Il gioco è passato tutto in Rust + Bevy. Il prototipo JS è fermo al commit `35266ce` e resta il riferimento delle regole.

- **Trunk:** `tank/main` a `d3b15fa`.
- **Tempi:** porting cominciato il 1° dicembre. Quattro sessioni in parallelo dal 2 dicembre, finito il 5. La stima era 20-23 dicembre.
- **Suite completa:** 675 test passati, 0 falliti, 3 ignorati. Gli ignorati sono le misure dei tempi.
- **Codice:** circa 70.000 righe di Rust in 124 file, più 27 file di test d'integrazione. 205 commit da inizio dicembre.
- **Prestazioni:** sulla GTX 1080 Ti, a qualità alta e su mappa di 192 m, 158 fps con frame medio 6,3-6,8 ms. Il p99 è 12,8 ms, sotto il budget di 16,6 ms. Il frame peggiore, 20 ms, cade durante il caricamento.
- **Prove:** circa 150 screenshot in `production/qa/evidence/`. L'ultimo è `porting-fine-angolo.png`.

## Cosa c'è nel gioco

### Mondo
- **Generatore:** è quello del JS, con voxel da 25 cm.
- **Dimensioni:** mappe da 192 m a 1 km, con una schermata di caricamento a otto fasi.
- **Biomi e geografie:** fiume, guadi, laghi, mesa, canyon, terrazze.
- **Insediamenti:** villaggi, rovine e zone industriali, con le regole B1-B7 e B9.
- **Il resto:** strade, alberi e ostacoli poligonali (relitti, barili, fieno, cavalli di frisia).
- **Invecchiamento:** gli edifici hanno intonaco scrostato, ruggine, colature e fuliggine.

### Distruzione
- **Colpi:** l'HE scava a sfera, l'AP a tunnel. Ogni colpo lancia detriti del colore del materiale.
- **Crolli:** progressivi, piano su piano. Il blocco che cade spinge chi sta sotto e lascia macerie a cumulo.
- **Fuoco:** si propaga su legno ed erba, consuma i voxel e fa crollare le case bruciate.
- **Acqua:** riempie i crateri e conserva il volume. Se il cratere si apre sull'argine, il lago si svuota dentro la breccia.

### Il carro
- **Guida:** WASD sul rilievo, torretta lenta verso il mouse, linea di tiro che diventa rossa oltre l'ostacolo.
- **Colpi:** HE, AP e incendiario. Coassiale con calore e inceppamento.
- **Danni:** per faccia e per componente: cingoli, motore, cannone, equipaggio. È il sistema semplice di oggi, da ridisegnare.
- **Officina (O) e schermo del carro (K):**
  - le quattro armi pesanti: railgun, laser, obice, salva di razzi;
  - i sistemi attivi sui tasti 1-6: fumo, azoto, saldatrice, radar, razzi.
- **Modello:** viene da Blender, con molle, ruote e cingoli che scorrono, antenna, e la torretta che vola nello scoppio.

### Squadre
- **Selezione e posture:** più squadre, scelta con 1-9, quattro posture con le loro regole di fuoco.
- **Ordini:** il menu completo:
  - attacca, soppressione, ripiega, scorta, imboscata, settore, assalto;
  - tappe in coda e formazioni.
- **Trasporti:** il vano del carro, la jeep e il semicingolato.
- **Presidio degli edifici:**
  - si entra e si prendono finestre e tetti, si spara da dentro, si esce;
  - assalto con flashbang e corpo a corpo;
  - le squadre esperte prendono una casa da sole.
- **Mestieri e gradi:**
  - recluta, medico, geniere, radiofonista, cecchino, anticarro;
  - XP e gradi; il medico salva chi cade, il geniere ripara e costruisce sacchi e nidi;
  - i radiofonisti portano gli ordini oltre il raggio del carro.
- **Morale e soppressione:** il morale dipende da addestramento e grado. Le squadre si riparano e ripiegano da sole quando non reggono.
- **Radio:** il raggio è limitato e si accorcia se il capocarro è ferito. Pausa tattica con Spazio.

### L'Orda e le fazioni
- **IA a bande:** vista con cono e udito, cinque stati, trova-inchioda-aggira, soppressione da entrambi i lati, morale di banda.
- **Prestazioni dell'IA:** 60 predoni in 10 bande pensano in 0,02-0,05 ms per passo.
- **Mestieri dei predoni:** razzieri, kamikaze, lanciafiamme, cani, mortai, cecchini che scalano le pareti, mitraglieri, straccioni. Combattono con la dottrina base di fuoco e manovra.
- **Mezzi:** moto, buggy, technical, camion, carro, semovente.
- **Il Capo:** comanda dalla sua fortezza.
- **Fazioni:** cinque, con le loro zone, la reputazione e la dottrina di chi tiene la zona.

### Campagna
- **Regione:** settori, strade, fronte dell'Orda che avanza, salvataggio tra un settore e l'altro.
- **Caserma:** reclutamento.
- **Campi:** campi da prendere col loro bunker, missioni, 21 schede di eventi, incarichi.
- **Ultima difesa:** al campo dell'esercito, con piste su più settori.
- **Ricognizione:** intel, mappa tattica, ricognizione col passo silenzioso, chiamata di fuoco.
- **Missioni speciali:** scorta dei profughi e sabotaggio del deposito dell'Orda.
- **Carico:** squadre, mezzi, gradi e mestieri passano da un settore all'altro.

### Interfaccia, grafica e suono
- **HUD:** STATO CARRO, carte delle squadre con XP e gradi, minimappa e mappa del settore fino a 1 km.
- **Nebbia di guerra:** anche nella vista 3D. Il fumo nasconde i predoni anche nella nostra nebbia.
- **Luce e colore:** come il JS, con ombre, bloom, traccianti, lampi, fuoco e fumo da flipbook, sbuffi per materiale.
- **Qualità:** quattro livelli scelti dalla GPU, che scendono e risalgono da soli.
- **Suono:** sintetizzato con le formule del JS, una ventina di suoni, volume secondo la distanza, M per il muto.
- **Dati:** in `data/` (ADR-0002), con l'editor web `tools/balance`. Si ricaricano a gioco aperto con `--features dev`.

## Cosa resta fuori, e perché

Ogni voce ha il suo motivo nel piano (`production/porting-plan.md`, «Il giro dei Non ancora» e le note di fase).

| Voce | Perché è rimandata |
|---|---|
| Piastre vere del nostro carro, corazza reattiva (ERA) | Il sistema dei danni si ridisegna (decisione tua) |
| Modelli dei mezzi dell'Orda, dei cani e dei mestieri | Aspettano lo stile scelto (PS1+) |
| Rig dei trasporti (ruote che sterzano, molle, cingoli) | Serve il rig anche per jeep e semicingolato |
| Patina dei mezzi (ruggine, fango) | Uno shader a sé |
| Mirino dell'arma pesante, vista 3D del carro in officina | Coi modelli nuovi |
| Scala di render e antialiasing | Servono al filtro PS1+ |
| Voxel che non fanno ombra sui modelli, ombre morbide | Limiti del renderer, da provare a parte |
| Ponti (B8) | In attesa: per ora ci sono i guadi |
| Pendenze `wgSlopes`, ciuffi d'erba che bruciano, terreno liscio | Rifiniture del mondo |
| Anelli e scie nell'acqua | Solo aspetto |
| Fotogrammi alterni da lontano | In Bevy l'animazione si calcola comunque a ogni fotogramma |
| Ricerca di percorso fallita che costa 2-3 ms | Rimedio: una mappa delle zone raggiungibili |
| Cecchino che sale più lento sotto il fuoco | Breve, da fare in seguito |

## Cosa non è verificato

- **Prova del direttore:** nessuno ha giocato una partita intera, campagna compresa, dopo il porting. I sistemi hanno test e screenshot uno per uno, ma l'insieme non è stato provato.
- **Ritirata e mestieri in combattimento vero:** sono provati solo dai test.
- **Hardware:** le misure vengono tutte dalla GTX 1080 Ti di questa macchina.
- **Una scritta vecchia:** l'overlay di sviluppo (F2) dice ancora "P5 fetta verticale".

## I prossimi passi, in ordine

1. **Prova di gioco (tu).** Una campagna di 2-3 settori: segna cosa si rompe, cosa è noioso, cosa manca rispetto al JS. Il comando:
   - `cargo run --release -- --run` per la campagna;
   - `cargo run --release` per una missione sola.

   Da questa prova nasce la lista delle correzioni.
2. **Filtro PS1+** (`--look ps1`). Prima a schermo, sulle cinque scene di riferimento, per decidere lo stile prima di rifare i modelli. Ne derivano:
   - la Sezione 9 dell'art bible, dalle tue immagini nello Studio;
   - il fotogramma obiettivo.
3. **Ridisegno dei danni.** Un documento breve (GDD) con il modello semplice che vuoi, poi il codice al posto di `own_damage.rs`. Dopo questo vengono le piastre vere e l'ERA.
4. **Strumento mappe GIS.** Si sceglie un riquadro di massimo 1×1 km sulla mappa del mondo e se ne ricava una mappa di gioco da DTM/LiDAR e OSM. Mi serve un luogo di prova.
5. **Generatore voxel v2.** Zone di controllo, spazi liberi attorno ai siti, registro dei terreni in `data/terrain.toml`, validatore su 100 semi.
6. **Modelli nello stile scelto:** mezzi dell'Orda, cani, mestieri, civili. Poi il rig dei trasporti e la patina dei mezzi.
7. **Più mestieri per l'Orda,** come hai chiesto.
8. **Rifiniture tecniche:**
   - la mappa delle zone raggiungibili;
   - i ponti;
   - `wgSlopes`;
   - le ombre dei voxel sui modelli.

I passi 2 e 3 possono andare in parallelo, in due sessioni. Anche 4 e 5 vanno in parallelo, perché toccano lo stesso generatore da due lati.
