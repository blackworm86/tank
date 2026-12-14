# L'IA dell'Orda: percezione, bande, obiettivi, soppressione (proposta)

Data: 2026-12-02. Stato: **approvato** il 2026-12-02 ("Approvo, A1-A3 subito"): D1-D6 come proposte nel §13, D7
i passi A1-A3 subito, prima delle squadre complete. Dal direttore: "ragioniamo ora sui nemici. Al momento hanno una
logica non leggibile e non so se abbiamo strutturato le loro strategie e tattiche." Il direttore chiede di pensare a
quattro cose: le sfere di aggro, i livelli di organizzazione, gli obiettivi e il terreno, la soppressione. Chiede
anche dei case study.

Dove si costruisce: **in Rust**. Dal 2026-12-02 l'IA dei predoni è congelata nel JS (`production/porting-plan.md`,
congelamento a scaglioni), quindi questo progetto diventa una fase del porting. Le regole già buone del JS sono il
punto di partenza; tutto il resto è nuovo.

Fonti:
- l'analisi del codice JS e Rust (2026-12-02);
- le note di ricerca in `research_notes/Enemy AI case studies/case_studies.md`, con le fonti e il loro grado di
  affidabilità.

---

## 1. Com'è oggi

### 1.1 Il JS: tanta regola, poca struttura

Il prototipo ha molte delle idee giuste, ma sparse. Ogni uomo decide quasi tutto da solo, e il giocatore non vede
perché.

- **Percezione.** In teoria la vista è `raider_sight` 30 m × l'arma, + 2 m per grado. In pratica è tagliata alla
  gittata dell'arma (`unitstep.js:445`), quindi un fuciliere nota il nemico solo entro 20,9 m. Il giocatore può
  stare a 25–30 m senza essere visto, contro il numero scritto nella taratura. La vista è a 360°, senza cono.
- **Allerta.** Un gruppo si allerta:
  - quando un membro sceglie un bersaglio;
  - quando viene colpito;
  - con il railgun o la salva;
  - con una chiamata radio.
  Il cannone normale non fa rumore.
- **Allerta senza percezione.** I gruppi di caccia ricevono la posizione esatta del carro a ogni pensiero: è
  onniscienza, e si sente.
- **Memoria.** C'è un solo punto noto per gruppo (`g.known`). Dopo 14 s senza vederlo, il primo uomo che se ne accorge
  azzera l'allerta e torna a casa; gli altri restano dove sono (`unitstep.js:493-504`).
- **Guinzagli.** I limiti di distanza dei gruppi stanno in due tabelle che non coincidono: campo 22 o 28 m, forte 11
  o 14. Pattuglia 36 e caccia illimitato.
- **Organizzazione.**
  - Il gruppo ha un capo (doctrine.js), una qualità da 1 a 5 e un piano ogni 2,5 s con i ruoli: inchioda, aggira, razzo,
    cerchia, ritirata.
  - Le metà del gruppo si danno il cambio ogni 5 s, ma la metà ferma si blocca e basta: non è un vero "uno spara,
    l'altro si muove".
  - Fra gruppi c'è solo la chiamata di rinforzo.
  - Non c'è formazione e non c'è un percorso di squadra: ognuno fa il suo A*.
- **Tipi speciali.** Cecchino, mortaio, lanciafiamme e cani hanno un loro `think` che passa prima del piano del gruppo.
  Il ruolo che il gruppo dà loro non fa niente, e il lanciafiamme e il razzo attraversano lo scoperto senza cercare
  copertura.
- **Soppressione.** È un timer di 2,5 s, acceso da ogni colpo di mitragliatrice o da un'esplosione: mira × 0,5,
  velocità × 0,6, morale −6/s. **Nessun nemico cerca di sopprimere apposta.** "Inchioda" vuol dire solo "stai nella
  fascia di tiro e spara". Il morale c'è ed è buono (soglie, gradi, resa).
- **Leggibilità.** C'è già:
  - la radio "Contatto! … a ore X";
  - il segno del capo;
  - "soppresso" sopra i predoni;
  - il cerchio d'arrivo del semovente.
  Manca:
  - lo stato di allerta visibile;
  - chi aggira e chi inchioda;
  - "soppresso" sopra i nostri uomini.

### 1.2 Rust: una pattuglia di tre fucilieri

