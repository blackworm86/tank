# Interfaccia pixel art v01 (14 dicembre 2026)

Il prototipo del direttore, ricevuto come `RUSTLINE_interface_v01.zip` (11 file Aseprite), e le sue risposte alle
domande. Sostituisce l'interfaccia FTL di [interfaccia.md](interfaccia.md); i segni sulla mappa sono elencati in
[icone-mappa.md](icone-mappa.md). La bozza non è finita: mancano ordini, formazioni, regole d'ingaggio, posture, i nomi
delle squadre, l'occhio, gli scudi e le schede dei mezzi.

**Regola d'implementazione: fedele al pixel.** Tela logica 1280 × 720, ogni sprite disegnato 1:1 alle coordinate del
file, senza scalare, sfumare o ridisegnare a mano. Gli sprite si esportano dai file Aseprite, non si rifanno.

**Sorgenti e importazione.** I file del direttore stanno in `design/interfaccia-v01/aseprite/`.
`python tools/ui-import/importa.py --v01` li porta in `assets/ui/v01/`: ogni livello di `Interface_2` ritagliato sul
suo disegno, con il suo posto sulla tela in `layout.json`; i cursori, i segni dell'Orda e i simboli dei ruoli, le
animazioni come strisce di fotogrammi da sinistra a destra.

**Testo.** Il testo del mockup è il carattere di Aseprite a 2× (14 px). Il nome di chi parla e il messaggio sono due
scritte separate: il messaggio comincia 6 px dopo i due punti, non dopo uno spazio.

## 1. Lo schermo (`Interface_2.aseprite`, 1280 × 720)

Riquadri dei livelli in pixel (x0, y0, x1, y1), come nel file.

| Livello | Riquadro | Cosa è | Stato |
|---|---|---|---|
| `TANK_HEALT_BAR` | 28, 12, 438, 55 | Salute del carro, 25 tacche | visibile |
| `LOADING_AMMO` | 28, 60, 182, 86 | Caricamento del colpo | visibile |
| `AMMO` / `AMMO_TEXT` | 190, 62, 436, 84 | Caselle AP, HE, FR, IN con il conteggio, non scelte (solo bordo) | visibile |
| `AMMO_SELECTED` / `_TEXT` | 188, 60, 438, 86 | Le stesse, scelte (sfondo pieno) | visibile, è lo stato alternativo |
| `RADIO` / `TEXT_RADIO` | 444, 12, 1014, 86 | Radio chiusa: l'ultima riga, triangolino ▼ | visibile |
| `RADIO_EXP` / `_TEXT` | 444, 12, 1014, 182 | Radio aperta: lo storico, triangolino ▲ | nascosto |
| `WORKSHOP_BUTTON` / `_TEXT` | 1102, 14, 1218, 50 | Bozza: officina con i rottami (399) e chiave inglese | visibile, da ripiazzare |
| `MAP_MINI` | 1020, 12, 1222, 230 | Minimappa, triangolino ▼ | visibile |
| `MAP_EXPANDED` | 316, 12, 1012, 708 | Mappa grande | nascosto |
| `SQUADS` | 24, 624, 1186, 706 | Quattro squadre da quattro schede | visibile |
| `SQUAD_Soldier_Detail` | 336, 624, 450, 706 | Scheda allargata di un soldato | nascosto |
| `ORDER_MENU` / `_TEXT` | 492, 412, 726, 566 | Menu degli ordini | visibile |
| `CURSOR_TEST` | 480, 384, 554, 499 | Prova dei cursori | visibile, solo prova |
| `Layer 1`, `Layer 2` | tutto | Due foto del gioco usate come sfondo | nascosti |

### Il carro (in alto a sinistra)

- La barra grande è la salute del carro. La barra sottile sotto è il **caricamento del colpo**.
- Le munizioni AP, HE, FR, IN: la scelta ha lo sfondo pieno. Si scelgono **cliccando la casella** o facendole
  **ciclare con TAB**, come oggi.

### La radio (in alto al centro)

- Chiusa mostra l'ultima riga; il triangolino la apre nello storico.
- Il nome di chi parla ha il colore della sua squadra; una riga senza nome è un avviso del gioco.

### Minimappa, officina, menu (in alto a destra)

- Il triangolino apre la **mappa grande**; aperta, il gioco **va in pausa**.
- Il pulsantone con il numero è l'**officina**: mostra i **rottami** e gli manca ancora il simbolo dell'ingranaggio.
- La **chiave inglese** è il **menu del gioco**: uscire, salvare, impostazioni. Tutte e due sono bozze, da ripiazzare.

### Le squadre (in basso)

- Quattro squadre, chiamate **A, B, C, D**, nei colori `#2e7bff`, `#ff3fd0`, `#16d9c5`, `#a35cff` (dal 15 dicembre la quarta è il lilla `#c9a0ff`: il viola, per chi non distingue rosso e verde, era uguale al blu della prima). Il giocatore le
  **rinomina con un doppio clic sul nome**; i nomi sopra le squadre li aggiunge il direttore.
- Ogni scheda: simbolo del ruolo, grado, ritratto, barra della salute.
  - **Grado**: pallini gialli, da nessuno (livello 0) a tre (livello 3).
  - **Salute**: barra verticale a sinistra, si svuota dall'alto in basso; **arancione sotto il 75%**, **rossa sotto il
    25%**.
  - **Quadrato nero** al posto del simbolo: **posto vuoto**.
  - **Caduto**: avrà un simbolo suo e un'animazione del ritratto, poi la scheda sparisce dopo qualche secondo (da
    disegnare).
- **Ritratti**: uno per soldato, generato proceduralmente e animato. Per ora è un ritratto unico di prova.
- **Clic** su una scheda: seleziona **tutta la squadra**.
- **Mouse sopra** una scheda: apre la **scheda allargata** (ritratto grande e un riquadro). Nel riquadro andranno
  probabilmente il nome del soldato o della soldatessa e le abilità speciali, forse attivabili con un tasto: da
  decidere.
