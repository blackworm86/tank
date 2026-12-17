# Revisione di giocabilità · Rustline Commander · 17 dicembre 2026

Commit provato: `c0a8260` su `main`. Nessun file del gioco è stato toccato: solo questo rapporto e le sue prove in
`production/qa/evidence/revisione-2026-12-17/`.

## In breve: i cinque verdetti

1. **È godibile? No, non ancora.** Ci sono pezzi che promettono (il cannone con la torretta lenta, gli edifici che
   crollano, le mappe a moduli, i ritratti), ma insieme non fanno un gioco che si gioca per piacere. Tre giochi
   convivono (azione col carro, tattica di squadre con furtività, viaggio alla FTL) e si ostacolano a vicenda.
2. **È giocabile? Sì da capo a fondo, no per un estraneo.** La corsa parte, si attraversano i settori, c'è
   l'officina, gira a 53-150 fotogrammi al secondo e non si è mai bloccato. Ma ci sono suggerimenti coi tasti
   sbagliati, mezzi che si comprano e non arrivano in campo, la fine partita coperta da altre scritte, nessuna guida.
3. **Troppe informazioni? In combattimento sì, e sono quelle sbagliate.** In quiete 35 segni, in uno scontro con
   tre squadre 78, col massimo delle squadre oltre 100. Si vede moltissimo di chi guarda chi e quasi niente del
   perché si sta perdendo.
4. **Cosa manca?** Prima di tutto la campagna non usa le mappe nuove che hai approvato: usa ancora le vecchie. Poi
   le abilità degli scafi, squadre che contino, una guida, il sonoro, metà delle armi, una vera fine.
5. **Il bilanciamento? Non è iniziato.** I numeri sono quelli del prototipo JS. La mitragliatrice del carro vale
   quasi sette squadre di fucilieri, tre razzi distruggono il mezzo di partenza, l'economia non lascia comprare.

**La cosa più importante:** dal tuo «non giocabile» del 9 dicembre sono entrati 118 commit. Hanno prodotto molto,
ma quasi tutto è stato provato a pezzi, in scene di prova. Dagli appunti di sessione la partita intera, dal titolo
alla fine, non risulta rigiocata da allora. Dei sei problemi di quel giorno, nel gioco vero (la campagna) nessuno è
chiuso.

---

## Come è stata fatta, e cosa non è stato fatto

- **Costruito e fatto girare il gioco vero** (`cargo build --release`, 13 minuti): dieci corse automatiche con foto
  (`--hud`, `--aids`, `--sight`, `--ai`, `--squad`, `--mission`, `--fx`, `--campaign` due volte, il giocatore
  automatico della sandbox contro nemici attivi) e quattro mappe a moduli. Foto, tempi di fotogramma, registri.
- **Letti i valori** (`config/`, `data/base/`) e calcolati tempi per uccidere, tenuta del carro ed economia.
- **Confrontato il design con il codice** punto per punto (`loop.md`, `carro.md`, `soldati.md`, `nemici.md`,
  `mappe.md`, `comandi.md`, `percezione-informazione.md`).
- **Suite dei test:** 1086 verdi, 0 falliti, 10 ignorati.

**Non ho giocato a mano.** Mentre lavoravo sul computer c'era un'altra partita aperta, non mia (avviata alle
07:28, sul salvataggio vero). Per guidare la finestra avrei dovuto prendere il controllo dello schermo. Quindi
ciò che riguarda la *sensazione* (peso del carro, ritmo, soddisfazione di un colpo) è dedotto da foto, numeri e
codice, non provato con le mani. Il tuo giudizio giocando vale più del mio.

Ogni affermazione porta la sua fonte: **visto** (foto o registro di una corsa di oggi), **misurato**, **dal codice**
(letto, non visto succedere), **stima**.

---

## Il punto di partenza: i sei problemi del 9 dicembre

