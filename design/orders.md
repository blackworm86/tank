# Schema degli ordini (versione 1, 6 dicembre 2026)

Questa è la bozza che il direttore e il coordinatore costruiscono una domanda alla volta. Ogni ordine sta in una
tabella di dati (`config/orders.toml`, letta da `src/systems/order_table.rs`; un solo `orders::give` applica ogni ordine), non nel codice: per aggiungere un ordine si aggiunge una riga.
Le righe segnate **[?]** aspettano una decisione.

Questa bozza parte da quello che il gioco fa oggi. L'inventario del 6 dicembre ha trovato:
- 17 ordini, due versioni di «Fermi», tasti diversi da quelli del brief;
- un menu che si apre tenendo premuto il tasto destro;
- ordini accettati solo in pausa tattica o tenendo F (radio).

## 1. La grammatica

Ogni ordine si dà in quattro passi:

1. **Chi:** le squadre scelte, con il click sinistro, il riquadro oppure i tasti 1-9. Le squadre fuori dal raggio
   radio non ricevono l'ordine, tranne esploratori e cecchini, che hanno la loro radio.
2. **Il gesto:**
   - **click:** un punto o un bersaglio;
   - **clicca-trascina-rilascia:** un punto più una direzione, che diventa un settore;
   - **tieni premuto:** il menu delle alternative;
   - **Shift:** l'ordine si mette in coda invece di sostituire quello in corso.
3. **Cosa c'è sotto il cursore:** nemico, edificio, carro, trasporto, posto di scorta, compagno o terreno, in
   quest'ordine di precedenza.
4. **L'ordine:** viene dal gesto e dal bersaglio (tabella 2). Il ruolo della squadra può dare un ordine speciale in
   più (tabella 3).

Regole fisse:
- **Un ordine nuovo cancella il vecchio:** compito, coda, settore, percorso, ricognizione e «seguimi». Fa eccezione
  solo lo Shift.
- **Il cursore mostra l'ordine prima del click:** icona e nome.
- **Gli ordini si confermano a voce e con un segno a terra:** un punto, una freccia o un settore, che resta finché
  l'ordine è attivo.

## 2. Ordini base (tutte le squadre)

| Bersaglio sotto il cursore | Click | Clicca-trascina-rilascia | Tieni premuto (menu) |
|---|---|---|---|
| Terreno | **Muovi al riparo** | **Muovi e guarda**: tiene il settore verso il trascinamento | Muovi senza sparare, Assalta, Imboscata |
| Nemico | **Attacca** | — | Sopprimi, Attacca senza inseguire [?] |
| Edificio libero o nostro | **Entra e presidia** | Entra e guarda il lato verso il trascinamento | Esci |
| Edificio nemico | **Assalta l'edificio** | — | Assedia: circonda e sopprimi [?] |
| Carro comandante | **Seguimi** (in formazione) | — | Sali sul carro, Ripiega sul carro |
| Trasporto | **Sali** | — | Scendi |
| Posto di scorta | **Prendi questo posto** | — | — |
| Compagno | **Scorta questa squadra** | — | — |