- Il **carro e i mezzi di supporto** avranno una scheda nella fila, da disegnare.

### Il menu degli ordini

- Una fascia nel colore della squadra con il nome, poi le azioni numerate (1 Vai qui, 2 Lancia fumogeno, 3 Lancia
  Satchel), la voce sotto il cursore evidenziata nel colore della squadra.
- In fondo **ROE** e **andatura**. Si cambiano in tre modi: tasti rapidi; pulsanti sopra ogni squadra o accanto a
  tutte le squadre (da disegnare); **clic sulla riga del menu**, che fa ciclare il valore e **non chiude il menu**.

## 2. Gli sprite

| File | Misura | Contenuto |
|---|---|---|
| `Cursors.aseprite` | 32 × 48 | Un livello per cursore: `Cursor_Idle` (freccia), `Cursor_Select` (freccia vuota: sopra qualcosa da cliccare), `Cursor_Attack` (rosso con mirino), `Cursor_Multi_Idle`, `Cursor_Multi_Select` (con ⊕) |
| `Cursor_Load.aseprite` | 32 × 48, 3 fotogrammi da 100 ms | Freccia che entra nel riquadro: **entrare in un edificio o salire su un mezzo** |
| `Cursor_Unload.aseprite` | 32 × 48, 3 fotogrammi da 100 ms | Freccia che esce: **uscire da un edificio o scendere da un mezzo** |
| `Enemy_Alert.aseprite` | 32 × 32 | «!» rosso: banda in allarme |
| `Enemy_Investigate.aseprite` | 32 × 32 | «?» giallo: banda che cerca. **Tinto di rosso** è lo **sparo sentito**, con il cerchio dell'errore a terra |
| `Enemy_Pinned.aseprite` | 32 × 32 | Freccia rossa in giù: banda inchiodata |
| `Enemy_Retreat.aseprite` | 32 × 32 | Freccia bianca: banda in ritirata. **Gira verso dove scappa la banda** |
| `Enemy_Radio.aseprite` | 32 × 32, 4 fotogrammi da 100 ms | Il radiofonista che trasmette: un punto, poi da una a tre onde |
| `Units_Big.aseprite` | 256 × 32, celle 32 × 32 | Simboli dei ruoli per le schede |
| `Units_Small.aseprite` | 128 × 16, celle 16 × 16 | Simboli dei ruoli **sopra i soldati sulla mappa** |

**Shift vuol dire sempre «aggiungi»**: con i cursori Multi aggiunge squadre alla selezione, oppure accoda ordini in un
percorso sulla mappa.

**Simboli dei ruoli**, nell'ordine dei fogli (il foglio di oggi, `assets/ui/units.png`, ha un altro ordine e il
mirino al posto del ⁘):

| Cella | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Simbolo | — | X | \ | + | m | ⊥ | ⁘ | Λ |
| Ruolo | recluta | fuciliere | esploratore | medico | geniere | mitragliere | cecchino | anticarro |

Sopra i soldati l'icona piccola **non deve coprire il soldato**, e **diventa trasparente** dove si sovrappone ad altri
soldati o icone.

## 3. Segni sulla mappa

- **Occhio dell'avvistamento**: da disegnare. Si apre da chiuso ad aperto **in 4 scatti, 25% a scatto**, **senza
  barra**.
- **Scudi del riparo** (17 dicembre 2026): i tre disegni 16×16 del direttore (`interfaccia-v01/scudi-copertura.png`):
  rosso e rotto allo scoperto, giallo col meno al riparo leggero, verde col più al riparo pesante. In gioco
  `assets/ui/v01/COVER_0..2.png`, bianchi col contorno nero, tinti coi colori `bad`, `xp`, `ok` della tavolozza. La
  barretta verso il nemico più vicino esce dallo scudo nel suo colore, bordata di nero, larga `line_px`.
- **Sagoma del predone perso**: la forma 3D del predone in **rosso trasparente**, nel suo ultimo punto noto.
- **Cerchio radio e tutte le linee sulla mappa**: linee e cerchi **in pixel**, nello stile dell'interfaccia 2D.
- Le **frecce della staffetta** restano da ridisegnare.

## 4. Carattere e palette

