# Soldati e mezzi

Ripartenza dai fondamentali (vedi `loop.md` e `carro.md`). Qui ci sono solo le decisioni prese con il direttore, una alla volta.

## Decisioni

### 1. Si comandano squadre (2026-12-09)

- Gli ordini si danno a una squadra intera.
- Ogni uomo della squadra ha il suo mestiere e lo svolge da solo, dentro l'ordine ricevuto.

### 2. Squadre miste (2026-12-09)

- **Il giocatore compone ogni squadra mescolando i mestieri**, e può ridefinirla in qualsiasi momento.
- **Gli specialisti aggiungono alla squadra comandi e abilità**, quelli del loro mestiere.
- **Più uomini dello stesso mestiere rafforzano la sua abilità.** Per esempio, quattro fucilieri sono molto più efficaci negli assalti, e una squadra di mitraglieri tiene soppressa un'area con più efficacia.
- La scelta è tra un insieme di abilità diverse (squadra mista) e un'abilità molto forte (squadra omogenea).

### 3. Le dimensioni (2026-12-09)

- **Al massimo 4 squadre, di al massimo 4 uomini ciascuna**: 16 uomini in campo.
- Ogni uomo conta e ogni posto nella squadra è una scelta.
- **Nessun limite di composizione (2026-12-21).** Il solo vincolo è il massimo di 4 uomini: una squadra può essere di 4 cecchini, 4 medici, 4 anticarro. Il cecchino nuovo resta nella sua squadra.

### 4. Il mestiere cresce sul campo (2026-12-09)

- Il soldato fa esperienza e sale di grado. A certi gradi il giocatore sceglie la sua specializzazione.
- Chi viene trovato in una tappa, per esempio liberato da un campo, può avere già un mestiere, ma può comunque specializzarsi di più.
- Tenere in vita un veterano è un investimento sulla corsa.

### 5. I mestieri: la bozza del direttore (2026-12-09)

Dalla bozza `RUSTLINE_Soldati.xlsx` (foglio UNITA). Il radiofonista è eliminato; il medico non ha evoluzioni.

| Mestiere | Parole chiave | Liv. 1 | Liv. 2 | Liv. 3 |
|---|---|---|---|---|
| **Recluta** | spendibile, apprendimento | (liv. 0) +50% esperienza da ogni fonte | — | — |
| **Fuciliere** | assalto, medio raggio, coesione | comando *Assalta l'edificio*: la squadra entra in un edificio occupato e cerca di eliminare i nemici | equip. *Flashbang* prima dell'irruzione: −50% morale ai nemici nell'edificio | equip. *Granate*: danneggiano i nemici e l'edificio |
| **Esploratore** | velocità, stealth, connessione | comando *Ricognizione*: va al punto alla massima velocità, al 50% di visibilità, senza ingaggiare; se il punto è un edificio vuoto ci entra e trattiene il fuoco | equip. *Binocolo*: +50% raggio di visione | equip. *Visore termico*: vede i nemici nascosti entro il raggio di visione |
| **Geniere** | demolire, riparare, preparazione | comando *Satchel charge*: carica da 10 m di raggio, antifanteria e antiedificio come un FRAG | ? | ? |
| **Medico** | cura, resistenza, morale | ? | ? | ? |
| **Mitragliere** | soppressione, difesa, corto raggio | comando *Sopprimi*: cono tracciato trascinando; precisione −50%, ma i nemici nel cono perdono il 50% di morale | equip. *Munizioni antifanteria*: calo di morale al 75% | solo i bonus numerici del livello |
| **Cecchino** | copertura, lunghissimo raggio, stealth | comando *Colpo antimateriale*: rallenta del 50% per 10 s un mezzo non corazzato | equip. *Munizioni .50*: ignora i ripari leggeri e distrugge un voxel di riparo a ogni colpo | solo i bonus numerici del livello |
| **Anticarro** | anticarro, campo minato | comando *RPG*: colpo anticarro, più efficace secondo il lato colpito; la squadra cerca la posizione migliore | comando *Mine*: campo minato nascosto di 10 m di raggio, danno anticarro e antifanteria | solo i bonus numerici del livello |