La fetta verticale ha portato solo il minimo:
- una banda di 3 `r_rifle` che gira per quattro punti;
- vista 30 m con la linea di vista sulle altezze;
- allerta per vista o per colpo;
- 14 s di calma;
- la fascia a 0,75 della gittata, la copertura cercata ogni 3 s;
- il tuffo di lato davanti al carro;
- la ritirata al 60 % di perdite.

Mancano morale, soppressione, ruoli, capi, tipi speciali e guinzagli. Ci sono anche alcuni difetti:
- la ritirata non finisce mai;
- due uomini possono scegliere lo stesso posto (`claim_spot` riceve una lista vuota);
- ogni esplosione che ferisce un predone gli rivela la posizione esatta del carro.

È il punto giusto per rifare l'IA con una struttura: c'è poco da buttare.

---

## 2. Cosa insegnano gli altri giochi

Le note complete, con le fonti, sono in `research_notes/Enemy AI case studies/case_studies.md`. Qui ci sono solo le
idee che usiamo.

Affidabilità delle fonti:
- **[P]** fonte primaria (sviluppatori, GDC, articoli tecnici);
- **[S]** fonte secondaria (stampa, riassunti di talk);
- **[C]** conoscenza nota del gioco, non riverificata in questa ricerca.

| Gioco o tecnica | Cosa fa | Cosa ne prendiamo |
|---|---|---|
| **Halo 2-3** (Bungie, Isla GDC 2005/2008) [P/S] | L'IA ragiona su un mondo *creduto*, che può essere sbagliato; incontri brevi (circa 30 s); in Halo 3 le squadre scendono su compiti con priorità e capienza ("massimo 2 sul fianco"). I costi grossi sono raggi di vista e percorsi. | Memoria dei contatti che può sbagliare; compiti con capienza; budget sui raggi. |
| **Killzone** (Guerrilla, Straatman 2005; tesi 2007) [P] | Tre livelli: comandante, capo gruppo, soldato. Le posizioni si scelgono con un punteggio: copertura e linea di fuoco verso la minaccia principale. Percorsi tattici che pesano l'esposizione. | I tre livelli; il punteggio delle posizioni; il percorso che evita il fuoco. |
| **F.E.A.R.** (Orkin GDC 2006) [P, solo estratti] | Pochi stati e un pianificatore. Comportamenti di squadra (avanza di copertura in copertura, aggira, sopprimi). La coordinazione è in parte un'*illusione*: le frasi radio ("Ci aggira!") annunciano quello che fanno, e il giocatore lo legge come intelligenza. | Annunciare le intenzioni: costa poco e vale molto. |
| **Brothers in Arms** (Gearbox) [S] | "Trova, inchioda, aggira, finisci." La soppressione è il passo "inchioda"; un indicatore sopra il nemico mostra quanto è soppresso. I recensori notano che i nemici aggirano poco. | La dottrina in quattro tempi, per l'IA e per il giocatore; l'indicatore di soppressione visibile. |
| **Company of Heroes** (Relic) [S/C] | Coperture leggere e pesanti visibili a terra; soppressione → inchiodati (non si muovono, sparano male); ritirata a un punto sicuro. Nella campagna i nemici corrono negli edifici quando sono attaccati, ripiegano su punti forti e si raggruppano (diario 7 [P]). | Stati di soppressione a gradini, ben visibili; ripiegare e raggrupparsi invece di morire sul posto. |
| **Close Combat / Combat Mission** [C, S] | Ogni soldato ha un morale con molti stati (inchiodato, rannicchiato, in panico, rotto); la soppressione è un valore separato che pesa sul morale. | Soppressione e morale separati, ma collegati. Tre stati visibili invece di nove. |
| **WARNO / Steel Division** (Eugen) [P blog] | La soppressione è uno *stress*: ogni colpo in arrivo lo alza e abbassa la precisione; allo stress massimo la fanteria è inchiodata; la corazza ne riduce l'effetto. | Un contatore continuo, non un timer. |
| **Total War** [S/F] | Il morale cala per i fianchi, il retro e gli alleati in rotta, a catena. | La rotta di una banda pesa sulle bande vicine, con un tetto. |
| **XCOM** (Firaxis, GDC 2013) [S] | Le posizioni hanno un punteggio: distanza, copertura, fianco, vicinanza agli alleati. Il "pod" si attiva tutto insieme quando uno vede. | Il punteggio delle posizioni; l'attivazione di banda. |
| **Ghost Recon Future Soldier** (Dave Mark 2011) [S] | I nemici prima provano ad aggirare, altrimenti ripiegano su una copertura migliore. Essere aggirati è una frustrazione *giusta*. | L'aggiramento come tratto di alcune bande, ben annunciato. |
| **Horizon Zero Dawn** (Guerrilla 2019) [S] | Una lavagna di gruppo aggiornata lentamente: un'uccisione non allerta il branco se nessuno la nota; un tetto ai ruoli. | La lavagna dei contatti, lenta, che vede solo quello che i membri vedono. |
| **Utilità (Dave Mark)** [S] | Ogni scelta ha un punteggio fatto di considerazioni pesate, più un *momento* che fa tenere una scelta presa. | Le scelte della banda e del comandante. |
| **HPA\*, campi di flusso** [P] | Percorsi gerarchici fino a 10 volte più veloci dell'A* (entro l'1 % dell'ottimo); un campo di flusso per molte unità. | Un percorso per squadra, non per uomo. |