- **Carattere**: quello di Aseprite, fogli `aseprite_font.png` e `aseprite_mini.png` (cartella `data/fonts`
  dell'installazione). Licenza **Creative Commons Attribution 4.0**, © David Capello: si può usare nel gioco citandolo
  nei crediti.
- **Colori piatti del file**: nero `#000000`, bianco `#ffffff`, fondo dei pannelli `#000000` a metà trasparenza,
  verde salute `#4dff3d`, giallo `#fff23d`, squadre `#2e7bff` `#ff3fd0` `#16d9c5` `#a35cff`, munizioni AP
  `#f8bc88`, HE `#80a8fc`, FR `#a4fcb8`, IN `#cc6080`. Il ritratto di prova ha una sua palette.

## 5. Nel gioco (stato dell'implementazione)

Fatto, dai pezzi esportati e misurati sul disegno (`assets/ui/v01/layout.json`, sezione `slots`):

- **Carro**: barra a 25 tacche (le tacche spente in grigio scuro, tutte rosse sotto la soglia bassa), caricamento
  (grigio mentre ricarica), quattro caselle munizioni nel colore del proiettile che contengono, grigie a colpi
  finiti; un clic sulla casella carica quel proiettile, TAB come prima.
- **Officina e menu del gioco**: sotto la minimappa finché il direttore non li piazza; nell'officina l'ingranaggio
  è ancora quello vecchio.
- **Radio**: in alto; chiusa l'ultima riga, il triangolino la apre sulle ultime tre, come nel disegno.
- **Minimappa**: nella cornice del disegno; il triangolino apre la mappa del settore (come G).
- **Schede delle squadre**: in basso, quattro per squadra; ricostruite dai pezzi danno 0 pixel di differenza dal
  disegno. Un clic sceglie la squadra.
- **Menu degli ordini**: in tre fasce (testa, una fascia a riga, piede), alto quanto le sue righe; un clic su ROE o
  andatura la cambia e il menu resta aperto. Il titolo è il nome della squadra in maiuscolo, con "SQUADRA" davanti
  una volta sola.
- **Cursori Load e Unload**: sulla mappa, quando il clic destro darebbe l'ordine di entrare in un edificio, nel vano
  del carro o su un mezzo (Load) o di uscirne e scendere (Unload); animati sui tre fotogrammi da 100 ms.
- **Scheda allargata** (`SQUAD_Soldier_Detail`): passando il mouse su una scheda, la sua scheda allargata si apre nello
  stesso punto e copre verso destra quelle accanto; ritratto grande di prova, riquadro nero vuoto finché il direttore
  non decide cosa contiene. Ricostruita dai pezzi `DETAIL` e `PORTRAIT_DETAIL_TEST`: 0 pixel di differenza.
- **Mappa grande** (`MAP_EXPANDED`): G o il triangolino della minimappa la aprono nella cornice del disegno, sopra il
  gioco in pausa, senza il fondo scuro e il titolo di prima; il triangolino ▲ nell'angolo la chiude (come G ed Esc),
  i tasti sono nel suggerimento al passaggio del mouse. Cornice e triangolino: 0 pixel di differenza.
- **Ordine di disegno**: i segni sul terreno (mirino del carro, segni dell'Orda, segni di comando) vanno sotto i
  pannelli del direttore, mai sopra.
- **Cursori**: freccia, freccia vuota sopra un comando, rossa sopra un nemico, con ⊕ tenendo Maiusc.
- **Segni dell'Orda**: gli sprite del direttore sopra il capo banda; la radio animata accanto al radiofonista.
- **Icone sopra i soldati**: `Units_Small`, trasparenti dove si sovrappongono.

**Scarti dal disegno, voluti.** La prima riga del menu ("Vai qui") e il valore della ROE nel disegno sono 1 px più
in alto delle altre righe: nel gioco le righe stanno tutte sulla griglia di 16 px. Nel menu le righe sono bianche come
nel disegno (prima avevano il colore dell'ordine) e la descrizione dell'ordine sotto il menu non c'è più: resta nel
suggerimento al passaggio del mouse.

**Pezzi vecchi spostati, in attesa di disegno** (il direttore: «Spostali, così posso successivamente disegnarli e
ridisporli»): andatura e formazione del carro e la barra dei sistemi sotto le munizioni; il pannello delle squadre a
sinistra sotto di loro; il pulsante dei coni accanto all'officina; la riga dell'uscita sotto l'officina.

**Squadre**: al massimo **quattro** soldati (il direttore, 2026-12-14), come le quattro schede del disegno; il limite è `economy.squad_max_size` nei dati.

**Munizioni**: le caselle hanno il colore del proiettile che contengono (HE arancione, AP azzurro), come i traccianti e
il mirino, non quello del disegno (il direttore, 2026-12-14).

**Da chiedere o da fare**: i nomi delle squadre A-D con il doppio clic per rinominarle (risposta R13: il gioco le
chiama ancora "Squadra 1", e il disegno dei nomi deve ancora arrivare).

**Quattro blocchi agganciati ai bordi** (il direttore, 17 dicembre 2026, con un suo bozzetto): l'interfaccia è divisa
in quattro blocchi, ciascuno al suo posto nel disegno da 1280 × 720 e tenuto al suo bordo dello schermo
(`Zone` in `src/presentation/paint.rs`):

- **Carro**, in alto a sinistra: salute, officina, ricarica, munizioni, formazione, andatura, moduli.
- **Vista, mappa e impostazioni**, in alto a destra: coni, rotazioni, impostazioni, minimappa e le righe
  dell'obiettivo.
- **Radio**, fra i due blocchi in alto: parte dove la disegna il direttore e si allarga di tutta la larghezza in più
  (il direttore: «Deve allargarsi»). Chiusa resta **sempre** a schermo, anche senza messaggi: dal 15 al 19 dicembre
  spariva alla sola linguetta 12 s dopo l'ultimo messaggio (prova di leggibilità), e in alto restava un vuoto
  (`radio_hide_s` in `config/interfaccia.json`, ora 0: non sparisce mai). Si allungano solo le sue colonne tutte uguali (da 6 a 544 dei 570 px del
  disegno, `RADIO_ALIKE`); gli angoli e la linguetta restano come disegnati, e le righe dei messaggi si allungano
  con lei. Un test controlla che quelle colonne restino uguali se il disegno cambia.
  **Per il direttore, se ridisegna la radio**: la colonna che si ripete è una qualsiasi fra la 6 e la 543 (contando da
  0 dal bordo sinistro di RADIO e RADIO_EXP, larghi 570): il gioco la ripete un pixel alla volta, a passi interi.
  Tutto ciò che sta fra le colonne 6 e 544 deve quindi essere uguale colonna per colonna; dettagli, angoli e
  linguetta vanno nei primi 6 pixel a sinistra o negli ultimi 26 a destra. Se vorrà un motivo ripetibile più largo
  di una colonna, basta dirlo: si cambia `RADIO_ALIKE` in `src/presentation/hud.rs`.
- **Squadre e ordini**, in basso a sinistra: pausa tattica, pulsanti di tutti, blocchi delle squadre.
- La mappa grande sta al centro dello schermo.

La tela mostra sempre almeno 1280 × 720 e, con la scala intera, quanto avanza: in una finestra più larga cresce in
larghezza (3440 × 1440: 1720 × 720), in una più stretta in altezza (2560 × 1600: 1280 × 800), a 1920 × 1080 in
tutte e due (1920 × 1080). Niente più colonne vuote a destra né pezzi
fuori schermo. I menu a tutto schermo (pausa, officina, campagna) restano in alto a sinistra della tela.

**Formazione e andatura del carro sulla riga dei moduli** (stesso bozzetto): i due pulsanti salgono sulla riga dei
moduli attivi (y 94); i loro stati si aprono subito sotto. I moduli attivi hanno sei caselle, da x 158 a 436, allineate
a destra con le munizioni, per scafi futuri con fino a sei moduli. Il disegno `Interface_3.aseprite` non ha ancora
questa riga: `tools/ui-import/importa.py` la sposta dopo l'importazione finché il disegno non la porta.

**Scala sempre intera** (il direttore, 2026-12-19: «L'ingrandimento deve essere sempre intero (1×, 2×, 3×…), e lo
spazio in più riempito dal layout»; prima, dal 2026-12-14, la tela si ingrandiva con la finestra, 1,5 volte a
1920 × 1080, con pixel larghi 1 e 2). Regola: il più grande numero intero che fa stare tutto il disegno di
1280 × 720, contato nei pixel veri dello schermo (anche con lo zoom di Windows al 125 o 150 %): 1× fino a 2559 × 1439,
2× da 2560 × 1440, 3× da 3840 × 2160. Lo spazio in più va ai quattro blocchi (sotto): blocchi agli angoli, radio
allungata per colonne ripetute, mai il disegno stirato. Solo una finestra più piccola di 1280 × 720 rimpicciolisce il
disegno per farlo stare. Esempi: 1920 × 1080 → 1×, tela 1920 × 1080; 3440 × 1440 → 2×, tela 1720 × 720. Prove:
`production/qa/evidence/scala-intera/`.

## 6. Interfaccia v03 (`Interface_3.aseprite`, 15 dicembre 2026)

Il direttore ha aggiornato lo schermo con molti pulsanti nuovi; il livello `KEY BINDINGS` dà il tasto di ciascuno.
Sostituisce i tasti di [tasti.md](tasti.md) dove sono in conflitto. **I pezzi vecchi dell'interfaccia si tolgono.**

### Tasti

| Pulsante | Tasto | Note |
|---|---|---|
| Officina (ingranaggio e rottami) | K | |
| Colpi AP, HE, FR, IN | Tab (mech, braccio destro: Maiusc+Tab) | Tab li fa ciclare, il clic sceglie |
| Radio: allarga i messaggi | R | |
| Coni visivi sì/no | T | |
| Ruota la vista | Q antioraria, E oraria | come oggi nel gioco; nel disegno le icone sono scambiate, si scambiano le icone (I2) |
| Impostazioni (chiave inglese) | Esc | dentro: audio sì/no e scala dei soldati (I5) |
| Minimappa: allarga la mappa | M | il riquadro della scala sotto la minimappa si toglie (I5) |
| Sistemi attivi del carro | 1-4 | visibili e usabili solo se il carro ne monta (I1) |
| Formazione delle squadre che seguono il carro | G | 6 stati, vedi sotto |
| Velocità del carro: al passo della fanteria, massima | Bloc Maiusc | |
| Pausa tattica | Spazio | |
| Squadra 1-4 (nome) | F1-F4 | doppio clic sul nome la rinomina (R13); le squadre sono numerate, non più A-D |
| Andatura | Z | per la squadra scelta, e «per tutti» in basso a sinistra |
| Regole d'ingaggio | X | idem |
| Seguitemi / fermati | C | idem |
| Sali / scendi dal mezzo | V | per la squadra |
| Seleziona tutte le squadre | H | nel disegno F; F tenuto resta la radio (I3) |
| Piano: gli ordini aspettano e partono insieme | Ctrl tenuto | prima V tenuto (I4) |
| Imboscata, al riparo, fermi qui | — | solo nel menu contestuale (I4) |

**Shift** aggiunge sempre: altre squadre alla scelta, altri ordini in coda sul percorso. **I comandi funzionano sempre,
guidando e comandando.**

### Pulsanti a stati

- Un tasto da tastiera fa ciclare gli stati del suo pulsante.
- Con due stati, il clic passa all'altro.
- Con più stati, il clic passa al successivo. Tenendo il mouse sopra compaiono gli altri stati, che si possono
  cliccare. Il livello `SQUAD_BUTTONS_STATES` ne è l'esempio: andature, regole d'ingaggio e formazioni.

**Formazioni (G):** le icone vanno, in ordine, alle 6 del gioco (`Formation::ALL`):
- diagonale «/» = Scaglione sx;
- diagonale «\\» = Scaglione dx;
- cuneo = Cuneo;
- fila orizzontale = Riga;
- fila verticale = Colonna;
- quadrato di 4 = Libera/Protezione.

### Spostare i soldati tra le squadre

- Si clicca e si tiene premuta la scheda di un soldato. Compaiono gli spazi «+» di tutte le squadre con posti liberi,
  e le squadre vuote (altrimenti nascoste), così se ne può creare una nuova.
- Si lascia la scheda su uno spazio «+»: il soldato passa a quella squadra.
- Se la si lascia su un soldato di una squadra piena, i due si scambiano di posto.
- Una squadra ha al massimo 4 soldati; le squadre sono al massimo 4.
- Nel gioco (15 dicembre 2026): la scheda diventa un trascinamento dopo 6 pixel e segue il mouse; lasciata su una
  scheda di una squadra con posto, il soldato entra in quella squadra; nello spazio «+» di un blocco vuoto nasce la
  squadra con il numero di quel blocco. Le regole della composizione (un cecchino, specialisti, mitraglieri) valgono
  per la squadra come sarà dopo lo scambio; se una non regge, la radio dice perché. Vale guidando e comandando.
- Doppio clic sul nome della squadra (R13): si riscrive; Invio lo tiene, Esc lo lascia, un clic altrove lo tiene.

### Passaggio del mouse, suggerimenti, colpi (15 dicembre 2026)

- Suggerimenti, altri stati dei pulsanti e scheda di dettaglio del soldato si aprono dopo `hover_delay_s` (1 s, `config/interfaccia.json`) col mouse fermo; gli altri stati restano aperti finché il mouse è sul pulsante o su di loro.
- Suggerimenti in lettere da 14 px. Elenco completo: [suggerimenti.md](interfaccia-v01/suggerimenti.md).
- Trascinando un soldato la sua scheda è piena sotto il mouse e sbiadita dove era e dove andrà; in uno scambio ciascuno dei due appare sbiadito al posto dell altro.
- Il clic su un colpo (o Tab) lo carica subito anche in pausa tattica.

- **Linee sul campo** (16 dicembre 2026): tutte le linee sopra il campo, segni 3D sul terreno e tratti 2D (mirino,
  ventagli, minimappa), hanno uno spessore minimo di **4 px** del disegno (`line_px` in `config/interfaccia.json`),
  scelto dal direttore dopo il confronto a 2, 4 e 6 px (`production/qa/evidence/interfaccia-v03/linee/`).

### Vista dipinta sul terreno (17 dicembre 2026)

Richiesta del direttore: i coni di vista disegnati sul terreno e sugli elementi che toccano, con i punti ciechi e le
coperture, e un velo colorato per la gittata effettiva delle armi dei nostri (`src/presentation/view_paint.rs`).

- Gli stessi raggi del settore di guardia: dall'occhio di ogni uomo sopra le celle della mappa; una cella è vista se
  nessun suolo o muro sulla strada sale sopra la linea; le facce dei muri rivolte all'occhio si colorano. Dietro case,
  muri, ripari e colline resta tutto scoperto: i punti ciechi.
- **Le nostre squadre**: in partita la squadra scelta, in pausa tattica tutte (la squadra scelta con un settore lo
  mostra col suo aiuto di prima). Ogni uomo dipinge dal suo occhio, dove guarda e quanto largo, nel colore della
  squadra: forte fin dove arriva la sua arma (`range_m` in `data/base/weapons.toml`: fucile 22 m, mitragliatrice 25 m,
  cecchino 80 m), tenue oltre, fin dove vede (34 m).
- **I coni dei predoni**: sul terreno, gialli per chi ci sta notando, bianchi per gli altri con T; al massimo
  `view_max_foes`, i più vicini ai nostri. Le vecchie linee nell'aria non ci sono più.
- Valori in `[aids]` di `config/game.toml`: `view_paint`, `view_near_alpha`, `view_far_alpha`, `view_foe_alpha`,
  `view_max_foes`, `view_redraw_s`.

### Combattimento sfoltito (17 dicembre 2026)

Scelta del direttore sul punto 7 della revisione di giocabilità (`production/qa/revisione-giocabilita-2026-12-17.md`,
§3): meno segni in uno scontro, e quelli che spiegano l'esito.

- **Coni dei predoni**: di base si vede solo il cono di chi ci sta notando (giallo). T o il pulsante dei coni li
  accende tutti.
- **Un segno per squadra** sopra il suo capo: il numero nel colore della squadra (pieno se è la squadra scelta), a
  sinistra la barra del morale (media della squadra, rossa se un uomo è scosso), a destra la barra della soppressione
  (l'uomo più soppresso; viola chiaro soppressa, viola inchiodata), come le barre delle schede. Fuori portata radio il
  segno è grigio. È disegnato dal codice nella tavolozza finché il direttore non lo disegna (misure in `sign` di
  `config/interfaccia.json`).
- **Icone del ruolo e scudi di copertura** dei nostri: solo per la squadra scelta; in pausa tattica per tutti. Lo
  scudo della squadra scelta sta a sinistra del suo segno. Le barre della salute dal 20 dicembre sono di tutti (sotto).
- **Occhio dell'avvistamento**: sopra una squadra sta a destra del segno; sopra il carro come prima.
- **Schede delle bande**: una alla volta, quella della banda più vicina al mouse; mai sopra la radio o la minimappa.
- **Obiettivo**: il riquadro sotto la radio non c'è più. Sotto la minimappa, nel carattere pixel, due righe: il tempo
  dell'Orda (giallo) e l'obiettivo con la distanza. In pausa tattica tutte le righe (tappa, terreno, missione, pista,
  incarichi). Misure in `objective`.
- **Direzione del colpo subito**: oltre al bordo rosso, un cuneo rosso sul bordo del campo dalla parte di chi ha
  sparato, per 1,5 s del combattimento (`hit`, `hit_s`).

### Segni sulle unità: sopra la testa, la barra sotto i piedi (20 dicembre 2026)

Il direttore: «le icone del tipo e di status (rotta, resa ecc) devono stare tutte SOPRA la testa del soldato, in modo
da mostrare completamente il modello; sposta invece la barra della vita SOTTO al modello. La barra della vita si deve
vedere anche sotto ai soldati amici, e al carro del giocatore».

- **La figura sullo schermo** di ogni unità è il riquadro che il suo modello disegnato occupa, misurato a ogni
  fotogramma. Per un uomo: il cilindro del suo corpo vero (1,8 m; accucciato i
  due terzi), lo stesso del puntatore, alto quanto arriva il suo modello in posa se è di più (il
  fucile alzato). Per i mezzi dell'Orda e il carro: le righe e le colonne che raggiungono i riquadri dei pezzi del
  modello (cingoli, scafo, torretta, cannone, antenne), ognuno girato col suo pezzo. Prima i segni stavano a un'altezza
  fissa (2,5-2,6 m sui piedi) e coprivano la testa delle figure più alte.
- **Sopra la figura, una riga** (il direttore: «Le icone devono essere disegnate a destra dell'icona del tipo di
  unità, in una riga»), `gap` (2 px) sopra il suo punto più alto. La prima icona è centrata sulla testa e non si sposta
  quando uno stato compare o sparisce; le altre seguono a destra, a passo fisso di 18 px (icona 16 + `icon_gap` 2).
  Tutto in pixel della tela, quindi moltiplicato per la scala intera dell'interfaccia. Al più `row_max` = 4 icone
  (il tipo e tre stati); in più si lasciano le meno importanti. L'ordine, da sinistra: tipo, resa, stato della banda
  («?», «!», ritirata, inchiodato), scosso («!» arancio), radio, copertura (lo scudo con la barretta verso il nemico, in
  pausa tattica). Per un predone senza icona del tipo la prima icona è il suo primo stato: il segno della banda o la
  bandiera sopra il capo banda, la radio a destra se il capo è il radiofonista. Tutte le icone della riga sono le 16 × 16
  del direttore (`assets/ui/v01/icone16/`, `design/icone-unita-16.md`). Le stellette del grado restano
  sopra l'icona del tipo; il segno della squadra (numero e barre) sopra la riga del capo, con lo scudo della squadra a
  sinistra e l'occhio a destra. Sopra il carro l'occhio dell'avvistamento; sopra un mezzo il nome del signore della
  guerra; sopra i protetti (profughi, miliziani amici) il pallino verde.
- **Sotto la figura**, `gap` sotto il suo punto più basso, la barra della salute, per tutti: i nostri sempre, i
  protetti (anche i miliziani delle fazioni), i predoni e i mezzi dell'Orda quando li vediamo (non solo se feriti), il
  capo con la barra lunga, il carro del giocatore. Verde i nostri e il carro, rossa l'Orda. Sotto la barra del capo
  di una banda arresa, mentre uno dei nostri la prende in consegna, la barra bianca della presa (4 s), a parte. Misure
  in `marks` di `config/interfaccia.json`: uomo 22 × 4, mezzo 36 × 4, capo 80 × 7, carro 48 × 5, presa 22 × 4 (almeno
  4 px, la linea minima).
- **Le icone 16 × 16 collegate** (il direttore, 20 dicembre: «Comincia a implementarle, le sistemerò poi io»). Tipo:
  lanciafiamme, mortaio, kamikaze e cane per i predoni di quei mestieri; moto, buggy, tecnica, camion corazzato, carro
  di rottami, semovente e carro del capo per i mezzi dell'Orda (un mezzo col titolo di signore della guerra prende
  «capo»; deposito e posto radio, strutture ferme, nessuna icona e solo la scritta: il direttore, 21 dicembre, «Togli
  la corona»); jeep e semicingolato per i nostri trasporti; guaritore, mercante e lettore per i civili delle fazioni
  (coloni, mercanti, ratti). I nostri otto ruoli e i predoni dello stesso mestiere restano sulle celle di `Units_Small`;
  il carro del giocatore non ha icona. «camion» è pronta ma non c'è ancora un nostro camion (`truck` è dell'Orda).
  Stati: `allerta` («!» della banda ingaggiata), `indaga` e `indaga_cerca` («?» giallo e rosso), `inchiodato`,
  `ritirata` (girata verso dove fugge), `resa` (la bandiera), `radio_0`-`radio_3` (fermo a 0, le onde girano mentre
  trasmette), `occhio_0`-`occhio_4` (l'avvistamento, rosso a 100), `in_cura` (la croce verde mentre la salute di un
  uomo sale: medico, guaritore, infermeria). Nessuna icona per «fuori portata radio» né per la fazione. Lo scosso
  resta il «!» arancio disegnato a pixel finché non c'è la sua icona. I tipi dei predoni solo in pausa tattica, come i
  nostri; quelli dei mezzi e dei trasporti sempre.
- **Il riquadro dei segnati** (ricognizione) gira intorno alla figura, 3 px fuori.
- La prova è `tests/unit_marks.rs` (la camera del gioco ai due capi dello zoom, l'uomo in
  piedi e accucciato, un mezzo, il capo e il carro con il cannone girato, in cinque punti dello schermo; ogni icona caricata è un PNG 16 × 16 sul disco); le foto in
  `production/qa/evidence/segni-unita/`.

### Carta espansa del soldato (22 dicembre 2026)

**Decisione del direttore.** Passando col mouse sulla carta di un soldato si apre la sua carta espansa: nome (dal
generatore di nomi), simbolo e specializzazione, grado, salute, esperienza, poteri come tasti, e la descrizione del
potere sotto il mouse. Sta sopra la fila delle carte, larga come il blocco della squadra (264 × 182 px a 1280 × 720),
nel colore della squadra; grigia fuori radio. Prende il posto della DETAIL. Mockup:
`design/interfaccia-v01/carta-espansa/` (`gioco.js` misure e regole, `icone.js` le icone).

- **Tempi** (`card_open` in `config/interfaccia.json`, separati da `hover_delay_s`, che resta per i suggerimenti):
  si apre dopo 0,3 s, passa alla carta vicina dopo 0,12 s, si chiude 0,25 s dopo che il mouse è uscito da carta e
  carta espansa. Non si apre mentre si trascina una carta, mentre un potere aspetta il punto o con un menu aperto.
- **Il mouse è della carta.** Con il mouse sopra, nessun clic, tasto destro, trascinamento, rotella o tiro del carro
  arriva al campo o ai pulsanti sotto; un clic a vuoto dentro non fa niente. Vale anche in pausa tattica
  (`Paint::grab`, `src/presentation/expanded_card.rs`).
- **Chi agisce: solo lui.** Un potere premuto sulla carta lo esegue quel soldato soltanto, non la squadra: va
  all'ordine del singolo uomo (`orders::ManTasks`, design/soldati.md §5 «Un uomo solo»); i compagni restano al loro
  ordine e lui torna da loro. Il menu del tasto destro resta com'è: dà lo speciale a tutti gli uomini scelti di quel
  mestiere. L'assalto da solo è rifiutato («Da solo non entro»): sulla carta è automatico finché il direttore non
  decide. Il razzo e il colpo antimateriale vanno al mezzo dei predoni sotto il punto; la soppressione è un settore
  da dove sta lui al punto.
- **Stato dei tasti dal gioco** (`jobs::power_state`): pronto, in attesa con i secondi, non aperto (livello), fuori
  radio («Fuori radio» sul tasto, «Lontano» sulla riga del nome), finite (flashbang e granate della squadra), a bordo
  di un mezzo, caduto, in arrivo. Il perché sta sulla riga del nome, a destra; sotto, la descrizione in due righe al
  massimo (prova `every_powers_words_fit_the_card`).
- **Tasti**: pronto, sotto il mouse, premuto, in attesa (con i secondi), non ancora aperto (con il livello), fuori
  radio, automatico (scuro, non si preme), in arrivo (non ancora nel gioco). Quali si premono e quali non sono ancora
  nel gioco lo dicono i dati: `press` e `coming` in `[power.*]` di `data/base/jobs.toml`; nomi e descrizioni in
  `data/base/locale/it.toml` (`power.<id>.name`, `.desc`, `.aim`).
- **Icone**: 28 × 28 px, una per potere più il lucchetto, in `assets/ui/v01/poteri/<id>.png`, pixel per pixel dal
  mockup, da ritoccare in Aseprite. La versione grigia (non aperto, fuori radio, in arrivo) la ricava il gioco.
- Un potere con bersaglio chiude la carta e mette il cursore in attesa del punto; la radio dice, a nome suo, che cosa
  indicare («indica dove piazzarla. Destro annulla.»); il tasto destro annulla. Gli Stimolanti partono subito.
- **Prova col cursore vero** (`RUSTLINE_CARD_RUN=<cartella>`, src/presentation/card_run.rs): il cursore della finestra
  e i suoi tasti, non un puntatore finto. Un clic sinistro e uno destro su un punto vuoto della carta aperta non danno
  ordini, non scelgono squadre, non aprono menu; lo stesso clic destro, a carta chiusa, dà l'ordine sul campo (il
  controllo che la prova dimostri qualcosa); la carica data dalla carta dell'ingegnere è sua soltanto.
- Soldato pronto per la promozione: tasto dorato «Scegli la specialità», che apre la scelta di oggi. La freccia
  dorata sulla carta piccola resta.
- **Nomi**: `data/base/names.toml` (nomi maschili, femminili, cognomi), pescati dal seme del ritratto, nome secondo il
  sesso della testa, nessun nome e nessun cognome due volte nella stessa campagna finché gli elenchi bastano
  (`src/systems/names.rs`). Solo i nostri soldati. Il nome resta nel salvataggio (`CarryMan.name`) e passa da una
  tappa all'altra; un salvataggio vecchio si carica e i suoi uomini ricevono un nome in campo.

**Regola che cambia.** Lo speciale del mestiere non sta più «solo nel menu contestuale» (design/orders.md §§ 3-4,
design/regolamento.md, design/fazioni.md): ora sta **in tutti e due**, nel menu contestuale e nella carta espansa.

### Scafi con più armi: menu K e barra del carro (24 dicembre 2026)

Il coordinamento (2026-12-24): «il menu K per gli scafi con più armi, e la barra in gioco»; il direttore: «Includi
subito i ratti». Regole delle armi in `design/ratti-nuove-unita.md` §1.1 e §1.3.

**Menu K, officina** (`src/presentation/tankscreen.rs`). Sugli scafi con più armi principali la colonna di sinistra
diventa «Armi principali», con un riquadro per arma:
- mech: «Braccio sinistro (clic sinistro)» e «Braccio destro (clic destro)», più il pulsante «Scambia i bracci»;
- carro modulare: «In tiro», «Riserva 1», «Riserva 2», nell'ordine in cui il braccio robotizzato le prende; sulla riga
  del nome ↑ e ↓ le spostano nel giro, × toglie una riserva (l'arma resta tua).

Ogni riquadro dice l'arma e i suoi numeri (danno, ricarica, colpi; nella prova senza limite di colpi la gittata al
posto dei colpi). Un clic su un riquadro apre la scelta delle armi per quel riquadro («Arma per: …»): sul mech un'arma
che sta sull'altro braccio va anche su questo (due uguali, comprata una volta: «Tua, anche sull'altro braccio»), sul
carro modulare si scambia con quella di questo riquadro; una nuova si compra (o si prende gratis in prova). Con due armi
uguali «Scambia i bracci» è spento. Da 25421e7e
ogni braccio prende qualunque arma, anche due pesanti (`slot_refuses` rifiuta solo le armi che non si montano). Nel K del campo i riquadri si vedono ma non
si cambiano («Si scelgono e si scambiano in officina»), come l'arma degli altri scafi. Sotto i riquadri, i colpi
dell'arma in uso («Colpi del sinistro», «Colpi in tiro»). Le scelte stanno nel carico (`Loadout::extra`) e passano nel
salvataggio.