**Evoluzione della recluta:** sceglie sempre tra il fuciliere e uno dei tre mestieri base. L'altro mestiere offerto è l'esploratore nel 50% dei casi, il geniere o il medico nel 25% ciascuno.

**Livelli e recluta (il direttore, 2026-12-21).**
- Il livello 0 è solo della recluta. Chi prende un mestiere, base o avanzato, entra al suo livello 1 e ha subito i poteri di livello 1. I poteri dei livelli 2 e 3 si aprono quando il soldato arriva a quel livello: è il prossimo lavoro, i poteri per livello.
- Alla recluta si offrono sempre il fuciliere e un altro mestiere estratto a sorte: 50% esploratore, 25% geniere, 25% medico. L'estrazione è legata al soldato, quindi a lui si offre sempre lo stesso mestiere.
- «Resta» è definitivo.
- Mitragliere, cecchino e anticarro (il direttore, 2026-12-21: «Sì, primo potere al liv. 1» e «Scendono al livello 2»): il primo potere (*Sopprimi*, *Colpo antimateriale*, *RPG*) si ha dal livello 1, il secondo (*Munizioni antifanteria*, *Munizioni .50*, *Mine*) dal livello 2. Il loro livello 3 dà solo i bonus numerici. La tabella sopra è già spostata così.
- I poteri e i livelli stanno nei dati: `[power.<id>]` in `data/base/jobs.toml` (mestiere, livello, comando del menu). Un comando speciale non ancora aperto si vede grigio nel menu, con «Liv.N ·» davanti al nome, e non fa nulla.
- Gli equipaggiamenti (flashbang, granate, cariche cave, munizioni .50 e antifanteria, visore termico) non hanno un comando a parte: aperti, funzionano da soli (il coordinatore, 2026-12-22). Finché la squadra non ha il livello, il menu dove servirebbero mostra una riga grigia che dice cosa arriva, per esempio «Liv.2 · Flashbang» sotto «Assalta l'edificio»; dal livello 2 quella riga sparisce e il numero di flashbang rimasti sta nella riga dell'assalto. Nei dati è `equip = true` sulla riga di `config/orders.toml`.
- Il menu degli ordini si allarga quanto serve perché ogni riga si legga intera: si allunga la parte centrale, tutta uguale, del disegno del direttore, mentre i bordi restano come sono.
- I numeri dei poteri della recluta e del medico (passo P3, proposte da provare) stanno in `data/base/rules/`:
  - la recluta impara in fretta: XP ×1,5 (`progression.xp_recruit_k`);
  - *Stimolanti*: 10 secondi senza soppressione per tutta la squadra, poi −15 di morale a testa; il medico li ridà dopo 60 secondi (`jobs.mor_stims_s`, `mor_stims_after`, `mor_stims_cd`). Si danno dal menu, cliccando sul terreno; la squadra continua l'ordine che aveva;
  - *Sangue freddo*: la squadra recupera il morale 1,5 volte più in fretta e ne perde solo il 60% (`jobs.mor_cold_regen_k`, `mor_cold_loss_k`).
- I numeri del passo P4 (proposte da provare):
  - *Granate* (fuciliere, livello 3): 3 per squadra a settore (`squads.squad_nades`). Nell'assalto, alla porta, ogni fuciliere di livello 3 ne lancia una dalla soglia verso un nemico dentro; scoppia su ciò che colpisce, 133 di danno al centro e 2 m di raggio, e rompe i voxel dell'edificio come un colpo (`nade_dmg`, `nade_blast`, `nade_bld`). La squadra aspetta 2 s alla porta, poi entra (`nade_wait`);
  - *Cassetta attrezzi* (geniere, livello 2): ripara 60 hp, poi va rimessa in ordine per 45 s (`jobs.eng_tbox_hp`, `eng_tbox_cd`); la radio lo dice. Il carro lo ripara solo fermo, sotto 0,5 m/s (`jobs.eng_still`);
  - *Cariche cave* (geniere, livello 3): la carica fa il cratere di 2 volte il suo esplosivo, quindi un varco più grande, e sui mezzi vicini 1,5 volte il danno, attraverso 90 mm di corazza (`config/game.toml [charge] shaped_*`). Sugli uomini colpisce come la carica normale.