La lezione che torna in quasi tutte le fonti: **l'intelligenza che il giocatore vede è quella che il gioco gli
annuncia.** Un aggiramento che nessuno nota non esiste; un "Ci aggirano a sinistra!" con una freccia rossa vale più di
un algoritmo migliore.

---

## 3. La proposta in breve

- **Tre livelli**, come i nostri:
  - il **Capo dell'Orda** sul settore;
  - la **banda** (3-8 uomini con un capo, come una nostra squadra);
  - l'**uomo**.
- Ogni livello decide solo quello che gli spetta, al suo ritmo.
- **La banda pensa e si muove come una squadra:**
  - un percorso, una formazione;
  - due nuclei: la *base di fuoco* inchioda, la *manovra* aggira o avanza;
  - uno stato visibile sopra il capo.
- **Sfere chiare** per ogni banda:
  - vista, udito, ingaggio, guinzaglio;
  - una regola scritta per abbandonare.
- **Niente onniscienza:** la banda sa solo quello che i suoi uomini vedono o sentono, e quello che la radio le dice.
- **La soppressione diventa un contatore**, uguale per i due lati. L'Orda la usa apposta: prima inchioda, poi aggira.
- **Tutto si annuncia:**
  - simboli di stato;
  - radio;
  - frecce di manovra quando la banda che manovra è vista;
  - "soppresso" e "inchiodato" anche sui nostri.

---

## 4. Le sfere: vedere, sentire, ingaggiare, lasciare

### 4.1 Gli stati di una banda

| Stato | Simbolo sopra il capo | Cosa fa |
|---|---|---|
| **Tranquilla** | nessuno | posto, pattuglia o viaggio; guarda il suo settore |
| **Sospettosa** | `?` giallo | ha sentito o intravisto: si ferma, si mette al coperto e manda 1-2 uomini a guardare verso il punto |
| **Ingaggio** | `!` rosso | ha un contatto vero: sceglie un compito di combattimento (§6) |
| **In ricerca** | `?` rosso | ha perso il contatto: va all'ultimo punto noto con cautela, per un tempo limitato |
| **In ripiegamento** | freccia bianca indietro | torna al punto di raccolta, poi si riorganizza |

Le transizioni:
- **da tranquilla a sospettosa:** un rumore, o un nemico visto oltre `notice` ma dentro la vista piena;
- **da sospettosa o tranquilla a ingaggio:** un nemico visto entro `notice`, o un uomo colpito;
- **da ingaggio a ricerca:** nessuno vede un nemico da `lose_s`;
- **da ricerca a tranquilla:** finito `search_s` (tutta la banda torna, non un uomo solo);
- **ritirata:** per morale (§8), da qualsiasi stato di combattimento.

### 4.2 I raggi (proposta, in `config/game.toml` `[ai]`)

