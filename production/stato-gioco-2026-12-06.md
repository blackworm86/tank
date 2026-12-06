# Stato del gioco, 6 dicembre 2026

Questo rapporto risponde alla partita di prova del direttore sulla build release di tank/main. Le cause vengono dalla
lettura del codice Rust e del prototipo JS al commit 35266ce. Ogni causa ha il file e la riga.

## In breve

Il porting ha portato quasi tutti i sistemi del JS, ma non li ha cuciti insieme come nel JS:
- non ci sono stati di gioco;
- il negozio non è agganciato all'uscita dal settore;
- alcuni valori sono scritti nei dati ma nessuno li legge, per esempio rottami dei mezzi, guardia del campo e
  distanza fra i nemici.

Intanto tre sessioni hanno aggiunto sistemi nuovi (mappe v3, nebbia, ordini) e nessuno ha giocato la build vera. Il
risultato passa 800 test ma gioca peggio del JS.

## Gli otto problemi

### 1. Segni incomprensibili a schermo

Sono quasi tutti cerchi e linee di debug, disegnati sempre e anche sopra il titolo. Il JS li teneva sulla minimappa.

| Segno | Dove nasce | Nel JS |
|---|---|---|
| anelli e paletti dei gruppi neutrali, anelli dorati dei lavori, anelli rossi dei campi | `campaign/encounters.rs:697-728` | solo minimappa |
| anello di 6 m per ogni indizio «?» | `campaign/intel.rs:244-250` | solo minimappa |
| triangoli, rombi e croci di intel | `intel.rs:671-695` | minimappa (le mine anche a terra) |
| anelli di cattura su tutti i campi | `campaign/sector.rs:892-916` | solo vicino al campo che stai prendendo |
| anello e palo delle piste, anello blu della ricognizione | `trails.rs:350`, `recon.rs:266` | minimappa |
| barre di soppressione sopra i predoni | `ai_view.rs:135-146` | solo con F3 |
| segno a terra dell'ordine di ogni squadra, sempre | `squad_view.rs:998-1005` (nuovo, schema ordini) | non c'era |
| anello radio tratteggiato anche sul titolo | `aids.rs:982-1015` | nascosto sul titolo |

**Correzione:** si tolgono dal 3D, o si spostano sulla minimappa, i segni che nel JS stavano lì. Gli ordini mostrano il
segno solo per la squadra scelta. Nessun segno sul titolo né sui menu.

### 2. Rottami quasi nulli, nessun veicolo nemico nel primo settore

- **Rottami di un mezzo distrutto:** un mezzo della Horde distrutto vale **1** rottame, come un fante.
  `campaign/mod.rs:611` paga tutto come fanteria. `scrap_vehicle` = 8 non viene mai pagato, e il mezzo non lascia
  munizioni né bottino. Nel JS c'era un raccoglibile da 8 rottami, più 3 colpi e il bottino (`combat.js:66-70`).
- **Grado dei campi:** ogni campo prende il grado del settore (`sector.rs:387, 428`). Nel JS il grado saliva con
  l'indice del campo (`world.js:254`), quindi già il secondo campo del settore 1 aveva moto o buggy.
- **Pattuglie:** sono tutte di fanteria (`mission.rs:194-217`). Nel JS ogni pattuglia tirava il suo tipo: moto, cani,
  folla, assalto, carro dei predoni, tecnica (`enemies.js:197-209`).
- **Banda in più:** `[[mission.band]]` aggiunge 5 uomini che il JS non aveva (`game.toml:1307`).

### 3. Mappe senza ripari

- Con la fase 8 delle mappe, le rovine isolate finiscono nei lotti vicino alle strade (`lots_on`, `kit.rs:1689`). In
  campo aperto spariscono. Nel JS stavano ovunque fuori strada, a 18 m dai siti.
- Il 22% delle celle dei muri è rotto a 0,75 m, sotto `cover_min_m` = 1 m, quindi non copre.
- Né il Rust né il JS spargono in campo aperto sacchi, muretti o staccionate. Nel JS però le rovine sparse facevano
  da riparo.

**Correzione:**
- le rovine isolate tornano in campo aperto come nel JS;
- i muri rotti restano almeno a 1 m;
- si aggiungono gruppi di ripari in campo aperto (muretti, staccionate, sacchi, relitti), con un numero per mappa nei
  dati.

### 4. Geografia caotica e difficile da leggere

Le mappe v3 (fasi 0-10) hanno corretto i difetti uno per uno: ponti, rive, conche, strade. Nessuno però ha guardato la
leggibilità d'insieme in partita. Il lavoro sulle mappe è fermo per decisione del direttore. Va ripreso solo con un
criterio di leggibilità deciso insieme, e provato giocando.

### 5. Menu fra le missioni incompleto