**Comandi base** (foglio COMANDI):
- con un clic: *Muovi qui*, *Attacca*, *Entra nell'edificio*, *Entra nel mezzo*;
- con clic e trascina: ancora da definire.

**Il medico (2026-12-09).** Non ha evoluzioni e cresce nel suo mestiere:

| Liv. 1 | Liv. 2 | Liv. 3 |
|---|---|---|
| passivo *Cura*: quando la squadra non è sotto il fuoco, cura lentamente i feriti | comando *Stimolanti*: per qualche secondo la squadra ignora la soppressione (il cono non si allarga, nessuno si inchioda); finito l'effetto, il morale cala un po' | passivo *Sangue freddo*: la squadra recupera il morale più in fretta e lo perde più lentamente |

Il medico è il controaltare del mitragliere: uno inchioda, l'altro rimette in piedi. Le proposte scartate, cioè *Posto di medicazione*, *Soccorso* e *Ripiegamento ordinato*, restano idee per altri mestieri o per i potenziamenti del carro.

**Il geniere (2026-12-09).** Segue la struttura degli altri mestieri: un comando speciale, poi equipaggiamenti.

| Liv. 1 | Liv. 2 | Liv. 3 |
|---|---|---|
| comando *Satchel charge*: carica da 10 m, antifanteria e antiedificio, come un FRAG | equip. *Cassetta attrezzi*: se la squadra è accanto al carro fermo, gli ripara la vita; ha un tempo di ricarica | equip. *Cariche cave*: la satchel fa anche danno anticarro e apre varchi più grandi nei muri |

**Radio (2026-12-09).**
- Una squadra con un esploratore ha copertura radio completa: i suoi uomini non hanno bisogno di essere in portata del carro.
- L'esploratore non fa da ripetitore per le altre squadre.
- La copertura si allarga potenziando la radio del carro, oppure con mezzi dedicati, per esempio la jeep e il semicingolato.

**Squadre omogenee: ogni uomo conta (2026-12-09).** Il comando di un mestiere lo eseguono tutti gli uomini di quel mestiere nella squadra, e l'effetto si somma da solo. Nel *Sopprimi*, 4 mitraglieri sono 4 armi nel cono; con l'*RPG*, ogni anticarro spara il suo razzo. Non ci sono regole aggiuntive.

**Un uomo solo: il potere premuto sulla carta (2026-12-22).** Sulla carta espansa del soldato ci sono i tasti dei suoi poteri. Alla domanda «quando premi un potere sulla carta, chi agisce?» il direttore ha risposto: «Solo lui». Il menu del tasto destro resta com'è: agiscono tutti gli uomini di quel mestiere nella squadra.