| Sfera | Valore proposto | Note |
|---|---|---|
| Vista piena (`sight_m`) | 32 m fanteria; cecchino 55; mezzi 38 | **non** tagliata dalla gittata. +2 m per grado; +fino a 12 m dall'alto; fumo e chiome la bloccano |
| Vista con cono (`fov_deg`) | ~~140° davanti, 360° in ingaggio~~ | **sostituita** (2026-12-14): coni per stato, 180° in combattimento; vedi `design/percezione-informazione.md` §2.1 |
| Notare (`notice_k`) | ~~0,65 della vista per carro lento, esploratore fermo, uomo strisciante~~ | **sostituita** (2026-12-14): contatore d'avvistamento; vedi `design/percezione-informazione.md` §3 |
| Udito: cannone (`hear_gun_m`) | 90 m | dà un punto sbagliato di ±12 m: sospetto, non contatto |
| Udito: mitragliatrice (`hear_mg_m`) | 55 m | ±8 m |
| Udito: motore del carro veloce (`hear_engine_m`) | 35 m | ±6 m |
| Ingaggio (`engage_k`) | la banda apre il fuoco entro 0,9 della gittata; l'imboscata entro `ambush_fire_m` 26 m | |
| Guinzaglio (`leash_m`) | campo 30, forte 15, imboscata 18, pattuglia 40 dalla rotta, caccia e rinforzo nessuno | **una** tabella sola |
| Memoria (`lose_s`, `search_s`) | 8 s senza vedere → ricerca; 20 s di ricerca → torna | il 14 s di oggi diviso in due tempi leggibili |

### 4.3 Come ingaggia

Una banda in ingaggio non insegue la cosa più vicina. Il capo sceglie un **bersaglio di banda**, con un punteggio:
- **la minaccia che può battere:** una banda senza armi anticarro non insegue il carro. Lo evita, si nasconde, o
  aspetta un compagno col razzo;
- **il bersaglio esposto:** una squadra in movimento allo scoperto vale più di una al coperto;
- **il bersaglio isolato:** fuori dal raggio radio del carro, o lontano dagli altri;
- **la vicinanza al suo compito:** il campo difende l'area, la caccia cerca il carro.

Gli uomini sparano al bersaglio di banda se lo vedono. Altrimenti sparano a ciò che vedono, ma restano nel posto che
la banda ha dato loro.

### 4.4 Quando lascia (le regole per abbandonare)

1. Il nemico esce dal guinzaglio: la banda **non** lo segue oltre. Tiene la posizione al bordo del guinzaglio e, dopo
   `lose_s`, torna.
2. Nessuno lo vede da `lose_s`: si passa alla ricerca, poi si torna.
3. Il morale cede (§8): la banda ripiega.
4. Il compito cambia (§7): il Capo la richiama, per esempio a rinforzare un campo.
5. **Bersaglio troppo forte:** il carro a meno di 15 m senza un'arma anticarro nella banda. La banda si sposta al
   coperto lontano dal muso del carro (oggi è il tuffo di lato, che diventa un compito di banda).

### 4.5 Come difende una posizione

Un campo o un forte ha una **zona di difesa**, un cerchio con il raggio del guinzaglio, e dei **posti**: le coperture
migliori verso le vie d'accesso, calcolate una volta quando nasce la mappa.

- **Tranquilla:** metà degli uomini sui posti, gli altri a riposo al centro.
- **Ingaggio:** tutti ai posti che guardano verso il contatto. La mitragliatrice va al posto con il campo di tiro più
  lungo.
- **Contrattacco:** un nemico entra nella zona, o una squadra nemica è inchiodata dentro i 35 m. La riserva esce con
  la dottrina del §6, poi torna.
- **Perdite oltre `reinforce_loss`:** la radio chiama una banda tranquilla vicina (come oggi nel JS), che arriva come
  *rinforzo*.
- **Il punto di raccolta** è dietro il campo: chi ripiega va lì, non nel nulla.

---

## 5. Livelli di organizzazione

### 5.1 Il Capo dell'Orda (uno per settore)

- **Ritmo:** pensa ogni 1 s.
- **Cosa vede:** non vede la mappa. Ha la **lavagna dei contatti**: quello che le bande hanno visto o sentito, con età
  e incertezza. La lavagna invecchia; un contatto vecchio diventa un cerchio più largo.
- **Cosa decide:** dà alle bande i **compiti**, ognuno con una capienza:

  | Compito | Capienza | Chi |
  |---|---|---|
  | Difendi (campo, forte) | le bande del campo | fisse |
  | Pattuglia | 1 banda per rotta | bande libere |
  | Imboscata | 1 per punto di passaggio | qualità ≥ 2 |
  | Rinforza | 1-2 per chiamata | la banda tranquilla più vicina entro 90 m |
  | Caccia | dall'arrivo dell'Orda: tutte le ondate | ondate |
  | Raccogli e riorganizza | chi ha ripiegato | bande sotto metà |