| # | Problema del 9 dicembre | Oggi | Perché |
|---|---|---|---|
| 1 | Mappe caotiche, senza ripari, illeggibili | **Risolto fuori dalla campagna, aperto dentro** | Le mappe a moduli (4 biomi, 12 impianti) esistono e si leggono bene, ma si aprono solo dal menu «Sviluppo: mappe». La campagna genera ancora le mappe vecchie (dal codice: `src/campaign/mod.rs:367`; visto: `campaign/porting-campagna-a-settore.png`) |
| 2 | Combattimento incomprensibile e sbilanciato; c'è un comandante nemico? | **Migliore sull'informazione, aperto sul resto** | Ora l'Orda ha un comandante, bande con stati visibili, vista a coni, rapporti radio. Ma ciò che decide uno scontro (morale, riparo, tipo di danno) resta invisibile, e i numeri non sono tarati |
| 3 | Interfaccia piena di problemi, tasti che si sovrappongono | **Molto migliore, non finita** | Interfaccia v03 disegnata da te, i tasti valgono guidando e in pausa, Alt mostra i tasti. Restano 12 conflitti scritti in `tasti.md`, due suggerimenti coi tasti vecchi, scritte che si coprono |
| 4 | Soldati deboli, la composizione non conta | **Aperto** | I numeri non sono cambiati. I bonus di composizione sono stati tolti e non rimessi. Delle 18 abilità di `soldati.md` ne esistono circa 9 |
| 5 | Ordini vaghi, loop poco chiaro | **Migliore sugli ordini, aperto sul loop** | 30 ordini con nomi espliciti e spiegazione. Il loop è deciso sulla carta (`loop.md`, 12 decisioni) ma il gioco ne applica una parte, e l'economia non lascia scegliere |
| 6 | Il carro deve essere il cuore | **Aperto** | I tre scafi cambiano quasi solo nei numeri (posti, velocità, corazza; l'APC guada); le tre abilità (Sbarco, Mordi e fuggi, Fortezza) non esistono; due scafi su tre sono bloccati e uno dei quattro traguardi non si può ottenere |

---

## 1. È godibile per un essere umano?

**Verdetto: no, non ancora.** Giudizio dato senza aver giocato a mano: pesalo di conseguenza.

### Cosa promette

- **Il carro.** Torretta che insegue il mouse, anello di dispersione che si stringe da fermo, colpi contati, e
  sotto il mirino il mezzo nemico mostra la corazza e se il colpo la buca (visto: `sight/carro-mirino-e-corazza.png`).
  È la parte più vicina a un gioco finito.
- **La distruzione.** Edifici in voxel che si bucano e cedono, fuoco e fumo a volumi (visto: `fx/`).
- **Le mappe a moduli.** Strade, lotti, siepi, isolati: si capisce dove passare e dove ripararsi (visto:
  `moduli-verde/`, `moduli-citta/`). Sono un'altra categoria rispetto alle mappe della campagna.
- **L'Orda che non sa tutto.** Rimesso alla partenza, il carro non viene più bersagliato per 40 secondi: l'hanno
  perso di vista davvero (misurato: `misure-corse.md`, sandbox, da 77 a 112 s).
- **I ritratti** e l'interfaccia in pixel art danno carattere.

### Cosa lo impedisce

1. **Tre giochi che si ostacolano.**
   - La percezione (occhio, coni, andatura furtiva) chiede di avanzare piano e non farsi vedere.
   - L'orologio dell'Orda chiede di correre: 7 minuti, poi ondate ogni 45 secondi.
   - La mitragliatrice del carro, infinita e fortissima, rende inutili sia la furtività sia le squadre.

   Misurato: l'andatura furtiva fa 1,3 m in 4 secondi (0,3 m/s). Cento metri furtivi sono 5 minuti su 7. Chi prova
   a usare il sistema più elaborato del gioco viene punito dall'orologio.
2. **Le squadre sono spettatrici.** Quattro fucilieri insieme fanno 28 danni al secondo; la coassiale 186. Si
   gestiscono fino a 16 ritratti per un contributo che il carro copre da solo (sezione 5).
3. **Non c'è una ricompensa che cresce.** Il brief dice che il mezzo cresce lungo la corsa. Con 80-190 rottami a
   settore e riparazioni a mezzo rottame per punto, quasi tutto se ne va in riparazioni (stima, sezione 5).
4. **Si muore in fretta e senza capire.** Nella corsa di campagna di oggi, carro fermo e un'ondata entrata a
   18 metri: carro distrutto in 22 secondi da tre razzi, 5 uomini su 8 persi, 2 predoni abbattuti (visto:
   `campagna-settore/porting-campagna-d1-settore.png`, `corsa.txt`). La scena è forzata (carro al 61%, Orda
   anticipata, nessuno che reagisce), ma il ritmo è quello: uno scontro ravvicinato si decide in venti secondi. E
   la partita persa riparte dal settore 1.
5. **Il silenzio.** 14 effetti sintetizzati (spari, scoppi, radio). Niente motore, cingoli, voci, musica (dal
   codice: `src/presentation/sound.rs:1`). In un gioco di carri metà della sensazione è lì.
6. **La campagna si gioca sulle mappe che avevi bocciato.**
7. **A ogni settore la finestra si chiude e si riapre.** Ogni settore è un programma nuovo (dal codice:
   `src/campaign/mod.rs:345`). A chi gioca sembra un'uscita dal gioco.

### Ricostruzione dei primi minuti (da foto e codice, non giocati)

- **Titolo.** Tre scafi, due bloccati. In alto a sinistra due pulsanti di sviluppo. «Continua la run» è disegnato
  sopra le caratteristiche del mezzo (foto del 13 dicembre, `menu-sviluppo-mappe/menu-principale.png`; non rifatta
  oggi per non toccare il salvataggio in uso).
- **Minuto 0.** La finestra si chiude e si riapre sul settore. APC, tre uomini dietro, molto nero attorno (la
  nebbia). In alto a destra alcune righe piccole: tappa, orologio dell'Orda, obiettivo. Nessuno dice «vai là».
- **Dopo 6 metri** la radio spiega il cannone. La riga è lunga e la radio chiusa la taglia: «…la torretta gira
  lenta. Da...» (visto: `mission/porting-p5-won.png`). Il resto si legge solo aprendo la radio con R, che nessuno
  ha ancora spiegato.
- **Dopo il primo colpo** la radio spiega la pausa tattica: «scegli una squadra (click o 1-4)». I tasti giusti
  sono F1-F4; 1-4 sono i sistemi del carro (dal codice: `src/systems/mod.rs:542`).
- **Primo contatto.** Sopra i soldati compare l'occhio, poi diventa rosso. Dalla prima tacca al massimo passano
  circa 1,5 secondi (misurato: corsa dell'IA). Non c'è il tempo di reagire che il design promette.
- **Lo scontro.** La mossa che funziona è tenere premuto il tasto destro. Le squadre sparano per conto loro.
- **L'uscita.** Un anello verde e un'etichetta, una volta esplorata. Invio, officina: 40 rottami in tasca, un
  sistema costa 170, un livello 50. Si ripara e si riparte.

---

## 2. È giocabile?

**Verdetto: sì dall'inizio alla fine; no per una persona che non l'ha costruito.**

### Cosa funziona (visto o misurato oggi)

- La catena completa esiste: titolo, settore, uscita, officina, carta della regione con il fronte dell'Orda,
  caserma, settore successivo, campo dell'esercito con 6 ondate e il Capo (visto: `campaign/`; la battaglia
  finale solo dal codice).
- **Prestazioni buone.** Mappa di prova 87-151 fps. Mappe a moduli: deserto 98, città 77, montagna 58, campagna
  verde 53 con cali a 26 (misurato: `misure-corse.md`). Solo campagna verde e montagna stanno sotto i 60.
- Nessun blocco in dieci corse. Il salvataggio rilegge uguale. 1086 test verdi.
- Il contenuto c'è: 9 tipi di missione, 9 tipi di predone a piedi, 7 mezzi dell'Orda, 21 incontri, 5 fazioni.

### Gli inciampi, dal più grave

| # | Cosa succede | Fonte |
|---|---|---|
| 1 | **Carro leggero (340 rottami) e Cacciacarri (360) si comprano in caserma e non scendono mai in campo.** Il gioco lo dice in piccolo: «I mezzi restano con il carro finché il porting non li porta in campo» | dal codice: `src/campaign/squads.rs:29`, `field.rs:166`; visto: `campaign/porting-campagna-b-caserma.png` |
| 2 | **A fine partita le righe dell'obiettivo sono disegnate sopra il pannello**: «Carro comando perduto» non si legge intero | visto: `campagna-settore/porting-campagna-d1-settore.png` |
| 3 | **Due suggerimenti indicano tasti che non valgono più**: «(G: le mappe)» in ogni settore (la mappa è M, G sono le formazioni) e «click o 1-4» per le squadre (sono F1-F4) | dal codice: `src/campaign/screen.rs:707`, `src/systems/mod.rs:542` |
| 4 | **Il primo consiglio via radio arriva tagliato** | visto: `mission/porting-p5-won.png` |
| 5 | **Il traguardo «Sfasciatecniche» non si può ottenere**: il conto delle tecniche distrutte è sempre zero | dal codice: `src/campaign/mod.rs:259` e `:680` |
| 6 | **Schede della banda e obiettivo finiscono sotto o sopra la radio** | visto: `campagna-settore/p6-ondata-strada.png`, `sandbox-attivi/att-027s.png` |
| 7 | Sulla carta della regione il pulsante «Caserma e officina» copre la riga di aiuto | visto: `campaign/porting-campagna-a-regione.png` |
| 8 | «Continua» riprende dall'inizio del settore: ciò che hai fatto dentro si perde | dal codice |
| 9 | A fine partita «R / Invio» fa ripartire il programma; in campagna è probabile che salti titolo e scelta dello scafo | dal codice, non visto: `src/presentation/hud.rs:1706` |
| 10 | Il titolo mostra a tutti «Sandbox di prova (T)» e «Sviluppo: mappe (M)»; parole come «porting» compaiono nei testi | visto |
| 11 | La pausa (Esc) ha due sole voci: audio e figure. Niente elenco dei tasti, niente volume | visto: `hud/porting-interfaccia-e-impostazioni.png` |
| 12 | I colpi a carica cava sono scritti «HE», che per chi conosce i carri è un'altra cosa | già nel test del 15 dicembre, resta |

### Due prove automatiche che oggi non provano più nulla

- **`--mission` esce con errore.** Doveva mostrare uno scontro: «scontro finito dopo 90 s; 0 predoni uccisi,
  0 perdite, colpi 0». Poi il carro va all'uscita e vince senza aver sparato (visto: `mission/`).
- **`--aids` esce con errore** su tre controlli: il nome della squadra, la scheda che non segue, «soppressione sul
  settore, 0 predoni soppressi».

Non so dire se è il gioco o il copione rimasto indietro: va guardato. Il fatto però è questo: **i test sono tutti
verdi e la prova che un combattimento avviene non gira.** È lo stesso schema del 6 dicembre.

### Quanto c'è da imparare

- **28 comandi diversi** in partita (circa 38 tasti fisici), con tre significati sul tasto destro del mouse.
- **30 ordini** nel menu contestuale.
- Da **23 pulsanti** cliccabili a schermo con una squadra a **38** con quattro.
- **12 conflitti** di tasti dichiarati in `tasti.md`.

Per confronto (stima a memoria, non misurata): Company of Heroes e XCOM chiedono una decina di tasti più una
griglia di comandi contestuali; Door Kickers meno di dieci; Men of War sta su questi numeri ed è famoso per essere
ostico. Rustline oggi sta dalla parte di Men of War, senza un tutorial.

---

## 3. Ci sono troppe informazioni a schermo?

**Verdetto: in quiete no; in combattimento sì. Il problema vero è la scelta, non la quantità.**

### Il conto

Segni distinti visibili insieme (barre, pulsanti, icone, anelli, linee, scritte), contati a mano sulle foto.

| Momento | Foto | Fissi ai bordi | Sul campo | Totale |
|---|---|---|---|---|
| Quiete, 1 squadra di 3 | `hud/porting-interfaccia-a-hud.png` | 29 | 6 | **35** |
| Scontro, 1 squadra di 3 | `sandbox-attivi/att-027s.png` | 30 | 21 | **51** |
| Scontro in campagna, 3 squadre, 8 uomini | `campagna-settore/p6-ondata-strada.png` | 48 | 30 | **78** |
| Scontro col massimo (4 squadre da 4) | proiezione | 61 | 40-50 | **100-110** |

Nella terza foto ho tolto dal conto le linee blu e la riga gialla «COMANDANTE ORDA»: sono segni di sviluppo che la
corsa di prova accende. Il pannello «Squadre di prova» della sandbox non è contato.

Per confronto (stima a memoria): Company of Heroes sta sui 45-55 in uno scontro, XCOM sui 20-25, Door Kickers sui
15-25. Con una squadra Rustline è in linea. Cresce più degli altri perché **mette un segno per ogni uomo** (una
scheda, un'icona del ruolo, spesso uno scudo), mentre `soldati.md` dice che si comandano squadre.

### Perché pesa più del numero

1. **Il vocabolario è enorme.** Il censimento del 16 dicembre (`design/interfaccia-v01/da-disegnare.md`) conta
   108 tipi di segno: 34 ai bordi, 18 sopra le unità, 28 linee e cerchi a terra, 15 del mirino, 9 della pausa,
   4 effetti. Chi gioca li deve imparare tutti senza una legenda.
2. **I coni visivi dei predoni sono accesi dall'inizio.** In uno scontro sono 4-5 grandi triangoli e cerchi
   bianchi, ora spessi 4 pixel (visto: `sandbox-attivi/att-027s.png`). È il segno più ingombrante e il meno utile
   una volta che si spara.
3. **Le scritte si coprono.** Obiettivo (fino a 7 righe), scheda della banda e radio occupano lo stesso angolo.
4. **Il nero.** La nebbia sul mai visto è nero pieno con i bordi a scalini, e compare dietro ogni dosso. Sulle
   mappe vecchie metà dello schermo è nero frastagliato (visto: `hud/porting-interfaccia-a-hud.png`). Non è
   un'informazione in più, ma è rumore che toglie leggibilità al resto.
5. **Tre caratteri diversi**: pixel in partita, liscio in officina e scheda del carro, a larghezza fissa in
   campagna e titolo.

### Cosa invece manca a schermo

- **Morale e soppressione della squadra.** `loop.md` (decisione 11) chiede un'icona e una barra sulla squadra.
  Oggi c'è una riga alla radio («Siamo inchiodati!»), un «!» sul soldato scosso e una scritta che svanisce.
- **Da dove arriva il danno al carro.** C'è il bordo rosso; non c'è una direzione.
- **Un obiettivo che si legga in un colpo d'occhio**, e una freccia verso l'uscita finché non è esplorata.
- **Quanto manca all'Orda**, in grande: oggi è dentro il blocco di righe piccole.
- **I numeri sulla barra del carro.** In una partita dove tre razzi uccidono, «quanti punti ho» conta.

### Rispetto al test di leggibilità del 15 dicembre

Quel test guardava se i singoli segni si leggono, e i suoi 15 punti sono stati corretti. Questo guarda quanti sono
insieme e se sono quelli giusti. Le correzioni di allora reggono (radio leggibile, squadra 4 distinguibile). I
4 pixel per tutte le linee aiutano a vederle e peggiorano l'affollamento quando sono tante: un motivo in più per
accenderne meno.

---

## 4. Quali caratteristiche mancano?

In ordine di peso sul divertimento. «Manca» vuol dire assente o finto nel gioco di oggi.

| # | Cosa manca | Stato | Dove è promesso |
|---|---|---|---|
| 1 | **La campagna sulle mappe a moduli.** Campagna verde, deserto, montagna, città esistono solo nel menu di sviluppo. Lì non ci sono officina, economia, missione di settore: è uno scontro singolo | assente | `mappe.md`, le tue indicazioni sui biomi |
| 2 | **Squadre che contano.** Abilità per livello (binocolo, visore termico, stimolanti, sangue freddo, colpo antimateriale, .50, mine, cariche cave: assenti); effetti della composizione (tolti); morale visibile | metà | `soldati.md` §2 e §5 |
| 3 | **Scafi come ruoli.** Sbarco, Mordi e fuggi, Fortezza non esistono; APC, leggero e pesante differiscono per numeri, posti e arma di partenza | assente | `carro.md` §2 e §6 |
| 4 | **Una guida.** Due consigli via radio (uno tagliato, uno coi tasti vecchi) e Alt per i tasti. Niente tutorial, niente schermata dei comandi | quasi assente | — |
| 5 | **Il banco di prova del tiro**, che spara in scenari fissi e misura le percentuali. Il colpo dei fanti è ancora una formula con un dado, non la balistica visibile | assente | `loop.md` decisione 11 |
| 6 | **Sonoro.** Motore, cingoli, voci alla radio, musica, volume | assente | — |
| 7 | **La scelta sulla carta del viaggio.** Il fronte avanza (c'è), ma non ci sono azioni che lo rallentano, né i Colpi comprati sulla carta, né relitti da rimettere in moto nelle tappe | parziale | `loop.md` decisioni 3, 4, 8, 9 |
| 8 | **Punti d'interesse facoltativi** che costano tempo e rischio, con contenuto nascosto | parziale (campi, depositi, incontri, sulle mappe vecchie) | `loop.md` 7, `mappe.md` 6 |
| 9 | **Mezzi alleati in campo.** Jeep e semicingolato scendono; carro di supporto e cacciacarri si pagano e non arrivano; tecnica e camion sono solo nemici | metà | `soldati.md` §6 |
| 10 | **Armi.** 10 su 20; nessun magazzino per scafo; l'officina offre solo i primi due sistemi che non hai, sempre nello stesso ordine | metà | `carro.md` §9 e §10 |
| 11 | **Costi diversi per sistema.** Oggi 50/100/150 uguali per radio e corazza | assente | `carro.md` §4 |
| 12 | **Fine della corsa.** Vittoria e sconfitta usano lo stesso pannello di numeri; gli sblocchi sono 2 scafi | minimo | `loop.md` 6 |
| 13 | **Durata.** Il design vuole tappe da 12-15 minuti e una corsa di 3 ore; l'Orda arriva a 7 minuti e le mappe si attraversano in 1-2 | diverso dal design | `loop.md` 5 |
| 14 | Danni a radio e capocarro che riducono la portata; salvataggio dentro il settore; tasti ridefinibili | assente | `carro.md` §7 |

Da ripulire, perché scritto nei valori ma morto nel codice: `coax_auto_cmd` e `coax_auto_level` (la coassiale non
spara mai da sola, come hai deciso; i valori restano), e il mestiere «operatore radio», ancora nell'albero dopo che
`soldati.md` l'ha eliminato.

---

## 5. Il bilanciamento a che punto è?

**Verdetto: non iniziato.** Su una scala «non iniziato, grezzo, tarato», il combattimento sta tra non iniziato e
grezzo; l'economia è non iniziata.

- Quasi ogni valore porta ancora la nota «da config.js»: sono i numeri del prototipo JS.
- Le eccezioni sono poche: i colpi e le armi dal tuo foglio, segnati «draft», e i valori della percezione, che il
  documento stesso chiama «di partenza, da provare».
- Il passo P12 «taratura giocando» è l'unico del piano della percezione non fatto.
- `tools/balance/` è un editor dei valori, non un banco che misura.

I numeri qui sotto vengono da `misure-bilanciamento.md` (calcolati dai file dei valori), salvo dove indicato.

### I cinque rischi più grossi

**1. La coassiale del carro cancella la fanteria.**

| Chi spara | Danni al secondo | Tempo per abbattere un predone allo scoperto |
|---|---|---|
| Recluta | 3,5 | 25 s |
| Fuciliere | 6,9 | 14,5 s |
| Squadra di 4 fucilieri | 28 | — |
| **Coassiale del carro** | **186** (98 contando il raffreddamento) | **1 s** |

La coassiale ha colpi infiniti, tira a 46 m (un fucile a 22) e vale 6,7 squadre di fucilieri. Si scalda dopo
3,2 secondi e torna in 2,8. Finché è così, il modo giusto di giocare è avanzare col tasto destro premuto, e ordini,
ripari e mestieri sono decorazione. È il rischio numero uno perché tocca insieme i problemi 4 e 6 del 9 dicembre.

**2. Tre razzi distruggono il mezzo di partenza; lo scafo pesante di fronte è quasi immune.**

| Arma dell'Orda | Colpi per distruggere APC / Leggero / Pesante, di fronte |
|---|---|
| Lanciarazzi (233 danni, buca 120 mm) | 3 / 3 / 58 |
| Cannone del carro rottame (170, buca 75 mm) | 3 / 4 / 118 |
| Cannone del Capo (283, buca 90 mm) | 2 / 3 / 71 |

Un razziere tira ogni 6 secondi: dal primo razzo alla fine ne passano 12. Visto oggi in campagna: tre razzi a 20,
20 e 4 metri, carro perso. L'APC ha 30 mm di fronte: lo buca tutto ciò che non è un fucile. Il Pesante ne ha 160:
di fronte non lo buca niente di ciò che l'Orda porta di solito. La scelta dello scafo passa da «un errore e sei
morto» a «di fronte sei intoccabile», senza vie di mezzo. E i fucili fanno 1 punto a colpo: contro il carro la
fanteria nemica o ha un razzo o non esiste.

**3. L'economia non lascia costruire niente.**

- Entrate (stima): 80-190 rottami a settore; 640-1500 in una corsa di 8 settori.
- Uscite: riparare mezzo APC 175; un livello di un sistema 50/100/150 (tutti e 9 al massimo: 2700); un sistema
  speciale 170-230; il 75 mm 280, il 105 mm 460, il railgun 650; un colpo 7 (riempire il 75: 210); una recluta 20.
- Un predone abbattuto vale 1 rottame. Un razzo che buca l'APC toglie circa 300 punti, cioè 150 rottami di
  riparazione: quanto 150 predoni.

Risultato: quasi tutto va in riparazioni e colpi. L'arma nuova, il momento più bello di un roguelite, è fuori
portata per gran parte della corsa. E i costi uguali per ogni sistema tolgono la scelta «dove spendo».

**4. Il tempo: orologio, furtività e avvistamento non stanno insieme.**

- Orda a 7 minuti, poi 4 cacciatori ogni 45 secondi, uno in più a ogni ondata.
- Andatura furtiva 0,3 m/s, lenta 1,4 m/s (misurato: corsa `--squad`).
- Contatore d'avvistamento: da 12 a 100 in 1,4 secondi (misurato: corsa `--ai`).
- Le ondate entrano dal bordo sulla strada: chi resta vicino all'ingresso se le trova a pochi metri (visto nella
  corsa di prova: 18 m).

**5. Gli scontri tra fanti sono lunghi e piatti; i nostri partono sotto.**

- Dietro un riparo pesante il tempo per abbattere un uomo triplica: fuciliere 41 s, recluta 73 s. Due gruppi al
  riparo si sparano per oltre un minuto senza esito, finché arriva il carro.
- Una recluta (3,5 danni al secondo) vale meno di un predone comune (4,7). Quattro reclute pareggiano tre predoni.
- Il cannoncino dell'APC ha 60 colpi a raffiche da 3: 20 raffiche in tutto, divise in quattro tipi (12 a
  frammentazione, cioè 4 raffiche contro la fanteria). L'arma principale del mezzo di partenza conta poco.

**In coda, da non dimenticare:** il Capo ha 3000 punti e 220 mm di fronte, 120 di fianco. Il 75 mm buca 110: lo
perfora solo da dietro. Il collaudo del 10 dicembre misurò 26 punti a colpo di fronte. Chi arriva in fondo con
l'arma sbagliata non può vincere, e l'economia non gli ha lasciato comprare quella giusta.

---

## Le 10 cose da fare per prime

In ordine di effetto sul divertimento. Per ognuna: lavoro stimato, modello e impegno consigliati.

| # | Cosa | Perché prima | Lavoro | Modello · impegno |
|---|---|---|---|---|
| 1 | **Giocare tu una corsa intera, dal titolo alla fine, e fermare i sistemi nuovi finché non è fatto.** In parallelo rimettere in piedi `--mission` come prova che uno scontro avviene | Il resto di questa lista è ipotesi finché non lo provi tu | 1-2 ore tue; mezza sessione per la prova | Sonnet 5.5 · medio |
| 2 | **Portare la campagna sulle mappe a moduli** (missione, campi, uscita, officina sui 12 impianti) | È il lavoro già fatto e approvato che oggi il giocatore non vede | 2-3 sessioni | Opus 5.5 · alto |
| 3 | **Decidere il rapporto tra carro e squadre**, poi tarare coassiale e fanti: o la coassiale costa (calore vero, gittata corta) o i fanti salgono | Senza questo metà del gioco è decorazione | 1 sessione di decisione con te, 1 di numeri | Fable 5.2 · alto per la proposta, Sonnet 5.5 · medio per i valori |
| 4 | **Costruire il banco di prova del tiro**: scenari fissi, tabella di tempi e percentuali a ogni modifica | Serve al punto 3 e a ogni taratura dopo; evita di tarare a occhio | 1 sessione | Sonnet 5.5 · alto |
| 5 | **Togliere le trappole**: mezzi che non arrivano (via dalla vendita, o farli scendere), fine partita coperta, suggerimenti coi tasti vecchi, radio che taglia i consigli, traguardo impossibile, parole di sviluppo nei testi | Costano poco e sono ciò che fa dire «è rotto» nei primi dieci minuti | mezza sessione | Sonnet 5.5 · medio |
| 6 | **Il primo quarto d'ora guidato**: 6-8 passi (muovi, mira, spara, pausa, ordina, riparo, uscita), obiettivo grande, freccia verso l'uscita, schermata dei tasti in pausa | Nessun estraneo arriva al secondo settore senza | 1 sessione | Sonnet 5.5 · alto |
| 7 | **Sfoltire lo schermo in combattimento**: coni spenti di base (solo chi ci sta notando), un segno per squadra sul campo, una scheda banda alla volta, obiettivo fuori dall'angolo della radio; aggiungere barra di morale e soppressione e la direzione del colpo subito | Meno segni, e quelli che spiegano l'esito | 1 sessione, dopo una tua scelta sui disegni | Opus 5.5 · alto |
| 8 | **Economia**: entrate per settore, costi per sistema, prezzo di riparazioni e colpi, in modo che entro il terzo settore si compri qualcosa che cambia il modo di giocare | È la ricompensa del roguelite | 1 sessione di proposta, poi i valori | Fable 5.2 · alto, poi Sonnet 5.5 · basso |
| 9 | **Le tre abilità degli scafi**, e i tre scafi aperti per la prova | Problema 6 del 9 dicembre; lavoro contenuto | 1 sessione | Sonnet 5.5 · alto |
| 10 | **Sonoro minimo**: motore e cingoli, colpo subito, tre o quattro voci radio, un tappeto musicale; volume nelle impostazioni | Grande effetto sulla sensazione; i suoni li devi scegliere o fornire tu | 1 sessione più i suoni | Sonnet 5.5 · medio |

Subito dopo: tempo e furtività (orologio a 12-15 minuti come da design, andature, contatore: il P12 mai fatto), le
abilità dei mestieri mancanti, la schermata di vittoria, i lotti più vari e le colline a terrazze già in sospeso.

**Cosa sconsiglio di fare adesso:** altri sistemi, altri biomi, altri disegni dell'interfaccia. Il gioco ha più
sistemi di quanti ne riesca a far sentire.

---

## Cosa non ho potuto verificare

- La sensazione di guida e di tiro e il ritmo di una partita vera: non ho giocato a mano.
- La durata reale di un settore e di una corsa: i 7 minuti dell'Orda e i tempi di attraversamento sono valori e
  stime, non cronometri.
- Il titolo di oggi (foto del 13 dicembre) e la battaglia finale (solo codice).
- I punti segnati «dal codice, non visto»: riavvio a fine partita, ripresa del salvataggio.
- I confronti con altri giochi sono a memoria.
- Tutto è stato misurato su una sola macchina (Ryzen 7 5800X, GTX 1080 Ti) a 1280×720.

## Prove

In `production/qa/evidence/revisione-2026-12-17/`:

- `misure-bilanciamento.md`: tempi per uccidere, tenuta del carro, economia, calcolati dai valori.
- `misure-corse.md`: tempi di fotogramma, esito di ogni corsa, registro della sandbox e dell'IA.
- `hud/`: interfaccia, minimappa, scheda del carro, officina, caserma, riparazioni, pausa.
- `campaign/`: carta della regione, caserma, primo settore.
- `campagna-settore/`: l'ondata dell'Orda in un settore vero, la fine partita, `corsa.txt`.
- `sandbox-attivi/`: lo scontro del giocatore automatico.
- `mission/`: la corsa che finisce senza sparare.
- `sight/`, `ai/`, `squad/`, `aids/`, `fx/`: mirino, percezione, andature e ordini, aiuti, effetti.
- `moduli-verde/`, `moduli-deserto/`, `moduli-montagna/`, `moduli-citta/`: le mappe a moduli con l'interfaccia.
