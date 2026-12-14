# Percezione, informazione e comando

**Stato:** approvato dal direttore il 2026-12-14. I valori sono di partenza, da tarare giocando (passo P12).
**Sostituisce:** la decisione D2 di `design/enemy-ai.md` §13 (cono 140°/360°). **Precisa:** le decisioni 2, 3 e 4 di
`design/nemici.md`. **Costruisce su:** i passi A1-A4 e A7 già fatti (`src/systems/ai.rs`, `src/systems/combat.rs`).
I riferimenti a file e righe valgono al commit `451a8c5`.

Questo documento ridefinisce, per i due lati, che cosa si vede, come si viene visti, come l'informazione passa di
mano e chi comanda con quella informazione. Solo alla fine arriva il comandante dell'Orda, che ne è il consumatore.

---

## 1. Principi

1. **L'informazione è una risorsa.** Nessuno sa una cosa se non l'ha vista, sentita o ricevuta da qualcuno.
2. **Il giocatore è in inferiorità numerica: la sua forza è sapere di più.** Vede subito tutto ciò che vedono il
   carro, i soldati e i mezzi in contatto radio. L'Orda ha il numero, ma vede per gradi e deve riferire.
3. **Stesse regole dove conta il combattimento** (balistica, soppressione, morale, coni di vista), **regole diverse
   dove conta l'informazione** (contatore d'avvistamento e catena dei rapporti valgono solo per l'Orda). È
   un'eccezione dichiarata alla decisione 3 di `design/nemici.md`.
4. **Il giocatore deve sempre poter leggere la situazione**: chi lo sta notando e da dove, dove guarda chi ha visto,
   che cosa sa il nemico, che cosa ha ordinato. Una sorpresa deve lasciare il tempo di reagire.
5. **Niente onniscienza.** Ogni decisione dell'Orda si deve poter ricondurre a un contatto sulla sua lavagna.

### Decisioni del direttore (2026-12-13 e 14)

| # | Decisione |
|---|---|
| P1 | In combattimento il cono è **180°** verso la minaccia; alle spalle si sente soltanto |
| P2 | Coni per stato: marcia 120°, ricerca 180° con scansione, riposo 360° lento. Valori di partenza, da provare |
| P3 | Il contatore d'avvistamento graduale vale **solo per i predoni**. I nostri vedono subito |
| P4 | Sopra la squadra notata c'è un occhio con barra; la **direzione dello sguardo si vede sempre**, anche se il predone non è visto |
| P5 | Quattro andature, scelte **con l'ordine di movimento**, separate dalla regola di fuoco (tasto X) |
| P6 | **Tutti i predoni visti** mostrano stato e cono; un pulsante e un tasto rapido accendono e spengono i coni |
| P7 | **Solo alcune bande hanno la radio**; le altre gridano o mandano una staffetta |
| P8 | Le intercettazioni arrivano **sempre dalla radio del carro**, entro la sua portata; migliorano potenziandola |
| P9 | Il comandante dell'Orda parla da un **posto radio distruggibile** sulla mappa |
| P10 | Un predone fermo dentro un riparo che nasconde si vede **solo da vicino** |

---

## 2. Vedere

### 2.1 I coni per stato

Valgono per i predoni e per i nostri soldati. Il cono decide **chi** si avvista (uomini e mezzi), non il terreno: la
nebbia sul terreno resta a 360° attorno a ogni nostro occhio, com'è oggi (`Fog::look`), per non far lampeggiare la
mappa a ogni passo.

| Stato | Cono | Dove guarda |
|---|---|---|
| **Marcia** (si muove, nessun contatto) | 120° | la direzione di marcia |
| **Riposo o posto** (fermo, nessun contatto) | 120° che ruota: un giro in 20 s | tutto attorno, a turno |
| **Sospetto o ricerca** | 180°, la testa oscilla di ±60° in 8 s | verso il punto sospetto |
| **Combattimento** | 180° | verso il contatto della banda, o il bersaglio |
| **Ripiegamento** | 120° | la direzione di fuga |
| **Agguato in attesa** | 180° | la strettoia che sorveglia (`AmbushPost::face`) |
| **Carro e mezzi** (i due lati) | 360° | l'equipaggio guarda tutto attorno |

- La scansione è deterministica: ogni uomo ha una fase diversa (il suo indice nella squadra), così due uomini fermi
  non guardano mai dalla stessa parte.
- Entro `touch_m` (4 m) chiunque è avvistato in ogni direzione, se c'è linea di vista.
- Cambia rispetto a oggi: l'agguato «guarda da ogni parte» (`combat.rs:1401`), e una banda in combattimento, in
  ricerca o in ripiegamento vede a 360° (`BandState::all_round`, `ai.rs:364`).

Per i nostri soldati lo stato si ricava così: in movimento è marcia; fermo senza aver sparato o subito colpi da
`fight_s` (5 s, `Battle::fighting`) è riposo; altrimenti è combattimento, rivolto al bersaglio. Un ordine con un
settore (*Presidia*, *Sorveglianza* del cecchino) fissa il cono sul settore e ne prende l'ampiezza, al massimo 180°.

### 2.2 Portata, alture, polvere

Restano i valori di oggi; cambia solo che tutti sono letti dai dati.

| Occhio | Portata | Dove sta oggi |
|---|---|---|
| Predone a piedi | 32 m, +2 m per grado | `ai.sight_m` |
| Cecchino predone | 55 m | `ai_sniper_sight`, **non collegato** |
| Equipaggio di un mezzo predone | 38 m | `ai_veh_sight`, **non collegato** |
| Nostro soldato, esploratore, cecchino, carro | come nella nebbia | `FogCfg::sight`, `scout_sight`, `sniper_sight`, `tank_sight` |

- **Alture:** +3 % di portata per metro di dislivello, al massimo +50 % (`high_sight_per_m`, `high_sight_max`),
  uguale per i due lati.
- **Tempesta di sabbia:** la portata di tutti scende a 0,32 (`Battle::sight_k`), e il contatore si riempie alla metà.
- **Fumo:** blocca la vista (`Fog::smokes`).
- **Polvere del carro in corsa su terreno secco:** si vede da 90 m come un rumore, con errore di 15 m (`hear_dust_m`).

### 2.3 I ripari che nascondono

Un **velo** è un riparo che nasconde senza fermare i colpi: cespuglio, siepe bassa, grano alto, e la finestra per chi
sta dentro un edificio. Nel codice i veli esistono già (`NavGrid::veil_at`, `Fog::veils`, `veil_see_m`).

- **Un nostro uomo dentro un velo** riempie il contatore dei predoni a 0,3 (§3.2).
- **Un predone dentro un velo, fermo da almeno 2 s e che non ha sparato da 3 s** (decisione P10) è visto dai nostri
  solo entro `hide_see_k` × portata:

| Chi guarda | `hide_see_k` | Con portata 34 m |
|---|---|---|
| Soldato, carro, mezzo | 0,33 | 11 m |
| Esploratore | 0,66 | 22 m |
| Esploratore con visore termico | 1,0 | tutta la portata |

- Se il predone si muove o spara, è visto come chiunque.
- Questa regola prende il posto di `ambush_seen_m` e di `Squad::lurk_m`, che oggi valgono solo per le bande in
  agguato (`combat.rs:1356`, `interface.rs:584`): diventa una regola dell'uomo, non della banda.

### 2.4 Sentire

Quello che è fuori dal cono si sente. Un rumore dà un punto con un errore: è un sospetto, mai un contatto.

| Rumore | Si sente a | Errore | Oggi |
|---|---|---|---|
| Cannone | 90 m | 12 m | c'è |
| Mitragliatrice | 55 m | 8 m | c'è |
| Motore del carro veloce | 35 m | 6 m | c'è |
| Fucile | 40 m | 8 m | **nuovo** |
| Passi, secondo l'andatura (§4) | 25, 12, 6 o 2 m | 4 m | **nuovo** |
| Grido d'allarme di una banda | 25 m | 0 (chi sente sa dov'è la banda) | **nuovo** |