- **La caccia non è onnisciente.** La banda va verso l'ultimo contatto della lavagna. Se la lavagna è vuota, va verso
  un'ipotesi: la direzione da cui il carro è entrato, o l'ultimo rumore di cannone. Una pattuglia di motociclette che
  vede il carro lo "segnala" alla radio, e il giocatore sente: "L'Orda ci ha trovati".
- **Momento:** un compito si cambia solo se il nuovo punteggio supera il vecchio di un margine (`task_margin`). Così
  nessuno fa avanti e indietro.

### 5.2 La banda (3-8 uomini con un capo)

La banda è lo specchio di una nostra squadra.
- **Il capo** decide ogni 0,5 s, a turno fra le bande. Calcola **un percorso per nucleo**, non uno per uomo.
- **Due nuclei**, quando ci sono almeno 4 uomini:
  - la **base di fuoco**: mitragliatrice, fucili, mortaio vicino, cecchino;
  - la **manovra**: fucili, razzo, lanciafiamme, cani.
- **Formazione:**
  - in viaggio, colonna o cuneo, con posti relativi al capo;
  - in combattimento, ogni uomo ha uno **spazio** (un cerchio di 4-6 m) dato dal capo, e dentro lo spazio sceglie lui
    la copertura (§5.3).
  - Due uomini non prendono la stessa copertura: la banda tiene la lista dei posti presi, e così si corregge il difetto
    di `claim_spot` in Rust.
- **Il capo morto:** dopo 3-12 s (secondo la qualità, come nel JS) un altro prende il comando. Fino ad allora la banda
  tiene la posizione e i nuclei tornano "inchioda".
- **La qualità (1-5) decide quali compiti sa fare:**

  | Qualità | Sa fare |
  |---|---|
  | 1 (marmaglia) | inchiodare e caricare |
  | 2 | anche la ricerca a coppie |
  | 3 | base di fuoco e manovra, a balzi |
  | 4 | anche l'aggiramento sui due lati e il fumo |
  | 5 | anche il contrattacco d'élite (come nel JS) |

### 5.3 L'uomo

- **Ritmo:** pensa ogni 0,25-0,4 s.
- **Cosa fa:** vede, spara, sceglie la copertura **dentro il suo spazio**: il punteggio di `bestSpot`, ristretto a un
  raggio piccolo, quindi molto più economico. Reagisce alla soppressione e al morale (§8).
- **I tipi speciali diventano capacità della banda**, non un'IA a parte:
  - il **cecchino** è un posto di base di fuoco su un'altura;
  - il **mortaio** risponde alle richieste di fuoco del capo, su ciò che la banda vede;
  - il **razzo** fa parte della manovra contro un mezzo;
  - i **cani** sono la punta della manovra, o una banda di caccia a sé;
  - i **mezzi** fanno banda da soli o con la fanteria che portano.

---

## 6. Obiettivi, percorsi e terreno: la dottrina dell'Orda

### 6.1 Trova, inchioda, aggira, finisci

Il ciclo di una banda in ingaggio con qualità ≥ 3:

1. **Trova:** il contatto entra nella lavagna. La banda dichiara "Contatto a ore X" alla radio.
2. **Inchioda:** la base di fuoco prende i posti verso il bersaglio e **spara per sopprimere** (§7.2), anche senza
   vederlo, sull'ultimo punto noto. La manovra aspetta al coperto.
3. **Aggira:** il capo sceglie un punto d'aggiramento (§6.3) e lo dichiara con la radio e la freccia. La manovra parte
   quando:
   - il bersaglio è almeno *soppresso*, oppure
   - sono passati `fix_wait_s` (6 s).
   Si muove a balzi, da copertura a copertura.
4. **Finisci:** la manovra apre il fuoco dal fianco; la base di fuoco tiene. Se il bersaglio ripiega, la banda avanza
   di un posto, ma non oltre il guinzaglio.

Le bande con qualità 1-2 fanno solo i passi 1, 2 e 4: inchiodano e caricano. Così la differenza fra marmaglia e veterani
si vede.

