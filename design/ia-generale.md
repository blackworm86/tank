# Il generale dell'Orda

**Stato:** approvato dal direttore il 2026-12-20, con le decisioni da Q1 a Q12 (§8). Restano da confermare Q13 e Q14,
che passano al design delle fazioni, Q15 (serve al passo G5) e Q16 (serve al passo G4): fino a parere contrario vale il
consiglio scritto. Il build segue il piano del §9.
**Supera:** `design/percezione-informazione.md` §8 (il comandante di oggi) e `design/regolamento.md` §8.7, §9.4, §9.9;
cambia il §9.11 (le ondate non pagano, §4.3).
**Tiene:** tutta la percezione (coni, contatore, rapporti, intercettazioni, posto radio): il generale continua a sapere
solo ciò che gli viene riferito. I riferimenti a file e righe valgono al commit `561f80d1`.

Il direttore, 2026-12-20: «non c'è ancora una ai generale ben sviluppata per i nemici. Vedo ancora nemici che
attaccano in massa, o si raggruppano in "cluster" che non fanno nulla, e il "generale" nemico non da comandi
intelligenti. Inoltre mancano le basi nemiche, FOB, prigioni da liberare, radio da distruggere, e diversi task che il
nemico porta avanti di tappa in tappa».

Vincoli già decisi: i soldati e i mezzi nemici valgono meno dei nostri e la loro forza è il numero; il nemico è
intelligente ma non imbattibile. Il terzo vincolo, «il gioco deve reggersi anche senza fazioni», è caduto il 2026-12-20: il
direttore vuole cominciare a mostrare le altre fazioni (§5).

---

## 1. Diagnosi

### 1.1 Come ho misurato

Una sonda temporanea ha fatto giocare l'Orda su **36 tappe a moduli vere**: quattro aspetti della campagna (verde,
deserto, montagna, città), tre semi (3, 1955, 77), tre livelli del comandante (1, 2, 3). Per ogni tappa: le bande della
missione, i campi come li mette `campaign::sector::setup`, il comandante schierato, dieci minuti di gioco a passi di
`Battle::step`, quattro ondate dal minuto 7.

Limiti da tenere presenti:

- **Il giocatore della sonda è finto.** Carro e uomini non muoiono, sparano solo fucili e coassiale (niente cannone), il
  carro risale la strada a 1,5 m/s e si ferma quando una banda combatte entro 45 m. Gli scontri quindi non finiscono: i
  picchi di predoni attorno al carro sono un tetto, non la media di una partita.
- **Niente mezzi dell'Orda**, niente dottrine di fazione.
- **Non ho guardato il gioco a finestra.** Il banco `--banco` non serve a questa diagnosi: gioca scontri singoli su un
  campo piatto, senza luoghi e senza comandante.

La sonda e il suo registro stanno nella cartella delle note condivise, sotto `ia-generale/`; non sono nel repo.

### 1.2 I difetti

| # | Difetto | Misura | Causa nel codice |
|---|---|---|---|
| D1 | **Bande enormi che si muovono come un blocco.** Un campo è una banda sola, un'ondata pure | In tutte le 36 tappe la banda più grande ha 18-23 uomini; le ondate ne hanno 11-14. Le nostre squadre ne hanno 4 | `src/campaign/sector.rs:500-502` (un `horde_band` per campo), `:673-684` (uno per ondata) |
| D2 | **La carica è di tutti insieme.** Una banda di qualità 1-2 manda ogni uomo alla carica dopo 9 s | Fino a 37 uomini in carica nello stesso istante; tra 9 e 32 in 34 tappe su 36. Il banco lo conferma (A5: carica nel 98% dei casi) | `src/systems/combat.rs:2521-2528` |
| D3 | **Nessuno decide quanti vanno.** Ogni banda che sente uno sparo va a vedere, ingaggia e insegue fino a tre volte il suo guinzaglio. Il comandante aggiunge una banda a ogni pensiero, senza contare chi c'è già | Fino a 10 bande in scontro insieme; fino a 70 predoni entro 35 m dal carro al livello 3, 39 al livello 1 | udito 40-90 m in `data/base/rules/ai.toml`; inseguimento ×3 in `src/systems/ai.rs:32`; regole 1 e 2 in `src/systems/command.rs:354-374` |
| D4 | **Arrivati, si fermano.** La banda senza un punto d'aggiramento resta a «inchiodare» per sempre: non assalta, non ripiega, non dà il cambio | Verde, seme 3, livello 3: 71 uomini di 7 bande entro 25 m dal carro, 69 fermi, al minuto 5; uguale al minuto 8 | `src/systems/combat.rs:2576` («inchioda (nessun aggiramento)») |
| D5 | **Gli ammassi di bande ferme.** Riserva, guardia del posto radio e capi delle pattuglie stanno sullo stesso punto esatto | In 25 tappe su 36 almeno tre bande calme entro 10 m l'una dall'altra; fino a 6 bande, o 85 uomini in 5 bande, per 8-10 minuti su 10 | `src/systems/command.rs:295-309` (riserva e pattuglie sugli stessi luoghi), `src/systems/combat.rs:1452-1457` (un solo punto per tutti) |
| D6 | **Il generale quasi non parla.** Il livello è quello del settore: 1 nelle prime tre colonne, cioè riserva zero e un ordine ogni 12 s. E può comandare solo riserve e pattuglie | Livello 1: zero ordini in 10 tappe su 12 (al massimo 2). Livello 2: da 0 a 5, zero in 5 su 12. Livello 3: da 3 a 14. In città, zero ordini in tutte le tappe ai livelli 1 e 2 | `src/campaign/sector.rs:483`; `free()` in `src/systems/command.rs:315-317`; aggirare e seconda linea solo dal livello 3, `:394` |
| D7 | **Ordini senza criterio.** Vale la prima regola che si applica; nessun controllo sulla forza di chi riceve l'ordine | «Aggira» dato a bande di 2 e 3 uomini; «caccia» a un presidio di 22 uomini, che lascia il campo | `src/systems/command.rs:353-427` |
| D8 | **I campi si svuotano.** La tappa a moduli ha di solito un solo sito «campo»; gli altri campi nascono lungo la via e il comandante non li conosce come luoghi. I loro presidi restano senza luogo, diventano riserva e partono | Nelle due tappe guardate banda per banda, quattro «rinforza» su cinque sono andati a un presidio di 17-23 uomini | `src/campaign/sector.rs:495-496`, `src/horde/command.rs:34-38` |
| D9 | **Caccia e rinforzo arrivano e restano lì.** Un solo punto di arrivo, nessun seguito | Bande in caccia, rinforzo o aggiramento calme e ferme fino al 47% del loro tempo; oltre il 20% in 11 tappe su 36 | `src/systems/combat.rs:1467-1478` |
| D10 | **Le ondate non sono comandabili.** Ricevono la via all'ingresso e la percorrono in tondo; il compito «caccia» non è tra quelli che il generale può cambiare | Regola letta nel codice | `src/campaign/sector.rs:676`, `:694`; `src/systems/command.rs:315-317` |
| D11 | **La città confonde il generale.** Ogni gruppo di tre case è un «villaggio» da proteggere | 41-44 luoghi «villaggio» per tappa di città: tutte le bande finiscono di guardia a isolati qualunque | `src/horde/command.rs:63-75` |
| D12 | **Nessuna memoria tra le tappe.** La campagna conserva solo il fronte e la reputazione | Nessun campo dell'Orda nel salvataggio | `src/campaign/region.rs:149-179` |

Due cose da verificare al primo passo del build, non dimostrate: una pattuglia di 11 uomini è rimasta sullo stesso punto
per sei minuti con un solo uomo in moto (forse `src/systems/combat.rs:2136-2146`); gli avamposti amici contano come
campi dell'Orda (`src/horde/command.rs:35`).

**Verificate tutte e due al passo G1 (2026-12-20), e corrette.**

- **La pattuglia ferma: vera, con tre cause.** Il giro avanzava solo quando *tutti* gli uomini erano fermi sul punto:
  bastava un uomo rimasto indietro per fermare la banda per sempre. Ora, con metà dei suoi sul punto, la banda aspetta
  `gen_round_wait_s` e riparte senza chi non arriva. Poi, in città: una banda nata in agguato dentro un palazzo riceveva
  dal generale un altro compito prima del primo passo dei presidi, non veniva mai alloggiata nel palazzo e due uomini
  restavano murati. Ora chi nasce dentro un edificio ne è occupante e ne esce dalla porta quando la banda è mandata
  altrove (`src/systems/garrison.rs`). Infine, il generale dava giri di pattuglia tra due luoghi a 4 m l'uno
  dall'altro: ora l'altro capo del giro è il primo luogo ad almeno `gen_rest_gap_m`. Sul banco: da 7 pattuglie
  bloccate in 36 tappe a 0 (T10).
- **Gli avamposti amici contati come campi dell'Orda: vero.** Ora è un luogo «campo» solo un sito campo o il centro di
  un campo vero della tappa (`src/horde/command.rs`).

Una cosa che **non** è un difetto: le bande vicine che ignorano uno scontro sono poche (mediana 5% del tempo). Il
problema è il contrario: ci vanno tutte.

---

## 2. Il generale nella tappa

### 2.1 Le forze: bande piccole con specialisti

Deciso dal direttore il 2026-12-20: «Bande piccole con specialisti».

- **Una banda ha da 4 a 6 uomini** (`gen_band_min` 4, `gen_band_max` 6): un capo fuciliere, **uno specialista**, e
  fucilieri o marmaglia secondo la qualità. I predoni in mappa restano gli stessi di oggi.
- **Lo specialista dà il ruolo alla banda.** Un campo o un'ondata uniscono bande di ruoli diversi, e il generale dà i
  compiti secondo il ruolo.
- **Caduto lo specialista, la banda perde il ruolo** e diventa una banda di fucilieri. È il bersaglio che il giocatore
  sceglie: il cecchino lo marca, come oggi marca il radiofonista.
- **Il generale comanda gruppi**: da una a tre bande con un solo compito e un nome («Gruppo Corvo»).
- **Ogni banda ferma ha il suo posto di sosta**, a 15 m o più dalle altre (`gen_rest_gap_m`). Mai due bande sullo stesso
  punto.
- **Lontano dal santuario e dall'enclave.** Sulla tappa di una fazione che ha il santuario del Culto o l'enclave dei
  Ratti, nessun posto di sosta sta a meno di `settle_clear_m` (70 m) da lì, e il generale non conta tra i suoi luoghi
  quelli più vicini di così; campi e depositi a parte, che la mappa tiene già a quella distanza (passo G5c, nota
  della sessione Fazioni).
- **Ogni campo è un luogo**, anche quello nato lungo la via. Una sua banda non lo lascia finché il campo sta in piedi.
- **In città** un luogo è un isolato sul viale o un incrocio, non ogni gruppo di case: al massimo `gen_town_max` 6.

#### I ruoli

| Banda | Specialista | C'è già? | Il generale la manda a | Non la manda mai a |
|---|---|---|---|---|
| **Anticarro** | lanciarazzi (2 nelle ondate di cacciatori) | sì | cacciare il carro, tendere l'agguato sulla strada, sbarrare una strettoia | inseguire la fanteria |
| **Base di fuoco** | mitragliere | sì | fissare, tenere un luogo, coprire una strettoia | aggirare, assaltare |
| **Tiratori** | tiratore scelto | sì | fare la vedetta sulle alture, coprire da lontano, colpire i nostri specialisti | assaltare |
| **Mortaio** | mortaista | sì, ma oggi solo dentro i campi, a 5 m da una casa | appoggiare da dietro un luogo tenuto, sul punto che un rapporto gli dà | entrare in contatto |
| **Assalto** | lanciafiamme | sì | stanare da case e ripari, assaltare dopo che una base di fuoco ha fissato | tenere da lontano |
| **Branco** | kamikaze o cani, con la marmaglia | sì | rompere una linea, correre sul carro fermo | tenere un luogo |
| **Genieri** | geniere | **no**: regole al §2.9, modello da fare | minare e sbarrare la strada davanti al giocatore, far saltare un ponte, aprire i nostri ripari, costruire nidi e l'avamposto | combattere in linea |
| **Fucilieri** | nessuno (banda che ha perso lo specialista) | sì | pattugliare, tenere, fare numero in un assalto | — |

Che cosa c'è e che cosa manca:

- **Ci sono come unità** (`design/regolamento.md` §2.5): fuciliere, mitragliere, lanciarazzi, cecchino, mortaista,
  lanciafiamme, kamikaze, marmaglia, cane.
- **Manca il geniere dell'Orda**: l'unità e il modello. Il direttore lo vuole subito (2026-12-20): le regole sono al
  §2.9. Esistono già i pezzi su cui lavora: le mine della mappa (`src/systems/minefield.rs`), i ricci di ferro, i ponti
  che si distruggono, la carica e i sacchi del nostro geniere.
- **Manca il ruolo di banda.** Oggi gli specialisti sono mescolati in una banda sola, per riga di qualità
  (`src/horde/trades.rs:261-267`); mortaista e cecchino entrano solo come aggiunte dei campi (`:333-348`). Del ruolo il
  comandante legge una cosa sola: se la banda ha un'arma anticarro (`src/systems/command.rs:131`).
- **Manca il compito «Appoggia»** per il mortaio: tirare su un punto riferito senza muoversi.
- **Mancano i segni**: l'icona del ruolo sulla scheda della banda, e il ruolo nelle intercettazioni («Gruppo Corvo,
  anticarro»).

#### Chi riceve quale compito

| Compito | Ruolo preferito | Se manca |
|---|---|---|
| Caccia al carro | anticarro | branco con kamikaze; mai una banda senza armi contro il carro |
| Fissa | base di fuoco | tiratori, poi fucilieri |
| Aggira, assalta | assalto, branco | fucilieri |
| Vedetta | tiratori | fucilieri |
| Appoggia | mortaio | nessuno |
| Taglia, sbarra | genieri, anticarro | base di fuoco |
| Tieni, proteggi | base di fuoco | qualunque, tranne branco e mortaio |

Un attacco sceglie il gruppo dal bersaglio: contro il carro, base di fuoco più anticarro; contro fanteria in una casa,
base di fuoco più assalto; contro fanteria allo scoperto, base di fuoco più mortaio.

#### Come si compongono campi, ondate e pattuglie

| Che cosa | Livello 1 | Livello 2 | Livello 3 |
|---|---|---|---|
| Campo | 2 bande: base di fuoco, anticarro | 3 bande: più assalto o tiratori | 3-4 bande: più mortaio |
| Ondata di cacciatori | 2 bande: anticarro, base di fuoco | 3 bande: più una seconda anticarro | 3 bande: più assalto o branco |
| Pattuglia | 1 banda: fucilieri o branco | 1 banda: tiratori o base di fuoco | 1 banda di qualunque ruolo |
| Agguato | 1 gruppo: anticarro e base di fuoco | uguale | uguale, più tiratori |

**Da ritarare sul banco:** oggi il 60% dei cacciatori di un'ondata porta il lanciarazzi (`horde.hunter_rpg`). Con le
bande a ruoli i lanciarazzi di un'ondata scendono a circa uno su quattro. Gli obiettivi C1 e C3 del banco diranno se
servono tre lanciarazzi per banda anticarro.

### 2.2 Il quadro: che cosa legge a ogni pensiero

Dalla sola lavagna dei rapporti, come oggi:

- **Forza nota del giocatore:** le squadre diverse riferite negli ultimi 60 s, per 4 uomini; il carro vale 4 (§2.3).
- **Asse:** la direzione degli ultimi contatti, prolungata fino all'obiettivo dell'Orda più vicino o all'uscita.
- **Allerta della tappa**, che cambia che cosa è permesso:

| Allerta | Quando | Che cosa fa il generale |
|---|---|---|
| Quiete | nessun rapporto | pattuglie, vedette, agguati; le riserve ai posti di sosta |
| Allarme | un rapporto | un gruppo va a guardare; gli altri tengono |
| Battaglia | contatto presso un luogo tenuto, o il carro riferito | un attacco coordinato alla volta (due dal livello 4), più un blocco davanti al giocatore |
| Crisi | perso il 40% degli uomini, o minacciato il posto radio | seconda linea, tutto sugli obiettivi che restano |

### 2.3 Il bilancio delle forze

È la regola contro l'attacco in massa.

Deciso dal direttore il 2026-12-20: «Farei un tetto dinamico, da 2 a 4 nemici per uomo».

- **Tetto d'impegno:** in uno scontro il generale tiene al massimo *tetto* predoni per ogni nostro uomo noto. Il tetto
  va da 2 a 4. Gli uomini noti sono quelli del §2.2: 4 per ogni squadra riferita, 4 per il carro.
- **Perché si parte da 2:** sul banco un nostro fuciliere Base al riparo vale 2 predoni, un Élite 3,5. A 2 lo scontro è
  alla pari con le reclute; a 4 lo è con i veterani dietro un buon riparo.

**Che cosa fa salire il tetto.** Confermato dal direttore il 2026-12-20: alla domanda se il tetto cambia anche dentro la
tappa o solo con livello e pressione, «Anche nella tappa».

| Che cosa | Quanto | Perché |
|---|---|---|
| Il livello del generale | +0,25 per livello oltre il primo (`gen_commit_level`) | l'Orda cresce di numero lungo la corsa, mentre i nostri salgono di grado |
| La pressione dell'Orda (§3.2) | +0,2 per punto (`gen_commit_press`) | chi lascia fare le operazioni trova attacchi più grossi |
| L'Orda difende un suo obiettivo (base, posto radio, deposito, prigione entro 40 m dallo scontro) | +0,5 (`gen_commit_defend`) | per ciò che conta spende di più |
| Ogni attacco respinto in questa tappa | +0,5 (`gen_commit_repulse`) | dopo la pausa torna con più uomini: lo scontro cresce a ondate, con il respiro in mezzo |

`tetto = 2 + 0,25 × (livello − 1) + 0,2 × pressione + 0,5 se difende + 0,5 × attacchi respinti`, mai sotto 2, mai
sopra 4. I primi due termini valgono per tutta la tappa e arrivano a 4 solo con livello 5 e pressione 5; gli altri due
cambiano dentro la tappa.

| Esempio | Tetto | Contro carro e due squadre note (12 uomini) |
|---|---|---|
| Livello 1, pressione 0 | 2,0 | 24 predoni, cioè 4-5 bande |
| Livello 3, pressione 2 | 2,9 | 35 |
| Lo stesso, vicino alla base dell'Orda | 3,4 | 41, ridotti a 40 |
| Livello 5, pressione 5 | 4,0 | 48, ridotti a 40 |
| Livello 1, una sola squadra nota | 2,0 | 8 predoni: due bande |

- **Il carro vale 4 uomini** nel conto (`gen_tank_men`), non 8: contro il carro contano i lanciarazzi, non il numero. Su
  un carro solo vanno le bande anticarro e una base di fuoco, entro il tetto.
- **Mai più di 40 predoni in uno scontro** (`gen_commit_men_max`), qualunque sia il tetto: oltre non si legge più nulla.
- **Si contano bande intere:** il generale aggiunge bande finché restano nel tetto; una va sempre.
- **Il tempo passato nella tappa non alza il tetto.** Lo fanno già l'orologio e le ondate: due orologi sarebbero una
  punizione doppia per chi gioca con calma.
- **Chi è in più non si ammassa:** blocca la strettoia successiva, aggira, o resta in riserva.
- **Una banda non va da sola a uno scontro che sente.** Riferisce e aspetta l'ordine. Fanno eccezione chi è colpito e chi
  ha il contatto entro `gen_join_m` 25 m. L'inseguimento a tre volte il guinzaglio resta solo ai gruppi in caccia.

**Come è costruito (passo G2).**

- **Chi è «nello scontro»:** le bande ingaggiate entro `gen_fight_m` 60 m dal contatto e quelle mandate lì (caccia,
  aggira, rinforza), contate per uomini vivi. Il generale manda un'altra banda solo se, intera, resta nel tetto; se lì
  non c'è nessuno, una va sempre.