Il vano truppe del mech è chiuso: il suo riquadro dice «Non si migliora» e i Dettagli «Il mech non trasporta truppe:
il vano è chiuso e non si migliora», senza pulsante. Il mech non ha la coassiale (due armi principali al posto di
principale e coassiale): la Coassiale non compare nella sua officina (`hull.mech.without`), e la colonna di sinistra
ha un riquadro in meno. «Cingoli e ruote» si chiama «Gambe» sul mech e «Cuscino d'aria» sull'hovertank (solo il nome,
`hull.<scafo>.system.tracks.*` nel locale; i dati restano). Le armi che sparano finché si tiene premuto (laser,
lanciafiamme) dicono «continuo» al posto di «ricarica 0.0 s»; nei Dettagli anche dopo quanto si fermano («si scalda
in 8 s», «fiamma per 10 s»: `tank_weapons.laser_heat`, `flamer_fuel`). I sistemi avanzati arrivano a 6 slot, tasti 1-6.

La figura al centro è quella dello scafo, vista dall'alto nei colori del giocatore (oliva, secondo oliva, oliva scuro,
canna di fucile, catrame: `PLAYERS_PAINT`): il mech, l'hovertank con le piastre laterali e i due reattori, il carro
modulare con otto ruote, le due riserve sul portapacchi e il braccio. I tre scafi vecchi restano disegnati come prima.
Il mech è quello ridisegnato (e656cc50), in metri sulla pianta di `ratti_mech.glb` e sulla vista dall'alto della tavola
`ratti_mech-c04.png`: il torso a elmo con gli spigoli tagliati, la cabina che sporge davanti col suo vetro, il tetto
con le due piastre dei moduli dietro, il radiatore e i due getti del salto in coda; i due bracci stretti ai fianchi
(±1,64 m) con la piastra in cima, la cassa delle munizioni dietro e il cannone avanti fino a 3,25 m; dei piedi, sotto
tutto, spuntano solo gli artigli esterni (4,49 m da uno all'altro), come si vede dall'alto.

**Barra del carro, in gioco** (`src/presentation/hud.rs`). Sui due scafi con più armi il blocco del carro ha una riga in
più sotto quella del cannone (32 px; formazione, andatura e sistemi scendono di tanto, `tank_row_dy`; gli altri scafi
restano come disegnati):
- mech: il braccio destro come il sinistro, la sua barra di ricarica, il calore in una linea al piede, i suoi colpi nei
  quattro riquadri, cliccabili come quelli di sopra (`rounds_row`: il suggerimento dice «Braccio destro, … Clic per
  caricarlo, Maiusc+Tab per il successivo»); una S e una D nere a sinistra delle due barre dicono quale braccio. Un'arma pesante, su
  qualunque braccio, dice il suo stato nella stessa forma (`heavy_row`): la riga di `heavy::hud_line` (carica, calore,
  batteria, razzi, carburante, missili, filo) nel carattere pixel, nel suo colore, e una barretta 60 × 10 incorniciata
  di bianco; se la riga non ci sta cadono prima le parole fra parentesi, poi parole intere (il suggerimento la tiene
  tutta). Accanto al cursore del braccio destro restano l'anello, la sua ricarica e la D; per una pesante solo quello
  che serve mentre si mira (i segni della salva mentre Shift li mette), niente che ripeta la barra;
- carro modulare: nella barra il braccio robotizzato (il cambio di 3 s si riempie in giallo; la ricarica di 10 s in
  grigio; piena in giallo quando il tasto prende la prossima arma, vuota senza riserve), poi l'arma in tiro piena e le
  due riserve incorniciate, la prossima in giallo; nei riquadri il calibro (75, 105) o una sigla (G40, GL, RL, RAIL…).
  Le armi in riserva tengono carica e calore (25421e7e): al piede di ogni riquadro una linea di 2 px dice il calore
  dell'arma messa via, o la barra della pesante, o la ricarica (`reserve_state`, letta con `Stash::peek`).

**Icone dei moduli** (`assets/ui/v01/moduli/`, disegnate con `tools/icone16/moduli.py`). Al posto delle sigle SCU, TOR,
DRO, SAL e BRA, cinque icone 28 × 28 nello stile dei poteri (corpo nero, bordo bianco, un colore): scudo a impulsi
(cupola azzurra su un carro), torretta automatica, drone esploratore, Jump Jets (freccia su due fiamme), braccio
robotizzato. Gli stati, nel riquadro del sistema: pronto, l'icona a colori; attivo (scudo alzato, drone in volo, torretta
in piedi, mech in salto, braccio che cambia), una cornice gialla dentro quella bianca; in ricarica, l'icona grigia e il
riquadro che si scurisce dall'alto; non disponibile (il braccio senza riserve), l'icona grigia col lucchetto. Il
suggerimento dice lo stato e i secondi che mancano. **Proposta**: sono disegni miei, il direttore li può ritoccare nel
file e rigenerare.