### 6.2 Il percorso tattico

- **Il percorso** resta l'A* sulla griglia di 1 m, uno per nucleo, con un costo in più per le celle **esposte**.
- **La mappa d'esposizione:** a ogni contatto noto, le celle che quel contatto vede entro la sua gittata. La si calcola
  su una griglia di 2 m, ogni 0,5 s, solo attorno alle bande in ingaggio.
- **Il costo:** `cost += expose_k × esposizione` (proposta: `expose_k` 3). La manovra preferisce i fossi, i muri e le
  case. La base di fuoco no: deve vedere.
- **Il muso del carro:** chi porta il razzo paga di più le celle davanti al cannone del carro (l'arco di ±45°).

### 6.3 Il punto d'aggiramento

Il capo prova 6-10 punti su un arco a 70°-130° dalla linea "bersaglio → base di fuoco", da entrambi i lati, alla fascia
di tiro della manovra. Ogni punto ha un punteggio:

```
punteggio = w_cov × copertura_al_punto − w_exp × esposizione_media_del_percorso
            − w_len × lunghezza / velocità + w_ang × angolo_dal_fronte_del_bersaglio
            − w_ally × vicinanza_ad_altri_aggiramenti
```

Vince il punto migliore se supera `flank_min`. Altrimenti niente aggiramento: la banda inchioda e aspetta, oppure
chiama il mortaio. Due bande non aggirano dallo stesso lato: è la capienza del Capo.

### 6.4 Il terreno

- **Altezza:** un posto alto dà più vista e più punteggio (come `foe_high_k` del JS).
- **Edifici:** la base di fuoco li usa come posti (finestre); la manovra li usa per passare coperta.
- **Coperture distruttibili:** un posto la cui copertura è appena crollata perde il punteggio, e la banda ne cerca un
  altro. Il crollo sopprime chi c'era dietro.
- **Mezzi:** si mettono in scafo nascosto dietro una cresta (come oggi nel JS) e girano attorno come cavalleria
  leggera.

---

## 7. La soppressione

### 7.1 Il modello: un contatore per uomo, uguale per i due lati

- **Il contatore** `S` va da 0 a 100.
- **Ogni colpo che passa entro `near_m` (1,5 m) o colpisce aggiunge:**
  - fucile 4; mitragliatrice 7;
  - scheggia o granata 25 × vicinanza; cannone 40 × vicinanza;
  - fuoco vicino 10/s.
- **Copertura:** la pesante dimezza l'aggiunta, la leggera la riduce di un quarto. Il grado la riduce del 10 % per
  livello.
- **Recupero:** cala di `recover` 12 punti al secondo, dopo 1,5 s senza colpi.

**Gli stati, visibili sopra l'uomo e sopra la squadra:**

| Stato | Soglia | Effetto |
|---|---|---|
| normale | < 35 | — |
| **soppresso** | ≥ 35 | mira × 0,6, velocità × 0,7, non avanza allo scoperto, cerca copertura |
| **inchiodato** | ≥ 75 | a terra, non si muove, spara solo a chi è entro 10 m, morale −5/s |

La soppressione della squadra è la media dei suoi uomini. La banda nemica la legge per decidere quando muovere la
manovra.

### 7.2 L'Orda sopprime apposta

- **Il compito "sopprimi"** della base di fuoco: la mitragliatrice e i fucili sparano su un'**area** (l'ultimo punto
  noto della squadra) anche senza vederla, a raffiche, finché la squadra non è inchiodata o per `suppress_s`. I colpi
  non devono colpire: devono passare vicino.
- **Il bersaglio da sopprimere:**
  - la squadra che si muove allo scoperto;
  - la squadra che spara di più alla banda;
  - la mitragliatrice del giocatore, se si vede.
- **Il razzo aspetta la soppressione** prima di uscire (come `rocketWaits` del JS, ma letto dal contatore).
- **Il mortaio:** il capo lo chiama su una squadra che resta al coperto pesante più di 10 s.

### 7.3 L'Orda reagisce alla soppressione

- **Banda soppressa** (media ≥ 35): la base di fuoco risponde al fuoco; la manovra si ferma al coperto.
- **Banda inchiodata:**
  - chiama il mortaio, se lo ha;
  - getta fumo (qualità ≥ 4);
  - ripiega di un posto.