- **Vicino a un obiettivo** vuol dire entro `gen_commit_defend_m` da un campo, un deposito o il posto radio.
- **La banda che non va da sola:** una banda che ha ricevuto un compito segue il nemico solo entro il guinzaglio del
  suo posto, non più tre volte tanto. Per questo `gen_join_m` non serve come chiave a parte. Senza generale (banco dei
  duelli, sabbiera) vale la regola di prima.
- **Chi si può spostare:** prima le riserve, poi le pattuglie e chi era stato mandato a uno scontro finito; chi tiene
  un luogo solo per una breccia, per il carro o per uno sbarramento. Mai le bande di un campo, la guardia del posto
  radio, chi combatte, chi ripiega, chi aspetta un ordine.
- **Gli attacchi respinti** alzano il tetto nella formula, ma si contano dal passo G3, che definisce quando un attacco
  è respinto. La pressione è entrata con il passo G6 (§3.2): il generale della tappa la prende dalla campagna.
- **Schieramento:** ogni luogo va alla banda libera più adatta: la più vicina, con `gen_role_walk_m` di vantaggio per
  ogni gradino di preferenza del ruolo, mai un ruolo escluso. Mortaio e genieri aspettano al campo.
- **«Appoggia»:** una banda mortaio (anche di un campo) tra `gen_support_min_m` e `gen_support_max_m` da un contatto
  *visto* tira su quel punto per `gen_support_s`, senza muoversi e senza vederlo. Su un rumore no.
- **I gruppi** nascono quando il generale manda bande allo stesso scontro: fino a `gen_group_max` per gruppo, con un
  nome. Il nome arriva al giocatore con le intercettazioni del piano (G4).

### 2.4 L'attacco coordinato, e come finisce

Un attacco ha tre parti, date a bande diverse dello stesso gruppo:

1. **Fissa:** una banda al riparo, a 0,8 della sua gittata, tiene il giocatore sotto il fuoco.
2. **Aggira:** una banda di almeno 4 uomini gira per la via più coperta. Parte quando la prima è in posizione. Senza una
   via coperta non parte: va a bloccare.
3. **Taglia** (dal livello 3): una banda sulla strettoia tra il giocatore e l'uscita.

L'assalto parte quando il bersaglio è soppresso, o dopo `gen_assault_s` 25 s, e non con tutti: carica la banda che ha
aggirato, la base di fuoco resta dov'è.

**Come finisce** (il nemico non è imbattibile). Deciso dal direttore il 2026-12-20: «Ripiega verso una struttura
amica; se non c'è nessuna struttura rimasta, si arrende».

- **Attacco respinto:** perso il 40% del gruppo (`gen_break_loss`), il gruppo rompe il contatto. Vale lo stesso per una
  banda che il morale manda in ritirata (regola di oggi: morale sotto 30, o perdite del 60%).
- **Dove va:** alla **struttura dell'Orda in piedi più vicina** (§4.1), scegliendo prima quelle senza un nostro contatto
  entro 40 m. Non più al «punto di passaggio più lontano» di oggi.
- **Che cosa fa lì:** si riordina in 15 s, come oggi. Le bande rimaste sotto i 3 uomini si fondono in una. Poi si unisce
  a chi difende la struttura; il generale può rimandarla fuori solo dopo `gen_rally_s` 30 s.
- **Se la struttura cade mentre ci va**, va alla successiva.
- **Se nella tappa non resta nessuna struttura dell'Orda, si arrende** (§2.5). Le bande di ondata no: tornano al bordo
  ed escono dalla mappa (§2.5).
- **La pausa resta:** dopo un attacco respinto il generale non ne lancia un altro contro lo stesso gruppo nostro per
  `gen_lull_s` 40 s. È il respiro del giocatore mentre la banda ripiega. Non ferma le ondate dell'orologio, né i
  difensori di una struttura che il giocatore va ad attaccare.
- **Stallo:** un gruppo che fissa da più di `gen_stall_s` 30 s senza che niente cambi riceve un ordine nuovo. Nessuna
  banda resta in un compito finito.
- **Caccia senza preda:** arrivata sul punto e trovato nessuno, la banda cerca per 20 s sui due luoghi vicini, poi torna
  in riserva.

Che cosa ne viene per il giocatore: chi ripiega gli mostra dove sono le strutture; ogni struttura presa toglie un punto
di raccolta; l'ultima diventa il ridotto dove si radunano i resti. Tolta anche quella, la tappa si può ripulire.

**Come è costruito (passo G3a: come finisce un attacco).**

- **Il gruppo conta i suoi uomini alla partenza.** Quando ai suoi restano il 60% o meno (chi ripiega per il morale
  conta come perso), le sue bande ricevono «ripiega» sulla struttura in piedi più vicina, anche se combattono e oltre
  gli ordini del livello. Il generale segna un attacco respinto: il suo tetto sale (§2.3).
- **Sono strutture** i campi, i depositi e il posto radio finché parla. Un campo preso, distrutto o ripulito non lo è
  più. Base e prigione entrano con G5.
- **Chi ripiega per il morale** va alla stessa struttura, non più al punto più lontano del suo giro. Ognuno ha il suo
  posto di sosta lì attorno, così due bande non si ammucchiano. Se la struttura cade mentre ci va, prende la
  successiva.
- **Una struttura vicina al nemico da cui si scappa non è un rifugio.** La banda scarta le strutture entro
  `gen_rally_clear_m` dal suo contatto, e attorno a quella scelta prende un posto di sosta dal lato lontano. Senza
  questa regola, sul banco le ondate battute «ripiegavano» sul campo che il carro stava attaccando e restavano nello
  scontro (45 predoni entro 35 m dal carro, contro i 34 di prima). Se per lei non resta nessun rifugio ma altrove
  una struttura è in piedi, vale la regola di prima (il punto più lontano).
- **La banda di un campo** ripiega dentro il suo campo finché è in piedi: è la sua difesa. Caduto il campo, va alla
  struttura successiva come le altre.
- **Riordinata,** la banda ha per compito «tieni» quella struttura, e ci torna anche quando torna la calma. Per
  `gen_rally_s` il generale non la manda altrove.
- **La pausa** vale entro `gen_fight_m` dal punto dell'attacco respinto: per `gen_lull_s` nessuna banda va lì a
  cercare, a dare la caccia al carro o ad aggirare. Rinforzi a un luogo attaccato e sbarramenti sì.
- **Caccia senza preda:** una banda mandata a un punto, arrivata entro `gen_arrive_m` e senza nessuno da combattere
  per `gen_search_s`, torna al compito dello schieramento. Dal passo G4a ci torna da sé, senza aspettare un ordine (il
  capobanda sa da dove è venuto), anche se il rapporto che l'ha mandata non è ancora vecchio; lo stesso vale per una
  banda mandata a uno scontro che in `gen_search_s` non si è mossa di `gen_stuck_m` (non trova la via). Chi rinforza
  un luogo è «arrivato» quando sta ai posti di sosta attorno al luogo. Vale anche per le ondate.
- **Senza strutture in piedi** la banda della tappa si arrende (§2.5, passo G3c) e la banda di ondata esce dal bordo
  (§2.5, passo G4a). La fusione delle bande sotto i 3 uomini è
  rimandata.

**Come è costruito (passo G3b: l'attacco in parti).**

- **Il turno d'assalto.** Con il generale, in uno scontro (le bande ingaggiate entro `gen_fight_m` dallo stesso
  contatto) carica una banda alla volta. Le altre **fissano**: restano a `gen_fix_range_k` 0,8 della gittata e
  tirano; sulla scheda il loro compito è «fissa».
- **L'assalto è di chi aggira.** Se il generale ha mandato una banda ad aggirare quel nemico, le altre la aspettano e
  non caricano; carica lei quando arriva e combatte. La aspettano al più `gen_assault_s` + `gen_stall_s` (55 s): se
  non arriva, il turno torna alle altre.
- **Senza nessuno mandato ad aggirare** (livello 1, o nessuna banda adatta) carica la banda ingaggiata da più tempo.
- **Quando parte:** bersaglio soppresso, o `gen_assault_s` 25 s dall'inizio dello scontro. Prima erano 9 s e ogni
  banda per conto suo.
- **Una carica già partita non si richiama:** quella banda tiene il turno finché combatte; poi tocca alla successiva.
- **Mai la banda di un campo:** tiene il campo. Le bande addestrate (qualità 3 e più) non caricano: fanno il loro
  fissa-e-aggira interno, come prima.
- **Le ondate dell'orologio** fino a G3c caricavano per conto loro. Dal passo G4a sono comandate (§2.6): hanno un
  compito dal generale, contano nel suo tetto ed entrano nel turno dell'assalto come le bande della tappa.
- **Stallo:** un gruppo con una banda che combatte da `gen_stall_s` 30 s e con gli stessi uomini da altrettanto
  riceve un «aggira», a ogni livello: una banda fresca di almeno `gen_flank_min` uomini che resti nel tetto, altrimenti
  la più grande del gruppo stesso. Uno per scontro; poi il gruppo aspetta altri 30 s.
- **Fissa, aggira, taglia** restano tre regole del generale già costruite: chi va a vedere fissa, dopo
  `cmd_flank_after_s` parte un aggiramento (dal livello 2), e una banda sbarra la strettoia davanti al giocatore.
- **Non costruito:** la prova della «via coperta» per chi aggira. Oggi il generale sceglie solo il lato con più
  luoghi; chi aggira non rinuncia se la via è scoperta. Serve la carta dei ripari nelle regole del generale: la
  propongo con G5, quando i luoghi diventano obiettivi.

### 2.5 La resa

Costruita al passo G3c (prima non esisteva: `design/regolamento.md` §7.4 e §9.7 la segnavano come mancante).

**Quando una banda si arrende:**

- deve ripiegare e nella tappa non c'è più nessuna struttura dell'Orda in piedi;
- oppure è in rotta e uno dei nostri la raggiunge entro `surrender_near_m` 7 m per 6 s. È la regola che il progetto
  aveva già approvato e mai costruito.

**Chi non si arrende mai:** le bande di qualità 5, i kamikaze, i cani (scappano dalla mappa), i capi con un nome, gli
uomini di ondata (vedi sotto).

**Come si vede:** gli uomini gettano l'arma e alzano le mani, fermi dove sono, con un segno bianco sopra la banda. I
nostri non sparano più su di loro. Alla radio: «Si arrendono!».

**Prenderli in consegna:** uno dei nostri uomini, o il carro, entro `surrender_take_m` 6 m per `surrender_take_s` 4 s.
Presi, vanno al bordo della mappa e ne escono: nessuna scorta da fare.

**Che cosa ottiene il giocatore da una banda presa** (deciso dal direttore il 2026-12-20: «Senza reclute»):

| Che cosa | Quanto |
|---|---|
| Rottami | 2 per uomo, 5 per lo specialista (un predone ucciso ne dà 1) |
| Esperienza | la stessa di un'uccisione, alla squadra che li prende |
| Un'informazione | la prima che manca, in quest'ordine: dov'è il posto radio; le strutture dell'Orda non ancora viste; un'operazione dell'Orda sulla carta (§3.1); da dove e quando entra la prossima ondata |

Niente reclute: le reclute vengono dai prigionieri liberati (§4), e così restano due premi diversi.

**Se il giocatore li ignora** (deciso dal direttore il 2026-12-20: «Scappano»): restano a mani alzate per `surrender_wait_s` 45 s. Poi, se nessuno dei
nostri è entro `surrender_watch_m` 30 m, scappano disarmati al bordo più vicino ed escono dalla mappa. Nessun premio,
nessuna punizione.

**Chi spara sugli arresi:** per il resto della tappa nessuna banda si arrende più.

**Le ondate non si arrendono.** Deciso dal direttore il 2026-12-20: «Escono dal bordo, le ondate dell'orda servono a
mantenere la pressione sul giocatore, se sconfiggerle dà ricompense invoglia il giocatore a rimanere, e questo non deve
succedere (come in FTL, quando si viene raggiunti dai Ribelli le battaglie non danno ricompense)».

- Le ondate entrano anche quando nella tappa non resta nessuna struttura.
- **Respinta, con una struttura in piedi:** ripiega lì come le altre bande (§2.4). Resta una banda di ondata e non paga
  nulla (§4.3).
- **Respinta, senza strutture in piedi:** torna al bordo da cui è entrata ed esce dalla mappa. Se su quella via c'è uno
  dei nostri entro 40 m, va al bordo più vicino che ne è libero.
- **In rotta e raggiunta dai nostri:** non vale la regola dei 7 m. Continua a scappare verso il bordo.
- Chi è uscito non torna. L'ondata successiva entra al suo tempo, come se niente fosse.

**Come è costruito (passo G3c: la resa).**

- **Quando:** la banda è in ritirata e nessuna struttura dell'Orda è in piedi (campi, depositi, posto radio), oppure è
  in rotta e uno dei nostri uomini, o il carro, resta entro `gen_surrender_near_m` da uno dei suoi per
  `gen_surrender_near_s` di fila.
- **Chi mai:** le bande di ondata, le bande sopra la qualità `gen_surrender_q_max` (4: la 5 non si arrende), le bande
  con un kamikaze o un cane vivo. Senza un generale sulla tappa nessuno si arrende. I capi con un nome non esistono
  ancora nel gioco: la loro eccezione entra quando arrivano.
- **Che cosa succede:** gli uomini si fermano dove sono, non sparano e non sono più bersagli, né dei nostri né del
  carro in automatico. Il generale non li comanda più. Alla radio «Si arrendono!»; sopra la banda una bandiera bianca;
  nella scheda della banda «compito: si arrende».
- **La presa:** uno dei nostri o il carro entro `gen_surrender_take_m` per `gen_surrender_take_s` di fila; sotto la
  bandiera una barretta mostra il tempo che passa. Presi, camminano al bordo più vicino e spariscono dalla mappa: non
  sono uccisioni e non lasciano corpi. Alla squadra che li prende va l'esperienza di un'uccisione per uomo. In
  campagna la paga arriva subito: «Prigionieri: +N rottami» (`scrap_surrender` per uomo, `scrap_surrender_spec` per
  lo specialista, in `economy.toml`).
- **L'informazione:** oggi il prigioniero segna sulla mappa il posto radio, se è in piedi e non l'ha già detto un
  altro; poi una struttura in piedi alla volta. Le operazioni dell'Orda e la prossima ondata entrano con G4 e G6,
  quando esistono.
- **Ignorati:** dopo `gen_surrender_wait_s` senza nessuno dei nostri entro `gen_surrender_watch_m` corrono al bordo
  più vicino e spariscono. Nessun premio.
- **Sparare sugli arresi:** se un arreso perde vita, per il resto della tappa nessuna banda si arrende più e chi si
  era arreso torna in rotta. Alla radio: «Hanno sparato su chi si arrendeva: nessun predone si arrenderà più.» Un
  colpo che arriva entro 1,5 s dalla resa era già in volo e non conta.
- **Che cosa manca:** la posa a mani alzate. I modelli dei soldati non hanno quel movimento: finché la sessione dei
  modelli non lo aggiunge, gli arresi restano in piedi fermi con l'arma. Il codice ha già il segnale
  (`Soldier.yielded`) a cui agganciarlo.
- **Sul banco:** nelle 36 tappe nessuna banda si arrende, perché il giocatore del banco non abbatte le strutture e
  non insegue chi fugge. La regola è provata dai test (`tests/general_surrender.rs`) e dalla prova in gioco
  (`RUSTLINE_P10`, foto `-resa.png`). Il banco controlla solo che le ondate non si arrendano mai (T15).

### 2.6 Riserva, rinforzi, seconda linea

- **Riserva dal livello 1:** almeno una banda, dietro l'obiettivo che vale di più.
- **Le ondate sono i rinforzi del generale.** Entrano dal bordo come oggi, a 60 m o più da noi, e ricevono un compito
  all'ingresso: rinforzare una struttura, cacciare, tagliare l'uscita. Il generale può cambiarlo.
- **Seconda linea** dal livello 2, non più dal 3: sono le strutture in piedi più vicine all'uscita.

**Come è costruito (passo G4a: le ondate comandate).**

- **All'ingresso** ogni banda di ondata riceve subito il suo compito dal generale, in quest'ordine:
  1. una struttura dell'Orda in piedi con un nostro avvistato entro `cmd_break_m`: la rinforza, se quello scontro ha
     posto sotto il tetto del momento;
  2. altrimenti la caccia (verso il rapporto più fresco, o lungo la strada), se quello scontro ha posto sotto il tetto,
     se è uno degli attacchi che il livello permette insieme (§2.7) e se non è nella pausa dopo un attacco respinto;
  3. altrimenti, dal livello 3, sbarra la strettoia più vicina all'uscita che nessuno sbarra ancora; se no aspetta di
     riserva alla struttura in piedi più vicina al punto da cui è entrata, fuori dallo scontro. Aspetta dunque alle
     spalle del giocatore, che va verso l'uscita: le ondate spingono da dietro. Senza un luogo dove aspettare, caccia.
- **Dopo**, è una banda del generale come le altre: può ricevere un altro compito, conta nel tetto, carica solo quando
  tocca a lei (§2.4). La calma la riporta di riserva alla struttura più vicina al suo ingresso.
- **Battuta con una struttura dove ripiegare:** ci ripiega e ci resta a tenerla, come le altre (§2.4). Resta di ondata.
- **Battuta senza un rifugio** (nessuna struttura in piedi, o nessuna lontana dal nemico da cui scappa): torna al
  punto del bordo da cui è entrata e sparisce dalla mappa. Se sulla via c'è uno dei nostri o il carro entro
  `gen_wave_exit_clear_m`, prende il bordo più vicino con la via libera; se non ce n'è, quello più lontano da noi. Chi
  esce non è un'uccisione e non torna. Alla radio, se la vediamo: «I cacciatori lasciano il campo.»
- **Senza un generale** sulla tappa le ondate fanno come prima.
- **Non ancora costruito (G4b):** le ondate che non pagano, il loro segno e la frase alla prima che entra, le
  intercettazioni del piano con il nome del gruppo.

### 2.7 I livelli

Cinque livelli lungo le otto colonne, non tre: colonne 0-1 livello 1; 2-3 livello 2; 4-5 livello 3; 6 livello 4; 7 e
la battaglia finale livello 5.

| Livello | Pensa ogni | Attacchi insieme | Sa fare |
|---|---|---|---|
| 1 | 10 s | 1 | fissare e assaltare di fronte; riserva di una banda |
| 2 | 8 s | 1 | più l'aggiramento e la seconda linea |
| 3 | 6 s | 1 | più il taglio verso l'uscita |
| 4 | 4 s | 2 | più il contrattacco sul posto radio e sui campi presi |
| 5 | 3 s | 2 | più la finta: un gruppo si fa vedere, l'attacco vero arriva dall'altro lato |

Un generale di livello basso è lento e prevedibile, non sciocco.

**Come è costruito (passo G4a).** Il livello viene dalla colonna (`gen_level_cols`), 5 nella battaglia finale; prima la
campagna usava solo 1, 2, 3 e 5. «Pensa ogni» è `cmd_think_s`. «Attacchi insieme» è `gen_attacks`: il generale non
apre uno scontro nuovo (caccia o allarme) se i suoi gruppi sono già a tanti scontri quanti il livello ne permette;
mandare un'altra banda a uno scontro già aperto si può sempre, e così rinforzare un luogo attaccato. L'aggiramento e la
seconda linea partono dal livello 2 (c'erano già); lo sbarramento verso l'uscita ora parte dal livello 3. Il
contrattacco sui campi presi (livello 4) e la finta (livello 5) aspettavano gli obiettivi che si prendono e si perdono.
Il banco prova i livelli 1, 2 e 3.

**Il contrattacco (passo G5c).** Dal livello 4, quando una struttura dell'Orda è presa o cade (un campo, un deposito,
il posto radio preso intatto), il generale manda due bande (`counter_bands`) a riprendersela: le più libere e le più
vicine, quindi di solito la riserva della base. Vale una volta per struttura; conta nel tetto e negli attacchi che il
livello permette insieme; non parte in crisi né verso uno scontro in pausa dopo un attacco respinto. Le bande arrivano,
combattono chi trovano e, se non trovano nessuno, tornano al loro compito. La struttura persa resta persa. La finta del
livello 5 non è ancora costruita.