- **Cosa c'è già:** tutta la logica del Mezzo, cioè armi, colpi, sistemi, montaggio e livelli. Sta in
  `systems/loadout.rs:556-644` e `presentation/workshop.rs`, ma si apre solo con **O durante la partita**.
- **Cosa manca:** all'uscita dal settore il gioco va dritto alla mappa della campagna (`campaign/mod.rs:790`). Manca
  l'officina da campo che il JS apriva in `leaveSector()` (`campaign.js:306-312`), con tre schede: Mezzo, Caserma,
  Riparazioni.
- **Schermata di viaggio:** ha solo Caserma e Riparazioni (`campaign/field.rs`).

**Correzione:** l'officina si apre all'uscita dal settore come nel JS, sul carico che la run porta con sé.

### 6. Nessun suggerimento dei tasti

- **Cosa c'è:** il pannello F1 esiste, ma lo indica solo una scritta di 11 px in basso a destra.
- **Cosa è sbagliato nel pannello:** mostra «O officina», che nel JS non c'era, e il tasto di sviluppo F3. Mancano
  invece righe che il JS aveva.
- **Cosa manca del tutto:**
  - la schermata di pausa «P o Esc per riprendere»;
  - i tasti scritti sui pulsanti;
  - un indizio alla prima partita.

### 7. Nei menu la battaglia continua e il mouse sparisce

- **Nessuno stato di gioco:** non esistono stati di gioco. La pausa è sparsa in circa 20 punti.
- **Titolo:** il settore dietro il titolo è già vivo. `close()` riavvia il tempo anche quando passa alla schermata di
  viaggio (`title.rs:182`). Spazio, K, G e O funzionano anche sul titolo.
- **Viaggio:** una run ripresa da un salvataggio costruisce il settore vivo e non lo mette mai in pausa. I colpi che
  senti sono la simulazione che gira davvero.
- **Cursore:** `reticle::hide_pointer` (`reticle.rs:186`) nasconde il puntatore guardando solo `Screen::Play`, non la
  schermata della campagna. Il puntatore del gioco sta sotto il pannello. Con K torna perché si apre un'altra
  schermata.
- **Nel JS:** la battaglia avanzava solo nella scena `play`. In tutte le altre scene il gioco disegnava il suo
  puntatore.

**Correzione:**
- veri stati di gioco: titolo, viaggio, officina, partita, pausa;
- la simulazione e i suoni della battaglia girano solo in partita;
- il cursore è visibile in ogni menu.

### 8. Nemici in massa, senza ripari, ammassati, che vedono prima

- **Vista:** i nemici vedono a 32 m tutto intorno, appena ingaggiati. I nostri soldati vedono per la nebbia solo se
  stanno entro 28 m dal carro (`interface.rs:436`). Fuori da quel cerchio un nostro uomo è visto senza vedere. La
  regola è la stessa del JS, ma ora le squadre si allargano di più. In più la linea di vista dei nemici e quella della
  nebbia usano due misure diverse del terreno (`combat.rs:477` contro `fog.rs:221`).
- **Movimento:** nel JS ogni predone si muoveva da riparo a riparo con un punteggio: +10 riparo pesante, −7 terreno
  aperto, −9 a meno di 1,4 m da un compagno (`tactics.js:31-53`). Nel Rust il predone va dritto alla distanza di tiro
  e cerca riparo solo quando è fermo o soppresso (`combat.rs:1234-1245`).
- **Campi:**
  - la guardia del campo (`guard_counter` 26 m) non è letta, quindi il campo esce tutto;
  - nel Rust i predoni del campo nascono ammucchiati al centro, nel JS stavano sparsi sui posti del campo.
- **Udito:** i predoni sentono il carro misurando a qualunque uomo della banda, ogni passo. Nel JS si misurava da un
  rappresentante, al massimo ogni 0,5 s. Un colpo che ferisce qualcuno ingaggia l'intera banda.

**Correzione:**
- il movimento a punteggio del JS, con la distanza fra compagni;
- la guardia del campo;
- i predoni sparsi sui posti del campo;
- l'udito come nel JS;
- la stessa misura del terreno per la vista dei nemici e per la nebbia.

## Ordine di lavoro proposto

Una correzione alla volta. Ognuna si chiude avviando la build e provando quel punto, con una sola foto.

1. **Stati di gioco:** menu fermi, niente suoni dietro, cursore visibile (problema 7).
2. **Interfaccia pulita:** via i segni di debug, pannello dei tasti e pausa come nel JS (problemi 1 e 6).
3. **Officina all'uscita del settore** (problema 5).
4. **Rottami dei mezzi, grado dei campi e pattuglie con mezzi** (problema 2).
5. **IA nemica come nel JS** (problema 8).
6. **Ripari in campo aperto** (problema 3).
7. **Leggibilità della geografia,** da decidere col direttore (problema 4).

Lo schema degli ordini continua a parte, come ha deciso il direttore.