- **Agisce solo lui.** I compagni tengono l'ordine che avevano: non lo aspettano, non lo seguono, non lo richiamano. Quando ha finito torna dalla squadra, dove sono gli altri in quel momento.
- **Un ordine nuovo del giocatore alla squadra vale anche per lui** (dal menu, da un clic, da un tasto) e interrompe il suo.
- **Quello che la squadra decide da sé invece no** (il coordinatore, 2026-12-28): finché un suo potere aspetta il punto o il suo ordine è in corso, la squadra non prende un edificio di sua iniziativa, e se ci stava già andando si ferma. Se si ritira da sé, lui resta al suo ordine. Resta fuori la fuga dalla carica nemica: scappano tutti e l'ordine finisce.
- **Valgono i controlli di oggi:** vivo, a piedi, il livello giusto del suo mestiere, il tempo di attesa, le scorte, la radio. Se tiene un edificio, ne esce da solo.
- **Ricognizione** (esploratore): va al punto senza sparare, poi torna, sempre senza sparare.
- **Carica da demolizione** (geniere): va al punto, piazza la carica (cava, dal suo livello 3) e torna.
- **Cura qui** (medico): va al punto e cura chi è lì e i feriti vicini; quando non c'è più nessuno da curare, o le bende finiscono, torna.
- **Stimolanti** (medico): li dà lui, con il suo livello; l'effetto è su tutta la squadra, come dal menu, e l'attesa resta quella della squadra.
- **Sopprimi il settore** (mitragliere): va al vertice del settore e tiene il fuoco sulla punta finché la squadra non riceve un ordine nuovo.
- **RPG** (controcarro): sul mezzo premuto si avvicina finché lo vede a tiro, tira un razzo e torna. Il razzo che tira da sé al mezzo più vicino resta.
- **Colpo antimateriale** (cecchino): si avvicina finché vede il mezzo a tiro, un colpo, poi torna. Un mezzo non corazzato (nessuna faccia dello scafo oltre 15 mm: moto, buggy, tecnica, jeep, camion) va al 50% della velocità per 10 s; su uno corazzato il colpo non basta e lo dice alla radio. Dato alla squadra, lo tira ogni suo cecchino. Il colpo dopo aspetta 20 s: provvisorio, da provare nella partita di prova del direttore (`rules.jobs.amat_cd`).
- **Mine** (controcarro): va al punto e ci posa 6 mine nascoste nel raggio di 10 m, contro mezzi e fanteria (300 di danno e 80 mm da sotto ciascuna, come quelle del posamine del carro); i nemici le fanno saltare a piedi o sulle ruote, noi mai. Poi torna. Dato alla squadra, lo fa ogni suo controcarro. Il campo dopo aspetta 90 s (proposte: `rules.jobs.mines_n`, `mines_cd`).

**Gli effetti di P6, come sono scritti (2026-12-22).**
- *Ricognizione* (esploratore): va al punto di corsa, qualunque sia il passo della squadra; per la vista e l'udito dei nemici conta come l'avanzata lenta (design/percezione-informazione.md §3.2) e in più lo notano alla metà (`rules.jobs.recon_seen_k`); non spara. Se il punto è un edificio senza nemici va alla porta, ci entra e trattiene il fuoco: resta a guardare finché la sua squadra non riceve un ordine nuovo. La ricognizione data alla squadra su un edificio vuoto lo fa occupare a tutta la squadra, con la postura «Non sparare».
- *Visore termico* (esploratore, liv. 3): un nemico nascosto in un velo lo vede fin dove vede, come l'equipaggio del carro con il suo termico. Senza visore l'esploratore lo vede entro i due terzi della portata, come dice la tabella di design/percezione-informazione.md §2.3 (prima di P6 lo vedeva entro un terzo, come ogni soldato, fino al livello 3).

**Gli effetti di P5, come sono scritti (2026-12-22).** Numeri in `data/base/rules/jobs.toml`, il codice in `src/systems/combat.rs` e `src/systems/jobs.rs`.
- *Sopprimi* (mitragliere, liv. 1): mentre tiene il settore, sul nemico visto nel cono mira al 50%; ogni nemico nel cono scende al 50% del suo morale massimo, e non risale oltre finché il fuoco continua. Con le *Munizioni antifanteria* (liv. 2) scende al 25%.
- *Munizioni .50* (cecchino, liv. 2): un riparo leggero non lo protegge più dal suo colpo; ogni colpo su un uomo al riparo toglie uno strato di voxel costruiti (alto un voxel) dalla cella che lo copre, in cima a un riparo basso, a 1,2 m dai piedi su uno alto. Il terreno naturale resta. Provvisorio, da provare nella partita di prova del direttore: su un sacco da 1 m basta un colpo perché non copra più.
- **Assalta l'edificio: da solo non regge, e il gioco lo rifiuta** («Da solo non entro»). Il corpo a corpo di oggi: ogni secondo ogni uomo dentro colpisce con il 45%, e due colpi uccidono. Su 20.000 prove, un uomo solo contro due difensori vince il 2% delle volte (24% con il flashbang); contro tre, quasi mai. Una squadra di quattro contro tre vince l'89% (con il flashbang il 100%). Da decidere con il direttore: vedi «Da decidere».