- **Uomo inchiodato allo scoperto:** striscia verso la copertura più vicina, invece di stare fermo a morire.

### 7.4 Perché è giusto anche per il giocatore

Lo stesso contatore vale per le nostre squadre. Le mitragliatrici dei predoni inchiodano i nostri uomini e lo si vede
("inchiodato" sopra la squadra, la barra sulla scheda). Il giocatore impara la dottrina perché la subisce: per
liberare una squadra inchiodata deve sopprimere chi la inchioda, o coprirla col carro.

---

## 8. Morale, ripiegamento, rotta

- **Il morale individuale del JS resta:** soglie per addestramento, colpi, compagni morti, capo morto, recupero al
  coperto.
- **Morale di banda** = media dei vivi, con il capo che pesa doppio. Le soglie:
  - **scossa** (< 50): niente aggiramenti, solo inchiodare;
  - **ripiega** (< 30, o perdite ≥ `retreat_loss`): la banda torna al punto di raccolta, ancora sparando se il grado
    lo consente;
  - **in rotta** (< 15): corre via. La marmaglia si arrende entro 7 m (come nel JS).
- **Il ripiegamento finisce.** Al punto di raccolta, dopo `regroup_s` (15 s) senza colpi, la banda si riorganizza:
  - si unisce a un'altra banda sotto metà, oppure
  - riceve dal Capo il compito "difendi" lì.

  Così si corregge il difetto della ritirata infinita in Rust.
- **Effetto a catena, con un tetto:** una banda in rotta entro 25 m toglie 10 al morale delle bande vicine, al più una
  volta ogni 10 s.

---

## 9. Leggibilità: ciò che il giocatore vede

**Simboli sopra il capo di ogni banda vista:**
- `?` giallo: sospetto;
- `!` rosso: ingaggio;
- `?` rosso: ricerca;
- freccia: ripiega.

**Il segno del capo** c'è già.

**Frecce di intenzione**, solo quando il giocatore vede la banda che manovra:
- una freccia rossa tratteggiata dal nucleo di manovra al suo punto d'aggiramento;
- un ventaglio arancione dalla base di fuoco all'area che sopprime.