Per il giocatore: un predone che spara fuori dalla vista dei nostri, ma entro l'udito di uno di loro, lascia sulla
mappa un segno sonoro (un `?` con il suo cerchio d'errore), con lo stesso meccanismo delle voci di
`campaign/intel.rs` (`Intel::hints`).

---

## 3. Essere visti: il contatore d'avvistamento

Vale solo per l'Orda che guarda i nostri (decisione P3).

### 3.1 Il modello

Ogni banda tiene un contatore **M da 0 a 100 per ogni bersaglio**: ciascuna squadra nostra, il carro, ciascun mezzo
nostro. I bersagli sono al massimo una decina, quindi il costo è trascurabile.

- Quando un predone pensa (`Battle::think_one`, ogni 0,35-0,5 s) e ha un bersaglio nel cono, entro la portata e in
  linea di vista, calcola una **velocità di riempimento** `r` in punti al secondo. Della squadra conta l'uomo più
  visibile. La banda tiene la `r` più alta tra i suoi uomini: sei uomini non vedono sei volte più in fretta.
- A ogni passo della simulazione: se la `r` è fresca (ha meno di 0,6 s), `M += r × dt`; altrimenti, dopo `hold_s`
  (1 s) senza nessuno che guardi, `M −= decay × dt`.
- **M ≥ 35: sospetto.** La banda passa a *Sospettosa* con un punto sbagliato di `sus_err_m` (6 m) e manda 1-2 uomini
  a guardare, come oggi.
- **M = 100: visto.** Contatto vero, la banda passa a *Ingaggio*. Finché qualcuno guarda, M resta 100; poi valgono
  `lose_s` e `search_s` di oggi.

### 3.2 La formula

```
r = (100 / notice_base_s) × k_dist × k_andatura × k_riparo × k_luce × k_bersaglio × k_allerta
se r < min_rate: r = 0      (troppo poco per distinguerlo)
```

| Fattore | Valore di partenza |
|---|---|
| `notice_base_s` | 6 s: un uomo che cammina allo scoperto al bordo della portata |
| `k_dist` | da 1 al bordo della portata a `near_k` = 6 a distanza zero, lineare. A metà portata 3,5 |
| `k_andatura` in movimento | corsa 2,0; passo 1,0; avanzata lenta 0,5; furtiva 0,25 |
| `k_andatura` da fermo | corsa e passo 0,6; avanzata lenta 0,3; furtiva 0,12 |
| `k_andatura` di carro e mezzi | oltre il passo della fanteria 2,0; al passo 1,0; fermo 0,6 |
| `k_riparo` | scoperto 1,0; riparo leggero 0,7; riparo pesante 0,5; dentro un velo 0,3 (vale il più basso) |
| `k_luce` | 1,0; in tempesta 0,5 |
| `k_bersaglio` | uomo 1,0; esploratore 0,5; cecchino fermo 0,25, in movimento 0,75; mezzo 3,0; carro 4,0 |
| `k_allerta` | banda tranquilla 1,0; sospettosa o in ricerca 1,5; in ingaggio 2,0 |
| `min_rate` | 2 punti al secondo |
| `decay` | 10 punti al secondo, dopo `hold_s` = 1 s |

**Avvistamento immediato (M = 100):**
- il bersaglio ha sparato da meno di 3 s (`fired_seen_s`) ed è nel cono, a portata e in linea di vista;
- il bersaglio è entro `touch_m` = 4 m con linea di vista, in qualsiasi direzione.

**Tempi che ne escono** (portata 32 m, banda tranquilla), e che il test del passo P3 deve ritrovare:

| Situazione | Al bordo (32 m) | A metà (16 m) |
|---|---|---|
| Corsa allo scoperto | 3 s | 0,9 s |
| Passo allo scoperto | 6 s | 1,7 s |
| Avanzata lenta allo scoperto | 12 s | 3,4 s |
| Furtiva allo scoperto | 24 s | 6,9 s |
| Furtiva dentro una siepe | mai (`r` = 1,25 < 2) | 23 s |
| Esploratore furtivo dentro una siepe | mai (`r` = 0,6) | 46 s (`r` = 2,2) |
| Carro al passo della fanteria | 1,5 s | 0,4 s |

Questa formula prende il posto di `ai.notice_k`, di `ai::noticed` e della regola «visto solo entro
`ambush_reveal_m`» per chi è furtivo (`combat.rs:1168-1171`).

**Un'eccezione resta com'è oggi:** una nostra squadra con l'ordine *Imboscata*, ferma e che non ha sparato, è notata
solo entro `ambush_reveal_m` (8 m); oltre, `r` = 0 (`orders::lurking`, `combat.rs:1171` e `:1803`).

---

## 4. Andature e regola di fuoco dei nostri

Oggi un solo comando, la postura (tasto X), lega andatura e fuoco (`Posture`, `Gait`, `infantry.rs:429-496`). Si
separano (decisione P5).

### 4.1 Le quattro andature

| Andatura | Velocità | Rumore | Contatore dei predoni | Altro |
|---|---|---|---|---|
| **Corsa** | 1,0 (il `run_k` di oggi) | 25 m | × 2,0 | mira peggiore in movimento, com'è oggi |
| **Passo** | 0,6 | 12 m | × 1,0 | è l'andatura normale |
| **Avanzata lenta** | 0,35 | 6 m | × 0,5 | chini, da riparo a riparo; il primo colpo non ha la penalità del movimento |
| **Furtiva** | 0,2 | 2 m | × 0,25 | strisciando; dentro un velo quasi invisibili |

- L'andatura è della **squadra** e resta finché non si cambia; la scheda della squadra la mostra.
- **Si sceglie con l'ordine:** il menu del destro tenuto ha in testa le quattro andature; un clic destro semplice usa
  l'andatura corrente. Il tasto **N** (libero oggi) la fa girare sulla squadra scelta.
- Sotto il fuoco (soppresso o inchiodato) valgono le regole della soppressione, non l'andatura.
- I predoni non hanno andature scelte: marciano al passo, in combattimento corrono da riparo a riparo, come oggi.

### 4.2 La regola di fuoco

Resta sul tasto X, con tre valori: **Fuoco libero**, **Rispondi al fuoco**, **Non sparare**. Sparisce la postura
*Aggressiva*: quello che faceva (un ordine sul terreno diventa un assalto) lo fa già l'ordine *Assalto*. Sparisce
anche l'ordine *Vai senza sparare* (`move_quiet`), che diventa «andatura furtiva più Non sparare».

---

## 5. I ricognitori

L'esploratore e il cecchino, suo mestiere avanzato, sono le unità che raccolgono informazioni. Si aggiunge a quanto
già deciso in `design/soldati.md` (Ricognizione, binocolo, visore termico, radio propria).

| | Esploratore | Cecchino |
|---|---|---|
| Essere visto | `k_bersaglio` 0,5 sempre | 0,25 da fermo, 0,75 in movimento |
| Vedere | portata dell'esploratore; vede chi è nascosto in un velo da 0,66 della portata | portata del cecchino dentro il suo settore |
| Informazione | **scheda della banda** osservata per 3 s: quanti uomini, quali armi, chi porta la radio, quale compito ha | il radiofonista e la staffetta della banda osservata sono marcati |
| Colpo | normale | chi è colpito, o sente il colpo, ha solo una direzione con errore di 20°, mai la posizione; il cecchino non è «visto» per aver sparato oltre i 30 m |
| Radio | la squadra ha copertura completa (già deciso); in più fa da ricevitore per le intercettazioni entro 60 m | — |

Senza un esploratore il giocatore vede comunque stato e cono di ogni predone visto (decisione P6). Con l'esploratore
sa anche **chi conviene colpire per primo**.

---

## 6. Riferire: l'informazione dell'Orda

### 6.1 La catena

1. **Una banda sa** ciò che i suoi uomini vedono e sentono (`Band::contact`). Questo c'è già.
2. **La lavagna dell'Orda** (`Battle::board`) riceve solo i **rapporti arrivati**. Oggi ogni contatto ci finisce
   all'istante (`Battle::sense`, `combat.rs:829`) e nessuno la legge.
3. **Il comandante legge solo la lavagna** (§8). Le altre bande sanno solo ciò che il comandante ordina loro, o ciò
   che sentono gridare.

### 6.2 Come viaggia un rapporto

| Mezzo | Chi | Tempo | Errore | Si interrompe se |
|---|---|---|---|---|
| **Radio** | una banda con il radiofonista | `report_s` = 8 s di trasmissione | `report_err_m` = 10 m | il radiofonista muore, è inchiodato, o corre |
| **Voce** | ogni banda, al primo contatto | subito | nessuno | — ; la sentono le bande entro 25 m, che diventano sospettose |
| **Staffetta** | una banda senza radio, con almeno 3 uomini | il tempo di corsa fino alla radio più vicina (banda con radio o posto radio), poi 8 s | 15 m | la staffetta muore o è inchiodata per più di 10 s |

- **Quante radio:** una quota delle bande, che cresce con il livello del comandante (§8.5). Il campo e il posto radio
  ce l'hanno sempre. Il radiofonista ha un'antenna sullo zaino.
- **Un rapporto invecchia:** vale `report_keep_s` = 30 s sulla lavagna (`ai_report_s`, oggi non collegato), poi è
  solo «ultima zona nota».
- **Chi muore prima di riferire non avverte nessuno.** Restano i rumori: gli spari insospettiscono le bande che li
  sentono, e una di loro può riferire «spari» con l'errore dell'udito.
- **Il silenzio radio** (solo dal livello 3): una banda con la radio che non risponde all'appello, ogni `checkin_s`,
  genera un sospetto sul suo posto. Una pattuglia eliminata in silenzio regala tempo, non l'invisibilità per sempre.

### 6.3 Le falle d'onniscienza da chiudere

| # | Falla | Dove | Rimedio |
|---|---|---|---|
| F1 | Ondate, ondate della difesa, ultima resistenza, incontri e sbarchi dai camion nascono in *Ingaggio* sulla posizione esatta del carro | `campaign/sector.rs:271-276` (parametro `alert` di `horde_band`), usato a `:582`, `:718`, `:882`; `campaign/encounters.rs:125-129`, `:367`, `:582`; `campaign/title.rs:644`; `horde/mod.rs:828-832`; `horde/trades.rs:774-778`; i mezzi con `alert: Some(t.pos)` a `sector.rs:584` | nascono tranquille con il compito *Caccia* verso l'ultimo rapporto sulla lavagna; senza rapporti, risalgono la strada |
| F2 | Le ondate nascono in cerchio a 58-72 m dal carro | `sector.rs:576`, `:715` | entrano dal bordo della mappa, sulla strada dietro il giocatore o dal cancello dell'Orda |
| F3 | Un predone colpito conosce la bocca da fuoco esatta | `Battle::land`, `combat.rs` intorno alla riga 2187; `ai_hit_err` non collegato | direzione del colpo con errore di `hit_err_m` (12 m); contatto `seen: false` |
| F4 | Il predone sceglie il riparo contro minacce che non conosce | `threats_of`, `combat.rs:251`, chiamata a `:1504` | solo il contatto della banda e i nemici che lui stesso vede |
| F5 | Il kamikaze punta scafi che non vede | `horde/trades.rs:495` | solo scafi visti da lui, o il contatto della banda |
| F6 | Il simbolo di stato si disegna su ogni banda, anche nella nebbia; il ventaglio del fuoco alla cieca pure | `presentation/ai_view.rs:199`, `:222` | solo se un uomo della banda è visto (`seen_men`) |
| F7 | Chi ripiega senza contatto fugge dalla posizione vera del carro | `combat.rs:1245` | fugge dall'ultimo punto noto, o verso il suo punto di raccolta |
| F8 | I mezzi dell'Orda vedono il carro all'istante | `horde/mod.rs:662-674` | passano dal contatore, con `k_bersaglio` del carro |
| F9 | La banda sceglie la squadra bersaglio dalle posizioni vere | `Battle::target_squad`, `combat.rs:1553` | solo tra le squadre con M = 100 per quella banda |

---

## 7. Leggibilità: ciò che il giocatore vede

| Cosa | Come si vede | Quando |
|---|---|---|
| **Essere notati** | sopra la squadra (o il carro) un occhio con una barra: il M più alto tra le bande. Gialla fino a 100, con una tacca a 35; a 100 diventa rossa con un suono | sempre |
| **Da dove** | un arco di 30° attorno alla squadra, verso chi la sta notando | sempre, anche se quel predone non è visto (P4) |
| **Chi** | una linea sottile dalla squadra al predone, e il suo cono si colora | solo se quel predone è visto |
| **Coni dei predoni** | il cono di ogni predone visto, pieno entro 1,5 × portata dai nostri e attenuato più lontano | pulsante sull'interfaccia e tasto **L** (P6); accesi all'inizio |
| **Stato della banda** | `?` giallo, `!` rosso, `?` rosso, freccia bianca, sul capo | solo se un uomo della banda è visto |
| **Ultima posizione nota** | una sagoma grigia dove il predone è stato visto l'ultima volta, che sbiadisce in 30 s | quando un predone visto esce dalla vista |
| **Rumori** | `?` con il cerchio d'errore | un predone spara fuori vista ma entro l'udito dei nostri |
| **Rapporto in corso** | un'onda sopra il radiofonista con il tempo che manca; un segno sopra la staffetta che corre | solo se sono visti |
| **Scheda della banda** | uomini, armi, radio, compito | osservata da un esploratore per 3 s |
| **Intercettazioni** | una riga alla radio e un segno sulla mappa (§8.6) | entro la portata della radio del carro |
| **Posto radio** | la sua antenna e un segno sulla mappa | quando è visto, o localizzato dalle intercettazioni |

---

## 8. Il comandante dell'Orda

Una mente per tappa (decisione 2 di `design/nemici.md`), che parla da un posto radio (decisione P9).

### 8.1 Che cosa sa

- La mappa e i suoi **luoghi** (§8.2), le sue bande e i loro compiti.
- **Solo** i rapporti arrivati sulla lavagna, con ritardo ed errore.
- Sa che il giocatore entra dal lato di partenza e vuole l'uscita; non sa dove e quando.

### 8.2 I luoghi segnati

All'inizio della tappa si costruisce un elenco di luoghi dalla mappa, ciascuno con una posizione, una direzione da
guardare e un valore (più alto vicino alla strada tra partenza e uscita).

| Luogo | Da dove viene | Compito tipico |
|---|---|---|
| Posto d'agguato su una strettoia | `TacMap::ambush`, `MapLand::ambushes` | *Agguato* |
| Strettoia, ponte, guado | `TacMap::chokes`, `Layout::ford_at`, ponti delle `ways` | *Blocca* |
| Altura | `TacMap::overlooks`, `Layout::rises` | *Vedetta* (cecchino o mitragliatrice) |
| Campo | `Layout::camp`, siti `SiteKind::Camp` | *Tieni*, riserva |
| Posto di blocco | `Layout::checkpoint` | *Blocca* |
| Deposito | `Layout::depot` | *Proteggi* |
| Borgo, palazzi | `Layout::borgo`, `Layout::town` | *Tieni* dall'interno (U-S1) |
| Diga | `Layout::mount` | *Proteggi* |
| Posto radio | nel campo più lontano dalla partenza, o sul luogo di valore più alto vicino all'uscita | *Proteggi* |

### 8.3 I compiti

`Tieni(luogo)`, `Agguato(luogo)`, `Vedetta(luogo)`, `Pattuglia(da luogo a luogo)`, `Blocca(luogo)`,
`Proteggi(luogo)`, `Riserva(luogo)`, `Rinforza(luogo)`, `Caccia(contatto)`, `Aggira(contatto, lato)`,
`Ripiega(seconda linea)`.

Un compito dà alla banda il posto, i punti di passaggio e il guinzaglio (`Band::post`, `Band::wps`); il resto lo fa
la dottrina che c'è già (inchioda, aggira, finisci). Le pattuglie camminano **tra i luoghi**, non più in cerchio.

### 8.4 Come decide

**Schieramento iniziale**, in quest'ordine finché ci sono bande: posto radio, campi, agguati (quanti ne dà il
livello), vedette sulle alture, blocchi sui ponti e guadi della strada, pattuglie tra i luoghi; una quota resta in
riserva al campo.

**A ogni pensiero** (ogni `think_s` del suo livello), guarda i rapporti freschi e applica la prima regola che vale,
per al più `orders_max` ordini insieme:

1. **Sfondamento:** un contatto entro 30 m da un luogo tenuto. La riserva più vicina riceve *Rinforza*.
2. **Carro avvistato:** la banda libera più vicina con un'arma anticarro riceve *Caccia*.
3. **Sbarramento:** con due contatti successivi stima la direzione del giocatore; una banda libera riceve *Blocca*
   sulla prossima strettoia, ponte o guado tra il giocatore e l'uscita. È il «presidia la strada davanti».
4. **Aggiramento** (dal livello 3): se una banda è in ingaggio da più di 20 s, una banda libera riceve *Aggira* sul
   fianco più coperto.