Il tasto della carta legge lo stato del potere (`jobs::power_state`): pronto, in attesa con i secondi, non ancora aperto con il livello, fuori radio, senza scorte, non ancora nel gioco, non del suo mestiere, caduto, a bordo. Il codice dell'ordine: `orders::give_man`, la coda `orders::ManTasks`.

**Albero dei mestieri (2026-12-09).** Arrivato al livello 2, un soldato può restare nel suo mestiere e prenderne il livello 2, oppure passare al mestiere avanzato:

- fuciliere → mitragliere;
- esploratore → cecchino;
- geniere → anticarro.

Il medico non ha evoluzioni.

Nel gioco (2026-12-21) la scelta ha come ultima riga «Resta [mestiere]»: il soldato tiene il suo mestiere, sale fino a Élite e non gli si offre più nulla. La scelta è definitiva (il direttore, 2026-12-21). La carta del soldato pronto mostra una freccia dorata. La stessa scelta si fa anche nella base, fra le tappe: la caserma ha la sezione «Promozioni».

**Dalle buche si esce sempre (2026-12-23).** Dopo la partita di prova il direttore ha scritto che i soldati restavano chiusi nelle buche: un geniere, rientrato nel cratere della sua carica, ne ha piazzata un'altra e non è riuscito a scappare. Le regole, per noi e per l'Orda:
- *Un uomo chiuso in una buca ne esce arrampicandosi con le mani.* È chiuso quando, camminando senza arrampicarsi, non arriva fuori da un tratto di al massimo 600 celle da 1 m (`pathing.pit_max_cells`): un cratere, crateri uno nell'altro, una trincea chiusa. Allora sale ogni parete di terreno naturale alta fino a 8 m per cella (`scramble_max_m`), dalla buca o a 2 celle da essa (`pit_grow`), a 0,5 m/s (`infantry.scramble_rate`, lo scalatore 1,1). Se una via a piedi c'è, la prende: una rampa, un lato basso.
- *Non diventa un modo per salire.* Una scarpata o una parete di roccia in campo aperto, un muro, un edificio restano come prima: si sale solo per uscire da una buca chiusa. Gli scalatori (cecchino, esploratore) salgono le pareti di roccia come prima.
- *Chi piazza una carica ha una via di fuga.* La miccia dura quanto serve all'uomo più lento per uscire dal raggio della carica sui soldati, più 2 s (`charge.fuse_spare_s`), e mai meno dei 10 s di prima. Chi finirebbe la corsa dentro il raggio va 1,5 m oltre (`charge.clear_m`). Se servirebbero più di 30 s (`charge.fuse_max_s`), per esempio dentro un cortile chiuso da muri, la carica non si piazza e la radio lo dice.
- *Chi è fermo ricalcola.* Un uomo la cui strada finiva prima della meta, dopo che il terreno cambia (una breccia, un cratere), dopo 3 s cerca di nuovo la strada (`infantry.stall_s`).

### 6. I mezzi alleati (2026-12-09)

- **Un mezzo lo guida la squadra che ci sale**: da solo non si muove.
- La squadra porta i suoi mestieri, il mezzo la mobilità e le sue armi. Per esempio, un semicingolato con una squadra di mitraglieri è una base di fuoco mobile.
- Si comanda la squadra, e il mezzo la segue. Il limite resta di 4 squadre.
- **Le armi dei mezzi alleati hanno munizioni infinite**, cannoni compresi. Il loro costo è trovarli, oppure comprarli a caro prezzo.