Prove: `tests/rats_weapon_boxes.rs` (i clic sul pannello vero, le regole dei riquadri, il salvataggio); foto
`production/qa/evidence/menu-k-armi/<risoluzione>/<scafo>/` (`RUSTLINE_ARMS_RUN`, `src/presentation/arms_run.rs`).

### Periscopio di tiro (28 dicembre 2026)

Parole del direttore: «la fanteria NON DEVE ESSERE PIU INGRANDITA … un cerchio che mostra ingrandito di 3 volte il
mondo di gioco attorno al cursore … con un cerchio di 150 pixel di diametro, con un cerchio bianco attorno, attivabile
premendo e lasciando subito il tasto centrale del mouse».

- **Tocco del tasto centrale:** accende o spegne la lente. Tenuto o trascinato, il tasto ruota ancora la vista, a lente
  accesa o spenta. Le soglie del tocco (0,25 s, 6 px) e la lente (diametro, ingrandimento, bordo) sono in `[lens]`,
  `config/game.toml`.
- **Il mondo è ridisegnato**, non ingrandito dai pixel dello schermo: una seconda telecamera, con lo stesso occhio di
  quella di gioco e un campo stretto attorno al cursore (`src/presentation/lens.rs`). Ciò che copre un uomo fuori lo
  copre anche dentro. I blocchi del filtro pixel sono larghi sullo schermo come fuori.