5. **Seconda linea** (dal livello 3): con più di `fallback_loss` degli uomini persi, una volta per tappa, tutte le
   bande davanti alla seconda linea (i luoghi più vicini all'uscita) ricevono *Ripiega*.
6. **Calma:** nessun rapporto da 60 s. Le bande tornano allo schieramento.

**Gli ordini viaggiano:** via radio in `order_s` = 3 s alle bande con la radio; alle altre solo con una staffetta
partita dalla banda con radio più vicina, o a voce se una banda con radio è entro 25 m. Una banda senza radio e senza
staffetta resta al suo compito.

**Le ondate** (allo scadere del timer): entrano dal bordo, sulla strada, con *Caccia* verso l'ultimo rapporto sul
carro. Senza rapporti risalgono la strada luogo per luogo, con le moto avanti a cercare. La frase «L'Orda ci ha
trovati!» si dice solo quando un rapporto sul carro arriva alla lavagna.

**Il posto radio distrutto:** nessun ordine nuovo e nessuna intercettazione; le bande tengono l'ultimo compito e si
avvisano solo a voce; le ondate entrano comunque, ma senza sapere nulla. Si distrugge con il cannone o con la carica
del geniere.

### 8.5 Come cresce

| Livello | Bande con radio | Pensa ogni | Ordini insieme | Riserva | Appello radio | Aggira, seconda linea |
|---|---|---|---|---|---|---|
| 1 | 25 % | 12 s | 1 | nessuna | no | no |
| 2 | 40 % | 9 s | 2 | 15 % | no | no |
| 3 | 55 % | 6 s | 3 | 20 % | ogni 60 s | sì |
| 4 | 70 % | 4 s | 4 | 25 % | ogni 45 s | sì |
| 5 (il Capo) | 85 % | 3 s | 5 | 30 % | ogni 30 s | sì |

Il livello viene dalla colonna della tappa sulla carta del viaggio (`sector_tier`), con il 5 per la battaglia finale.

### 8.6 Le intercettazioni

- Ogni ordine e ogni rapporto trasmesso **per radio** può essere intercettato se il carro è entro `intercept_m`
  (120 m di base) da chi trasmette o da chi riceve. Una squadra con un esploratore è un ricevitore in più, entro 60 m.
- **Radio di base:** una riga alla radio con il tipo di messaggio e la direzione a otto venti rispetto al carro
  («Intercettato: una banda a nord-est riceve l'ordine di bloccare»).
- **Radio potenziata:** la riga dà anche il luogo, con un segno sulla mappa e un cerchio d'errore di 10 m.
- **Radiogoniometria** (facoltativa, da decidere al passo P11): ogni intercettazione disegna per 20 s una linea dal
  carro verso il posto radio, con ±15° d'errore. Due linee prese da punti diversi lo localizzano.

---

## 9. Valori di taratura

Tutti in `data/base/rules/ai.toml`, con i nomi nello stile del JS, collegati in `src/content/rules_map.rs` alla
sezione tipata `ai.perception` (un numero, un posto solo).

| Chiave | Valore | Sezione |
|---|---|---|
| `ai_fov_march`, `ai_fov_rest`, `ai_fov_search`, `ai_fov_fight`, `ai_fov_retreat`, `ai_fov_ambush` | 120, 120, 180, 180, 120, 180 | §2.1 |
| `ai_scan_rest_s`, `ai_scan_search_s`, `ai_scan_search_deg` | 20, 8, 60 | §2.1 |
| `ai_touch_m` | 4 | §2.1 |
| `ai_hide_see_k`, `ai_hide_see_scout_k`, `ai_hide_still_s` | 0,33, 0,66, 2 | §2.3 |
| `ai_hear_rifle`, `ai_hear_rifle_err`, `ai_hear_steps` (4 valori), `ai_hear_steps_err`, `ai_hear_voice` | 40, 8, [25, 12, 6, 2], 4, 25 | §2.4 |
| `ai_notice_base_s`, `ai_notice_near_k`, `ai_notice_min_rate`, `ai_notice_decay`, `ai_notice_hold_s` | 6, 6, 2, 10, 1 | §3 |
| `ai_notice_sus`, `ai_notice_sus_err` | 35, 6 | §3 |
| `ai_notice_pace_k` (4), `ai_notice_still_k` (4), `ai_notice_cover_k` (4) | [2, 1, 0,5, 0,25], [0,6, 0,6, 0,3, 0,12], [1, 0,7, 0,5, 0,3] | §3.2 |
| `ai_notice_target_k` (uomo, esploratore, cecchino fermo, cecchino mosso, mezzo, carro) | [1, 0,5, 0,25, 0,75, 3, 4] | §3.2 |
| `ai_notice_alert_k` (tranquilla, sospettosa, ingaggio), `ai_notice_storm_k` | [1, 1,5, 2], 0,5 | §3.2 |
| `pace_k` (4 velocità) in `[infantry]` | [1,0, 0,6, 0,35, 0,2] | §4 |
| `ai_report_s`, `ai_report_err`, `ai_report_keep_s`, `ai_runner_err`, `ai_runner_pin_s`, `ai_order_s` | 8, 10, 30, 15, 10, 3 | §6 |
| `ai_hit_err`, `ai_sniper_dir_err_deg`, `ai_sniper_quiet_m` | 12, 20, 30 | §5, §6.3 |
| `cmd_radio_share`, `cmd_think_s`, `cmd_orders`, `cmd_reserve`, `cmd_checkin_s` (5 valori ciascuno) | tabella §8.5 | §8.5 |
| `cmd_fallback_loss`, `cmd_break_m`, `cmd_calm_s`, `cmd_flank_after_s` | 0,5, 30, 60, 20 | §8.4 |
| `cmd_intercept_m`, `cmd_intercept_scout_m`, `cmd_intercept_err`, `cmd_bearing_err_deg` | 120, 60, 10, 15 | §8.6 |
| `ghost_s` in `[ai_view]` | 30 | §7 |

Le chiavi di oggi senza collegamento si sistemano al passo P0: `ai_sniper_sight`, `ai_veh_sight`, `ai_high_max`,
`ai_hit_err`, `ai_engage_k`, `ai_hunt_rumor_s`, `ai_hunt_err`, `ai_report_s`, `ai_tgt_hull_k`, `ai_tgt_open_k`.
Spariscono `ai_fov_deg`, `ai_notice_k`, `foe_ambush_seen`.

---

## 10. Casi limite

- **Una squadra divisa**, con un uomo visibile e tre nascosti: conta l'uomo più visibile; a M = 100 il contatto è la
  sua posizione, non quella degli altri.
- **Uomini a bordo del carro o di un mezzo:** non hanno un contatore proprio; conta il mezzo.
- **Dentro un edificio:** alla finestra vale il velo (0,3); lontano dalle finestre non c'è linea di vista.
- **Due bande guardano la stessa squadra:** due contatori separati; l'occhio mostra il più alto e l'arco punta a quella banda.
- **Il radiofonista muore a metà rapporto:** il rapporto è perso. Se la banda ha almeno 3 uomini manda una staffetta.
- **La staffetta arriva e la radio non c'è più:** corre al posto radio; se è distrutto, il rapporto è perso.
- **Tutte le radio distrutte:** l'Orda combatte per bande isolate che si avvisano a voce.
- **Il giocatore fermo e nascosto per minuti:** nessun rapporto, il comandante resta allo schieramento. È voluto: il
  timer dell'Orda è la pressione, non l'onniscienza.
- **Tappa senza campo:** il posto radio va sul luogo di valore più alto vicino all'uscita, con una banda a
  proteggerlo.
- **Nebbia spenta** (`RUSTLINE_FOG=0`, prove): tutto visto, coni e simboli sempre disegnati.

---

## 11. Criteri di accettazione

1. Un nostro uomo fermo a 10 m **dietro** un predone in combattimento non è visto; lo stesso uomo davanti lo è.
2. I tempi della tabella del §3.2 si ritrovano entro ±10 %.
3. In 100 semi della corsa automatica nessuna banda ha un bersaglio, una meta o un contatto che non venga da un
   proprio avvistamento, da un rumore, da un grido o da un ordine nato da un rapporto arrivato.
4. Una pattuglia senza radio eliminata in meno di 8 s, a più di 40 m da ogni altra banda, lascia la lavagna vuota.
5. Con il posto radio distrutto il comandante non dà più ordini e le intercettazioni cessano.
6. Con i coni spenti (tasto L) nessun cono è disegnato; i simboli di stato restano.
7. Nessun simbolo, cono o ventaglio è disegnato su un predone che nessun nostro occhio vede.
8. Il costo dell'IA resta nel bilancio di A7 (`tests/ai_load.rs`): 60 predoni, nessun passo oltre la soglia di oggi.
9. Il direttore gioca una tappa per bioma e giudica: sa sempre chi lo sta notando, capisce dove guarda il nemico, e
   può eliminare una pattuglia senza allarmare la mappa.

---

## 12. Piano di build

**Regole per ogni passo.** Prima il test, poi il codice. Un passo tocca solo i file elencati. Ogni valore sta in
`data/base/rules/ai.toml` e ha la sua riga in `rules_map.rs`. Si chiude con `cargo test --profile fast` tutto verde,
la corsa automatica del passo e le foto in `production/qa/evidence/percezione/`. Niente lavoro fuori dall'elenco: ciò
che emerge si annota in fondo a questo documento. I test seguono lo stile di `tests/ai.rs` (aiuti `shipped_config`,
`setup`, `band`, `run`; nomi a frase).

**Ordine e dipendenze:** P0 → P1 → P3 → P4 → P5 → P6 → P7 → P9 → P10 → P11. P2 dipende solo da P0 e si può fare in
qualsiasi momento prima di P3. P8 viene dopo P5 e P7. P12 chiude.

**Da confermare alla prima lettura del passo** (in questa sessione tre letture del codice non sono riuscite): il corpo
di `Battle::aim` (`combat.rs:1745`) e di `Battle::land` (`combat.rs:2107`), citati per nome e per riga indicativa.

### P0 · Dati e chiavi

- **Fare:** struttura `PerceptionCfg` (campo `perception` di `AiCfg`, `src/systems/ai.rs:37`) e `CommandCfg` (campo
  `command`), con `deny_unknown_fields`; tutte le chiavi del §9 in `data/base/rules/ai.toml`; le righe in `LINKS`
  (`src/content/rules_map.rs:97-165`). Collegare o cancellare le dieci chiavi orfane. `pace_k` in `InfantryCfg`.
  Nessun comportamento cambia.
- **Test:** `tests/content.rs`: `every_ai_rule_in_the_data_is_linked_or_listed_as_unused`; la configurazione
  spedita si carica.
- **Prova:** uscita del test. Nessuna foto.
- **Modello:** Sonnet 5.5, impegno medio.

### P1 · I coni per stato

- **Fare:**
  - `src/systems/ai.rs`: togliere `BandState::all_round`; aggiungere `enum Look { March, Rest, Search, Fight,
    Retreat, Ambush }`, `fn look_of(state, post, moving) -> Look`, `fn fov(cfg, look) -> f32`,
    `fn gaze(cfg, look, heading, toward: Option<Vec2>, t, phase) -> f32` (la direzione dello sguardo, con la
    scansione); `in_view(cfg, look, gaze, off)` prende lo sguardo invece dell'intestazione.
  - `src/systems/combat.rs`: `think_one` (`:1398-1410`) usa `look_of` e `gaze`; via la riga `lookout` (`:1401`).
  - Gli altri usi di `all_round` passano a un confronto esplicito sullo stato: `ai.rs:462`, `combat.rs:1356` e
    `:1739`, `campaign/sector.rs:1445`, `presentation/ai_view.rs:254`.
  - `src/systems/fog.rs`: `Eye` prende `face: f32` e `arc: f32` (TAU per carro e mezzi); `Fog::sees` (`:268`) fa
    il controllo del cono; `Fog::look` resta a 360°.
  - `src/presentation/interface.rs`: `eyes_within` (`:493`) riempie `face` e `arc` dallo stato dell'uomo (§2.1).
  - `src/horde/mod.rs:662`: invariato (360°).
  - `src/presentation/ai_view.rs:253-262`: i coni del pannello F3 disegnati con `fov` e `gaze` veri.
- **Test:** nuovo `tests/perception.rs`:
  `a_fighting_band_does_not_see_a_man_behind_it`, `a_man_at_rest_sees_all_round_within_one_scan`,
  `a_marching_band_sees_120_degrees_ahead`, `an_ambush_watches_its_chokepoint_not_its_back`,
  `anyone_within_touch_is_seen_whatever_the_cone`, `our_man_does_not_spot_a_raider_behind_him_and_the_tank_does`.
  Aggiornare i test di `tests/ai.rs` che contano sul 360° (`:107`, `:121`) e i doctest di `in_view`.
- **Prova:** corsa `--ai`, nuova fase «coni»: quattro foto con F3 (marcia, riposo a due istanti, combattimento) in
  `percezione/p1-*.png`.
- **Modello:** Opus 5.5, impegno alto.

### P2 · Andature e regola di fuoco

- **Fare:**
  - `src/systems/infantry.rs`: `enum Pace { Run, Walk, Slow, Crawl }` al posto di `Gait` (`:429-447`); `Squad::pace`;
    `Posture` (`:451`) ridotta a `Free`, `Return`, `Hold`; la velocità a `:892-895` legge `pace_k`.
  - `src/systems/combat.rs`: `:1150`, `:1164` e `:1966` leggono `pace`; nuovo `NoiseKind::Steps(Pace)` e
    `NoiseKind::Rifle` (`ai.rs:412`), emessi dai nostri in movimento e a ogni colpo di fucile.
  - `config/orders.toml`: via `move_quiet` e `stop_quiet`; `src/systems/orders.rs`: i loro casi.
  - `src/presentation/ordermenu.rs`: la riga delle quattro andature in testa al menu;
    `src/presentation/squad_view.rs:800-808`: X gira tre valori, **N** gira l'andatura;
    `src/presentation/hud.rs:1169`, `:1535` e `cards.rs`: la scheda mostra andatura e regola di fuoco.
  - La postura non è nei salvataggi della campagna (nessun uso in `src/campaign/`): niente da migrare.
- **Test:** nuovo `tests/paces.rs`: `the_four_paces_move_at_their_share_of_the_run`,
  `a_running_squad_is_heard_at_25_m_and_a_crawling_one_at_2`, `the_pace_and_the_fire_rule_change_apart`,
  `a_plain_right_click_keeps_the_squads_pace_and_the_menu_sets_it`. Aggiornare `tests/orders.rs`,
  `tests/order_table.rs`, `tests/ai.rs:624-728` (i test sulle posture) e `infantry.rs:1593-1596`.
- **Prova:** foto del menu con le andature, della scheda, e una per andatura in campo: `percezione/p2-*.png`.
- **Modello:** Sonnet 5.5, impegno medio.

### P3 · Il contatore d'avvistamento

- **Fare:**
  - `src/systems/ai.rs`: funzioni pure `fn notice_rate(p: &PerceptionCfg, d, reach, pace, moving, cover, veiled,
    target: TargetKind, alert: BandState, storm) -> f32` e `fn notice_step(p, m, rate: Option<f32>, unseen_s, dt)
    -> f32`; `enum TargetKind { Man, Scout, Sniper, Vehicle, Tank }`.
  - `src/systems/combat.rs`: `Band` prende `notice: Vec<Notice>` con `Notice { target: TargetId, m, rate, rate_t,
    from: usize }` (`from` è l'uomo che guarda, per l'arco del §7); `think_one` (`:1403-1415`) calcola `rate` invece
    di scegliere il nemico più vicino; `think` applica `notice_step` a ogni passo e chiama `sense` a 35 (contatto
    `seen: false`, errore `sus_err_m`) e a 100 (`seen: true`). Via `noticed` (`ai.rs:471`), `notice_k`
    (`ai.rs:43`, `rules_map.rs:99`, `ai_view.rs:244`), la colonna `quiet` di `foes` (`:1162-1177`) e
    `Battle::stealthy` (`:1149`). Resta `ambush_reveal_m` per la sola *Imboscata* (`:1171`, `:1803`).
  - `src/horde/mod.rs:662-674` e `crews_report` (`:777`): l'equipaggio usa lo stesso `notice_rate` (chiude F8).
- **Test:** nuovo `tests/detection.rs`: `the_notice_times_match_the_design_table` (le sette righe del §3.2, ±10 %),
  `a_man_crawling_in_a_hedge_at_the_edge_is_never_noticed`, `the_meter_falls_once_nobody_looks`,
  `at_35_the_band_is_suspicious_with_an_error_and_at_100_engaged`, `a_shot_is_seen_at_once_inside_the_cone`,
  `six_men_looking_fill_the_meter_no_faster_than_one`,
  `a_squad_in_ambush_is_noticed_only_within_ambush_reveal`. Riscrivere i test di `tests/ai.rs` che leggono
  `notice_k` (`:107-150`, `:547-560`, `:689-700`) e i test interni di `ai.rs` (`:627-642`).
  `tests/ai_load.rs` resta nel bilancio.
- **Prova:** corsa `--ai`, fase «contatore»: valori di M stampati ogni mezzo secondo e tre foto con F3 (0, 35, 100)
  in `percezione/p3-*.png`.
- **Modello:** Opus 5.5, impegno alto.

### P4 · I ripari che nascondono ai nostri occhi

- **Fare:** `src/systems/fog.rs`: `Fog::sees` prende `hidden: bool` e un `hide_k` per occhio (`Eye::hide_k`);
  `src/presentation/interface.rs:573-593` (`seen_men`): `hidden` vale per l'uomo dentro un velo, fermo da
  `hide_still_s` e che non ha sparato (serve `Soldier::still_s` in `infantry.rs`, e il tempo dell'ultimo colpo dei
  predoni in `Battle::fired`); via `Squad::lurk_m` (`infantry.rs:531`), `combat.rs:1356`, `ai.ambush_seen_m`.
  Lo stesso controllo in `combat::seen_by_player` (`:551`), che oggi non usa né cono né veli: deve chiamare la
  stessa funzione della nebbia.
- **Test:** in `tests/perception.rs`: `a_still_raider_in_a_hedge_shows_within_a_third_of_the_sight`,
  `a_scout_sees_him_from_two_thirds`, `once_he_moves_or_fires_he_shows_as_anyone`,
  `the_radio_and_the_fog_agree_on_who_is_seen`. Aggiornare `tests/ai.rs:121`.
- **Prova:** due foto della stessa imboscata nella siepe, da 20 m e da 10 m: `percezione/p4-*.png`.
- **Modello:** Opus 5.5, impegno medio.

### P5 · Leggibilità

- **Fare:**
  - Nuovo `src/presentation/notice_view.rs`: l'occhio con la barra sopra squadre e carro (il M più alto, da
    `Band::notice`), la tacca a 35, il rosso a 100 con il suono; l'arco di 30° verso `Notice::from`; la linea e il
    cono colorato se quell'uomo è in `seen_men`.
  - `src/presentation/ai_view.rs`: i coni di ogni predone visto (attenuati oltre 1,5 × portata), fuori dal
    pannello F3; risorsa `ShowCones(bool)`, tasto **L**, pulsante in `interface.rs`; `:199` e `:222` solo per le
    bande viste (chiude F6).
  - Ultime posizioni note: risorsa `Ghosts` (posizione, tempo) aggiornata quando un predone esce da `seen_men`,
    disegnata come sagoma grigia per `ghost_s`; anche sulla minimappa (`minimap.rs`, `MiniMarks`).
  - Segni sonori: un colpo di un predone non visto entro l'udito di un nostro uomo aggiunge un `Hint` (`intel.rs:48`).
  - `config/interfaccia.json`: colori e posizione del pulsante.
- **Test:** nuovo `tests/legibility.rs` (funzioni pure estratte dalla vista): `the_eye_shows_the_highest_meter`,
  `the_arc_points_at_the_watcher_even_unseen`, `no_symbol_cone_or_fan_is_drawn_for_an_unseen_band`,
  `a_raider_lost_from_sight_leaves_a_ghost_for_ghost_s`, `the_cones_key_hides_the_cones_and_keeps_the_symbols`.
  Aggiornare `tests/ui_layout.rs` per il pulsante.
- **Prova:** quattro foto (essere notati da un predone non visto, da uno visto, coni accesi e spenti, sagoma
  dell'ultima posizione) e un video di 20 s di un avvicinamento furtivo: `percezione/p5-*`.
- **Modello:** Sonnet 5.5, impegno alto.

### P6 · Chiudere le falle d'onniscienza

- **Fare**, una falla alla volta nell'ordine della tabella del §6.3:
  - F1, F2: `campaign/sector.rs`: `horde_band` perde il parametro `alert`; nuova `fn entry_point(map, ways, from)`
    per l'ingresso dal bordo sulla strada; le ondate a `:568-590`, `:709-720`, `:882` nascono tranquille con i punti
    di passaggio sulla strada e, se c'è, l'ultimo rapporto fresco sul carro dalla lavagna. Lo stesso in
    `encounters.rs:125-129`, `:367`, `:582`, `title.rs:644`, `horde/mod.rs:828-832`, `horde/trades.rs:774-778`, e
    `alert: None` nei `Spawn` dei mezzi (`sector.rs:584`). La frase «L'Orda ci ha trovati!» (`:586`) si sposta a
    quando il rapporto arriva; all'ingresso si dice «L'Orda è entrata nella mappa».
  - F3: `Battle::land`: il contatto di chi è colpito è la direzione del colpo, a `hit_err_m`, `seen: false`.
  - F4: `threats_of` (`combat.rs:251`) riceve solo il contatto della banda e i nemici che l'uomo vede.
  - F5: `horde/trades.rs:495`: `seen(f)` o contatto della banda.
  - F7: `combat.rs:1245`: senza contatto, via dal primo punto di passaggio più vicino al bordo.
  - F9: `Battle::target_squad` (`:1553`): solo squadre con M = 100 per la banda.
- **Test:** nuovo `tests/knowledge.rs`: `a_wave_enters_calm_from_the_map_edge_on_the_road`,
  `a_wave_with_no_report_walks_the_road_and_one_with_a_report_goes_to_it`,
  `a_raider_hit_from_the_dark_guesses_the_direction_not_the_muzzle`, `a_bomber_does_not_home_on_a_hull_it_never_saw`,
  `no_band_acts_on_what_it_never_learnt` (100 semi: ogni `Band::contact` e ogni `Band::target` deve avere un
  avvistamento, un rumore, un grido o un ordine come origine; serve un campo `Contact::why`). Aggiornare
  `tests/horde.rs`, `tests/horde_brain.rs`, `tests/horde_trades.rs`, `tests/mission.rs`.
- **Prova:** corsa `--campaign` con il timer scaduto: due foto con F3 (ondata che entra dal bordo, ondata che
  risale la strada senza sapere dov'è il carro) e il registro: `percezione/p6-*`.
- **Modello:** Opus 5.5, impegno alto.

### P7 · I rapporti

- **Fare:**
  - `src/systems/ai.rs`: `struct Report { from_band, contact, due_t, via: Via }`, `enum Via { Radio, Runner, Voice }`.
  - `src/systems/combat.rs`: `Battle::reports`; `sense` (`:807-833`) non scrive più sulla lavagna: apre un rapporto
    (radio, se la banda ha un radiofonista vivo) o fa partire la staffetta; `fn deliver(&mut self, …)` porta sulla
    lavagna i rapporti scaduti, con l'errore; il grido (`NoiseKind::Voice`) al primo contatto. `Band::radio:
    Option<usize>` (l'uomo con la radio), `Band::runner: Option<Errand>`.
  - Il radiofonista predone: mestiere `r_radio` in `data/` (un fuciliere con l'antenna), assegnato in
    `horde/trades::assign` secondo `cmd_radio_share`; l'antenna in `presentation/soldier_model.rs`.
  - La staffetta: l'ultimo uomo della banda (mai il capo), corre alla radio più vicina (`go_to`), fuori dalla
    dottrina finché non arriva.
  - `presentation/notice_view.rs`: l'onda con il tempo sopra chi trasmette, il segno sopra la staffetta, se visti.
- **Test:** nuovo `tests/reports.rs`: `a_radio_band_reports_after_8_s_with_an_error_of_at_most_10_m`,
  `a_patrol_killed_within_8_s_leaves_the_board_empty`, `a_pinned_radio_man_does_not_transmit`,
  `a_band_without_a_radio_sends_a_runner_and_a_dead_runner_reports_nothing`,
  `a_shout_makes_the_bands_within_25_m_suspicious_and_no_farther`, `a_report_is_stale_after_30_s`.
- **Prova:** video di 30 s: una pattuglia con radio avvista, il radiofonista viene ucciso al sesto secondo, la
  lavagna (F3) resta vuota; una foto della staffetta in corsa: `percezione/p7-*`.
- **Modello:** Opus 5.5, impegno alto.

### P8 · I ricognitori

- **Fare:** `k_bersaglio` per mestiere in `notice_rate` (già previsto in P3: qui si collega al mestiere vero);
  `hide_k` dell'esploratore e del visore termico in `eyes_within`; la scheda della banda in
  `presentation/cards.rs`, aperta dopo 3 s di osservazione continua di un esploratore (`campaign/recon.rs`,
  nuova `Recon::watched`); radiofonista e staffetta marcati; il colpo del cecchino: in `Battle::land`, direzione con
  `sniper_dir_err_deg` e nessun `fired_seen_s` oltre `sniper_quiet_m`.
- **Test:** nuovo `tests/recon_roles.rs`: `a_scout_fills_the_meter_at_half_the_rate`,
  `a_still_sniper_at_a_quarter`, `a_band_watched_3_s_by_a_scout_shows_its_card`,
  `a_snipers_shot_from_50_m_gives_a_direction_within_20_degrees_and_does_not_reveal_him`.
- **Prova:** foto della scheda della banda e del radiofonista marcato: `percezione/p8-*.png`.
- **Modello:** Sonnet 5.5, impegno alto.

### P9 · Il bersaglio di banda

- **Fare:** `Band::focus: Option<TargetId>` scelto dal capo a ogni pensiero della dottrina (`Battle::doctrine`,
  `combat.rs:1613`) con il punteggio di `design/enemy-ai.md` §4.3: batte ciò che può battere (`ai_tgt_hull_k`),
  preferisce chi è esposto e in movimento (`ai_tgt_open_k`), chi è isolato, chi è vicino al suo compito; solo tra i
  bersagli con M = 100. `Battle::aim` (`:1745`): l'uomo spara al bersaglio di banda se lo vede, altrimenti a ciò
  che vede.
- **Test:** in `tests/ai.rs`: `a_band_without_rockets_does_not_pick_the_tank`,
  `the_band_fires_on_the_squad_in_the_open_before_the_nearer_one_in_cover`,
  `a_man_who_cannot_see_the_focus_fires_on_what_he_sees`.
- **Prova:** corsa `--ai`, fase «bersaglio»: una foto con le traccianti su una sola squadra: `percezione/p9.png`.
- **Modello:** Opus 5.5, impegno medio.

### P10 · Il comandante dell'Orda

- **Fare:**
  - Nuovo `src/systems/command.rs`, regole pure: `struct Place { kind, at, face, value }`, `enum Task` (§8.3),
    `struct Command { level, places, tasks: Vec<Option<Task>>, radio_post, cut, think_t, orders: Vec<Order> }`,
    `fn deploy(cfg, places, bands) -> Vec<Task>` (§8.4), `fn decide(cfg, cmd, board, bands, t) -> Vec<Order>`
    (le sei regole, nell'ordine), `fn second_line(places, exit)`.
  - Nuovo `src/horde/command.rs`, sistema Bevy: costruisce i luoghi da `TacMap` (`world/tacmap.rs:131`), `Layout`
    (`world/modular.rs:509`) e `MapLand`; chiama `deploy` dopo `mission::start` (`systems/mission.rs:181`) e dopo
    `sector::setup` (`campaign/sector.rs:361`); a ogni `think_s` chiama `decide`, consegna gli ordini (radio in
    `order_s`, staffetta, voce) e li traduce in `Band::post`, `Band::wps`, `Band::task`.
  - Il posto radio: una struttura distruttibile con l'antenna, posata sul luogo scelto; distrutta, `Command::cut`.
  - Le ondate di P6 ricevono il compito *Caccia* dal comandante.
  - `Command` è un campo di `Battle`, così i test lo guidano senza Bevy.
- **Test:** nuovo `tests/commander.rs`: `the_bands_are_deployed_on_the_marked_places_in_order_of_value`,
  `a_report_near_a_held_place_sends_the_nearest_reserve`, `a_tank_report_sends_the_band_with_rockets`,
  `two_reports_send_a_band_to_block_the_next_chokepoint_toward_the_exit`,
  `past_the_loss_threshold_the_bands_fall_back_to_the_second_line_once`,
  `with_the_radio_post_destroyed_no_order_is_given`, `a_band_without_a_radio_gets_its_order_only_by_runner`,
  `a_level_1_commander_gives_one_order_at_a_time_and_a_level_5_five`, `with_no_report_the_commander_does_nothing`.
  `tests/ai_load.rs`: il pensiero del comandante resta nel bilancio.
- **Prova:** pannello F3 esteso (luoghi, compiti, lavagna, ordini in viaggio). Corsa automatica su una tappa per
  bioma: foto dello schieramento iniziale, della riserva che si muove dopo un rapporto, del ripiegamento sulla
  seconda linea, del posto radio distrutto; un video di 60 s: `percezione/p10-*`.
- **Modello:** Opus 5.5, impegno alto. È il passo più grande: si divide in due consegne, schieramento sui luoghi e
  poi reazione ai rapporti, ciascuna con i suoi test.

### P11 · Le intercettazioni

- **Fare:** in `src/horde/command.rs`, ogni ordine e rapporto per radio entro `intercept_m` dal carro (o
  `intercept_scout_m` da un esploratore) chiama `Battle::say("Radio", …)` con tipo e direzione a otto venti
  (`intel::clock_to` è il modello); con la radio potenziata (`Loadout`) anche il luogo e un `Hint` con cerchio
  d'errore. La radiogoniometria solo se il direttore la approva qui.
- **Test:** nuovo `tests/intercepts.rs`: `an_order_within_120_m_is_heard_with_its_kind_and_bearing`,
  `beyond_the_reach_nothing_is_heard`, `the_upgraded_radio_gives_the_place_within_10_m`,
  `a_runners_order_is_never_intercepted`, `a_scout_squad_hears_within_60_m_of_itself`.
- **Prova:** foto della riga alla radio e del segno sulla mappa, con la radio di base e potenziata: `percezione/p11-*.png`.
- **Modello:** Sonnet 5.5, impegno medio.

### P12 · Taratura giocando

- **Fare:** il direttore gioca una tappa per bioma dal menu «Sviluppo: mappe». Si ritoccano solo i valori del §9,
  si aggiorna la tabella dei tempi del §3.2 e il suo test. I nuovi schieramenti si vedono nel menu (regola
  `dev-maps-menu`).
- **Prova:** il giudizio del direttore sul criterio 9 del §11, annotato qui sotto.
- **Modello:** Sonnet 5.5, impegno medio.

---

## 13. Che cosa cambia negli altri documenti (fatto il 2026-12-14)

- `design/enemy-ai.md` §13, D2: «sostituita da `design/percezione-informazione.md` §2.1».
- `design/enemy-ai.md` §4.2, righe del cono e di `notice_k`: rimando ai §2 e §3 di questo documento.
- `design/nemici.md` §2: il comandante parla da un posto radio distruggibile.
- `design/nemici.md` §3: l'eccezione dell'informazione (contatore e rapporti solo per l'Orda).

## 14. Fuori da questo documento

- I mestieri speciali dell'Orda come capacità di banda (A6 di `design/enemy-ai.md`): restano in `horde/trades.rs`.
- I percorsi che pesano l'esposizione (`design/enemy-ai.md` §6.2).
- La notte e la luce del giorno: nel gioco non ci sono; `k_luce` è il punto dove entreranno.
- Le fazioni: usano le stesse regole dell'Orda; i loro comandanti si decidono con le fazioni.

## 15. Note emerse durante la costruzione

Cose uscite fuori dall'elenco dei passi, annotate e non fatte (regola del §12).

**P0 (2026-12-14)**

- `ai_fov_deg`, `ai_notice_k`, `foe_ambush_seen` restano nei dati e nei `LINKS`: il codice di oggi le legge ancora, e P0
  non cambia comportamento. Spariscono con P1 (coni), P3 (contatore) e P4 (veli).
- `ai_report_s` cambia significato: era «un rapporto sulla lavagna vale 30 s» (inutilizzata), ora è il ritardo di un
  rapporto (8 s); il vecchio significato è `ai_report_keep_s` (30 s).
- Tre chiavi `[ai]` erano senza collegamento e non stanno nell'elenco delle dieci del §9: `sup_fire`, `sup_frag`,
  `sup_rank_k` (guadagni dell'indicatore di soppressione che il porting non ha mai collegato). Il test
  `every_ai_rule_in_the_data_is_linked_or_listed_as_unused` le elenca come inutilizzate insieme a `ai_band`; da
  collegare o cancellare quando si tocca la soppressione.
- `pace_k` e `ghost_s` stanno in `data/base/rules/ai.toml` (l'area `ai` dei dati) anche se il loro posto tipato è
  `[infantry]` e `[ai_view]`.

**P2 (2026-12-14)**

- L'andatura predefinita di una squadra nuova è il **Passo** (0,6 della corsa), come dice il §4.1: tutte le squadre
  vanno più piano di prima, quando la postura «Normale» correva. Gli scenari di `tests/mission.rs`,
  `tests/order_robustness.rs`, `tests/tactics.rs` e la corsa automatica `--squad` erano tarati sulla corsa e mettono
  la squadra a Corsa. Da riguardare giocando (P12): i tempi di raggiungimento delle squadre sulla mappa.
- «Silenziosa» vale per ora **Lenta o Furtiva** (`Pace::quiet`), con le vecchie regole `ambush_reveal_m` e
  `notice_k`: restano finché P3 e P4 non le sostituiscono. La Lenta non ha ancora «il primo colpo senza penalità del
  movimento» (§4.1): non è nell'elenco di P2.
- Toccati per forza, anche se non nell'elenco di P2: `src/presentation/aids.rs` (le ombre dell'ordine contavano la
  postura Aggressiva), `src/presentation/interface.rs` (il test della radio), `tests/mission.rs`,
  `tests/order_robustness.rs`, `tests/tactics.rs`.
- Via la postura Aggressiva: il clic semplice a terra era un assalto per una squadra Aggressiva; ora va al riparo, e
  l'assalto è solo l'ordine *Assalto*.
- `Command::Ground { quiet }`, `Squad::quiet_leg`, `Task`/`Stop { quiet }` restano: nessuna riga del menu produce più
  una tappa «senza sparare», ma il campo serve ancora a `recon.rs`, ai test e agli ordini del campo. Da togliere
  quando si rifà il percorso degli ordini.
- `InfantryCfg::stealth_k` (`sight.stealth_speed`) non è più letto da nessuno: la furtiva ora usa `pace_k`. Da
  cancellare con la prossima pulizia dei dati.
- Il tasto **N** è ora riservato (`order_table::RESERVED`). La scheda squadra mostra il tag della regola di fuoco e quello
  dell'andatura; un clic sul tag cicla ancora la regola di fuoco, come X.
- Rumori: un uomo in marcia emette `Steps(andatura)` quattro volte al secondo e ogni colpo di fucile emette `Rifle`.
  Ogni banda li sente con la sua portata (`ai.perception.hear_steps_m`, `hear_rifle_m`) e diventa sospettosa: da
  tarare giocando, perché ora una squadra che corre a 25 m dietro una banda la mette in allarme.

**P1 (2026-12-14)**

- Nuova chiave `ai_fight_s` (5 s, `ai.perception.fight_s`): il §2.1 dice che un nostro uomo fermo passa al riposo
  «senza fuoco né colpi da 5 s», ma il §9 non aveva la chiave. `ai_fov_deg` e `AiCfg::fov_deg` sono tolti (dati,
  schema, `LINKS`); `ai_notice_k` e `foe_ambush_seen` restano fino a P3 e P4.
- Lo sguardo dell'imboscata è l'intestazione dei suoi uomini, che `campaign/sector.rs` volta già verso la strettoia
  (`p.face`): nessun campo nuovo nella banda.
- Via la riga `lookout`: un'imboscata non vede più a 360° un nostro uomo silenzioso. Guarda la strettoia; alle
  spalle vede solo entro `touch_m` (4 m) o lo sente.
- Una banda **a riposo** ora vede alle spalle entro una scansione (20 s): il test di `tests/ai.rs:107` è riscritto così.
  Una banda di pattuglia **in marcia** guarda solo i 120° davanti a sé.
- I nostri coni sono calcolati in `update_fog` (che ha la `Battle`) e tenuti in `Fog::cones`, così `seen_men` e i
  suoi chiamanti nel HUD e nella minimappa non cambiano firma. Il carro, i mezzi e l'osservatore di `jobs.rs`
  guardano a 360° (`Eye::all_round`).
- Toccati per forza, anche se non nell'elenco di P1: `src/systems/jobs.rs` (due `Eye` a 360°), `tests/ai.rs`,
  `tests/paces.rs` (la Furtiva a 3 m alle spalle ora è dentro `touch_m` e si vede: il controllo «non sentita» passa a
  4,5 m).
- Nel banco di prova di `tests/ai.rs` i predoni non camminano: un sentiero mai percorso li lascia «in marcia» per
  sempre. Il test del riposo svuota i loro sentieri a ogni passo.

**P3 (2026-12-14)**

- Nuova chiave `ai_notice_fresh_s` (0,6 s, `ai.perception.notice_fresh_s`): la «r fresca» del §3.1 non aveva una chiave
  nel §9. Tolta `ai_notice_k` (dati, schema, `LINKS`, `AiCfg`) con `ai::noticed`; il commento di `ai_notice_cover_k`
  diceva «per andatura», ma i valori sono scoperto, leggero, pesante, velo.
- **Il cespuglio in cui sta l'uomo non lo nasconde più al contatore**: `combat::sees` lo nascondeva del tutto oltre
  7 m (`[bushes] see_through_m`), e la tabella del §3.2 (furtiva in siepe vista in 23 s a 16 m) non si sarebbe mai
  avverata. Il contatore usa `sees_into`: i cespugli in mezzo nascondono ancora, quello in cui sta conta 0,3. Il fuoco
  dei predoni usa ancora `sees` (vecchia regola): da decidere con P4, che tocca i veli per i nostri occhi.
- **Il fuoco dei predoni passa dal contatore**: tolto `Battle::stealthy`, un predone di una banda non ancora in
  ingaggio spara solo a un bersaglio su cui la sua banda ha M = 100; una banda in ingaggio spara a chi vede, come
  prima. Resta `ambush_reveal_m` per la sola *Imboscata*.
- Una banda **in ripiegamento** ha `k_allerta` 1,5, come una sospettosa (il §3.2 non la nomina).
- Una squadra **in ricognizione** (`Battle::quiet_squads`, `campaign::recon`) conta al contatore come Lenta al
  massimo; l'uomo **accucciato** non conta più da sé (contano andatura e moto, §3.2).
- Gli uomini **a bordo** del carro o di un trasporto non hanno contatore (§10): non sono più tra i nemici che i
  predoni cercano, né tra le minacce di `threats_of`.
- Il carro «ha sparato» quando cannone o coassiale sono stati sentiti entro il doppio della sua mezza lunghezza da
  meno di `fired_seen_s` (`Battle::gun_t`).
- I mezzi dell'Orda (F8): un mezzo di una banda riempie il contatore della banda sul carro; un mezzo senza banda ha
  un contatore suo (`Veh::notice`). L'equipaggio guarda ancora a 360° e non ha l'avvistamento immediato per il colpo.
- Sul pannello F3 una barra sopra ogni nostra squadra e sopra il carro mostra il M più alto (gialla, tacca a 35, rossa
  a 100): è un aiuto di prova, l'occhio vero è del passo P5. Tolto l'anello `notice_k`.
- `Pace::quiet` non aveva più chi la chiamasse (serviva solo a `stealthy`): tolta.
- Toccati per forza, anche se non nell'elenco di P3: `src/systems/infantry.rs` (`Pace::quiet`), `tests/horde.rs`,
  `tests/horde_brain.rs` (i campi nuovi di `Veh`; il mezzo di prova parte con il contatore pieno; nuovo test
  `a_vehicle_on_its_own_makes_the_tank_out_through_its_counter_not_at_once`), `tests/perception.rs` (4 s invece di 1),
  `tests/sandbox.rs` (il predone di prova ora guarda il carro: di spalle non lo vedeva). In `tests/ai.rs` gli scenari
  di dottrina, soppressione e memoria partono con il contatore pieno (`seen_already`); i test della ricognizione e
  della furtiva confrontano ora i tempi.

**P4 (2026-12-14)**

- La regola del velo è una funzione sola, `Eye::reaches` (`src/systems/fog.rs`): portata, alture, cono, `touch_m` e
  `hide_k`. La chiamano la nebbia (`Fog::sees`) e la radio (`combat::seen_by_player`); ciascuna poi traccia la linea di
  vista sulla propria griglia. Gli occhi della radio sono quelli della nebbia all'ultimo sguardo (`Battle::eyes`,
  scritti da `update_fog`); senza nebbia (prove, avvio) i nostri uomini e il carro a 360° alla portata dei predoni.
- «Nascosto» (`ai::hidden`): dentro un velo, fermo da `hide_still_s` (`Soldier::still_s`, nuovo, tenuto da
  `walk_all`) e senza aver sparato da `fired_seen_s` (3 s). `Battle::fired` ora segna anche i colpi dei predoni (prima
  solo i nostri: la prova automatica dell'imboscata in `campaign/sector.rs` contava sempre 0 predoni che hanno sparato).
  La nebbia tiene i nascosti in `Fog::hidden`, come i coni in `Fog::cones`.
- **Il cespuglio in cui sta non nasconde più il predone da sé**, né alla nebbia né alla radio: lo nasconde la regola
  del terzo. I cespugli **tra** lui e l'occhio nascondono ancora oltre `veil_see_m` (7 m): un predone in mezzo a una
  macchia fitta è nascosto come prima; la regola del terzo vale per chi sta nella prima fila e guarda fuori.
- La portata nascosta è `hide_k` × la portata **dell'occhio**: per un soldato 0,33 × 34 = 11 m, come la tabella del
  §2.3; per il carro, con il visore termico della dotazione (portata intorno a 60 m), circa 20 m, e per un esploratore
  (54 m) 36 m. La tabella era scritta con 34 m per tutti: da guardare giocando (P12). Il visore termico
  dell'esploratore (1,0) non c'è nel gioco: nessuna riga.
- Tolti `Squad::lurk_m`, `ai.ambush_seen_m`, la chiave `foe_ambush_seen` (dati, schema, `LINKS`) e `eyes_within`: un'imboscata
  dell'Orda allo scoperto ora si vede a tutta portata; nascosta in un velo, a un terzo.
- L'osservatore di `jobs.rs` e i mezzi dell'Orda (`SeenVehs`) chiedono `Fog::sees` con `hidden = false`.
- La prova è nella corsa `--ai` (fase «veli», con la nebbia accesa): una siepe piantata a 45 m dal carro con tre predoni
  fermi dentro, la nostra prima squadra a 20 m e poi a 10 m con un settore verso la siepe. Le foto restano di
  `percezione/p4-*`; la corsa fallisce se a 20 m se ne vede uno o a 10 m nessuno. Per piantarla, il disegno dei
  cespugli è ora una funzione pubblica (`bushes_view::draw_bushes`).
- Toccati per forza, anche se non nell'elenco di P4: `src/systems/ai.rs` (`hidden`), `src/systems/jobs.rs`,
  `src/campaign/sector.rs`, `src/presentation/bushes_view.rs`, `tests/transport.rs` (la nuova firma di
  `seen_by_player`).

**I tre modi (2026-12-14, prima di P5)**

- Il direttore: «serve che tutte le modifiche si applichino al gioco, alla modalità sandbox e alla modalità test
  mappe». Codice dei coni, del contatore e dei veli: uno solo per i tre modi (`mission::start`, il sistema `fight`,
  `update_fog`, i cespugli). La sandbox aggiunge le sue bande con `add_band` e le tiene ferme fino a F5
  (`raiders_still`): ferme non pensano, quindi il contatore parte con F5.
- **Le mappe del gioco e della sandbox non avevano cespugli**: il generatore procedurale (`layout.rs`) lasciava
  `bushes` vuoto, così P4 non vi scattava mai. Ora `trees::undergrowth` pianta il sottobosco attorno ai tronchi e
  macchie di sterpi allo scoperto, con quattro chiavi nuove in `data/base/rules/world.toml` (`bush_ring` 0,15,
  `bush_ring_m` 2, `bush_patches` 0,02, `bush_patch_density` 0,5). Sul seme 1955: 2681 cespugli nel settore di
  bosco, 2255 nella sandbox; la tappa a moduli ne ha 731.
- Le mappe procedurali non hanno posti d'imboscata (`MapLand::ambushes` vuoto): le bande in *Imboscata* nascono solo
  nelle tappe a moduli. Non corretto: è un lavoro sulle mappe.
- Prova: `tests/modes.rs`, un test per modo, ciascuno con il mondo fatto come lo fa quel modo (la sandbox con il suo
  sistema `put_range` su un'app vera, F5 premuto).

**P5 (2026-12-14)**

- Nuovo `src/presentation/notice_view.rs`. L'occhio con la barra sopra ogni nostra squadra e sopra il carro, sempre
  (non più solo con F3), con la tacca a `notice_sus` e il rosso a 100. A 100 suona una volta il nuovo
  `SfxKind::Spotted`: due toni a una quinta, nessuno dei suoni delle armi. Poi l'arco di 30° verso chi guarda, visto o
  no, e la linea quando è visto. Infine i coni dei predoni visti, con il tasto **L** e il pulsante accanto alle
  opzioni (`tank.cones` in `config/interfaccia.json`). La barra di prova di P3 nel pannello F3 è tolta.
- Chi vedono i nostri occhi è ora una risorsa, `interface::SeenMen`, riempita da `hide_unseen_raiders`: la leggono i
  simboli, i ventagli, l'occhio, le sagome e i rumori. Il simbolo di stato e il ventaglio del fuoco alla cieca si
  disegnano solo per le bande con un uomo visto (F6); con F3 per tutte. La freccia rossa della manovra resta com'era,
  e si vede quando i nostri l'hanno vista muoversi.
- Un equipaggio dell'Orda che nota (Notice senza `from`) non ha posizione propria nel contatore: l'arco punta al primo
  uomo vivo della sua banda.
- Le sagome (`Ghosts`) e i rumori (`Heard`) contano sull'orologio del combattimento. I rumori non usano `Intel::hints`,
  che esiste ma lavora solo in campagna e toglie il «?» di una banda appena smette di essere calma. Il «?» va anche
  sulla minimappa, la sagoma come un punto grigio.
- Nuove chiavi in `ai.toml` sotto `[ai_view]`: `heard_s` (8 s, il §7 non dice quanto resta un rumore),
  `notice_arc_deg` (30), `cone_full_k` (1,5) e `cone_dim` (0,3, il «attenuato» del §7). Colori nuovi: `notice`,
  `spotted`, `cone`, `ghost`, `noise`.
- La prova è nella corsa `--ai` con `RUSTLINE_AI_P5=1` (fase «leggibilità», dopo i veli; poi la corsa finisce, perché le
  fasi A1-A4 sono tarate su un mondo che questa lascia cambiato: senza la variabile la corsa `--ai` resta quella di
  prima). Un predone 15 m alle spalle della nostra prima squadra, a 85 m dal
  carro, su terreno piano: la squadra cammina sul posto, perché un uomo fermo a 15 m resta sotto il ritmo minimo del
  §3.2. Le foto: `p5-notato-da-non-visto`, `p5-notato-da-visto-coni-accesi`, `p5-coni-spenti`, `p5-sagoma`. Poi
  20 s di avvicinamento lento da 35 m: 41 fotogrammi, uno ogni mezzo secondo, montati in `p5-avvicinamento.gif` (manca
  ffmpeg, quindi niente mp4).
- L'avvicinamento non va sempre allo stesso modo: il cono a riposo gira tutt'attorno, e se all'arrivo guarda altrove il
  contatore sale e ricade. In una corsa è arrivato a 100 in 8 s (quella delle foto e della gif), in un'altra a 20 e poi
  è sceso a 0. La corsa non lo giudica; lo giudicano i test.
- La prima scelta del posto (un pendio a terrazze) lasciava il predone 2,4 m sotto la squadra, senza linea di vista:
  il contatore restava a 0. Il posto ora vuole terreno piano e una linea libera verso ciascuno dei nostri.
- Toccati per forza, anche se non nell'elenco di P5: `src/presentation/hud.rs` (il pulsante),
  `src/presentation/sound.rs`, `tests/sound.rs` (il suono nuovo) e `tests/modes.rs` (la prova per modo).

**P6 (2026-12-14)**

- Ogni contatto dice da dove viene: `Contact::why` (`Seen`, `Heard`, `Hit`, `Shout`, `Order`). Il test
  `no_band_acts_on_what_it_never_learnt` (100 semi) e `tests/modes.rs` (gioco, sandbox, tappe a moduli: la funzione
  `origins`) chiedono che ogni contatto e ogni bersaglio ne abbiano uno. I contatti dati a mano nelle prove e nei test
  (il campo del titolo, le prove dei mestieri, i test) sono `Order`.
- F1, F2: la funzione del §12, `entry_point`, è diventata due: `sector::wave_start` (dove entra un'ondata) e
  `sector::hunt_wps` (che strada prende). Si entra dal capo della strada più lontano dall'uscita. Se la strada si ferma
  prima del bordo (succede: sul seme del test finiva a 41 m), si entra dal punto del bordo più vicino a quel capo, a metà
  di `ai_wave_edge` (12 m, chiave nuova). Senza rapporti l'ondata risale la strada un punto ogni `ai_hunt_step`
  (20 m, chiave nuova); con un rapporto
  fresco sulla lavagna va dritta lì. `horde_band` ha perso `alert`: ogni banda dell'Orda nasce tranquilla, anche quelle
  degli incontri (`encounters.rs`: l'attacco cammina verso il punto d'incontro) e dei sentieri. «L'Orda ci ha
  trovati!» si dice quando una banda di cacciatori passa a *Ingaggio* con un contatto visto; all'ingresso si dice
  «L'Orda è entrata nella mappa». Le ondate della difesa arrivano dal bordo verso il punto da difendere; l'ultima
  resistenza nasce tranquilla.
- `horde/mod.rs`: l'equipaggio che scende da un mezzo grida il contatto (`Shout`) solo se il mezzo, o la sua banda,
  aveva visto il carro (M = 100); altrimenti scende tranquillo.
- F3: un uomo colpito da chi la sua banda non vede ha un contatto `Hit` sulla direzione del colpo, a `hit_err_m`, non
  visto. Se lo vede già (M = 100), il contatto è esatto. Per sapere chi spara si guardano il carro (coassiale) e le
  nostre squadre; gli altri colpi restano come prima.
- I contatti presi dal rumore di un'arma (`hear gun`, esplosioni) restano `seen: true` come prima, con `why: Heard`: il
  §6.3 non li elenca tra le falle. Da rivedere con P7 (i rapporti), se si vuole che il rumore dia solo una direzione.
- F4: `threats_of` riceve solo i nemici che l'uomo vede, più il contatto della banda entro `THREAT_M`.
- F5: il kamikaze punta un mezzo che vede, o quello entro l'errore del contatto della banda più `ai_bomber_told`
  (8 m, chiave nuova). Test: `a_bomber_does_not_home_on_a_hull_it_never_saw` in `tests/horde_trades.rs`.
- F7: senza contatto la ritirata va al punto di passaggio più vicino al bordo, se è più vicino al bordo della banda;
  altrimenti `retreat_m` verso il bordo più vicino. Il vecchio test `a_band_that_loses_heart_falls_back…` in `tests/ai.rs`
  dava per scontato che la banda sapesse dov'era il carro: ora le si dà il contatto visto. Accanto c'è un test nuovo, la
  ritirata senza contatto verso il bordo.
- F9: `target_squad` è una funzione libera e sceglie solo tra le squadre con M = 100 per la banda.
- `tests/horde.rs`, `tests/horde_brain.rs` e `tests/mission.rs` non hanno richiesto modifiche.
- I tre modi: le ondate di cacciatori esistono solo nel gioco (settori della campagna). La sandbox e le tappe a moduli
  non ne hanno: le bande vi nascono già sulla mappa. F3, F4, F5, F7 e F9 sono codice comune a tutti e tre (`Battle::step`
  e i mestieri). La prova per modo è `origins` in `tests/modes.rs`.
- Prova: la seconda corsa `--campaign` riprende il settore con l'Orda in arrivo a 8 s e scatta `p6-ondata-entra` (1 s
  dopo l'arrivo) e `p6-ondata-strada` (12 s dopo), con F3, sulla prima banda di cacciatori; il registro stampa stato,
  contatto e punti di passaggio (`percezione/p6-registro.txt`). In una corsa l'ondata entra a 126 m dal carro, tranquilla
  e senza contatto, con 10 punti su per la strada: in 12 s ne fa 13, e la nebbia la copre perché nessuno dei nostri la
  vede. In un'altra entra a 32 m dal carro con 2 punti, l'ultimo sul carro: il punto è quello di un rapporto della
  lavagna. Vede il carro subito (`Seen`) e passa a *Ingaggio* (`p6-ondata-con-rapporto-*`).
- Le due foto di P6 spostano più in là la foto `d1-settore` della corsa, che cadeva così nello stesso fotogramma di
  quella del cratere della ricognizione e si perdeva («Duplicate render target»). Ora aspetta mezzo secondo dopo il
  cratere.
- La cartella `target/foto` condivisa con un worktree ha lasciato a cargo un binario vecchio creduto nuovo («Finished in
  1 s»). Per le foto, dopo un worktree, toccare `src/lib.rs` prima della build.

**P7 (2026-12-14)**

- La lavagna riceve solo i rapporti arrivati. `Battle::sense` non ci scrive più: annota ciò che la banda ha saputo
  da sé (non un grido, non un ordine), e il passo dei rapporti (`reports_step`) lo manda per la radio della banda o
  con una staffetta. In `ai.rs` ci sono i tipi nuovi `Report`, `Via` (radio, staffetta) ed `Errand`. Sulla lavagna il
  rapporto arriva con il punto spostato fino al suo errore (`report_err_m` 10 m, `runner_err_m` 15 m), con l'errore
  sommato a quello del contatto e con l'ora d'arrivo. Vale `report_keep_s` (30 s): prima la lavagna si svuotava
  dopo `lose_s` + `search_s`.
- Il radiofonista è il secondo uomo della banda (`Band::radio`), non un mestiere `r_radio` come diceva il §12. I
  modelli dei soldati sono glTF per mestiere, e un mestiere nuovo avrebbe voluto un modello suo. L'antenna è un segno
  disegnato sopra di lui quando i nostri lo vedono (`notice_view::radio_marks`), con tre onde che si accendono man mano
  che il rapporto parte. Sopra la staffetta vista ci sono due frecce verso la radio a cui corre.
- Quante radio: una banda la riceve con la quota `cmd_radio_share` del livello del comandante. I dadi sono suoi (un
  hash del numero della banda), così quelli del combattimento restano com'erano e le scene dei test non si spostano.
  Il campo ce l'ha sempre. Il livello lo dà la campagna (`Battle::set_level`, chiamato all'avvio del settore): il
  livello della tappa, 5 per la battaglia finale. La sandbox e le tappe a moduli restano al livello 1 (25 %) finché
  P10 non porta il comandante.
- La radio tace mentre il radiofonista è inchiodato. La pausa «se corre» del §6.2 non c'è: un radiofonista che si
  sposta da un riparo all'altro continua a parlare, altrimenti in combattimento i rapporti non arriverebbero quasi
  mai. Se il radiofonista muore, il rapporto è perso. Al contatto dopo, una banda di almeno tre uomini manda la
  staffetta, se c'è una radio (§10).
- La staffetta è l'ultimo uomo vivo della banda: mai il capo, né un mestiere che si muove da sé, né un uomo in un
  edificio. Ne parte una per allarme, finché la banda non torna tranquilla. Parte al suo turno di pensare: la prima
  versione la faceva partire subito, e `tests/ai_load.rs` ha trovato 9 ricerche di percorso in un passo con dieci
  bande allarmate insieme. Consegna a `touch_m` (4 m) dal radiofonista, che poi parla per `report_s`. Se la sua radio
  muore corre alla più vicina; senza radio, o inchiodata più di `runner_pin_s`, il rapporto è perso. Il posto radio
  arriva con P10.
- Il grido: una banda tranquilla al suo primo contatto grida, e lo sentono le bande tranquille entro `hear_voice_m`
  (25 m, da capo a capo). Diventano sospettose, con un contatto `Shout` non visto sul punto di chi grida. Le bande
  già in allarme non lo ascoltano, perché sanno già. Non serve un `NoiseKind::Voice`: il grido va da banda a banda.
- La nota del P6 sui contatti presi dal rumore: per la lavagna è risolta, perché ciò che una banda sente arriva solo
  con un rapporto, con l'errore dell'udito e `why: Heard`. Resta com'è lo stato della banda: chi è colpito da una
  granata passa a *Ingaggio* verso il punto sentito (`seen: true`). È una scelta di sensazione, da decidere giocando
  (P12) o con il direttore.
- Prova per modo: `reports` in `tests/modes.rs`. Nel gioco, nella sandbox e nelle tappe a moduli il rapporto arriva
  sulla lavagna 8 s dopo l'avvistamento, entro l'errore.
- Prova `--ai` con `RUSTLINE_AI_P7=1` (e `RUSTLINE_FOG=0`: lontana dai nostri occhi la staffetta sarebbe nella
  nebbia). Una pattuglia di tre senza radio vede la nostra squadra da 8 m e manda la staffetta a una banda con la radio
  55 m più in là: `p7-staffetta`. Il suo rapporto arriva in circa 20 s, a 11-14 m (errore 15-19: 15 della staffetta più quello del contatto). Poi la pattuglia, con
  la sua radio, ci rivede, e il radiofonista è ucciso al sesto secondo: 30 s filmati, la lavagna (F3) vuota dall'inizio
  alla fine (`p7-radio.gif`, il registro in `p7-registro.txt`). L'antenna e le onde si leggono poco in questa scena,
  perché la pattuglia è addosso alla nostra squadra: da rivedere giocando. Il posto per la scena vuole terreno piano e libero, e la camera guarda da dove nessun
  edificio copre la strada. La pattuglia, di qualità 1, nel frattempo carica la squadra.
- Toccati fuori dall'elenco del §12: `campaign/sector.rs` (il livello), `tests/ai.rs` (il test della lavagna dà la
  radio alla banda), `tests/legibility.rs` (i segni della radio), `tests/modes.rs`.

**P9 (2026-12-14)**

- Il punteggio (`band_focus`, `combat.rs`): per ogni nostra squadra vista (M = 100) la distanza del suo uomo più vicino,
  per `ai_tgt_open_k` (0,7) se più di metà degli uomini è allo scoperto e in movimento, per `ai_tgt_alone_k` (0,8,
  nuovo) se tutti sono fuori dalla portata radio del carro; il carro, se visto, alla sua distanza per `ai_tgt_hull_k`
  (4) se la banda non ha un ruolo di `ai_tgt_hull_roles` (nuovo: `r_rpg`, `r_bomber`). Vince il punteggio più basso.
- «Vicino al suo compito»: per un campo o un'imboscata la distanza si misura dal posto, per le altre bande dal loro
  centro. Il compito vero arriva con il comandante (P10), che potrà dare il suo punto.
- Il bersaglio si sceglie a ogni pensiero della dottrina e si cancella quando la banda esce da *Ingaggio*, insieme al
  piano. La dottrina fissa e aggira la squadra bersaglio; senza un bersaglio squadra resta la regola di prima.
- `aim`: un predone spara all'uomo più vicino della squadra bersaglio, o al carro, se è a tiro e lo vede; altrimenti a
  ciò che vede. Nella prima prova un predone dietro lo spigolo di un edificio non vedeva C e ha sparato su A: è la
  terza regola.
- Da giudicare giocando (P12): una squadra che si ferma sotto il fuoco perde lo «scoperto e in movimento» al pensiero
  dopo, e la banda può passare all'altra squadra, se è più vicina. Così anche quando non la vede più: il contatore resta
  a 100 per `ai_notice_hold_s` e poi cala.
- Prova per modo: `focus` in `tests/modes.rs`. Nel gioco, nella sandbox e nelle tappe a moduli una banda di fucili
  sceglie la nostra squadra e non il carro, e con un lanciarazzi sceglie il carro.
- Prova `--ai` con `RUSTLINE_AI_P9=1` (e `RUSTLINE_FOG=0`, perché la banda si veda nella foto): una banda di quattro
  fucili ferma, la squadra A ferma a 12-13 m, la squadra C che cammina allo scoperto a 13-15 m dall'altra parte. La
  banda sceglie C al primo pensiero e lo tiene per i 3 s filmati; soppressione massima A 0, C 22: `p9.png`, il registro
  in `p9-registro.txt`. Nella foto le traccianti arancioni cadono attorno a C, nessuna su A; due dei quattro predoni
  restano dietro l'edificio. Nella scena gli sguardi della banda su A e C sono tenuti freschi, perché la prova riguarda la
  scelta e non la vista.
- Toccati fuori dall'elenco del §12: `presentation/focus_run.rs` (nuovo, la corsa di prova), `presentation/vetrina.rs`
  (la ricerca del posto aperto, ora comune), `presentation/mod.rs`, `presentation/ai_view.rs`, `tests/modes.rs`.

**P10 (2026-12-14)**

- I luoghi (`horde/command.rs::places`) vengono dalla `MapLand`, che ogni modo ha: campi e avamposti, posti d'agguato
  (le tappe a moduli; le mappe procedurali non ne hanno), il mezzo di ogni ponte e di ogni guado della strada maestra
  (celle sotto più di `cmd_ford_m` d'acqua) come strettoie, il vecchio muro dei predoni come posto di blocco, la diga, i
  borghi (`cmd_town_min` edifici entro `cmd_town_r_m`), le alture (terreno aperto `cmd_rise_m` sopra l'anello a
  `cmd_rise_ring_m`, le `cmd_rises_max` più alte). Non usa la `TacMap` né il `Layout`: nella campagna mancano quindi
  le strettoie e i punti di vista dello schema tattico. Il valore di un luogo è `exp(-d / cmd_value_m)`, `d` la sua
  distanza dalla via fra l'ingresso e l'uscita; il fronte guarda l'ingresso.
- Lo schieramento (`systems/command.rs::deploy`) va in quest'ordine: il posto radio (*proteggi*), i campi (*tieni*),
  gli agguati (`cmd_ambushes` per livello), le alture (*vedetta*), le strettoie e i posti di blocco di valore almeno
  `cmd_road_worth` (*sbarra*), depositi, dighe e borghi (*proteggi*), poi pattuglie fra i luoghi migliori; la quota
  `cmd_reserve` resta in riserva al campo migliore. Ogni luogo va alla banda libera più vicina. Il posto radio è il
  campo più lontano dall'ingresso, se no il luogo migliore vicino all'uscita; è un mezzo dell'Orda di tipo `depot` con
  il titolo «POSTO RADIO».
- Le sei regole (`decide`) seguono il §8.4. «Libera» vuol dire viva, non in ingaggio, non in ripiegamento, senza un
  ordine in viaggio, e con compito nessuno, riserva o pattuglia. Le regole 4 (aggiramento) e 5 (seconda linea) valgono
  dal livello 3. La seconda linea sono i luoghi più vicini all'uscita, la quota `cmd_second_line_share`; ripiegano solo
  le bande più lontane dall'uscita della linea, e una volta sola.
- Gli ordini viaggiano (`Battle::send`): per la radio della banda in `order_s`, a voce se una banda con radio è entro
  `hear_voice_m`, altrimenti con una staffetta della banda con radio più vicina. Un ordine radio si perde con il
  radiofonista, uno a staffetta con la staffetta. Una staffetta d'ordine non segue la sua banda e torna dopo la
  consegna.
- La lavagna del carro (`Battle::hull_board`) è nuova: un rapporto è «carro» se la banda aveva il carro a 100 vicino al
  punto. La regola 2 la legge, e anche «L'Orda ci ha trovati!» della campagna, al posto della lavagna generale.
- Le ondate del P6 prendono il compito *Caccia* verso il loro ultimo punto.
- Il comandante non comanda nel laboratorio `--ai`, che muove le sue bande a mano: lì la corsa A1 voleva la banda
  ripiegata riorganizzata al suo punto di raccolta, e il comandante l'aveva messa a guardia del posto radio.
- Al livello 1 la riserva è 0 (`cmd_reserve`). Le tappe a moduli e la sandbox partono al livello 1: lì il comandante
  schiera, ma non ha riserve finché la campagna non alza il livello.
- Da rivedere: in città i borghi sono molti (48 luoghi nella tappa «quartiere») e il loro centro cade spesso su un
  tetto; nel bocage i luoghi sono pochi (5), perché le alture non superano `cmd_rise_m` e la strada non ha guadi.
  Quando il posto radio cade, il gioco dice anche «Il deposito di carburante salta in aria!», perché il posto riusa il
  deposito. Se il posto radio non scende sulla mappa, `Fleet::fallen` lo dà per caduto e il comandante si taglia da
  solo.
- Prova per modo: `commander` in `tests/modes.rs`. Nel gioco, nella sandbox e nelle tappe a moduli un comandante di
  livello 5 schiera ogni banda sui luoghi della mappa, con il posto radio. Un rapporto accanto a un luogo tenuto manda
  una riserva. Il settore di gioco del test ha una sola banda di missione: il test ne aggiunge fino a quattro sui
  luoghi, come fa `sector::setup` con campi e avamposti.
- Il carico: `tests/ai_load.rs`, con un comandante di livello 5 su 12 luoghi e un rapporto ogni 2 s. IA media 0,06 ms,
  p99 1,35 ms, nessun passo oltre i 2 ms.
- Prova `RUSTLINE_P10=<prefisso>` (con `RUSTLINE_NO_TITLE=1 RUSTLINE_FOG=0`), una tappa a moduli per bioma
  (`--moduli --biome verde|deserto|montagna|citta --layout bocage|dune|diga|quartiere --seed 3`). Il comandante si
  rischiera al livello 4 sugli stessi luoghi e sullo stesso posto radio. Le foto:
  - `p10-<bioma>-schieramento`: lo schieramento dall'alto;
  - `-riserva`: un rapporto accanto al luogo tenuto più vicino a una riserva, e la riserva parte dopo 4 s;
  - `-seconda-linea`: uccisi tre uomini su cinque per banda, le bande ripiegano dopo 6 s;
  - `-posto-radio`: distrutto il posto radio e messo un rapporto, nessun ordine parte.

  Tutti e quattro i passi riescono in tutti e quattro i biomi. Il registro è in `p10-registro.txt`, il film della
  campagna in `p10-campagna.gif`: tutta la prova, circa 34 s, un fotogramma ogni mezzo secondo. I segni sono F3 (in
  prova anche senza F3):
  - i luoghi, un rombo per tipo con nome e valore, e un'antenna sul posto radio;
  - il compito di ogni banda, una linea al suo luogo e il nome;
  - la lavagna del carro, due anelli arancioni;
  - gli ordini in viaggio, un tratteggio giallo con il compito e il mezzo;
  - la riga del comandante sopra il registro radio.

  Per il giocatore non c'è un segno nuovo: il posto radio si vede come mezzo dell'Orda con il titolo «POSTO RADIO» e la
  sua barra.
- Toccati fuori dall'elenco del §12:
  - `presentation/command_view.rs` e `presentation/command_run.rs` (nuovi), e `presentation/mod.rs`;
  - `campaign/sector.rs`, `systems/ai.rs` (`Report::hull`, `Errand::hull`, i nuovi valori del comandante);
  - `presentation/vetrina.rs` e `tests/legibility.rs`, per i nuovi campi;
  - `tests/modes.rs`.

**P8 (2026-12-14)**

- `k_bersaglio` per mestiere c'era già dal P3: `think` riconosce `scout` e `sniper` dal ruolo del soldato. Il P8 lo
  prova: `tests/recon_roles.rs` misura la velocità vera del contatore, a metà per l'esploratore e a un quarto per il
  cecchino fermo (tre quarti in movimento).
- Anche il `hide_k` dell'esploratore c'era già dal P4. Il visore termico, invece, nel codice esiste solo come modulo
  del carro (`mod_thermal`). L'equipaggiamento del soldato di `design/soldati.md` (binocolo, visore termico) non è
  ancora costruito. Perciò il P8 lo collega al carro: con il termico, l'equipaggio vede un predone nascosto in un velo
  fin dove vede (`hide_k` 1, `FogCfg::thermal`). Quando ci sarà l'equipaggiamento del soldato, andrà sull'occhio
  dell'esploratore.
- `Eye::by` dice di chi è l'occhio (squadra, uomo). La ricognizione lo usa per distinguere l'esploratore e il cecchino.
  `combat::field_eyes` sono gli occhi di ripiego quando la nebbia non ne ha dati, ora con il proprietario.
- La scheda della banda: `Recon::watched` conta i secondi in cui un esploratore vede almeno un uomo vivo della banda;
  appena nessun esploratore lo vede, il conto riparte. A `ai_scout_watch_s` (3 s, chiave nuova) la scheda si apre e
  resta aperta per quella battaglia. Il sistema `recon::watch_step` gira in ogni modo dove c'è una battaglia, non solo
  in campagna.
- La scheda (`cards::band_card`) dice uomini vivi, armi (il nome del mestiere e quanti), se il radiofonista è vivo e
  il compito: quello del comandante, se c'è; altrimenti quello del pannello F3, altrimenti lo stato. Si disegna sopra
  il capo banda quando un uomo della banda è visto. **Segnaposto, da disegnare per il direttore:** il fondo nero a
  metà trasparenza dei pannelli e le lettere pixel bianche.
- Il cecchino marca il radiofonista e la staffetta che vede (`Recon::marked`); il marchio resta finché l'uomo vive e
  si disegna quando l'uomo è visto. **Segnaposto, da disegnare per il direttore:** quattro angoli gialli `#fff23d`
  attorno all'uomo e un anello giallo sulla minimappa.
- Il colpo del cecchino: chi è colpito da un cecchino che la banda non ha visto riceve un contatto nuovo,
  `Why::Bearing`. È solo la direzione, girata a caso fino a `sniper_dir_err_deg`, con il punto a `sniper_quiet_m`
  lungo di essa e l'errore altrettanto lungo: mai la posizione. Lo stesso per chi sente lo sparo: il cecchino fa un
  rumore suo, `NoiseKind::Sniper`, udito come il fucile.
- Oltre `sniper_quiet_m` lo sparo del cecchino non lo rivela: in piano la vista dei predoni (32 m) arriva appena oltre i
  30 m, ma dall'alto arriva fino a 48 m. Il test lo prova con la banda 10 m più in alto: a 25 m lo sparo lo mostra, a
  38 m no. Il test fallisce se si toglie la regola.
- Prova per modo: `scouts` in `tests/modes.rs`. Sul terreno del gioco, della sandbox e delle tappe a moduli: gli
  esploratori aprono la scheda in 3 s, i cecchini marcano il radiofonista, e un cecchino a 40 m colpisce o è sentito e
  la banda ha solo la direzione, entro i 20°.
- Prova `RUSTLINE_P8=<prefisso>` (con `RUSTLINE_NO_TITLE=1`), su una tappa a moduli per bioma. La banda più vicina
  con due uomini resta ferma, con il secondo uomo radiofonista; la nostra prima squadra, fatta di esploratori, si
  mette a 14 m con una linea libera. Le foto:
  - `p8-<bioma>-scheda`: la scheda della banda;
  - `p8-<bioma>-radiofonista`: gli stessi uomini fatti cecchini, con il radiofonista marcato.
- Toccati fuori dall'elenco del §12:
  - `systems/fog.rs` (`Eye::by`, `FogCfg::thermal`) e `presentation/interface.rs`;
  - `systems/ai.rs` (`Why::Bearing`, `NoiseKind::Sniper`, `bearing_point`, `scout_watch_s`);
  - `campaign/mod.rs` e `presentation/mod.rs`, per registrare i sistemi;
  - `presentation/recon_run.rs` (nuovo, la prova);
  - i dati (`ai.toml`, `rules_map.rs`, `fields.toml`);
  - `tests/perception.rs`, `tests/knowledge.rs` e `tests/modes.rs`, per il nuovo campo e il nuovo `Why`.

**P11 (2026-12-14)**

- Le intercettazioni stanno in `Battle::intercept` (`systems/combat.rs`), non in `horde/command.rs` come diceva il §12:
  gli ordini e i rapporti nascono lì (`send`, `open_report`, la consegna della staffetta), e il comandante vive nella
  battaglia. Le funzioni pure sono in `systems/command.rs` (`wind`, `Task::verb`).
- Chi ascolta (`Battle::ears`, rifatto a ogni passo): il carro, se vivo, entro `cmd_intercept_m` (120 m), e ogni nostro
  esploratore a piedi entro `cmd_intercept_scout_m` (60 m). Una trasmissione si sente se un ascoltatore è entro la sua
  portata dall'estremo che trasmette o da quello che riceve (l'ordine: posto radio e banda; il rapporto: banda e posto
  radio).
- Si intercetta quello che va per radio: l'ordine per radio al momento in cui parte, il rapporto del radiofonista al
  momento in cui si apre e quello che la staffetta consegna alla radio. Un ordine a voce o a staffetta no. Con il posto
  radio distrutto (`Command::cut`) non si sente niente.
- La riga alla radio ha chi parla «Radio» (un nome senza squadra: il colore è un segnaposto, vedi sotto)
  e dice: «Intercettato: banda a nord-est, ordine: bloccare», oppure «…, rapporto». I venti sono otto, con il nord a +z.
- Radio potenziata: `Battle::radio_level` è il livello del sistema radio del carro (`Loadout::lvl("radio")`, messo
  dall'interfaccia). Sopra 0 la riga dà anche la distanza («banda a nord, 45 m, rapporto») e nasce un `Intercept`: un
  cerchio sul terreno e un anello sulla minimappa, di 10 m d'errore (`cmd_intercept_err`), che sbiadisce in
  `report_keep_s` (30 s). Non uso `Intel::hints`: quelli sono voci di bande da incontrare, con il loro punto interrogativo.
- La radiogoniometria non l'ho costruita: il §12 dice «solo se il direttore la approva qui».
- **Da disegnare per il direttore (segnaposto):** il colore delle righe intercettate (ora il verde acqua `#16d9c5`
  della palette, in `ai_view::relay_radio`, per distinguerle dagli avvisi salmone dell'Orda) e il cerchio dell'intercetta
  (giallo di `pal.notice`, e un anello sulla minimappa).
- Prova per modo: `tapped` in `tests/modes.rs`: un rapporto per radio nel terreno di ogni modo si sente con il carro a
  50 m e non a 200 m. `tests/intercepts.rs`: sei test (i cinque del §12 più il rapporto, con e senza posto radio).
- Prova `RUSTLINE_P11=<prefisso>` (con `RUSTLINE_NO_TITLE=1 RUSTLINE_FOG=0`), una tappa a moduli per bioma: la banda più
  vicina con due uomini si mette a 45 m dal carro, i nostri a un passo; foto `p11-<bioma>-base` (la riga) e
  `p11-<bioma>-potenziata` (la riga con la distanza e il cerchio).
- Toccati fuori dall'elenco del §12: `systems/combat.rs`, `systems/command.rs`, `presentation/interface.rs`,
  `presentation/ai_view.rs` (il colore), `presentation/notice_view.rs` (il cerchio), `presentation/intercept_run.rs`
  (nuovo), `presentation/mod.rs`; `tests/modes.rs`.