| Mezzo | Come si trova | Ruolo | Arma | Radio | Corazza |
|---|---|---|---|---|---|
| **Jeep** | relitto, villaggio | esplorazione rapida | mitragliatrice leggera | allarga la copertura | nessuna |
| **Semicingolato** | relitto, campo nemico | trasporto protetto | mitragliatrice pesante | allarga molto la copertura | leggera |
| **Tecnica** | catturata ai predoni | fuoco mobile | mitragliatrice o cannone senza rinculo | — | nessuna |
| **Camion** | relitto, insediamento | logistica: porta Colpi e rottami | — | — | nessuna |
| **Carro di supporto** | relitto da riparare, catturato | appoggio alla fanteria, contro fanteria ed edifici | cannone corto | — | media |
| **Cacciacarri** | catturato, accordo con una fazione | caccia ai corazzati | cannone lungo ad alta penetrazione, brandeggio limitato | — | forte di fronte, debole ai lati |

#### Il brandeggio del cacciacarri (2026-12-21)

Il direttore: «Il cacciacarri deve comportarsi come un vero cacciacarri; brandeggio orizzontale minimo di +/- 10 gradi, verticale di +/-30 gradi».

Il cannone sta in una casamatta e si muove poco. Per mirare più di lato deve girare tutto lo scafo. I cacciacarri veri della guerra:

| Mezzo | Orizzontale | Verticale | Fonte |
|---|---|---|---|
| StuG III Ausf. G | 10° per lato | da −6° a +20° (−8° nel manuale USA) | manuale USA TM-E 30-451; tank-afv.com |
| Jagdpanzer 38(t) «Hetzer» | 11° a destra, 5° a sinistra | da −6° a +10° | lonesentry.com; germanwarmachine.com |
| Pak 39 L/48 (Jagdpanzer IV) | 12° a sinistra, 10° a destra | da −8° a +22° | manuale USA TM-E 30-451 |
| Jagdpanther | 12–13° per lato | da −8° a +14° | manuale USA; onwar.com; Wikipedia |
| SU-100 | 10° per lato | da −3° a +20° | onwar.com |
| ISU-152 | 10° per lato | da −3° a +20° | onwar.com |

Le fonti non sono sempre d'accordo: i manuali e i siti danno un grado o due di differenza. Le schede dei giochi (World of Tanks, War Thunder) non le ho usate.

**Valori del nostro cacciacarri** (`data/base/units.toml`, `[unit.td]`):

- **Orizzontale ±12°** (`gun_arc_deg`): è la media dei veri ed è sopra il minimo del direttore. Oltre, se è fermo, il mezzo gira lo scafo verso il bersaglio a 40° al secondo (`ai.hull_turn_td`) e spara quando il cannone è a 3° dal bersaglio (`aim_tol_deg`). Se si muove, segue la sua strada e non spara fuori dall'arco.
- **Verticale ±30°** (`gun_elev_deg`, `gun_depr_deg`): il valore del direttore. È più largo dei veri (da −3°/−8° a +14°/+20°), perché le distanze del gioco sono corte e gli edifici alti: con i valori veri un bersaglio su un tetto vicino sarebbe irraggiungibile. Un bersaglio più su o più giù non viene colpito.
- Il cannone resta sempre dentro la casamatta: il modello lo libera fino a ±75°.

## Da decidere
- L'assalto premuto sulla carta (2026-12-22): «solo lui» non regge (sezione 5, «Un uomo solo»). Proposte: (a) dalla carta il fuciliere lancia da solo il flashbang o le granate dentro dalla porta, non entra e torna; (b) il tasto dell'assalto sulla carta dà l'ordine a tutta la squadra; (c) nessun tasto d'assalto sulla carta.
- Cosa fa il clic con trascinamento (foglio COMANDI).