- **Il centro della lente è il punto sotto il cursore.** La mira usa solo la telecamera di gioco: non cambia.
- **Mirino, anteprime, icone e barre** si vedono anche dentro, al posto giusto e a misura normale: li disegnano gli
  stessi sistemi una seconda volta (`LensMarks`). Un sistema nuovo che disegna segni del mondo va aggiunto lì, e deve
  solo disegnare.
- **Le scritte accanto al cursore** (anteprima delle abilità, ordine, «PIANIFICA», «Entra nell'edificio») con la lente
  accesa stanno appena fuori dal cerchio, intere: chi ne aggiunge una usa `Paint::tag_at`.
- **L'interfaccia resta sopra** e non si ingrandisce. Sopra di lei, nei menu e nella mappa la lente si nasconde; tornando
  in campo è com'era. La freccia della pausa resta sopra la lente.
- **Nebbia di guerra:** dentro si vede solo ciò che si vede fuori.
- I 150 px sono pixel dell'interfaccia: a 1440p, dove l'interfaccia è disegnata a 2x, sono 300 px dello schermo.
- Con la lente accesa le telecamere 3D sono due: un sistema che cerca quella di gioco usa `With<RtsCamera>`, non
  `With<Camera3d>` (lo controlla `tests/lens.rs`).
- Prova in partita: `RUSTLINE_LENS_RUN=<cartella>` con `--sandbox`. Foto in `production/qa/evidence/periscopio/`.