### 2.8 Che cosa legge il giocatore

- **Le intercettazioni dicono il piano**, per gruppo: «Gruppo Corvo: fissate il carro al guado. Gruppo Chiodo: aggirate
  da nord». Con la radio potenziata, anche dove.
- **Il posto radio distrutto** toglie il coordinamento, come oggi: ogni gruppo tiene l'ultimo compito.
- **La ritirata si sente:** «Ripiegano verso il campo». Chi ripiega lascia la sagoma dell'ultima posizione nota, che
  indica la direzione della struttura.
- **La resa si vede:** mani alzate e segno bianco (§2.5).
- **Le ondate si riconoscono:** le loro bande e i loro mezzi portano il segno dei cacciatori, e la radio lo dice alla
  prima che entra: «Cacciatori dell'Orda: da loro non si ricava niente. Verso l'uscita» (§4.3).

### 2.9 Il geniere dell'Orda

Deciso dal direttore il 2026-12-20: entra subito, con le bande piccole. Finché il modello non c'è usa un modello
provvisorio dell'Orda, con il segno del ruolo sulla scheda della banda.

**Chi è.** Un predone con zaino, mine e cariche; arma leggera (carabina), 90 PV come il fuciliere. Non combatte in
linea: lavora, e i fucilieri della sua banda lo coprono. **Caduto lui, il lavoro in corso è perso** e la banda torna
una banda di fucilieri.

**Quanti.** Una banda di genieri per tappa con probabilità 0,5 al livello 1; una al livello 2; una o due dal livello 3.
Nelle ondate solo con pressione 3 o più.

**I suoi cinque lavori:**

| Lavoro | Che cosa fa | Tempo | Limiti | Come si contrasta |
|---|---|---|---|---|
| **Mina** | una mina anticarro sulla strada o sul guado, davanti al giocatore lungo l'asse stimato; è la mina che c'è già (467 danni allo scafo) | 12 s | ne porta 2; al massimo 4 per tappa; mai a meno di 40 m da un nostro uomo noto | esploratore e geniere nostri la vedono a 12 e 10 m e il geniere la toglie in 3 s, come oggi; il carro a passo d'uomo vede la terra smossa a 6 m |
| **Sbarramento** | due ricci di ferro su una strettoia della strada: il carro non passa, gli uomini sì | 20 s | uno per geniere | cannone, lama dello scafo, o un'altra via; di solito lo copre una banda anticarro |
| **Ponte** | una carica su un ponte della via del giocatore; lo fa saltare quando i nostri sono riferiti entro 80 m | 25 s | solo dove ci sono ponti (in campagna oggi ci sono guadi: lì mina il guado); **mai con il carro sopra** | fermarlo mentre lavora; dopo, il guado o un'altra via |
| **Carica sui ripari** (dal livello 3) | una carica contro il muro o il nido dove stanno i nostri: esplode dopo 10 s, come la nostra | 6 s a 2 m dal muro | una per geniere | la miccia si sente e la radio avvisa: «Carica sul muro!»; uscire, o abbatterlo prima |
| **Costruisce** | un nido di sacchi per la base di fuoco su un luogo tenuto; il cantiere dell'avamposto (§3.1) avanza solo con un geniere vivo sul posto | 8 s il nido | — | uccidere i genieri ferma il cantiere senza assaltare tutta la base |

**Quando il generale lo usa:**

| Allerta | Compito ai genieri |
|---|---|
| Quiete | nidi sui luoghi tenuti; mine sulle strettoie della strada maestra |
| Allarme | mina e sbarramento sulla via stimata del giocatore, due luoghi più avanti |
| Battaglia | «Taglia»: sbarra la strettoia tra il giocatore e l'uscita; dal livello 3, la carica sui ripari |
| Crisi | mina l'accesso all'ultima struttura; fa saltare il ponte |

**Che cosa legge il giocatore:** il geniere al lavoro è in ginocchio e fermo, facile da riconoscere e da colpire; le
intercettazioni lo dicono («Gruppo Chiodo, genieri: minate il guado»); un geniere visto al lavoro lascia il segno della
mina sul punto. I predoni conoscono le proprie mine e non le fanno scattare, come oggi.

**Come è costruito (passo G2b, prima parte: la mina e lo sbarramento).** In `src/horde/sapper.rs`, nel passo fisso
subito dopo il combattimento:

- **Chi lavora.** Ogni banda di genieri che il generale mette sulla tappa (`eng_bands`, anche quelle delle ondate)
  prende un lavoro alla volta. Ne porta `eng_mines_carried` (2); sulla tappa al massimo `eng_mines_max` (4) in tutto.
- **Quale lavoro.** In quiete solo mine. Dall'allarme in poi prima lo sbarramento (uno per banda), poi le mine che le
  restano. Finito tutto, la banda torna al suo posto.
- **Dove.** Sempre sulla strada maestra. In quiete dal posto della banda verso l'ingresso del giocatore, al primo punto
  libero. Dall'allarme in poi dal punto dove il giocatore è stato riferito l'ultima volta (lavagna dei rapporti, uomini
  e carro) verso l'uscita, `eng_ahead_m` (60 m) più avanti. Il punto è libero se è a `eng_mine_clear_m` (40 m) o più da
  ogni nostro uomo noto e a `eng_gap_m` (8 m) o più da ogni altro lavoro. Oltre la fine della strada il lavoro si lascia.
- **Come.** La banda va sul punto: il compito del comandante non la distoglie, il lavoro in mano viene prima. Il
  geniere, entro `eng_step_m` (15 m), esce dalla fila e va sul punto; entro `eng_work_m` (2,5 m) si ferma, si
  inginocchia e lavora `eng_mine_s` (12 s) per una mina, `eng_barrier_s` (20 s) per lo sbarramento. I fucilieri della
  banda lo coprono: se la banda combatte lui continua; solo se la banda ripiega il lavoro si ferma.
- **Che cosa lascia.** La mina è la mina anticarro di sempre (467 danni), che i predoni non fanno scattare. Lo
  sbarramento sono due ricci di ferro di traverso sulla strada, 1,6 m dal centro per parte: ostacoli come quelli della
  mappa, il carro non passa, gli uomini sì.
- **Il geniere morto.** Il lavoro in corso è perso e la banda resta una banda di fucilieri.
- **La terra smossa.** Il carro che non va più forte di `tank_slow_m_s` (1,5 m/s) vede una mina non ancora vista entro
  `tank_spot_m` (6 m): la mina diventa segnata, con la riga «Terra smossa davanti al carro: una mina, segnata.». Vale per
  tutte le mine della tappa.
- **La prova.** `RUSTLINE_SAPPER=<prefisso>` con la campagna automatica: la prima mina in quiete, il carro riferito
  all'Orda, lo sbarramento in allarme, il carro fermo a 4 m dalla mina; tre foto in
  `production/qa/evidence/generale-g2b-geniere/` (`genieri-mina.png`, `genieri-sbarramento.png`, `genieri-terra.png`).
- **Rimandato alla seconda parte di G2b:** il nido di sacchi, la carica sui ripari, il ponte o il guado, i lavori in
  crisi, le intercettazioni («Gruppo Chiodo, genieri: minate il guado») e il segno lasciato da un geniere visto al lavoro.

**Come è costruito (passo G2b, seconda parte, prima metà: strettoie, crisi, radio e segno).**

- **Le strettoie prima.** Le strettoie della tappa sono i luoghi «strettoia» del comandante: i ponti e i guadi della
  strada maestra. Mine e sbarramento vanno sulla prima strettoia libera della strada, entro `eng_choke_m` (5 m) da
  essa, se sta al massimo `eng_choke_reach_m` (120 m) oltre il punto di partenza; altrimenti sul primo punto libero
  della strada, come nella prima parte. Questo risolve la scelta 1 della prima parte.