**Radio:**
- "Contatto a ore X" (c'è già);
- "Ci aggirano a sinistra!";
- "Mitragliatrice nemica ci inchioda";
- "L'Orda ci ha trovati";
- "Ripiegano".

**Sopra le nostre squadre:** "soppresso" e "inchiodato", e una barra di soppressione nella riga della squadra.

**Pannello F3 (sviluppo):**
- le sfere di ogni banda (vista, notare, udito, guinzaglio);
- il compito;
- il punto d'aggiramento;
- la mappa d'esposizione.

Serve a tarare e a capire quello che si vede.

---

## 10. Costi: quanto può spendere l'IA

**Budget:** l'IA nemica sta sotto **2 ms per passo** con 60 nemici in 10 bande. Oggi il frame medio è 1,9-2,7 ms,
con un tetto di 16,6 ms.

**Ritmi a turno:** ogni passo pensa solo una parte delle bande e degli uomini (round robin).

| Livello | Ritmo |
|---|---|
| Capo | 1 Hz |
| Banda | 2 Hz |
| Uomo | 3-4 Hz |
| Mappa d'esposizione | 2 Hz, solo vicino alle bande in ingaggio |

**Percorsi:**
- un A* per nucleo;
- la memoria delle mete irraggiungibili (c'è già in Rust).
- Più avanti, se le mappe grandi lo chiedono, un livello gerarchico (HPA*) o un campo di flusso per le ondate.

**Raggi di vista:**
- si guardano solo i nemici entro la vista;
- per ogni coppia la risposta si tiene 0,3 s;
- la lavagna si aggiorna dai risultati, non con nuovi raggi.

**Coperture:** la ricerca è ristretta allo spazio dell'uomo (4-6 m), non ai 9 m attorno a lui.

---

## 11. Valori di taratura (`[ai]` in `config/game.toml`)

| Gruppo | Valori |
|---|---|
| Vista | `sight_m`, `sniper_sight_m`, `veh_sight_m`, `fov_deg`, `notice_k` |
| Udito | `hear_gun_m`, `hear_mg_m`, `hear_engine_m` (con i loro errori) |
| Ingaggio e memoria | `engage_k`, `ambush_fire_m`, `lose_s`, `search_s` |
| Guinzagli | `leash_m.{camp, fort, ambush, patrol}` |
| Compiti | `task_margin` |
| Dottrina | `fix_wait_s`, `suppress_s` |
| Esposizione | `expose_k`, `expose_cell_m`, `flank_arc`, `flank_min`, pesi dell'aggiramento |
| Soppressione | `near_m`, gli incrementi per arma, `recover`, `sup_soft`, `sup_pin`, effetti |
| Morale di banda | `retreat_morale`, `rout_morale`, `retreat_loss`, `regroup_s`, `chain_r`, `chain_hit`, `chain_cd` |
| Ritmi | ritmi dei tre livelli, budget in ms |

Ogni valore ha accanto la sua fonte (la chiave del JS, o questo documento).

---

## 12. Piano in Rust, per passi

Ogni passo si chiude con test verdi, una corsa automatica, uno screenshot e il via del direttore.

| Passo | Cosa | Prova |
|---|---|---|
| **A1** | Percezione: stati di banda, vista non tagliata dalla gittata, udito con errore, lavagna dei contatti, memoria e ricerca, guinzagli in una tabella; F3 con le sfere | test: la banda nota a 32 m e non a 33; sente il cannone a 90 m con errore; dopo 8 + 20 s tutta la banda torna. Screenshot di F3 |
| **A2** | La banda: capo, formazione, un percorso per nucleo, posti esclusivi, cambio del capo; più bande su una mappa | test: nessun posto condiviso; un percorso per nucleo; la banda arriva compatta |
| **A3** | Soppressione a contatore per i due lati, stati visibili; morale di banda; ripiegamento che finisce | test: la mitragliatrice inchioda una squadra allo scoperto in meno di 4 s; la copertura pesante dimezza; la banda ripiega e si riorganizza |
| **A4** | Dottrina: base di fuoco e manovra, compito "sopprimi", mappa d'esposizione, punto d'aggiramento, frecce e radio | corsa `--ai`: una banda di qualità 3 inchioda una nostra squadra e la colpisce dal fianco entro 40 s; la marmaglia carica |
| **A5** | Capo dell'Orda: compiti con capienza, rinforzi, caccia senza onniscienza, rotta a catena | test: due bande non aggirano dallo stesso lato; la caccia senza contatti va verso l'ultimo rumore |
| **A6** | Tipi speciali come capacità: cecchino, mortaio, razzo, cani, mezzi | un test per tipo |
| **A7** | Taratura e misura: 60 nemici, AI ≤ 2 ms per passo | corsa di carico |

Stima: 6-8 sedute. Si inserisce nel porting dopo le squadre complete (P10), che portano la soppressione del nostro
lato. In alternativa A1-A3 subito, perché oggi la fetta ha già combattimento e soppressione mancante (D7).

---

## 13. Decisioni del direttore

- **D1, onniscienza della caccia:** proposta: no. Le ondate cercano dall'ultimo contatto o rumore, e le moto
  esploratrici "trovano" il carro con un annuncio.
- **D2, cono di vista:** proposta: 140° in tranquillità, 360° in ingaggio. Rende possibili gli agguati alle spalle;
  costa poco. **Sostituita il 2026-12-14** da `design/percezione-informazione.md` §2.1: coni per stato, 180° in
  combattimento, 120° in marcia.
- **D3, frecce di intenzione:** proposta: visibili solo quando la banda che manovra è vista dal giocatore. In
  alternativa sempre (più leggibile, meno realistico) o mai.
- **D4, soppressione uguale per i due lati:** proposta: sì. Cambia anche il nostro lato: le nostre squadre si
  inchiodano.
- **D5, il Capo dell'Orda come personaggio:** solo una regola, oppure un capo con nome e voce alla radio ("Il Macellaio
  manda i cani")? Proposta: regola ora, personaggio con la campagna.
- **D6, resa:** tenere la resa della marmaglia (come nel JS)? Proposta: sì.
- **D7, quando:** dopo le squadre complete (P10), o i passi A1-A3 subito? **Deciso: A1-A3 subito.** A3 porta la
  soppressione a contatore anche sulla squadra del giocatore che c'è già in Rust; A4-A7 seguono dopo il via del
  direttore su A3.

Le decisioni D1-D6 sono approvate come proposte.