Ordini senza bersaglio, con un tasto:
- **Z** Fermi qui (ce n'è uno solo);
- **G** Segui il carro, cioè torna in formazione;
- **R** Imboscata sul posto;
- **C** Al riparo sul posto;
- **B** Sali o scendi;
- **E** Speciale del ruolo;
- **X** Postura (prudente, normale, aggressiva);
- **V** Piano: gli ordini aspettano e partono insieme.

Gli ordini valgono solo in pausa tattica (Spazio) o tenendo premuto F (radio). Il click sinistro sceglie, il
destro ordina.

## 3. Ordini del ruolo

L'ordine speciale entra nel menu contestuale (destro tenuto; per ora senza tasto: dal 12 dicembre E gira la vista anche in pausa, il tasto dello speciale si deciderà poi; uno speciale a settore non trascinato guarda dalla squadra verso il punto) quando nella squadra scelta c'è
quel ruolo.

| Ruolo | Ordine speciale | Gesto | Effetto |
|---|---|---|---|
| Fucilieri (liv. 2) | *Flashbang* (equipaggiamento, nessun comando) | — | nell'assalto a un edificio tenuto dal nemico lanciano da sé le granate stordenti dalla porta, poi irrompono; la riga «Assalta l'edificio» dice quanti flashbang restano. Sotto il livello 2 il menu mostra solo la riga grigia «Liv.2 · Flashbang» (design/soldati.md §5) |
| Fucilieri (liv. 3) | *Granate* (equipaggiamento, nessun comando) | — | nello stesso assalto ogni fuciliere di livello 3 lancia da sé una granata dentro, sui nemici: li ferisce e danneggia l'edificio; la riga dice «(flashbang 2, granate 3)». Prima del livello 3, la riga grigia «Liv.3 · Granate» |
| Geniere (liv. 3) | *Cariche cave* (equipaggiamento, nessun comando) | — | la sua carica da demolizione diventa da sé una carica cava: varco più grande, danno anticarro ai mezzi vicini; la riga dice «Carica da demolizione (cava)». Prima del livello 3, la riga grigia «Liv.3 · Cariche cave» |
| Mitragliere | **Sopprimi settore** | clicca-trascina-rilascia | fuoco di soppressione su un ventaglio, finché non cambia ordine |
| Cecchino | **Copri settore** | clicca-trascina-rilascia | sceglie un posto alto e tira solo nel settore [?] |
| Esploratore | **Ricognizione** | click su un punto | va avanti in silenzio, rivela e torna [?] |
| Medico | **Cura qui** | click su un ferito o su un punto | cura chi è lì, poi resta al riparo vicino |
| Medico (liv. 2) | **Stimolanti** | click dove sta la squadra | per qualche secondo la squadra ignora la soppressione, poi il morale cala un po'; il medico li ridà dopo un minuto (design/soldati.md §5) |
| Anticarro | **Agguato ai mezzi** | clicca-trascina-rilascia | si apposta e tira solo sui mezzi che entrano nel settore |
| Anticarro | **Mine** | click sul terreno | va al punto e posa un campo minato nascosto di 10 m di raggio, contro mezzi e fanteria, poi torna; data alla squadra, la eseguono i suoi controcarro (design/soldati.md §5) |
| Cecchino | **Colpo antimateriale** (dalla sua carta) | click su un mezzo nemico | si avvicina finché vede il mezzo a tiro, un colpo che rallenta del 50% per 10 s un mezzo non corazzato, poi torna; data alla squadra, la eseguono i suoi cecchini; il menu non ha questa riga (design/soldati.md §5) |
| Anticarro | **RPG sul mezzo** (solo dalla sua carta) | click su un mezzo nemico | agisce solo lui: si avvicina finché vede il mezzo a tiro, tira un razzo e torna dalla squadra; il menu non ha questa riga. Il razzo che tira da sé al mezzo più vicino resta (design/soldati.md §5, «Un uomo solo») |

## 4. Il settore (clicca-trascina-rilascia)

- **Dove:** il punto in cui si preme è dove va la squadra.
- **Direzione:** la direzione del trascinamento è l'asse del settore.
- **Ampiezza e profondità:** dal ruolo, nei dati. Proposta: fucilieri 90°, mitragliere 45°, cecchino 30° e
  profondità lunga.
- **Sul terreno:** il settore si disegna a terra come un ventaglio, visibile mentre si trascina e finché l'ordine è
  attivo.

## 5. Tasti

Decisi il 6 dicembre (vedi il punto 7.4). Nessun tasto attacca: «attacca» si dà con il mouse, su un bersaglio.

| Tasto | Ordine |
|---|---|
| F (tieni premuto) | radio: ordini senza pausa |
| Spazio | pausa tattica |
| G | segui il carro, in formazione |
| Z | fermi qui |
| R | imboscata |
| C | al riparo |
| B | sali o scendi |
| — | speciale del ruolo: solo dal menu contestuale, tasto da decidere |
| X | postura |
| V | piano |
| 1-9, Alt+1-9, Shift | scegli la squadra, riforma, coda |

## 6. Mezzi di supporto

Trasporti e tecniche si scelgono come le squadre: click sinistro, riquadro o numero. Ordini:
- muovi;
- muovi e guarda (settore);
- attacca;
- segui il carro;
- fermi.

Click destro su un mezzo nostro con una squadra scelta: **sali**. Chi è a bordo segue il mezzo.

## 7. Decisioni

1. ~~Ordini in tempo reale o solo in pausa o con F?~~ **Deciso (6 dicembre):** gli ordini si danno solo in pausa
   tattica (Spazio) o tenendo premuto F (radio), come oggi. Fuori da lì il giocatore guida il carro.
2. ~~Click sinistro o destro?~~ **Deciso (6 dicembre):** il sinistro sceglie le squadre, il destro dà l'ordine:
   click, trascina o tieni premuto.
3. ~~Ruoli e ordini speciali~~ **Deciso (6 dicembre):** sei ruoli con un ordine speciale ciascuno:
   - fucilieri, flashbang;
   - mitragliere, sopprimi settore;
   - cecchino, copri settore;
   - esploratore, ricognizione;
   - medico, cura qui;
   - anticarro, agguato ai mezzi.

   I dettagli degli effetti in tabella 3 restano da rifinire in gioco.
4. ~~Tasti~~ **Deciso (6 dicembre):** quelli del brief, cioè G segui, Z fermi, R imboscata, C riparo, F attacca,
   B sali. **Correzione del direttore:** «attacca» si dà solo con il mouse, su un bersaglio, quindi **F resta la
   radio** (tenuto premuto). Gli altri tasti:
   - speciale del ruolo: dal 12 dicembre solo dal menu contestuale, tasto da decidere (E gira la vista);
   - X postura;
   - V piano;
   - B sali o scendi, secondo che la squadra sia a terra o a bordo;
   - U si libera.

   Tabella completa: G segui, Z fermi, R imboscata, C riparo, B sali o scendi, X postura, V piano,
   F radio, Spazio pausa tattica, 1-9 squadre, Alt+1-9 riforma, Shift coda.
5. ~~Mezzi di supporto~~ **Deciso (6 dicembre):** trasporti e tecniche si scelgono e si ordinano come una squadra.
   Possono muovere, attaccare, tenere un settore e seguire il carro, e chi è a bordo va con loro. Non hanno ordini
   da fanteria: niente entra o assalta un edificio, niente imboscata a piedi.

Restano da provare in gioco, e non bloccano il lavoro:
- «Attacca senza inseguire» e «Assedia»;
- i dettagli del cecchino e dell'esploratore;
- le ampiezze dei settori.