- **In crisi.** Il lavoro va all'accesso dell'ultima struttura: dal posto radio (dall'uscita se il posto radio è perso)
  verso l'ultimo rapporto sul giocatore, sul primo punto libero. La crisi tiene l'ordine dell'allarme: prima lo
  sbarramento, poi le mine.
- **La radio.** Dall'allarme in poi ogni lavoro preso è un ordine del comandante sulla radio dell'Orda: la nostra radio
  lo sente come gli altri ordini (carro entro 120 m, esploratore più vicino), «Intercettato: Gruppo Corvo a nord,
  genieri: minate il guado» (oppure «sbarrate», e «la strettoia» o «la strada»). In quiete i genieri lavorano senza
  ordini e la radio non dice niente.
- **Il segno.** Se uno dei nostri vede il geniere al lavoro su una mina (la vista della nebbia, come le righe della
  radio), la mina nasce segnata e la radio dice «Un geniere dell'Orda mina la strada: il punto è segnato.».
- **La prova.** La stessa `RUSTLINE_SAPPER`: dopo lo sbarramento il carro portato a 70 m dalla banda sente l'ordine
  della mina dopo; la nostra prima squadra sulla strada, 25 m prima del geniere, lo vede lavorare e la mina nasce
  segnata (`production/qa/evidence/generale-g2b2-geniere/genieri-segnata.png`).
- **Ancora da fare (G2b, seconda metà):** il nido di sacchi in quiete, la carica sui ripari dal livello 3, la carica
  sul ponte in crisi.

**Come è costruito (passo G2b, seconda parte, seconda metà: nido, carica sui ripari, ponte).**

- **L'ordine dei lavori.** Prima la carica sui ripari, poi il ponte, poi i lavori della strada (sbarramento e mine),
  per ultimo il nido. Ognuno una volta per banda di genieri, le mine come prima.
- **Il nido.** In quiete, finite le mine (o la tappa ne ha già 4), la banda fa un nido di sacchi al suo posto in
  `eng_nest_s` (8 s): una mezzaluna di cinque sacchi rivolta verso l'ingresso del giocatore, la stessa del nido del
  nostro mitragliere.
- **La carica sui ripari.** Dal livello `eng_breach_level` (3), in battaglia o in crisi: se uno dei nostri sta al riparo
  (dietro un muro, nei sacchi, in un edificio) entro `eng_breach_near_m` (4 m) da un rapporto della lavagna, il geniere
  va a mettere una carica `eng_breach_off_m` (2 m) prima di lui, dalla sua parte. La posa dura `eng_breach_s` (6 s); la
  carica è quella del nostro geniere (8 kg) e scoppia dopo `eng_breach_fuse_s` (10 s). Se uno dei nostri è entro
  `eng_fuse_hear_m` (20 m) sente la miccia e la radio dice «Carica sul muro!». Il geniere e la sua banda tornano al loro
  posto. Chi resta fermo dietro il muro è colpito: nella prova la nostra squadra, tenuta ferma, è morta tutta.
- **Il ponte.** In crisi, il primo ponte sulla strada maestra tra l'ultimo rapporto sul giocatore e l'uscita: il geniere
  lo cabla in `eng_bridge_s` (25 s). Il ponte salta quando uno dei nostri è riferito entro `eng_bridge_blow_m` (80 m),
  mai con il carro sul ponte: la campata più vicina al punto viene tagliata (le macerie fanno un guado, come per un
  ponte abbattuto), con uno scoppio di `eng_bridge_kg` (60 kg) per gli uomini vicini; la radio dice «Il ponte salta!».
  Lo scoppio da solo non basta: provato, nemmeno 400 kg abbattono una campata di cemento, perciò la campata si taglia.
- **La prova.** `RUSTLINE_SAPPER_CARICA=1` con `RUSTLINE_SAPPER=<prefisso>`: senza mine la banda fa il nido
  (`genieri-nido.png`); poi livello 3, la nostra squadra dietro i sacchi e riferita, il carro riferito, la banda a 35 m:
  il geniere posa la carica (`genieri-carica.png`), la radio avvisa, la carica scoppia (`genieri-scoppio.png`). Il
  ponte è provato solo dai test, perché la tappa della prova non ha ponti: due mappe, un ponte di legno e uno di
  cemento, e una campata cade in entrambi.

**Decise dal direttore il 2026-12-22** («Approvo», sulle sette regole dei genieri; per la terza qui sotto «Scappano
da soli»). Le scelte dei tre elenchi che seguono restano come sono, tranne la terza della seconda metà.

**Scelte della seconda parte di G2b, seconda metà (decise):**

1. La carica sul ponte taglia la campata invece di farla saltare con l'esplosivo, perché nessuna carica ragionevole
   abbatte il cemento.
2. Il nido è il nido del nostro mitragliere, al posto della banda e rivolto verso l'ingresso del giocatore.
3. **Sostituita dal direttore: «Scappano da soli»** (prima era: la carica colpisce chi resta fermo, e a spostarli è il
   giocatore dopo l'avviso alla radio). Un paio di secondi dopo la «Carica sul muro!» i nostri vicini alla carica
   corrono al riparo più vicino fuori dallo scoppio; restano solo se il giocatore ha ordinato di tenere la posizione.
   Un ordine nuovo vince sempre sulla fuga, e passato lo scoppio la squadra torna all'ordine che aveva; chi è
   inchiodato o a terra ferito non corre; da un edificio escono dal lato opposto alla carica; non corrono allo
   scoperto davanti ai nemici se c'è un riparo sicuro poco più lontano. Costruita, vedi «La fuga dalla carica» qui
   sotto.

**La fuga dalla carica («Scappano da soli», costruita il 2026-12-22).**

- **Quando.** `eng_flee_after_s` (2 s) dopo che il geniere ha posato la carica sui ripari (la radio ha già detto
  «Carica sul muro!»), ogni nostra squadra con un uomo entro il raggio dello scoppio sugli uomini più
  `eng_flee_margin_m` (3 m) scappa. La radio dice «<squadra>: via dalla carica!».
- **Chi resta** (scelta del coordinamento il 2026-12-22, provvisoria, da provare con il direttore): solo la squadra in
  agguato, perché muoversi la scopre; la radio avvisa («carica vicina! Siamo in agguato e restiamo fermi: spostateci
  voi»). Scappano tutte le altre: ferme senza ordine, con un settore da tenere, in marcia, in un edificio. Gli uomini
  inchiodati seguono le regole che ci sono (strisciano); nel gioco non c'è uno stato «a terra ferito».
- **Dove.** Di corsa, con l'ordine «al riparo», verso un punto sull'anello appena fuori dallo scoppio, dal lato
  opposto alla carica, il più vicino a loro. Un punto allo scoperto con un predone entro `eng_flee_foe_m` (40 m) è
  preso solo se nessun punto al riparo da lui c'è fino a `eng_flee_cover_m` (8 m) più in là.
- **Da un edificio** escono dal lato opposto alla carica, non dalla porta.
- **Dopo lo scoppio** la squadra torna da sola al suo ordine: il punto dove andava, il settore da tenere, l'edificio
  da tenere, il bersaglio da attaccare o sopprimere, il passo. Se intanto il giocatore le ha dato un ordine, vince il
  suo e la squadra non torna.
- **Prove:** `tests/general_sapper.rs` (cinque prove: chi scappa e chi resta, il punto fuori dallo scoppio dal lato
  opposto, il riparo poco più lontano invece dello scoperto, l'ordine del giocatore che vince, l'uscita dal lato
  opposto di un edificio). In gioco la prova `RUSTLINE_SAPPER_CARICA=1` con `RUSTLINE_SAPPER=<prefisso>`: la nostra
  squadra dietro i sacchi scappa prima dello scoppio (`genieri-fuga.png`).

**Scelte della seconda parte di G2b, prima metà (decise):**

1. Le strettoie sono i ponti e i guadi della strada maestra, quelli che il comandante già segna; una strettoia oltre
   120 m dal punto di partenza non attira il lavoro.
2. In quiete la radio non dice niente dei genieri: non ricevono ordini.
3. Il segno vale solo per le mine; lo sbarramento si vede da solo.

**Scelte della prima parte di G2b (decise):**

1. Mine e sbarramento vanno su tutta la strada maestra, non solo sulle strettoie: le strettoie non sono ancora segnate
   sulle mappe.
2. In allarme il lavoro va 60 m avanti dall'ultimo rapporto, al posto di «due luoghi più avanti».
3. Il geniere lavora anche mentre la sua banda combatte; si ferma solo se la banda ripiega.
4. In quiete le mine vanno dal posto della banda verso l'ingresso del giocatore, cioè sulla via da cui arriverà.

**Regola provvisoria, da provare nella partita del direttore (scelta del coordinamento il 2026-12-22): lo sbarramento
solo dove il carro non passa ai lati.** Provato con il carro vero, lo sbarramento in campo aperto non serviva: al centro
della strada il carro si fermava a 2 m dai ricci, ma 5 m di lato passava, da tutte e due le parti. Ora il geniere
mette i ricci solo in un punto della strada maestra, entro `eng_choke_reach_m` (120 m) dal suo inizio, dove da tutte e
due le parti, oltre i ricci, il carro non trova un varco largo quanto lo scafo (2,6 m) più `eng_barrier_margin_m`
(0,5 m): un muro, una casa o un salto più alto del gradino che il carro supera (`step_max_m`, 1,5 m), oppure acqua
profonda (`deep_water_m`, 1,3 m), sulla linea dei ricci e 2 m prima e dopo. È il controllo che il carro stesso fa
quando guida (`sapper::hull_steps`). Le siepi il carro le schiaccia: non chiudono niente. Senza un punto così la banda
rinuncia allo sbarramento e passa al lavoro dopo, le mine, con le regole e i numeri di sempre. Prove:
`tests/general_sapper.rs` (fra due muri sì, in campo aperto no, con un lato aperto no, su un ponte sopra acqua
profonda sì). La prova `RUSTLINE_SAPPER`, sulla sua mappa che non ha strettoie, mostra la banda che rinuncia
allo sbarramento e passa alle mine; il carro fermato in una strettoia vera resta da vedere nella partita del direttore.

---

## 3. Il generale di tappa in tappa

### 3.1 Le operazioni

Deciso dal direttore il 2026-12-20: le sei operazioni entrano tutte nel primo giro di lavoro. Lo stesso giorno ha
approvato una settima, l'«Assedio a un insediamento», che entra quando arrivano le fazioni (vedi sotto).

L'Orda ha un piano di campagna. A ogni mossa del giocatore sulla carta avvia o porta avanti **operazioni** sui settori
davanti a lui, entro due mosse. Ogni operazione ha un settore, una durata in mosse e un effetto. Il giocatore la
incontra nella tappa come obiettivo, e ciò che fa cambia le tappe dopo.

| Operazione | Dura | Se riesce | Nella tappa | Se il giocatore la ferma |
|---|---|---|---|---|
| **Avamposto in costruzione (FOB)** | 2 mosse | il settore e i vicini hanno una base: un campo in più e +1 al livello del generale | cantiere difeso da 2 bande; finito, è una base | niente base; il fronte ritarda di una mossa |
| **Convoglio di prigionieri** | 2 mosse, un settore per mossa | i prigionieri spariscono dietro il fronte | camion scortato sulla strada, da fermare senza distruggerlo | 2 reclute, o uno specialista se la scorta è presa di sorpresa |
| **Convoglio di rifornimenti** | 2 mosse | le ondate dei due settori dopo hanno il 20% di razzi in più | camion e scorta sulla strada | rottami e colpi; niente bonus |
| **Rinforzo del fronte** | 1 mossa | un settore presidiato: +50% di pattuglie | più pattuglie, niente obiettivo | si evita cambiando strada |
| **Caccia al carro** | finché vive | un gruppo con un capo che ha nome segue il giocatore: la prima ondata arriva 120 s prima | il capo entra con la prima ondata | ucciso il capo, la caccia finisce e le ondate tornano al loro tempo |
| **Ponte radio** | fisso | i settori vicini si coordinano: ondate 60 s prima | un posto radio con antenna alta | per due tappe le ondate arrivano 120 s dopo |
| **Assedio a un insediamento** (con le fazioni) | 2 mosse | il borgo di una fazione diventa una base dell'Orda (regole della base, §4); la fazione perde un punto di forza; l'insediamento passa a «occupato» | il borgo è sotto attacco: 2 bande dell'Orda e un mezzo contro i difensori della fazione | il borgo torna tranquillo; reputazione +20 con la sua fazione; pressione −1 |

**L'assedio è un gancio, da riempire con le fazioni.** Approvato dal direttore il 2026-12-20 (`design/fazioni.md` §4.2,
decisione D7), con due regole che lo reggono: **fazioni e Orda si combattono quando si vedono**, e **un insediamento
attaccato si difende**. Per il generale vale come le altre sei: sta nella lista del salvataggio, si scopre come le
altre, muove la pressione come le altre, e parte su un settore entro due mosse che ha un insediamento di una fazione,
meglio se già in crisi. Sostituisce la «crisi» del regolamento §11.3: un insediamento non cade più da solo, lo prende
l'Orda con un assedio che si può fermare. Il borgo preso è il luogo dove sorge l'«Avamposto in costruzione», se il
generale ne avvia uno in quel settore. Borghi, milizie, difensori e reputazione sono di `design/fazioni.md`; qui resta
solo ciò che fa il generale: il tipo nella lista (G6, senza effetti finché non ci sono le fazioni) e le due bande con
il mezzo che attaccano il borgo, comandate come un attacco coordinato (§2.4).

**Sulla carta si vedono solo le operazioni scoperte** (deciso dal direttore il 2026-12-20). Prima non c'è nessun segno,
nemmeno generico. Un'operazione si scopre così:

- un'intercettazione radio nella tappa, con il ponte radio o il posto radio nella portata;
- un esploratore che vede il cantiere, il convoglio o il capo dei cacciatori;
- una banda arresa o un prigioniero liberato che parla (§2.5, §4.2);
- il posto radio preso;
- un insediamento amico, o i Mercanti a pagamento (§5.4).

Scoperta, mostra sul suo settore che cos'è e quante mosse mancano. La pressione sale e scende anche per le operazioni che
il giocatore non ha mai visto: se ne accorge dall'orologio.

### 3.2 La pressione

Deciso dal direttore il 2026-12-20: l'orologio dell'Orda lo muovono le operazioni.

Un numero solo, da 0 a 5, tiene il conto: sale di uno per ogni operazione riuscita, scende di uno per ogni operazione
fermata o base distrutta. Muove l'orologio dell'Orda: i cacciatori arrivano a `420 − 40 × pressione` secondi, e ogni
ondata ha `pressione` uomini in più. Un posto radio distrutto nella tappa prima aggiunge 90 s. Chi ignora l'Orda la trova più forte; chi la colpisce guadagna tempo.

**Come è costruita l'ossatura (passo G6).**

- **La lista:** le operazioni stanno nel salvataggio della campagna, ognuna con tipo, settore, mosse rimaste, se il
  giocatore la conosce e se è in atto. Con loro la pressione. Un salvataggio fatto prima di questo passo si legge lo
  stesso: nessuna operazione, pressione 0.
- **A ogni mossa sulla carta**, anche attraversando un settore già giocato: le operazioni in corso contano una mossa
  in meno; poi l'Orda ne avvia una nuova (`ops_per_move`) su un settore davanti al carro entro due mosse
  (`ops_reach`). Il settore non è già giocato, non è il campo dell'esercito, non è già dietro il fronte, non è in una
  colonna più indietro del carro e non ha già un'operazione. Il tipo è tirato a sorte tra i sei, più l'assedio quando
  davanti c'è un insediamento da prendere (vedi «I fili delle fazioni»); una sola caccia al carro per volta. La sorte dipende dal seme della campagna e dalla mossa: la stessa campagna dà le stesse operazioni.
- **Quanto durano** (`ops_moves_*`): avamposto 2 mosse, convoglio di prigionieri 2, convoglio di rifornimenti 2,
  rinforzo del fronte 1, caccia al carro 1, ponte radio 1, assedio 2.
- **Arrivata alla fine**, un'operazione alza la pressione di 1, fino a 5 (`ops_pressure_max`). L'avamposto, la caccia,
  il ponte radio e il rinforzo del fronte (dal passo G6b) restano nella lista «in atto»; i convogli ne escono.
- **La pressione scende di 1** quando cade una base dell'Orda, e quando un'operazione è fermata.
- **Come si ferma un'operazione, per ora** (`ops_stop_mission`): se il giocatore compie la missione di una tappa che
  ha un'operazione ancora in corso, l'operazione è fermata. È una regola provvisoria: ogni operazione avrà il suo
  obiettivo nella tappa con i passi G6b e G6c, e allora questa regola si spegne. Un'operazione già in atto non si
  ferma così.
- **Che cosa muove la pressione:** l'orologio dell'Orda, `(420 − 40 × pressione)` secondi, dimezzati se il fronte ha
  già preso il settore, più l'eventuale ritardo del posto radio distrutto; ogni ondata di cacciatori ha `pressione`
  uomini in più prima del moltiplicatore di qualità; il tetto d'impegno del generale sale di 0,2 per punto (§2.3).
  L'ultima battaglia tiene il suo tempo.
- **Sulla carta** un'operazione nota si legge in rosso sopra il suo settore, con una parola e le mosse rimaste
  («avamposto 2», «ponte radio» se è in atto), e nei segnali del settore sotto il mouse («operazione dell'Orda:
  avamposto in costruzione, 2 mosse»). Le notizie della mossa dicono quando una è scoperta, finita o fermata. Di
  quelle non note non c'è nessun segno.
- **Come si scoprono, per ora:** nella tappa, il posto radio preso intatto (Q15), una banda arresa presa in consegna
  e i prigionieri liberati dicono ciascuno un'operazione: quella non ancora nota a meno mosse dal settore dove siamo.
  La radio dice quale e dove.
- **Non ancora:** (cantiere, convogli e antenna nella tappa sono fatti con G6c, §3.2) l'intercettazione come modo
  di scoprirle; le
  operazioni nella corsa a tappe in fila senza carta (§3.3).
- **Misura su 200 campagne simulate** (una strada dritta verso l'esercito, 6-7 mosse): la pressione media è 0,6 alla
  seconda mossa, 2,1 alla quarta, 3,7 alla sesta e 4,4 alla fine, fermando ogni operazione incontrata in corso; 2,5,
  4,5 e 5 senza fermarne nessuna. È alta per l'ultima parte della campagna: `ops_per_move`, le durate e
  `ops_pressure_s` vanno tarati con il passo G7, quando G6b e G6c avranno dato gli altri modi di fermarle.
- **Prove:** `tests/general_ops.rs`; in gioco una campagna con `RUSTLINE_AUTO_OPS=1` (due operazioni note sulla carta
  e pressione 2: l'orologio della tappa parte da 5:40 invece di 7:00), foto
  `production/qa/evidence/generale-g6/g6-carta.png` e `g6-orologio.png`.

**Come sono costruite le due operazioni senza obiettivo nella tappa (passo G6b).**

Deciso dal direttore il 2026-12-21 («Approvo»), sulle cinque scelte fatte costruendo il passo:

1. un settore rinforzato che non aveva pattuglie ne ha tre (`ops_reinforce_floor`);
2. pressione e caccia insieme non portano mai l'orologio dell'Orda sotto i 60 s (`ops_clock_min_s`);
3. i dodici nomi dei capi della caccia: Dente di Ferro, La Iena, Il Becchino, Mano Rossa, Il Corvo, La Sega, Occhio
   Morto, Il Fabbro, La Vedova, Il Mastino, Catena, Il Sarto;
4. il capo della caccia non paga rottami né esperienza, come ogni ondata: il premio è la caccia finita;
5. le tredici pattuglie di un settore di livello 3 rinforzato si riguardano con il passo G7.

- **Rinforzo del fronte.** Arrivato alla fine (una mossa) resta «in atto» sul suo settore. Quel settore ha la metà di
  pattuglie in più (`ops_reinforce_patrols`), e almeno la quota di un settore di livello 1 anche se era vuoto
  (`ops_reinforce_floor`): tre pattuglie diventano quattro, sei diventano otto, nove diventano tredici, e un settore
  che non ne aveva ne ha tre. Tredici sono molte: è un numero da guardare con il passo G7.
  Esce dalla lista quando il settore è stato giocato, oppure quando il carro lo ha superato per un'altra strada (il
  settore resta una colonna indietro): evitarlo non è fermarlo, la pressione che ha alzato resta. Se è noto, la carta
  lo mostra come le altre («rinforzi») e a inizio tappa il comando avverte delle pattuglie in più.
- **Caccia al carro.** Arrivata alla fine (una mossa) è «sulle nostre tracce»: non sta più sul settore dove è partita,
  segue il carro. Finché dura, in ogni tappa i cacciatori arrivano 120 s prima (`ops_hunt_s`), oltre al taglio della
  pressione; l'ultima battaglia tiene il suo tempo. Pressione e caccia insieme non portano mai l'orologio sotto i 60 s
  (`ops_clock_min_s`).
- **Il capo della caccia** ha un nome, scelto dal seme della campagna tra dodici (Dente di Ferro, La Iena, Il
  Becchino…); la caccia dopo ne ha un altro. Entra con la prima ondata di ogni tappa, nella prima banda: un capo
  predone nel suo mezzo (carro di rottami dal livello 2, tecnica sotto), più robusto di 1,6 volte, con due moto, come
  il signore della guerra della missione «caccia». Il nome è scritto sopra il suo mezzo.
- **Scoprirla.** Oltre ai tre modi di G6, la caccia si scopre vedendo il capo: appena uno dei nostri vede il suo
  mezzo la radio dice chi è, e la caccia è segnata. Chi parla di un'operazione (posto radio, banda arresa,
  prigionieri) dice per prima la caccia, perché è addosso a noi. Nota, la carta scrive «caccia: nome» sopra il settore
  del carro e nei segnali di ogni settore ancora da giocare.
- **Fermarla.** Distrutto il mezzo del capo la caccia è finita: esce dalla lista, la pressione scende di 1, dalle tappe
  dopo l'orologio torna al suo tempo. Se il capo sopravvive alla tappa, torna con la prima ondata della successiva.
  Come ogni ondata non paga rottami né esperienza (§4.3): il premio è la caccia finita.
- **Una regola corretta di G6:** la missione compiuta ferma solo un'operazione ancora in corso sul settore, mai una
  già in atto (prima la funzione toglieva la prima della lista su quel settore).
- **Prove:** `tests/general_ops.rs` (15 nuove, ognuna vista fallire a regola spenta); in gioco una campagna con
  `RUSTLINE_AUTO_OPS=1`, che ora aggiunge una caccia nota e il fronte rinforzato sui settori raggiungibili: la carta
  con «caccia: Dente di Ferro» e «rinforzi», l'orologio della tappa a 3:40 (pressione 2 e caccia) e il capo con il
  nome sopra il mezzo nella prima ondata, foto in `production/qa/evidence/generale-g6b/` (`g6b-carta.png`,
  `g6b-orologio.png`, `g6b-capo.png`, quest'ultima con nebbia spenta e segni di debug). Il capo ucciso e il capo
  visto da una caccia non ancora nota sono provati dalle prove, non rigiocati.

**Come è costruito il ponte radio (passo G6c, prima parte).**

- **In atto, sulla carta.** Un ponte radio in atto coordina il suo settore e quelli collegati da una strada: lì i
  cacciatori arrivano 60 s prima (`ops_relay_s`), oltre ai tagli di pressione e caccia e mai sotto i 60 s in tutto
  (`ops_clock_min_s`). Due ponti intorno allo stesso settore contano una volta sola. Un ponte ancora in preparazione
  non coordina nessuno. L'ultima resistenza tiene il suo tempo.
- **Noto, si legge.** Il settore del ponte porta «ponte radio» in rosso, come ogni operazione nota; i settori
  coordinati dicono nei loro segnali «ponte radio vicino: l'Orda arriva prima».
- **Nella tappa.** La tappa del settore del ponte, in atto o ancora in preparazione, ha un'antenna alta 20 m accanto
  al campo dell'avamposto (l'antenna di una base è 12 m). Il posto radio della tappa sta in quel campo, si chiama
  «PONTE RADIO» ed è il posto radio del generale a tutti gli effetti: distrutto, il generale tace; preso intero,
  svela un'operazione (Q15). Quel campo è sempre presidiato. Non è una base: vale quanto valeva e non ha la riserva
  accanto. Se la tappa ha anche una base, il ponte è la base stessa: la sua antenna è quella alta e il posto radio
  resta nella base. Su una tappa senza avamposto il ponte non si vede e non si può abbattere.
- **Abbattuto.** Il posto radio distrutto o preso intero abbatte il ponte: esce dalla lista, la pressione scende di
  1, e per le due tappe dopo (`ops_relay_late_stages`) i cacciatori arrivano 120 s più tardi (`ops_relay_late_s`).
  Questo ritardo e i 90 s del posto radio distrutto non si sommano: vale il più lungo. Si può abbattere anche un
  ponte ancora in preparazione. La radio e le notizie della mossa lo dicono.
- **Zittito dai Ratti.** L'accordo dei Ratti (`design/fazioni.md` §4.3) lascia un segno nel salvataggio con le tappe
  di silenzio: finché dura, nessun ponte coordina nessuno; ogni tappa lasciata ne consuma una.
- **Obiettivo nascosto.** Su una tappa con il ponte, l'obiettivo del posto radio si chiama «Ponte radio dell'Orda»
  e il premio scritto è «il generale zittito e i cacciatori in ritardo per le prossime tappe».
- **Nel menu Sviluppo: mappe.** Riga «Orda», pulsante «Ponte radio  NUOVO» (`--relay`, o `RUSTLINE_RELAY=1`): la
  tappa ha l'antenna alta e il posto radio lì, con o senza base.
- **Deciso dal direttore il 2026-12-21 («Approvo tutte»),** sulle cinque scelte fatte costruendo: l'antenna alta
  20 m (un segnaposto a voxel, finché non ha il suo modello); il ponte ancora in preparazione ha già l'antenna e si
  può abbattere; ponte preso e ponte distrutto valgono uguale; il ritardo del ponte e quello del posto radio non si
  sommano, vale il più lungo; due ponti vicini contano una volta.
- **Non ancora:** l'intercettazione radio con il ponte nella portata (§3.1), il cantiere dell'avamposto e i due
  convogli (resto di G6c).
- **Prove:** `tests/general_relay.rs` (15, viste fallire a regola spenta). In gioco: una tappa con `--relay` sotto la
  prova P10 (verdetto «ponte radio» vero: il posto radio nel campo dell'antenna, con il suo nome), foto a nebbia
  spenta `production/qa/evidence/generale-g6c-ponte/g6c-ponte-tappa.png`; il menu, `g6c-ponte-menu.png`; una
  campagna con `RUSTLINE_AUTO_OPS=relay` (un ponte noto e in atto sul settore giocato, pressione 2): «ponte radio»
  sulla carta (`g6c-ponte-carta.png`), l'orologio della tappa a 4:40 invece di 5:40 (`g6c-ponte-orologio.png`),
  l'obiettivo «Ponte radio dell'Orda» nella lista. Il ponte abbattuto in campagna (radio, notizie, ritardo nelle
  tappe dopo) è provato dalle prove, non rigiocato.

**Come è costruito l'avamposto (passo G6c, seconda parte).**

- **In costruzione, nella tappa.** La tappa del settore di un avamposto in costruzione ha il cantiere accanto al
  campo dell'avamposto: una soletta, due muri tirati su a metà, un'impalcatura con la tavola e una pila di blocchi
  (un segnaposto a voxel, finché non ha il suo modello). Quel campo è sempre presidiato, e al cantiere lavora una
  banda di genieri (§2.9), ferma al suo posto. Le bande che lo difendono sono due: la guarnigione del campo e i
  genieri. Su una tappa che ha già una base il cantiere non c'è.
- **Fermato.** Il cantiere si ferma quando muoiono tutti i suoi genieri o quando cade il campo accanto (preso,
  distrutto o ripulito): l'avamposto esce dalla lista, la pressione scende di 1 e il fronte dell'Orda perde una
  mossa. La radio e le notizie della mossa lo dicono. Anche la regola provvisoria della missione compiuta
  (`ops_stop_mission`), quando ferma un avamposto, fa perdere la mossa al fronte.
- **Finito.** Un avamposto finito è una base sul suo settore (§4.1: la base sulla tappa, qualunque siano colonna e
  sorte). Sul suo settore e su quelli collegati da una strada il generale ha un livello in più (`ops_fob_level`,
  mai oltre il 4: `ops_fob_level_max`) e la tappa ha un campo in più (`ops_fob_camps`). Due avamposti intorno allo
  stesso settore contano una volta. L'ultima resistenza resta com'è.
- **Caduto.** Se cade la base di un avamposto finito, l'avamposto se ne va con lei: i settori accanto perdono il
  livello e il campo in più. La caduta della base fa già scendere la pressione e perdere una mossa al fronte.
- **Si legge.** Sulla carta «avamposto 2» sopra il settore mentre lo costruisce, «avamposto» quando è finito. I
  settori accanto a un avamposto finito e noto dicono nei loro segnali «avamposto vicino: comandante più forte».
  Entrando nella tappa di un cantiere noto, il Comando dice dove sono i genieri e che cosa si guadagna a fermarli.
- **Nel menu Sviluppo: mappe.** Riga «Orda», pulsante «Cantiere  NUOVO» (`--cantiere`, o `RUSTLINE_SITE=1`).
- **Deciso dal direttore il 2026-12-21 («Approvo tutte»),** sulle cinque scelte fatte costruendo: le due bande del
  cantiere sono la guarnigione del campo e una banda di genieri in più; il cantiere si ferma uccidendo tutti i
  genieri o prendendo il campo, senza una barra di costruzione nella tappa; il livello in più vale sul settore e su
  quelli accanto, mai oltre il 4; un campo in più anche sui settori accanto; il cantiere a voxel provvisorio.
- **Non ancora:** i genieri che costruiscono davvero (il cantiere non avanza nella tappa: avanza di mossa in mossa,
  sulla carta), e i lavori del geniere (G2b).
- **Prove:** `tests/general_site.rs` (12, viste fallire a regola spenta). In gioco: una tappa con `--cantiere`
  sotto la prova P10, foto `production/qa/evidence/generale-g6c-cantiere/g6c-cantiere-tappa.png`; il menu,
  `g6c-cantiere-menu.png`; una campagna con `RUSTLINE_AUTO_OPS=site` (un avamposto noto in costruzione sul settore
  giocato e uno finito accanto): «avamposto 2» e «avamposto» sulla carta (`g6c-cantiere-carta.png`), la tappa con il
  cantiere, la banda dei genieri nel campo e il generale al livello 2 invece di 1. Il cantiere fermato in campagna
  (genieri uccisi o campo preso) è provato dalle prove, non rigiocato.

**Come è costruito il convoglio di prigionieri (passo G6c, terza parte).**

- **Nella tappa.** La tappa del settore di un convoglio in corso ha un camion blindato dell'Orda con i suoi uomini a
  bordo e due moto di scorta (`ops_convoy_bikes`). Partono 60 s dopo l'inizio della tappa (`ops_convoy_start_s`)
  dal capo della strada maestra verso l'uscita e la percorrono fino all'altro capo, quello da cui siamo entrati: il
  convoglio ci viene incontro, e si può preparare l'agguato. Sopra il camion c'è scritto «CONVOGLIO». Il camion è
  quello delle ondate: quando ci vede viene verso di noi e fa scendere i suoi sei uomini.
- **Si legge.** Un convoglio noto: entrando nella tappa il Comando dice quando parte, da dove e che cosa si guadagna;
  alla partenza la radio lo ripete. Uno non ancora noto si scopre vedendo il camion: la radio dice che cos'è, ed è
  segnato sulla carta.
- **Fermato.** Il camion è preso quando uno dei nostri (il carro o un uomo) gli arriva a 10 m (`ops_convoy_take_m`)
  e attorno al camion, entro 25 m (`ops_convoy_guard_m`), non c'è più nessun uomo o mezzo vivo dell'Orda. Preso, il
  convoglio è fermato: esce dalla lista e la pressione scende di 1. I prigionieri scendono e si uniscono a noi come
  squadra: due reclute (`ops_convoy_recruits`), oppure uno specialista se la scorta è stata presa di sorpresa, cioè
  se il primo colpo al convoglio (al camion o a una moto) è arrivato quando il camion non sapeva ancora di noi: un
  agguato. Da lì in poi la scorta scende e combatte come sempre. Lo specialista è tirato dal dado del settore tra infermiere, geniere,
  cecchino, mitragliere, esploratore e anticarro. Senza posto per un'altra squadra i prigionieri se ne vanno per la
  loro strada. La loro fazione (quella del settore, se no i Popoli Liberi) ci è grata: reputazione +10
  (`design/fazioni.md` §4.2). Il camion preso esce dalla mappa: il suo autista scappa.
- **Distrutto.** Il camion distrutto ferma il convoglio come se fosse preso, ma i prigionieri muoiono con lui: niente
  reclute, niente reputazione.
- **Passato.** Arrivato a 12 m dall'altro capo della strada (`ops_convoy_gone_m`) il camion esce dalla mappa: il
  convoglio continua.
- **Sulla carta.** A ogni mossa il convoglio di prigionieri ancora in corso va un settore indietro, verso il fronte:
  su un settore collegato da una strada, nella sua colonna o in una più indietro, non ancora giocato, non quello dove
  il carro sta o va, e senza un'altra operazione; prima il più indietro. Se non ha dove andare, resta. Quello sul
  settore dove va il carro lo aspetta lì.
- **La missione della tappa** non ferma più un convoglio: il convoglio ha il suo obiettivo (la regola provvisoria
  `ops_stop_mission` vale ancora per le altre operazioni).
- **Scelte fatte costruendo** (la terza sostituita dall'agguato, qui sotto): il convoglio parte dall'uscita e viene
  verso di noi, dopo 60 s; la scorta è il camion blindato con i suoi uomini più due moto, non due bande a piedi (non terrebbero il passo
  del camion); «presa di sorpresa» vuol dire che il primo colpo al convoglio arriva quando il camion non sa ancora di
  noi; il camion distrutto ferma il convoglio ma
  uccide i prigionieri; il camion preso esce dalla mappa, invece di restare come preda.
- **Corretto dopo la prima pubblicazione (bb62446f):** la sorpresa era «con gli uomini ancora a bordo», ma il
  mitragliere del camion vede i nostri e fa scendere la scorta già a 26 m (`horde.truck_unload`), molto prima dei 10 m
  per prenderlo: lo specialista non sarebbe uscito quasi mai. Ora conta il primo colpo, cioè l'agguato.
- **Non ancora:** un modello del camion dei prigionieri: oggi è il camion blindato dell'Orda. Sulle mappe di città la
  strada maestra è corta (un centinaio di metri): lì il convoglio la percorre in fretta.
- **Prove:** `tests/general_convoy.rs` (11, viste fallire a regola spenta). In gioco, campagne con
  `RUSTLINE_AUTO_OPS=convoy` (un convoglio di prigionieri noto sul settore giocato) e la prova `RUSTLINE_CONVOY`, che fa
  partire il convoglio a 5 s, lo rende ignaro di noi, mette fuori combattimento le sue moto (il primo colpo, un
  agguato), porta la nostra prima squadra accanto al camion e toglie di mezzo gli uomini che scendono: il camion è
  preso di sorpresa e lo specialista liberato (cecchino o anticarro) entra come nostra squadra «Ex prigionieri». Foto in `production/qa/evidence/generale-g6c-convoglio/`:
  `g6c-convoglio-camion.png` (il camion con la scritta sulla strada di montagna, vicino all'uscita),
  `g6c-convoglio-preso.png` (le moto in fiamme, la squadra nuova nella barra), `g6c-convoglio-citta.png` (lo stesso in
  città, il camion tra i palazzi). Il camion distrutto e quello passato sono provati dalle prove, non rigiocati.

**Come è costruito il convoglio di rifornimenti (passo G6c, quarta parte).**

- **Nella tappa.** Lo stesso camion con la stessa scorta del convoglio di prigionieri, sulla stessa strada e con gli
  stessi modi di finire (preso, distrutto, passato), scoperto allo stesso modo.
- **Riuscito.** Arrivato alla fine sulla carta, le ondate dei cacciatori delle due tappe dopo (`ops_supply_stages`)
  hanno il 20% di razzi in più (`ops_supply_rpg`: la quota di uomini con il razzo, `horde.hunter_rpg`, moltiplicata per
  1,2). Ogni tappa lasciata ne consuma una. Entrando in una di quelle tappe il Comando lo dice.
- **Preso.** Il convoglio è fermato (pressione −1) e il carico è dei Mercanti (`design/fazioni.md` §4.1 «Il carico
  rubato»): se siamo loro amici glielo rendiamo, e pagano il riscatto (50 rottami, `cargo_ransom`) con reputazione +15
  (`cargo_rep`); altrimenti lo teniamo: 70 rottami (`cargo_keep_scrap`), una cassa di colpi accanto al camion (quando i
  colpi si contano, come quella di un deposito preso) e reputazione −10 con i Mercanti (`cargo_keep_rep`).
- **Distrutto.** Il convoglio è fermato (pressione −1); il carico brucia con il camion: niente rottami né colpi.
- **Deciso dal direttore il 2026-12-22 («Approvo»)**, sulle quattro scelte fatte costruendo, con la sorpresa che è
  l'agguato (sotto, la stessa per i due convogli): il carico si rende da solo se siamo amici dei Mercanti, e
  si tiene da solo altrimenti, senza una scelta nella tappa; il camion distrutto non lascia nulla; «il 20% di razzi in
  più» vuol dire la quota di uomini con il razzo moltiplicata per 1,2.
- **Non ancora:** la banda dei Mercanti amici che tende l'agguato con noi (`design/fazioni.md` §4.2, passo F4).
- **La sorpresa, cambiata provandolo in gioco.** Nelle prime prove la scorta scendeva sempre prima che i nostri
  arrivassero a 10 m, e con la vecchia regola («uomini ancora a bordo») la sorpresa non c'era mai. Ora vale l'agguato:
  la scorta è presa di sorpresa se il primo colpo al convoglio arriva quando il camion non sa ancora di noi. La regola
  è la stessa per i due convogli (sopra, nel convoglio di prigionieri).
- **Prove:** `tests/general_supply.rs` (6, viste fallire a regola spenta) e il nuovo test della sorpresa in
  `tests/general_convoy.rs` (visto fallire a regola spenta). In gioco, due campagne con `RUSTLINE_AUTO_OPS=supply`
  (deserto e montagna) e la prova `RUSTLINE_CONVOY`: agguato al camion ignaro, moto e uomini scesi fuori combattimento,
  la squadra accanto al camion; in tutte e due il camion è preso di sorpresa e il carico tenuto, 70 rottami. Foto in
  `production/qa/evidence/generale-g6c-rifornimenti/`.

**I fili delle fazioni nelle regole del generale (passo F3 di `design/fazioni.md` §4.5).** Le regole sono delle
fazioni (`src/campaign/factobj/hooks.rs`); qui c'è solo dove il generale le chiama.

- **Dove parte l'assedio.** Quando l'Orda avvia un'operazione, l'assedio è tra i tipi tirati a sorte solo se davanti al
  carro, entro due mosse, c'è un insediamento che si può prendere: di Popoli Liberi, Culto, Ratti o Disertori, non già
  occupato né distrutto. Se esce, va sul primo di quelli: prima gli insediamenti in crisi, poi il più vicino. Appena
  parte, la fazione chiama: amica, l'assedio è subito noto sulla carta; neutrale, una voce nelle notizie della mossa;
  ostile, niente.
- **Se riesce** (due mosse): l'insediamento è «occupato» dall'Orda, la fazione perde un punto di forza, la pressione
  sale di 1 come per ogni operazione, e l'assedio esce dalla lista. La tappa di un insediamento preso dall'Orda ha
  sempre la sua base (§4.1), qualunque sia la colonna e la sorte. Un insediamento che una fazione ha tolto a un'altra è
  «occupato» anche lui, ma non è dell'Orda e non ha la base per questo.
- **Se il giocatore lo ferma.** Sulla tappa, con G6d (sotto, «Come è costruito l'assedio sulla tappa»): l'attacco
  rotto con i nostri lì. L'insediamento torna tranquillo, la fazione ringrazia (reputazione +20, nelle notizie), la
  pressione scende di 1. Dove l'assedio non si gioca sulla tappa (una fazione ostile, vedi sotto), resta la regola di
  prima: compiendo la missione della tappa con l'assedio ancora in corso.
- **Le notizie degli amici.** A ogni mossa, dopo che le operazioni sono avanzate, una fazione amica che tiene il
  settore di un'operazione non nota, o uno accanto, la dice: è nota. Per una caccia sulle nostre tracce vale il
  settore dove sta (o va) il carro, non quello dove la caccia era partita.
- **Il nascondiglio dei Popoli Liberi.** L'accordo lascia un segno nel salvataggio; uscendo dalla tappa diventa
  secondi in più sull'orologio dell'Orda della tappa dopo (120), sommati all'eventuale ritardo del posto radio
  distrutto, e il segno è consumato: vale per una tappa sola.
- **Il ponte radio zittito dai Ratti.** Fatto con il ponte radio (sopra): il segno dell'accordo spegne l'anticipo
  dei ponti per le sue tappe.
- **Il pedaggio dei Mercanti** (passo G6d). L'accordo lascia un segno nel salvataggio. Uscendo dalla tappa
  dell'accordo il segno aspetta la prima tappa della strada grande (i settori segnati `road` sulla carta) che ha
  davvero le pattuglie in più del fronte rinforzato: deciso dal direttore il 2026-12-22, «Sì, aspetta» (prima valeva
  per la prossima tappa della strada grande qualsiasi, e su 400 campagne serviva solo nell'8,5% dei casi). Quella
  tappa ha la sua quota di pattuglie senza quelle in più, e il segno è consumato quando la si lascia, non quando
  comincia: ripresa dal salvataggio, la tappa resta senza (`ops::toll_stage`, il segno `toll_used`). Le tappe fuori
  dalla strada grande, e quelle senza pattuglie in più, non lo consumano. Le notizie della mossa lo dicono.
- **Prove:** `tests/general_ops.rs` (10 nuove), `tests/faction_ops.rs` delle fazioni e, per l'assedio sulla tappa e
  il pedaggio, `tests/general_siege.rs`.

**Come è costruito l'assedio sulla tappa (passo G6d).**

- **Quando si gioca.** Sulla tappa di un settore con un assedio ancora in corso, se l'insediamento c'è e la sua
  milizia sta dalla nostra parte (fazione amica o neutrale). Una fazione ostile ha i suoi uomini dalla parte dei
  predoni, e oggi predoni e Orda non si combattono (manca il terzo lato): lì l'assedio non si gioca, e lo ferma la
  missione della tappa come prima.
- **L'attacco.** Parte 20 s dopo l'inizio del combattimento (`ops_siege_at_s`), o appena il carro o uno dei nostri
  arriva a 60 m dal borgo (`ops_siege_near_m`). Due bande partono a 70 m dal borgo (`ops_siege_from_m`): una di
  fronte, l'altra da un fianco, 1,3 radianti più in là (`ops_siege_flank`, circa 75°). Ogni banda ha 4 uomini più
  mezzo uomo per colonna (`ops_siege_men`, `ops_siege_men_col`), con la qualità e il livello del settore. Con la
  prima banda va un mezzo: un buggy, un carro di rottami dal livello 3. La milizia difende il borgo. La radio lo dice
  con la voce della fazione.
- **Come finisce.**
  - La milizia è tutta a terra: il borgo è dell'Orda subito. Succede come quando l'assedio arriva alla fine sulla
    carta: pressione +1, borgo «occupato», la fazione perde un punto di forza, l'assedio esce dalla lista.
  - L'attacco è rotto (a terra il 60% dei suoi uomini, `ops_siege_break`, o tutte le sue bande in rotta), oppure il
    borgo ha retto 150 s (`ops_siege_hold_s`). Se il carro o uno dei nostri è arrivato a 60 m mentre durava,
    l'assedio è rotto: borgo tranquillo, reputazione +20, pressione −1. Se no, il borgo ha retto da solo: borgo
    tranquillo, pressione −1, nessun ringraziamento.
  - Usciti dalla tappa prima della fine, l'assedio va avanti sulla carta.
- **Deciso dal direttore il 2026-12-22 («Approvo»)**, sulle cinque scelte fatte costruendo: il borgo che regge da solo
  ferma l'assedio senza ringraziare il carro; con una fazione ostile l'assedio non si gioca sulla tappa; il mezzo è un
  buggy (un carro di rottami dal livello 3); le due bande arrivano di fronte e di fianco, senza i compiti del
  comandante (fissa e aggira, §2.4); la quinta, il pedaggio, è sostituita da «Sì, aspetta» (sopra, nel pedaggio dei
  Mercanti).
- **La razzia durante un assedio** (scelta del coordinamento il 2026-12-22, il direttore ne è informato): con un
  assedio in corso sul settore la razzia «Borgo sotto attacco» (`design/fazioni.md` §4.1) non viene offerta, per ogni
  fazione che ne ha una: l'assedio ne prende il posto, con il suo premio (reputazione +20, pressione −1),
  `factobj::Stage::siege`.
- **Il camion dei convogli** porta il titolo «CONVOGLIO» ma nessun capo: sopra ha l'icona del camion corazzato, non la
  corona dei capi (`unit_marks::warlord`).
- **Prove:** `tests/general_siege.rs` (11 test; spente una alla volta, sette regole dell'assedio e tre del pedaggio, ognuna presa; poi la razzia tolta durante un assedio, e il pedaggio che aspetta le pattuglie in più e si consuma lasciando la tappa), e in `tests/general_convoy.rs` l'icona del camion. In gioco, una
  campagna con `RUSTLINE_AUTO_OPS=siege` (un assedio noto su un borgo dei Popoli Liberi) e la prova
  `RUSTLINE_SIEGE`: le due bande e il buggy arrivano al borgo da due lati; con la nostra squadra lì e l'attacco a
  terra l'assedio è rotto (borgo tranquillo, pressione da 2 a 1, reputazione +20); con la milizia a terra
  (`RUSTLINE_SIEGE_FALL=1`) il borgo è occupato (pressione da 2 a 3). Foto in
  `production/qa/evidence/generale-g6d-assedio/`.

### 3.3 Senza carta e senza fazioni

Le operazioni sono una lista nel salvataggio (tipo, settore, mosse rimaste). Vivono sui nodi della carta di oggi; in una
corsa a tappe in fila valgono lo stesso, contando le tappe al posto delle mosse. Le prime sei non dipendono dalle
fazioni; l'assedio sì, e senza fazioni non parte.

---

## 4. Gli obiettivi nelle tappe

Deciso dal direttore il 2026-12-20: «Diversi obiettivi sbloccabili per tappa, anche legati a fazioni». Ogni tappa ha la
sua missione, come oggi, più **da due a quattro obiettivi nascosti** che si sbloccano giocando (§4.2). Quelli dell'Orda
sono luoghi che il generale conosce e difende; quelli delle fazioni sono al §5.4.

| Obiettivo | Oggi | Com'è fatto | Chi lo difende | Il giocatore ottiene | Il nemico perde |
|---|---|---|---|---|---|
| **Campo** | c'è: bunker, anello di presa di 9 m, missione «campo» | com'è | guardia e presidio (2 bande), più la torre | 15 × livello rottami, colpi | una riserva |
| **Base (FOB)** | manca | recinto, due torri, tende, parco mezzi, deposito, antenna | 3 bande e un mezzo; da qui partono riserva e contrattacchi | 60 rottami, un sistema possibile, il fronte ritarda di una mossa | i rinforzi dentro la tappa; +120 s alle ondate |
| **Prigione** | in parte: la missione «soccorso» è un campo che cade e dà 2 reclute | gabbia dentro un campo o una base, prigionieri visibili | il presidio; con l'allarme da più di 90 s i prigionieri vengono portati via | 2 reclute; da una base, anche uno specialista con grado | niente di materiale |
| **Posto radio** | c'è in ogni tappa, ma è un deposito con un altro nome | baracca con antenna, visibile da lontano | la sua guardia (1 banda); dal livello 4 un contrattacco | il generale tace per la tappa; nella tappa dopo le ondate arrivano 90 s più tardi | il coordinamento e le intercettazioni |
| **Deposito** | solo nella missione «sabotaggio» e in una pista | fusti e casse, in una base o da solo | 1 banda | preso: colpi e rottami; fatto saltare: meno mezzi nelle ondate dopo | carburante e razzi |
| **Convoglio** | manca | camion e scorta sulla strada | 2 bande e moto | vedi §3.1 | l'operazione |
| **Posto di blocco** | c'è come luogo solo nelle mappe vecchie | sbarramento sulla strettoia | 1 banda | la strada libera | una strettoia |
| **Signore della guerra** | c'è: missione «caccia» | mezzo con scorta | la scorta | 25 rottami. Il capo della «caccia al carro» entra invece con un'ondata: niente bottino, ma ucciso ferma la caccia (§4.3) | il capo |

Servono modelli nuovi per base, gabbia, antenna e camion dei prigionieri, e lotti nuovi in `config/modules.toml`.

### 4.1 Le strutture come punti di raccolta

Sono **strutture dell'Orda**: base, campo, posto radio, deposito, prigione. Una struttura è **in piedi** finché non è
presa o distrutta: il campo con l'anello di presa o con il bunker sotto il 45% dei muri, come oggi; le altre quando il
loro edificio o mezzo è distrutto, o quando non resta nessun difensore e uno dei nostri è dentro.

- Chi ripiega va alla struttura in piedi più vicina (§2.4) e ne diventa un difensore.
- Ogni struttura tolta è un punto di raccolta in meno; tolta l'ultima, chi è respinto si arrende (§2.5).
- Posto di blocco, convoglio e signore della guerra non sono strutture: nessuno ci ripiega.
- Le bande di ondata ci ripiegano come le altre, ma senza strutture in piedi escono dal bordo invece di arrendersi
  (§2.5).

**Come è costruito (passo G5a).** Deposito e posto radio hanno due fini, e il giocatore sceglie quale:

| Struttura | Distrutta | Presa intera |
|---|---|---|
| **Deposito** | ogni ondata successiva della tappa ha un mezzo in meno (`depot_wave_veh`); le scorte ancora nel cortile bruciano con lui | 20 rottami (`scrap_depot`) e una cassa di colpi accanto, da prendere con il carro. Fatto saltare dopo, non toglie più mezzi all'Orda |
| **Posto radio** | il generale tace per la tappa, niente più intercettazioni; nella tappa dopo l'Orda ci trova 90 s più tardi (`radio_cut_next_s`). Non si può più prendere | le strutture dell'Orda ancora in piedi sono segnate sulla mappa; il generale passa a un altro apparecchio e continua a trasmettere. Distrutto dopo, non cambia nulla |

- **Presa:** nessun difensore vivo, non arreso e non in fuga entro 14 m (`struct_guard_m`), e almeno uno dei nostri a
  piedi entro 6 m (`struct_take_m`) per 5 s di fila (`struct_take_s`). Sopra la struttura compare una barra bianca,
  come per la banda che si arrende. Il carro da solo non prende niente.
- **Dove sono i depositi:** uno in ogni cortile-deposito della mappa (il lotto con magazzino, casse e fusti), nella
  metà libera del cortile. Lo difende il campo che gli sta accanto; se non c'è, quattro uomini suoi che tengono il
  cortile. La missione «sabotaggio» usa quel deposito, se la mappa ne ha uno. Il generale conosce come deposito ogni
  mezzo «deposito» vivo sulla mappa, anche quelli delle piste.
- **Il posto radio su un campo:** se il campo cade ma l'apparecchio è intero, il posto radio si può ancora prendere o
  distruggere.
- **Non ancora:** l'apparecchio e il deposito sono il mezzo provvisorio di oggi (una cassa scura); baracca, antenna e
  fusti veri arrivano dalla sessione Blender. I segni delle strutture svelate durano quanto un'intercettazione; dal passo
  G5b quelle che sono obiettivi nascosti restano segnate, con nome e premio (§4.2). L'operazione svelata dal posto radio preso (Q15) è del passo G6.

**Come è costruita la base (passo G5c).**

- **Dove:** finché non la costruiscono le operazioni dell'Orda (G6), una tappa ha una base con probabilità 40%
  (`base_chance`) dalla terza colonna in poi (`base_col_min` = 2), tirata sul seme del settore; mai nell'ultima
  battaglia. Serve che la mappa abbia un avamposto dei predoni: dove non c'è (la città, la campagna con il campo
  dentro la corte di una fattoria) la tappa resta senza base. Per vederla su una tappa qualunque: nel menu
  «Sviluppo: mappe (M)» la riga «Orda», voce «Base e prigione»; da riga di comando `--moduli --base`; in una
  campagna `RUSTLINE_BASE=1`.
- **Com'è fatta:** attorno al campo dei predoni dell'avamposto, ovunque stia nella sua casella. Un muro attorno a un
  cortile di 26 m con un solo cancello verso la strada più vicina (il muro si interrompe dove una strada lo
  attraversa); una torre di guardia in due angoli opposti; due container per gli alloggi; il palo della radio, alto
  12 m; il deposito (§4.1) nel lato che il cancello lascia libero; il resto del cortile è per i mezzi. Ogni pezzo sta
  solo dove il terreno è libero e in piano. Sono pezzi provvisori del corredo di oggi: tende, baracca e antenna vere
  arrivano dalla sessione Blender.
- **Chi c'è:** il suo campo è presidiato come un campo di livello 2 almeno (`base_tier`): tre bande. Una vedetta con la
  mitragliatrice ai piedi di ognuna delle due torri. Un mezzo almeno nel cortile. Il posto radio del generale sta
  dentro la base, e la riserva aspetta lì accanto: per il generale è il luogo che vale di più.
- **Come cade:** come un campo (anello di presa, bunker abbattuto, presidio annientato). Il deposito e il posto radio
  dentro si prendono o si distruggono a parte, con le loro regole.
- **Che cosa dà:** 60 rottami (`scrap_base`), comunque sia caduta, e altri 40 (`scrap_base_hoard`) se la base non
  teneva prigionieri; una volta su due (`loot_base`) un sistema che il
  carro non ha, da raccogliere con il carro; i prossimi cacciatori della tappa arrivano 120 s più tardi
  (`base_wave_delay_s`); lasciata la tappa, il fronte dell'Orda perde una mossa. Le sue bande rimaste scappano, come
  quelle di ogni campo che cade: sono i rinforzi che il generale perde dentro la tappa.
- **Dal passo G6:** caduta la base, la pressione dell'Orda scende di 1 (§3.2).
- **Visto in campagna** (con il passo G5b): la base nasce con tre bande e due mezzi e con i prigionieri nella
  gabbia. La caduta e i premi restano provati solo nelle loro regole.
- **Prove:** `tests/general_base.rs`; in gioco la prova P10 con `RUSTLINE_BASE=1` (la base dall'alto, il posto radio
  dentro e la riserva accanto), foto `production/qa/evidence/generale-g5c/g5c-verde-base.png`.

**Come è costruita la prigione (passo G5d).**

- **Dove:** una tappa ha i prigionieri dell'Orda quando la missione è il «soccorso», e in una base su due
  (`base_prison_chance`, il dado del settore): l'altra tiene al loro posto un bottino di rottami. La mappa
  costruisce la gabbia accanto al campo dei predoni dell'avamposto (a nord della sua casa, altrimenti a sud): sbarre
  d'acciaio attorno a 5 m per 5 m, la porta verso il campo. Dove la mappa non ha un avamposto, o il terreno accanto
  al campo non è libero e in piano, la gabbia non c'è e il «soccorso» resta com'era: il campo cade e due reclute si
  uniscono.
- **Chi c'è dentro:** nel campo del «soccorso» due prigionieri (`prison_men`); in una base da uno a tre
  (`base_prison_min`, `base_prison_max`), l'ultimo dei quali è uno specialista, uno tra infermiere, geniere,
  cecchino, mitragliere, esploratore e anticarro, scelto dal dado del settore. Si vedono nella gabbia. Sono nostri ma
  non si comandano; nessuno spara loro e nessuno li vede come bersaglio. Un'esplosione li uccide come chiunque.
- **Come si apre:** come si prende un deposito (§4.1): nessun difensore entro 14 m e uno dei nostri a piedi entro 6 m
  per 5 s, con la barra bianca «apertura della gabbia». Si apre anche quando il suo campo cade.
- **Portati via:** mentre la tappa è in allarme (il generale ha un rapporto su di noi), il posto radio trasmette e un
  difensore sta alla gabbia, corre un orologio. A metà la radio avverte; a 90 s (`gen_prison_move_s`) i prigionieri
  spariscono dalla mappa. L'orologio torna a zero se la tappa torna in quiete, e resta fermo senza difensori alla
  gabbia o con il posto radio distrutto: chi arriva in silenzio, o zittisce prima il generale, ha tutto il tempo.
- **Che cosa danno:** liberati, sono una squadra nostra, «Ex prigionieri»: reclute, più lo specialista della base, e
  da una base solo lo specialista entra al livello 1 (`prison_base_rank`), le reclute al livello base. Senza posto per un'altra squadra se ne vanno e
  lasciano 10 rottami a testa. La missione «soccorso» è compiuta quando sono liberi; portati via o morti, è fallita
  e resta solo l'uscita.
- **Dal passo G5b:** i prigionieri liberati scoprono un obiettivo nascosto (§4.2).
- **Finché sono nella gabbia non vedono per noi:** la nebbia non si apre attorno a loro (corretto con il passo G6:
  prima il campo attorno alla gabbia si vedeva da lontano, perché i prigionieri sono uomini nostri).
- **Deciso dal direttore il 2026-12-21:**
  1. «Ogni base deve avere una ricompensa o una sub-quest con scelte multiple; per ora metti prigionieri (da 1 a 3)
     oppure un reward in scrap». Ogni base ha, a sorte, la gabbia con 1-3 prigionieri oppure un bottino: 40 rottami
     in più quando cade (`scrap_base_hoard`), 100 in tutto. **Direzione, non costruita:** in futuro ogni base avrà una
     ricompensa oppure una missione secondaria a scelta multipla.
  2. «Sì, spariscono»: i prigionieri portati via spariscono dalla mappa, senza scorta a piedi.
  3. «Solo lo specialista»: da una base entra al livello 1 solo lo specialista liberato.
  4. «Solo la radio»: per i 90 s c'è solo l'avviso radio a metà, nessuna barra a schermo.
  5. «Sì, anche prima»: la gabbia si apre anche con il campo ancora in piedi.
- **Non ancora:** i prigionieri gente delle fazioni, con
  la reputazione (§5); il grado al solo specialista (oggi il livello è della squadra); la scorta che li porta via a
  piedi (oggi spariscono). Gabbia e prigionieri sono provvisori: le sbarre sono del corredo, gli uomini hanno il
  modello dei nostri fucilieri.
- **Prove:** `tests/general_prison.rs`; in gioco la prova P10 con `RUSTLINE_BASE=1` (due prigionieri nella gabbia della
  base, uno dei nostri accanto, la barra, poi la squadra nostra), foto
  `production/qa/evidence/generale-g5d/g5d-verde-gabbia.png`.

---

### 4.2 Gli obiettivi sbloccabili

**Quanti:** oltre alla missione, 2 obiettivi nascosti nelle tappe di livello 1, 3 al livello 2, 4 al livello 3
(`obj_hidden`). Vengono da tre fonti: le strutture e le operazioni dell'Orda nella tappa, la fazione che tiene il
settore o confina con esso (uno al massimo, due nei suoi settori), i ritrovamenti (cassa, relitto, sopravvissuti).
L'orologio dell'Orda non lascia il tempo di farli tutti: il giocatore sceglie.

**Tre stati:**

| Stato | Che cosa vede il giocatore |
|---|---|
| Nascosto | niente |
| Voce | un «?» sulla mappa con una zona larga 40 m, senza dire che cos'è |
| Scoperto | il segno esatto, il nome e il premio, nella lista sotto la minimappa |

**Come si sbloccano:**

| Che cosa fa il giocatore | Che cosa sblocca |
|---|---|
| Uno dei nostri lo vede | quell'obiettivo, scoperto |
| Intercetta un ordine che nomina un luogo | una voce con la radio di base; scoperto con la radio potenziata |
| Prende in consegna una banda arresa (§2.5) | un obiettivo dell'Orda, scoperto |
| Libera un prigioniero | un obiettivo scoperto: prima i depositi e le casse, che i prigionieri hanno visto riempire |
| Distrugge o prende il posto radio | tutte le strutture dell'Orda della tappa, scoperte |
| Tiene un'altura con un esploratore per 10 s | una voce per ogni obiettivo entro 80 m |
| Parla con un insediamento | uno scoperto: gratis dagli amici, 15 rottami dai neutrali, niente dagli ostili |

Un obiettivo ne può aprire un altro: il prigioniero liberato indica il deposito, il deposito dà le cariche per la base.

**Che cosa danno**, oltre a ciò che dice la tabella del §4:

| Premio | Da dove viene |
|---|---|
| Rottami e colpi | depositi, casse, convogli di rifornimenti |
| Uomini | prigioni e convogli di prigionieri (reclute, specialisti), fazioni amiche |
| Informazioni | posto radio, arresi, insediamenti: operazioni dell'Orda sulla carta, obiettivi della tappa dopo |
| Tempo | posto radio e ponte radio (ondate più tardi), base distrutta (il fronte ritarda) |
| Pressione dell'Orda −1 | ogni operazione fermata, ogni base distrutta |
| Reputazione, offerte | gli obiettivi delle fazioni (§5.4) |

**Come è costruito (passo G5b).**

- **Quali:** all'inizio della tappa il gioco sceglie gli obiettivi nascosti tra ciò che la tappa ha davvero, in
  quest'ordine: la base, la prigione, i depositi dell'Orda, il posto radio, i depositi nascosti, i relitti con un
  sistema, gli altri campi. Il campo e la gabbia della missione vengono per ultimi, solo se la tappa non ha altro
  per arrivare al numero: nascono già scoperti, con il premio nella lista e senza un secondo segno sulla mappa, e
  sono fatti quando la missione è compiuta. Due obiettivi non stanno a meno di 20 m l'uno
  dall'altro (`obj_apart_m`): la gabbia, il deposito e la radio dentro una base contano con la base. Una tappa che ha
  meno cose del numero chiesto ha meno obiettivi.
- **Voce:** un cerchio dorato largo 40 m (`obj_zone_m`) con un «?», sulla minimappa e sulla mappa del settore.
  L'obiettivo è dentro il cerchio ma non al centro: fino a 12 m più in là.
- **Scoperto:** un rombo dorato sul punto esatto, e una riga nella lista sotto la minimappa con nome, premio e
  distanza dal carro. La radio lo annuncia.
- **Fatto:** preso, distrutto, svuotato o perso (i prigionieri portati via). Sparisce dalla mappa e resta nel conto
  della lista: «Obiettivi: scoperti 2 su 3, fatti 1».
- **I sette modi, come sono oggi:**
  - *Vista:* il punto dell'obiettivo è in vista di uno dei nostri.
  - *Intercettazione:* un ordine o un rapporto che nomina un luogo entro 15 m dall'obiettivo (`obj_hear_m`), o entro
    l'errore del rapporto se è più largo. Con la radio di base è una voce; con la radio potenziata, o se il luogo è
    esatto, è scoperto.
  - *Banda arresa presa in consegna:* la struttura dell'Orda più vicina al carro.
  - *Prigionieri liberati:* prima il deposito dell'Orda, il deposito nascosto o il relitto più vicino alla gabbia;
    se non ce ne sono, l'obiettivo più vicino.
  - *Posto radio distrutto o preso:* tutte le strutture dell'Orda (base, prigione, depositi, campi). Non i
    ritrovamenti.
  - *Altura:* quando l'altura è tenuta (la regola che c'era già: uno dei nostri con la radio in cima per il suo
    tempo), una voce per ogni obiettivo nascosto entro 80 m (`obj_rumour_m`).
  - *Insediamento:* la scelta «Assolda i loro esploratori» dei borghi scopre l'obiettivo più vicino al borgo, oltre a
    rivelare la zona come prima. Il prezzo è quello che l'incontro ha già nei dati.
- **Non ancora:** l'obiettivo della fazione (§5.4, con G6 e le fazioni); il prezzo di 15 rottami dai neutrali come
  numero a sé; l'esploratore richiesto sull'altura (oggi basta chi ha la radio); il nome scritto sulla mappa accanto
  al segno (oggi è solo nella lista); le operazioni dell'Orda tra le fonti (G6). Gli obiettivi nascosti esistono solo
  in campagna: le mappe di «Sviluppo: mappe» non li hanno.
- **Deciso dal direttore il 2026-12-21:** (1) «Sì, uno solo»: base, gabbia, deposito e posto radio fanno un solo
  obiettivo. (2) «Sì, possono», e poi «Sì, così» sulla regola scritta sopra: il campo e la gabbia della missione
  possono essere obiettivi, per ultimi e già scoperti. (3) «Sì, meno obiettivi»: nessuno inventato per fare numero.
  (4) «Sì, uno solo»: i prigionieri liberati ne scoprono uno, come la banda arresa.
- **Prove:** `tests/general_objectives.rs`; in gioco una tappa di campagna con `RUSTLINE_BASE=1 RUSTLINE_OBJ_SHOW=1`
  (il primo obiettivo scoperto e il secondo una voce, fermi così per la foto), foto
  `production/qa/evidence/generale-g5b/g5b-lista.png` (la lista) e `g5b-mappa.png` (la mappa del settore).

### 4.3 Le ondate non pagano

Deciso dal direttore il 2026-12-20 (§8 Q12): le ondate servono solo a spingere il giocatore verso l'uscita. **Da un uomo
o da un mezzo di ondata non si ricava niente:** né rottami, né esperienza, né informazioni, né bottino. Bande, campi e
strutture della tappa continuano a dare i loro premi (§4, §2.5).

**Che cosa danno oggi, e che cosa va tolto.** Oggi il gioco non distingue: un uomo di ondata paga come uno della tappa.

| Oggi | Dove | Dopo, per le ondate |
|---|---|---|
| 1 rottame per ogni predone ucciso | `pay_kills`, `src/campaign/mod.rs:671-675`: paga `b.kills − run.kills_paid` senza guardare chi è caduto | niente |
| Il relitto di un mezzo distrutto: 8 rottami da recuperare, 15% tre colpi, 6% un sistema. Le ondate portano moto, camion, buggy e carro di rottami | `vehicle_wrecks`, `src/campaign/intel.rs:398-429`; i mezzi di ondata nascono in `src/campaign/sector.rs:696-698` | il relitto resta sul terreno come riparo, ma è vuoto e non è segnato sulla mappa |
| Esperienza: 10 per uccisione (×3 per un mezzo), 1 per colpo andato a segno | `XpHit`, `src/systems/combat.rs:3149`, pagata in `src/systems/jobs.rs:610` | niente, né per il colpo né per l'uccisione |
| Le uccisioni contano per gli incarichi «uccidi N predoni» | `src/campaign/encounters.rs:340-349`, sul conto unico `b.kills` (`src/horde/hit.rs:94` per i mezzi) | non contano: altrimenti l'incarico si farebbe aspettando le ondate |
| Il banco conta i rottami di tutti i caduti | `src/bench/run.rs:283` | i caduti di ondata fuori dal conto |
| Morale: +4 alla squadra che uccide | `jobs.mor_kill` | **resta**: è una regola dello scontro, non un premio da raccogliere |
| Resa: rottami, esperienza, un'informazione (§2.5) | regola nuova | mai: le ondate non si arrendono |

Le uccisioni di ondata restano nel conto di fine corsa, che è solo una statistica.

**Come è costruito (passo G4b).**

- **Il segno** va su ogni uomo della banda nel momento in cui l'ondata entra (`Soldier.hunter`) e resta suo per tutta
  la tappa, qualunque compito riceva la banda e dovunque ripieghi. Un mezzo è dei cacciatori se è entrato con una banda
  di ondata. Le ondate dell'ultima resistenza e quelle della missione «tieni la posizione» non hanno il segno: pagano
  come prima.
- **Rottami:** il conto che paga (`Battle::kills_counted`) è quello delle uccisioni meno gli uomini di ondata caduti e
  i mezzi di ondata distrutti. Il conto di fine corsa (`kills`) li tiene tutti.
- **Relitti:** un mezzo di ondata distrutto non lascia niente da recuperare e nessun segno sulla mappa.
- **Esperienza:** colpire o uccidere un uomo di ondata non dà esperienza.
- **Incarichi «uccidi N predoni»:** contano solo le uccisioni che pagano.
- **Banco della corsa:** i caduti delle ondate sono fuori dal conto dei rottami.
- **Come si riconoscono:** alla prima ondata la radio dice, una volta per tappa: «Cacciatori dell'Orda: da loro non si
  ricava niente. Verso l'uscita.» Nella scheda della banda c'è scritto «cacciatori». Un segno disegnato sopra le bande
  e sui mezzi di ondata manca ancora: serve un'icona del direttore, come per gli altri segni delle bande.
- **Intercettazioni del piano (§2.8):** l'ordine intercettato nomina il gruppo: «Intercettato: Gruppo Corvo a nord,
  ordine: dare la caccia». Una banda che non è in un gruppo resta «banda». I rapporti restano «banda a nord,
  rapporto».
- **Non costruito:** il capo della «caccia al carro» (arriva con le operazioni, G6); la fusione delle bande, che è il
  caso per cui il segno sta sull'uomo e non sulla banda.

**Come si riconosce un uomo di ondata.** Il segno si mette alla nascita, sull'uomo e sul mezzo, non sulla banda: oggi le
bande di ondata sono già elencate in `play.hunters` (`src/campaign/sector.rs:685`), ma le bande si fondono (§2.4) e il
segno deve seguire l'uomo.

**I casi di confine** (proposta, §8 Q16):

| Caso | Regola proposta |
|---|---|
| Un'ondata riceve dal generale un altro compito, o ripiega in un campo e lo difende | resta di ondata per tutta la tappa: i suoi uomini non pagano |
| Un campo o una base cadono con uomini di ondata dentro | la struttura paga il suo premio intero; gli uomini di ondata dentro non pagano |
| Una banda di ondata si fonde con i resti di una banda della tappa | ogni uomo tiene il suo segno: pagano solo quelli della tappa |
| I rinforzi che il generale manda da una base o da un campo della tappa | sono bande della tappa: pagano |
| Le bande in più dell'operazione «rinforzo del fronte» (§3.1) | sono nella tappa dall'inizio: pagano |
| I convogli (§3.1) | sono obiettivi, non ondate: pagano il loro premio anche se entrano dal bordo |
| Il capo della «caccia al carro», che entra con la prima ondata | niente rottami e niente esperienza; ucciso, la caccia finisce lo stesso e la pressione scende di 1. Il signore della guerra della missione «caccia» è della tappa e paga i suoi 25 rottami |
| Le ondate dell'ultima resistenza | sono la missione, e il giocatore non può andarsene: pagano come oggi |
| Le intercettazioni degli ordini dati alle ondate | restano: dicono da dove arriva la minaccia e aiutano ad andarsene |

---

## 5. Le fazioni

Questa sezione dà i ganci con il generale e con gli obiettivi. Identità, unità, veicoli ed edifici vanno decisi con il
direttore in un documento proprio, `design/fazioni.md` (§9).

### 5.1 Che cosa c'è oggi

| Che cosa | Nei dati e nelle regole | In gioco si vede |
|---|---|---|
| Cinque fazioni | Mercanti, Coloni dei Pozzi, Disertori della 4ª Divisione, Culto della Ruggine, Ratti di Ferro (`data/base/factions.toml`, `locale/it.toml`) | un colore sulla carta e una riga alla radio entrando nel settore |
| Reputazione | da −100 a +100 per tutta la corsa; un terzo passa agli alleati e contro i nemici (`src/campaign/factions.rs`) | prezzi, e una finestra di dialogo |
| Politica | zone, forza, insediamenti fiorenti o in crisi, espansione, guerra (`territory.rs`; regolamento §11.3) | le notizie sulla carta |
| Insediamento | un punto di incontro, sul borgo che la mappa ha già o lungo la strada | **figure dei nostri soldati o dei predoni ricolorate** (`figure = "rifle"`, `"medic"`, `"r_rpg"`…) |
| Uomini armati | bande con una dottrina: Ratti qualità 1-3 con marmaglia e cani, Culto con kamikaze e lanciafiamme, Disertori qualità 3-5, Coloni e Mercanti come milizia | **gli stessi modelli dell'Orda** |
| Incontri e lavori | 21 schede; lavoro per una fazione +45 rottami; pedaggio dei disertori 40 | finestre di testo |
| Unità, veicoli, edifici propri | **nessuno** | **nessuno** |

In breve: le fazioni esistono come regole e testo, non come cose sul campo.

**Due elenchi che non coincidono.** Le idee del direttore del 10 dicembre (`design/nemici.md` §6) parlano di Esercito,
Orda, Popoli Liberi, Mercanti del Wasteland, Ratti del Deserto, Culto della Ruggine e Disertori. I dati vengono dal
prototipo e dicono altro in due punti: i «Coloni dei Pozzi» sono i Popoli Liberi con un altro nome; i «Ratti di Ferro»
sono recuperatori con marmaglia e cani, mentre i Ratti del Deserto del direttore sono scienziati in enclavi con
tecnologie quasi miracolose. Va scelto (§8 Q13).

### 5.2 Proposta di identità

Seguo le idee del 10 dicembre.

| Fazione | Ruolo nella corsa | Con l'Orda | Con il giocatore | Offre |
|---|---|---|---|---|
| **Popoli Liberi** (oggi «Coloni») | i borghi attorno ai pozzi: riposo, cure, uomini | la subiscono: razzie, prigionieri, borghi occupati | amici se li difendi; non perdonano chi tratta con i Mercanti a loro danno | reclute, cure, riparo, notizie sulle tappe |
| **Mercanti del Wasteland** | la strada maestra: negozi in viaggio | pagano il pedaggio all'Orda finché conviene; i loro convogli sono preda | tutto ha un prezzo; amici di chi protegge i carichi | colpi, armi, mezzi, riparazioni, informazioni in vendita |
| **Disertori** | posti di blocco nei passi | cacciati dall'Orda e dall'Esercito | imprevedibili: pedaggio, accordo o agguato | veterani già formati; un accordo contro una base dell'Orda |
| **Culto della Ruggine** | deserto e terre bruciate: santuari | la tollera, odia le sue macchine | il carro è ciò che odia: ostile di partenza | poteri per i soldati, armi senza tecnologia |
| **Ratti del Deserto** | poche enclavi difesissime | la tengono fuori con la tecnologia | freddi; trattano con chi porta reperti | armi a energia (railgun, laser, arco: già nel gioco come armi del carro), scafi rari |
| **Esercito** | piccole pattuglie; il campo finale | la combatte | può unirsi, o prenderti per un disertore | veterani, rifornimenti, mezzi militari |

### 5.3 Unità, veicoli, edifici

Gli edifici sono **lotti a voxel** in `config/modules.toml`, come tutto il costruito; i modelli servono per soldati,
veicoli e oggetti di scena.

| Fazione | Unità | Veicoli | Edifici (lotti) e oggetti |
|---|---|---|---|
| Popoli Liberi | miliziano con fucile da caccia; guaritore | furgone agricolo con cassone | borgo con pozzo e torre dell'acqua, palizzata con cancello, orti e serre, infermeria |
| Mercanti | guardia di carovana; mercante (non combatte) | autotreno corazzato, che è il negozio; blindo di scorta | mercato sotto tettoie e container, sbarra del pedaggio |
| Disertori | i nostri otto mestieri con le insegne strappate (modelli che ci sono) | jeep e semicingolato dell'Esercito (ci sono) | posto di blocco con garitta e sacchi, tende militari |
| Culto della Ruggine | zelota con lama e bottiglie; profeta, che dà coraggio ai suoi e paura ai nostri; il kamikaze c'è | nessuno: rifiuta le macchine | santuario di rottami con totem, pira, recinto |
| Ratti del Deserto | tecnico in tuta con carabina a energia; torretta automatica | rover corazzato a sei ruote con laser | enclave a bunker con cupola e antenne, serra, generatore |
| Esercito | pattuglia (modelli che ci sono) | jeep, cacciacarri (ci sono) | avamposto (il sito esiste), campo finale |

**Modelli nuovi da passare alla pipeline** (Studio per le tavole, Meshy come calco dei soldati, Blender per tutti):

- **Soldati, 7:** miliziano, guaritore, guardia di carovana, mercante, zelota, profeta, tecnico dei Ratti.
- **Veicoli, 4:** furgone agricolo, autotreno corazzato, blindo di scorta, rover dei Ratti.
- **Oggetti, circa 10:** torretta automatica, pozzo e torre dell'acqua, sbarra, totem, pira, cupola con antenne,
  generatore, container, insegne e bandiere delle cinque fazioni.
- **Lotti a voxel, circa 12:** due o tre per fazione.
- **Già fatti, da ricolorare:** disertori ed Esercito.

Con i modelli che servono al generale (base, gabbia, antenna, cantiere, camion dei convogli, posa «mani alzate») sono
circa 27 modelli e 12 lotti.

### 5.4 Come si legano agli obiettivi e alle operazioni

**Obiettivi di fazione nella tappa** (entrano tra gli obiettivi nascosti del §4.2):

| Fazione | Obiettivo | Il giocatore ottiene | Se lo ignora |
|---|---|---|---|
| Popoli Liberi | **Borgo sotto attacco:** respingere la razzia dell'Orda per 120 s (la regola c'è: 150 s prima della crisi) | reputazione, cure, una recluta | il borgo va in crisi; tra due mosse è una base dell'Orda |
| Mercanti | **Scorta alla carovana:** l'autotreno attraversa la tappa sulla strada, l'Orda gli tende l'agguato | rottami, uno sconto, un'informazione | il carico va all'Orda: un convoglio di rifornimenti riuscito |
| Disertori | **Il posto di blocco:** pagare 40 rottami, combattere, o accordarsi | con l'accordo, una banda di veterani attacca con te una struttura dell'Orda della tappa | restano dove sono |
| Culto | **Il santuario:** consegnare un sistema del carro alla pira, o passare lontano | un potere per una squadra; la reputazione con i Ratti scende | un agguato lungo la via |
| Ratti del Deserto | **Il reperto:** prendere un prototipo da un relitto prima dell'Orda | un'arma a energia a prezzo d'amico | lo prende l'Orda: la prossima ondata ha un mezzo in più |
| Esercito | **La pattuglia dispersa:** raggiungerla prima dei cacciatori | una squadra veterana fino al campo | nessuna |

**Le operazioni dell'Orda colpiscono le fazioni:**

- **I prigionieri dei convogli sono gente delle fazioni.** Liberarli dà reclute e reputazione con la loro fazione.
- **I rifornimenti sono rubati ai Mercanti.** Riportarli vale più che tenerli, se si vuole la loro amicizia.
- **La base in costruzione sorge su un borgo occupato**, quando ce n'è uno nel settore.
- **Operazione nuova, «Assedio a un insediamento»** (2 mosse): riuscita, il borgo diventa una base dell'Orda e la
  fazione perde un punto di forza. È la «crisi» del regolamento §11.3 resa visibile.

**Le fazioni rispondono:**

- **Notizie:** gli amici dicono quali operazioni l'Orda ha in corso nei settori vicini; i Mercanti le vendono.
- **Accordi per rallentare l'Orda** (già deciso in `design/nemici.md` §1, mai costruito): i Disertori sabotano
  un'operazione per 60 rottami, pressione −1; i Popoli Liberi nascondono il carro, +120 s all'orologio nella loro tappa.
- **Uomini in campo:** una fazione amica che tiene il settore mette una banda sua accanto al giocatore quando l'Orda
  entra.

---

## 6. Numeri da tarare

Tutti in `data/base/rules/ai.toml`, collegati in `src/content/rules_map.rs`. Sono valori di partenza.

| Chiave | Valore | Che cosa regola |
|---|---|---|
| `gen_band_min`, `gen_band_max` | 4, 6 | uomini per banda |
| `gen_spec_per_band` | 1 | specialisti per banda |
| `gen_at_per_band`, `gen_at_per_wave_band` | 1 e 2 | lanciarazzi per banda anticarro, nei campi e nelle ondate |
| `gen_rest_gap_m` | 15 | distanza tra due bande ferme |
| `gen_town_max` | 6 | luoghi «abitato» per tappa |
| `gen_round_wait_s` | 20 | una pattuglia con metà dei suoi sul punto del giro riparte dopo questa attesa, senza chi non arriva |
| `gen_commit_min`, `gen_commit_top` | 2,0 e 4,0 | il tetto d'impegno, predoni per ogni nostro uomo noto |
| `gen_commit_level` | 0,25 | quanto sale per livello del generale |
| `gen_commit_press` | 0,2 | quanto sale per punto di pressione |
| `gen_commit_defend`, `gen_commit_defend_m` | 0,5 e 40 | quanto sale vicino a un obiettivo dell'Orda, ed entro quanti metri |
| `gen_commit_repulse` | 0,5 | quanto sale per ogni attacco respinto nella tappa |
| `gen_tank_men` | 4 | quanti uomini vale il carro nel conto |
| `gen_commit_men_max` | 40 | predoni in uno scontro, al massimo |
| `gen_join_m` | — | non serve una chiave: una banda con un compito segue il nemico solo entro il guinzaglio del suo posto (campo 30 m, pattuglia 40, agguato 18, presidio 15), mai tre volte tanto (G2) |
| `gen_known_s`, `gen_squad_men` | 60 e 4 | per quanti secondi un rapporto conta nel quadro; uomini per ogni nostra squadra riferita |
| `gen_fight_m` | 60 | una banda ingaggiata entro questa distanza dal contatto, o mandata lì, è «nello scontro» per il conto del tetto |
| `gen_group_max` | 3 | bande per gruppo, al massimo |
| `gen_role_walk_m` | 40 | allo schieramento una banda del ruolo preferito vale come se fosse più vicina di tanto, per ogni gradino di preferenza |
| `gen_reserve_from` | 3 | con almeno tante bande libere il generale ne tiene una in riserva, dal livello 1 |
| `gen_support_min_m`, `gen_support_max_m`, `gen_support_s` | 8, 44 e 20 | «Appoggia»: distanza del punto dalla banda mortaio, e per quanti secondi tira |
| `cmd_fallback_loss` | 0,4 | la crisi: perso questo, il generale ordina la seconda linea (era 0,5) |
| `gen_flank_min` | 4 | uomini minimi per aggirare |
| `gen_assault_s` | 25 | attesa prima dell'assalto |
| `gen_fix_range_k` | 0,8 | da che parte della gittata fissa chi non carica |
| `gen_break_loss` | 0,4 | perdite che rompono un attacco |
| `gen_lull_s` | 40 | pausa dopo un attacco respinto |
| `gen_rally_s` | 30 | attesa alla struttura prima di un nuovo ordine |
| `gen_rally_clear_m` | 40 | chi ripiega sceglie prima una struttura senza un nostro noto entro questa distanza |
| `gen_search_s`, `gen_arrive_m` | 20, 25 | caccia senza preda: quanto cerca la banda arrivata sul punto, e quanto vicino è «arrivata» |
| `gen_merge_under` | 3 | sotto questi uomini una banda si fonde con un'altra |
| `gen_surrender_near_m`, `gen_surrender_near_s` | 7 e 6 | resa di una banda in rotta raggiunta dai nostri |
| `gen_surrender_take_m`, `gen_surrender_take_s` | 6 e 4 | per prendere in consegna gli arresi |
| `gen_surrender_wait_s`, `gen_surrender_watch_m` | 45 e 30 | quanto aspettano, e fin dove li teniamo d'occhio |
| `scrap_surrender`, `scrap_surrender_spec` | 2 e 5 | rottami per uomo e per specialista (in `economy.toml`) |
| `gen_surrender_q_max` | 4 | fino a questa qualità ci si arrende: la 5 mai |
| `wave_pays` | no | se uomini e mezzi di ondata danno rottami, esperienza e relitti (in `economy.toml`) |
| `gen_wave_exit_clear_m` | 40 | un'ondata che esce evita la via con uno dei nostri entro questa distanza |
| `gen_level_cols` | 1, 1, 2, 2, 3, 3, 4, 5 | il livello del generale per colonna della campagna; la battaglia finale è 5 |
| `cmd_think_s` | 10, 8, 6, 4, 3 | ogni quanti secondi pensa, per livello |
| `gen_attacks` | 1, 1, 1, 2, 2 | scontri che attacca insieme, per livello |
| `gen_stuck_m` | 5 | una banda mandata a uno scontro che in `gen_search_s` non si è mossa di tanto torna al suo compito |
| `eng_bands`, `eng_men` | 0,5 / 1 / 1-2 / 1-2 / 2, e 4 | bande di genieri per tappa, per livello; uomini per banda (uno è il geniere) |
| `eng_mine_s`, `eng_mines_carried`, `eng_mines_max` | 12, 2, 4 | tempo per una mina, mine per banda di genieri, mine per tappa |
| `eng_mine_clear_m` | 40 | mai una mina o uno sbarramento più vicino di così a un nostro uomo noto |
| `minefield.tank_spot_m`, `minefield.tank_slow_m_s` | 6, 1,5 | il carro non più veloce di così vede la terra smossa di una mina entro questa distanza |
| `eng_barrier_s` | 20 | tempo per uno sbarramento |
| `eng_ahead_m` | 60 | dall'allarme in poi, quanto più avanti dell'ultimo rapporto sul giocatore, verso l'uscita |
| `eng_work_m`, `eng_step_m` | 2,5, 15 | il geniere lavora entro questa distanza dal punto; entro la seconda esce dalla fila e ci va |
| `eng_gap_m` | 8 | distanza minima tra due lavori dei genieri |
| `eng_choke_m`, `eng_choke_reach_m` | 5, 120 | un punto della strada entro la prima distanza da un ponte o un guado sta sulla strettoia; una strettoia oltre la seconda distanza dal punto di partenza non attira il lavoro |
| `eng_bridge_s`, `eng_bridge_blow_m` | 25, 80 | tempo per la carica sul ponte; distanza dei nostri a cui salta |
| `eng_breach_s`, `eng_breach_fuse_s`, `eng_breach_level` | 6, 10, 3 | carica sui ripari: posa, miccia, livello minimo |
| `eng_nest_s` | 8 | tempo per un nido di sacchi |
| `eng_breach_near_m`, `eng_breach_off_m` | 4, 2 | carica sui ripari: un nostro al riparo entro la prima distanza da un rapporto; la carica la seconda distanza prima di lui |
| `eng_fuse_hear_m` | 20 | i nostri entro questa distanza sentono la miccia e la radio avvisa |
| `eng_flee_after_s` | 2 | secondi dopo la carica sui ripari, i nostri vicini scappano da soli |
| `eng_flee_margin_m` | 3 | scappano fino a questi metri oltre il raggio dello scoppio |
| `eng_flee_cover_m` | 8 | un punto al riparo fino a questi metri più in là batte uno allo scoperto davanti al nemico |
| `eng_flee_foe_m` | 40 | un punto allo scoperto è davanti al nemico con un predone entro questi metri |
| `eng_barrier_margin_m` | 0,5 | lo sbarramento solo dove ai lati non c'è un varco largo quanto lo scafo più questo (provvisoria) |
| `eng_bridge_kg` | 60 | lo scoppio della carica sul ponte, per gli uomini vicini (la campata si taglia comunque) |
| `gen_stall_s` | 30 | stallo che chiede un ordine nuovo |
| `gen_think_s` | 10, 8, 6, 4, 3 | pensiero, per livello |
| `gen_attacks` | 1, 1, 1, 2, 2 | attacchi insieme, per livello |
| `radio_cut_next_s` | 90 | ritardo delle ondate nella tappa dopo un posto radio distrutto |
| `struct_take_m`, `struct_guard_m`, `struct_take_s` | 6, 14, 5 | presa di un deposito o del posto radio: uno dei nostri entro 6 m, nessun difensore entro 14 m, per 5 s (§4.1) |
| `depot_wave_veh` | 1 | mezzi in meno in ogni ondata successiva, per ogni deposito fatto saltare |
| `scrap_depot` | 20 | rottami di un deposito preso intero |
| `base_col_min`, `base_chance` | 2, 0,4 | da quale colonna l'Orda ha basi, e su quale parte delle tappe (finché non le costruiscono le operazioni) |
| `base_tier` | 2 | la base è presidiata come un campo di questo livello almeno: tre bande |
| `scrap_base`, `loot_base` | 60, 0,5 | rottami della base caduta, e probabilità che lasci un sistema |
| `scrap_base_hoard` | 40 | rottami in più dalla base che non tiene prigionieri |
| `base_prison_chance`, `base_prison_min`, `base_prison_max` | 0,5, 1, 3 | quante basi tengono prigionieri, e quanti (l'ultimo è lo specialista) |
| `base_wave_delay_s` | 120 | ritardo dei prossimi cacciatori della tappa, caduta la base |
| `counter_bands` | 2 | bande del contrattacco, dal livello 4 |
| `prison_move_s` | 90 | secondi di allarme, con un difensore alla gabbia, dopo i quali i prigionieri vengono portati via |
| `prison_men`, `prison_base_rank` | 2, 1 | prigionieri nella gabbia del «soccorso»; livello dello specialista liberato da una base |
| `obj_hidden_1`, `_2`, `_3` | 2, 3, 4 | obiettivi nascosti per tappa, per livello |
| `obj_apart_m` | 20 | distanza minima tra due obiettivi nascosti |
| `obj_zone_m` | 40 | larghezza della zona di una voce |
| `obj_hear_m` | 15 | quanto vicino all'obiettivo deve cadere il luogo di un'intercettazione |
| `obj_rumour_m` | 80 | fin dove un'altura tenuta dà voci |
| `obj_tell_scrap` | 15 | prezzo di un obiettivo da un insediamento neutrale (non ancora nei dati) |
| `ops_reach` | 2 | mosse davanti al giocatore |
| `ops_per_move` | 1 | operazioni avviate per mossa |
| `ops_pressure_s` | 40 | secondi tolti all'orologio per punto di pressione |
| `ops_pressure_men` | 1 | uomini in più per ondata per punto di pressione |
| `ops_pressure_max` | 5 | il massimo della pressione |
| `ops_moves_fob`, `_prisoners`, `_supply`, `_siege` | 2 | mosse che durano avamposto, convogli e assedio |
| `ops_moves_reinforce`, `_hunt`, `_relay` | 1 | mosse che durano rinforzo, caccia e ponte radio |
| `ops_stop_mission` | 1 | provvisorio: la missione compiuta ferma l'operazione in corso sul settore, non un convoglio (fino a G6c) |
| `ops_reinforce_patrols` | 0,5 | quota di pattuglie in più su un settore con il fronte rinforzato |
| `ops_reinforce_floor` | 0,35 | quota minima di pattuglie su un settore rinforzato, anche se era vuoto |
| `ops_hunt_s` | 120 | secondi di anticipo dei cacciatori in ogni tappa con una caccia sulle nostre tracce |
| `ops_clock_min_s` | 60 | pressione, caccia e ponte radio insieme non portano mai l'orologio dell'Orda sotto questo tempo |
| `ops_fob_level` | 1 | livelli in più del generale sul settore di un avamposto finito e su quelli accanto |
| `ops_fob_level_max` | 4 | gli avamposti non portano mai il generale oltre questo livello (il 5 è dell'ultima resistenza) |
| `ops_fob_camps` | 1 | campi in più sulle tappe del settore di un avamposto finito e di quelli accanto |
| `ops_relay_s` | 60 | secondi di anticipo dei cacciatori sul settore di un ponte radio in atto e su quelli accanto |
| `ops_relay_late_s` | 120 | ponte radio abbattuto o preso: secondi di ritardo dei cacciatori nelle tappe dopo |
| `ops_relay_late_stages` | 2 | per quante tappe dura quel ritardo |
| `ops_convoy_start_s` | 60 | secondi dopo l'inizio della tappa in cui un convoglio parte dal capo della strada verso l'uscita |
| `ops_convoy_step_m` | 20 | la via del convoglio lungo la strada, un punto ogni tanti metri |
| `ops_convoy_bikes` | 2 | moto di scorta, oltre agli uomini del camion |
| `ops_convoy_take_m` | 10 | a quanti metri uno dei nostri prende il camion ... |
| `ops_convoy_guard_m` | 25 | ... se entro questo raggio non c'è più nessuno dell'Orda vivo |
| `ops_convoy_gone_m` | 12 | a quanti metri dall'altro capo della strada il camion è passato |
| `ops_convoy_recruits` | 2 | reclute liberate da un convoglio di prigionieri fermato (uno specialista se la scorta è presa di sorpresa) |
| `ops_supply_rpg` | 0,2 | convoglio di rifornimenti riuscito: quota di razzi in più nelle ondate dei cacciatori ... |
| `ops_supply_stages` | 2 | ... per quante tappe |
| `ops_siege_at_s` | 20 | assedio sulla tappa: l'attacco parte dopo tanti secondi di combattimento ... |
| `ops_siege_near_m` | 60 | ... o appena il carro arriva a tanto dal borgo; uno dei nostri a tanto «c'è» |
| `ops_siege_from_m` | 70 | da quanto lontano dal borgo partono le due bande |
| `ops_siege_flank` | 1,3 | di quanti radianti la seconda banda gira sul fianco |
| `ops_siege_men`, `_men_col` | 4, 0,5 | uomini per banda, più tanti per colonna |
| `ops_siege_break` | 0,6 | quota dei suoi uomini a terra che rompe l'attacco |
| `ops_siege_hold_s` | 150 | secondi che il borgo deve reggere |

---

## 7. Come si misura

La sonda è uno scenario del banco (`src/bench/stage.rs`, `[stage]` in `config/banco.toml`, `rustline --banco-tappa
<cartella>`), con questi obiettivi su 36 tappe. Le righe da T1 a T10 del banco sono le prime dieci misurabili oggi; le
altre entrano con il passo che le costruisce. Dal passo G1 il banco fa girare anche i presidi degli edifici, come il
gioco: le bande in agguato nei palazzi vi entrano e ne escono dalla porta. Dal passo G3a ci sono T11 (ritirate finite
entro i posti di sosta di una struttura in piedi, 50 m) e T12 (la pausa più corta dopo un attacco respinto). T3 e T4
leggono il tetto a riposo: dopo ogni attacco respinto il tetto sale di 0,5 per decisione del direttore, quindi nelle
tappe con più attacchi respinti i predoni vicini al carro possono superare quei due valori restando nel tetto del
momento. Dal passo G3b T13 legge i predoni che il generale ha mandato allo scontro del carro oltre il tetto del
momento (il più alto dell'ultimo minuto) e una banda di tolleranza, e T14 gli uomini delle bande della tappa in carica
nello stesso istante; T2 conta anche le ondate dell'orologio, che fino a G4 caricano per conto loro. Dal passo G3c
la tabella ha la colonna «Rese: tappa, ondata» e T15 legge le bande di ondata che si arrendono (mai); la resa delle
bande della tappa senza strutture la provano i test, perché il banco non abbatte le strutture. Dal passo G4a le ondate
sono comandate: T2 (uomini in carica insieme, ondate comprese) scende da 20 a 6 e T4 (predoni entro 35 m al livello 3)
da 38 a 30, tutti e due verdi; T7 (la sosta più lunga di una banda mandata fuori) da 40 a 33 s. T3 (livello 1) sale da
27 a 33 in una sola tappa, dove il carro si ferma accanto all'unico campo e si sommano i suoi difensori, le bande che
fissano e le ondate in riserva lì accanto; nelle altre tappe di livello 1 scende (27→18, 23→21, 21→17) e T13 resta a
zero: nessuno è mandato oltre il tetto del momento. La tabella ha la colonna «Ondate uscite dal bordo»: sul banco resta
a zero, perché le strutture restano in piedi e le ondate battute ci ripiegano; l'uscita la provano i test e la prova
in gioco.

| Obiettivo | Oggi | Dopo |
|---|---|---|
| Uomini per banda, al massimo | 23 | 6 |
| Uomini in carica nello stesso istante, al massimo | 37 | 6 |
| Uomini delle bande della tappa in carica nello stesso istante (senza le ondate) | 26 | 6 |
| Predoni entro 35 m dal carro, al massimo, livello 1 (12 uomini noti, pressione 0) | 39 | 24 |
| Predoni entro 35 m dal carro, al massimo, livello 3 (12 uomini noti, pressione 0) | 70 | 30 |
| Predoni in uno scontro oltre il tetto del momento, più una banda di tolleranza | nessuna regola | mai |
| Tappe con tre o più bande calme entro 10 m | 25 su 36 | 0 |
| Ordini per tappa con contatto, livello 1 | 0 in 10 tappe su 12 | almeno 4 in ogni tappa |
| La sosta più lunga di una banda mandata in caccia, rinforzo o aggiramento | 491 s (ferme fino al 47% del tempo) | al più 20 s |
| Secondi senza attacchi dopo un attacco respinto | non misurato | almeno 30 |
| Bande respinte che raggiungono una struttura in piedi | nessuna regola | almeno 9 su 10 |
| Bande della tappa respinte che si arrendono quando non restano strutture | 0 | tutte, tranne chi non si arrende mai |
| Bande di ondata respinte, senza strutture in piedi, che escono dal bordo | nessuna regola | tutte |
| Bande di ondata che si arrendono | nessuna regola | mai |
| Rottami, esperienza, relitti da recuperare e uccisioni d'incarico da uomini e mezzi di ondata | come gli altri | 0 |
| Premi di bande, campi e strutture della tappa, con un'ondata sulla mappa | — | uguali a oggi |
| «Aggira» a bande sotto i 4 uomini | 6 ordini in 36 tappe | mai |
| Bande con uno specialista alla nascita | nessuna regola | tutte |
| Pattuglie calme ferme sullo stesso punto del giro per 120 s | 7 in 36 tappe (con le bande piccole, prima delle correzioni di G1) | 0 |
| Compiti dati al ruolo preferito, quando una banda di quel ruolo è libera | nessuna regola | sempre |
| Mine posate a meno di 40 m da un nostro uomo noto | nessuna regola | mai |
| Ponti fatti saltare con il carro sopra | nessuna regola | mai |
| Lavori del geniere interrotti quando cade | nessuna regola | tutti |

Poi la prova del direttore, giocando.

---

## 8. Decisioni del direttore

| # | Domanda | Opzioni | Consiglio |
|---|---|---|---|
| Q1 | Come sono fatte le bande | **Deciso il 2026-12-20: «Bande piccole con specialisti».** Bande da 4-6 uomini, ognuna con il suo specialista che le dà il ruolo (§2.1) | — |
| Q2 | Tetto d'impegno | **Deciso il 2026-12-20: «un tetto dinamico, da 2 a 4 nemici per uomo».** Che cosa lo fa salire, **confermato il 2026-12-20: «Anche nella tappa»**: il livello e la pressione per tutta la tappa; dentro la tappa la difesa di un obiettivo dell'Orda e gli attacchi respinti (§2.3) | — |
| Q3 | Dopo un attacco respinto | **Deciso il 2026-12-20: «Ripiega verso una struttura amica; se non c'è nessuna struttura rimasta, si arrende»** (§2.4, §2.5, §4.1). La pausa di 40 s resta, salvo parere contrario | — |
| Q4 | Orologio dell'Orda | **Deciso il 2026-12-20: «Operazioni».** L'orologio lo muove la pressione: più in fretta quando le operazioni dell'Orda riescono, più piano quando il giocatore le ferma (§3.2) | — |
| Q5 | Quali operazioni per prime | **Deciso il 2026-12-20: «Tutte e sei subito».** Base in costruzione, convoglio di prigionieri, convoglio di rifornimenti, rinforzo del fronte, caccia al carro, ponte radio (§3.1) | — |
| Q6 | Posto radio distrutto | **Deciso il 2026-12-20: «Anche nella tappa dopo».** Nella tappa: niente ordini e niente intercettazioni, come oggi. Nella tappa successiva: le ondate arrivano 90 s più tardi (`radio_cut_next_s`), oltre a ciò che dice la pressione | — |
| Q7 | Obiettivi facoltativi | **Deciso il 2026-12-20: «Diversi obiettivi sbloccabili per tappa, anche legati a fazioni».** Da due a quattro nascosti per tappa, sbloccati giocando (§4.2); gli obiettivi di fazione al §5.4. Il vincolo «senza fazioni» cade | — |
| Q8 | Le operazioni sulla carta | **Deciso il 2026-12-20: «Solo se scoperte».** Un'operazione compare sulla carta solo dopo che il giocatore l'ha scoperta (§3.1); prima non c'è nessun segno | — |
| Q9 | Il geniere dell'Orda | **Deciso il 2026-12-20: «Subito».** Entra con le bande piccole (passo G1), con un modello provvisorio finché quello vero non c'è; regole al §2.9 | — |
| Q10 | Che cosa dà una banda arresa | **Deciso il 2026-12-20: «Senza reclute».** Rottami, esperienza e un'informazione (§2.5) | — |
| Q11 | Gli arresi ignorati | **Deciso il 2026-12-20: «Scappano».** Dopo 45 s senza nessuno dei nostri vicino lasciano la mappa, disarmati, e non danno più nulla (§2.5) | — |
| Q12 | Le ondate quando non restano strutture | **Deciso il 2026-12-20: «Escono dal bordo, le ondate dell'orda servono a mantenere la pressione sul giocatore, se sconfiggerle dà ricompense invoglia il giocatore a rimanere, e questo non deve succedere».** Due regole: l'ondata respinta senza strutture esce dal bordo e non si arrende (§2.5); le ondate non danno nessun premio (§4.3) | — |
| Q13 | I Ratti | (a) i «Ratti del Deserto» del 10 dicembre: scienziati in enclavi, armi a energia; i recuperatori con marmaglia e cani dei dati passano ai margini dell'Orda; (b) restano i «Ratti di Ferro» recuperatori dei dati | **(a)**: è l'idea più recente, e le armi a energia sono già nel gioco |
| Q14 | Quali fazioni mostrare per prime | (a) Popoli Liberi e Mercanti, poi Disertori, poi Culto e Ratti; (b) tutte insieme | **(a)**: danno subito «borgo sotto attacco» e «scorta alla carovana»; i Disertori costano poco perché i modelli ci sono |
| Q15 | Il posto radio preso senza distruggerlo | **Deciso il 2026-12-21: «Sì, due premi».** È una scelta: distrutto zittisce il generale e ritarda le ondate della tappa dopo; preso intatto scopre le strutture e gli obiettivi nascosti della tappa e un'operazione sulla carta, ma il generale continua a parlare (§4.1, costruito nel passo G5a; gli obiettivi nascosti con G5b, l'operazione con G6) | — |
| Q16 | I casi di confine delle ondate che non pagano (§4.3) | (a) la tabella del §4.3: il segno segue l'uomo per tutta la tappa; le strutture pagano sempre; il capo della caccia al carro non dà bottino ma la sua morte ferma la caccia; le ondate dell'ultima resistenza pagano come oggi; (b) altro | **(a)** |
| Q17 | Quanti assedi avvia l'Orda | **Deciso il 2026-12-21: «Con la taratura G7».** Per ora il numero non si tocca (233 assedi avviati su 200 campagne simulate, più di uno a campagna, due su tre riescono se nessuno li ferma, §3.2); si tara nel passo G7 insieme alla pressione di fine campagna e alle pattuglie dei settori rinforzati | — |

---

## 9. Piano di build (dopo l'approvazione)

| Passo | Che cosa | Modello e impegno |
|---|---|---|
| G0 | La sonda nel banco come scenario «tappa», con gli obiettivi del §7 (oggi rossi) | Sonnet 5.5, medio |
| G1 | Bande piccole con specialisti e ruoli, composizione di campi, ondate e pattuglie, posti di sosta, ogni campo un luogo, luoghi di città; il geniere dell'Orda come unità, con il modello provvisorio; le due verifiche del §1.2 | Opus 5.5, alto |
| G2 | Il quadro, l'allerta, il bilancio delle forze, i gruppi, i compiti dati per ruolo, «Appoggia»; il generale può cambiare ogni compito | Opus 5.5, alto |
| G2b, mina e sbarramento (fatto) | La banda di genieri posa mine sulla strada maestra in quiete; dall'allarme sbarra la strada avanti al giocatore con due ricci; il geniere in ginocchio lavora coperto dalla banda; la terra smossa vista dal carro lento (§2.9) | — |
| G2b, strettoie, crisi, radio e segno (fatto) | Mine e sbarramento sulla prima strettoia (ponte, guado) a portata; in crisi all'accesso dell'ultima struttura; gli ordini dei genieri intercettati dalla radio; la mina segnata se un nostro vede il geniere al lavoro (§2.9) | — |
| G2b, nido, carica sui ripari e ponte (fatto) | Il nido di sacchi in quiete al posto della banda; dal livello 3 la carica 2 m prima dei nostri al riparo, con l'avviso alla radio; in crisi il ponte della via del giocatore cablato, che salta con i nostri entro 80 m e mai con il carro sopra (§2.9) | — |
| M | Il modello del geniere dell'Orda, dalla sessione Modelli (Studio, Meshy come base, Blender a mano, Mixamo); non blocca G1-G2b | — |
| G3 | Attacco coordinato, ripiegamento sulle strutture, resa, pausa, stallo, caccia senza preda; servono una posa «mani alzate» e il segno bianco | Opus 5.5, alto |
| G4a (fatto) | Livelli su otto colonne, attacchi insieme per livello, ondate comandate che battute senza rifugio escono dal bordo; chi è mandato e non si muove torna al suo compito | — |
| G4b (fatto) | Intercettazioni del piano; le ondate non pagano (§4.3: il segno alla nascita, rottami, relitti, esperienza, incarichi, banco), il loro segno e la frase alla prima che entra; aggiornare `design/regolamento.md` §9.11 | Sonnet 5.5, alto |
| G5a (fatto) | Deposito e posto radio come strutture: presi interi o distrutti, con due premi diversi (§4.1, Q15); un deposito in ogni cortile-deposito della mappa; il ritardo delle ondate nella tappa dopo | — |
| G5c (fatto) | La base (FOB) sul lotto dell'avamposto: muro, due torri, palo della radio, deposito; tre bande e un mezzo, il posto radio e la riserva lì; i suoi premi (§4.1); il contrattacco dal livello 4 (§2.7) | — |
| G5d (fatto) | La prigione: gabbia accanto al campo dell'avamposto o nella base, prigionieri visibili, aperta come si prende un deposito, portati via dopo 90 s di allarme; reclute e specialista (§4.1) | — |
| G5b (fatto) | Obiettivi sbloccabili: i tre stati, i sette modi di sbloccarli, la lista sotto la minimappa, la zona con il «?» e il rombo sulla mappa (§4.2) | — |
| G6 (fatto) | L'ossatura delle operazioni: la lista nel salvataggio, la pressione che muove orologio, ondate e tetto, i segni sulla carta; il tipo «Assedio a un insediamento» è nella lista ma non parte finché non ci sono le fazioni (§3.2) | — |
| G6b (fatto) | Le operazioni senza obiettivo nuovo nella tappa: rinforzo del fronte (più pattuglie finché il settore non è giocato o superato), caccia al carro (capo con nome nella prima ondata, cacciatori 120 s prima, finita quando il capo muore) (§3.2) | — |
| G6c, ponte radio (fatto) | Il ponte radio: i settori accanto con i cacciatori 60 s prima, l'antenna alta e il posto radio «PONTE RADIO» nella tappa, abbattuto o preso dà 120 s di ritardo per due tappe; zittito dall'accordo dei Ratti; pulsante nel menu Sviluppo: mappe (§3.2) | — |
| G6c, cantiere (fatto) | L'avamposto: in costruzione il cantiere nella tappa con i suoi genieri, fermato (genieri morti o campo caduto) lascia il fronte indietro di una mossa; finito è una base, con un livello e un campo in più sul settore e su quelli accanto; pulsante nel menu Sviluppo: mappe (§3.2) | — |
| G6c, convoglio di prigionieri (fatto) | Il camion blindato con due moto parte dall'uscita lungo la strada; preso libera due reclute (uno specialista se la scorta è presa di sorpresa), distrutto ferma il convoglio senza liberare nessuno, passato esce dalla mappa; sulla carta va un settore indietro a ogni mossa (§3.2) | — |
| G6c, convoglio di rifornimenti (fatto) | Lo stesso camion sulla strada; riuscito, il 20% di razzi in più nelle ondate delle due tappe dopo; preso, il carico dei Mercanti reso agli amici per il riscatto o tenuto (rottami, colpi, reputazione −10); distrutto, brucia (§3.2) | — |
| G7 | Taratura sul banco, poi la prova del direttore. Da tarare: la pressione troppo alta a fine campagna (§3.2), le tredici pattuglie di un settore rinforzato di livello 3, quanti assedi avvia l'Orda (Q17), e per ultimi C1, C3 e U4 del banco | Sonnet 5.5, medio |
| G6d (fatto) | L'«Assedio a un insediamento» sulla tappa: due bande e un mezzo attaccano il borgo, la milizia lo difende; rotto con i nostri lì lo salva, la milizia a terra lo dà all'Orda subito; e il pedaggio dei Mercanti sulle pattuglie della strada grande (§3.2) | — |
| F | **Le fazioni, in una sessione a parte:** prima `design/fazioni.md` con il direttore, poi le tavole e i modelli, poi il build una fazione alla volta | design: Opus 5.5, alto; tavole e prompt: Sonnet 5.5, medio; build: Opus 5.5, alto per la prima fazione, Sonnet 5.5, alto per le altre |

G1-G4 non dipendono da G5-G6c: si possono giocare e giudicare prima. G6b non aspetta modelli; G6c sì, e il convoglio è
l'unica cosa del tutto nuova: un obiettivo che si muove.

Le fazioni non stanno in questo piano: sono un lavoro grande quanto il generale. Il loro design può partire subito, in
parallelo, perché non tocca codice; il build viene dopo G1-G4, quando il generale sa usare gruppi e obiettivi. I ganci
del §5.4 (obiettivi di fazione, assedio, accordi) entrano con G5b e G6.
