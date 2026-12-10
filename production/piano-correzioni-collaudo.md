# Piano: correggere ciò che il collaudo ha trovato

2026-12-10. Nasce dal collaudo della sandbox (`production/qa/collaudo-sandbox-2026-12-10.md`) e da tre richieste del direttore:

- «Voglio che prima elabori un piano per risolvere le incoerenze e i problemi, dettagliato e completo, facile da capire per me»;
- «Aggiungi anche un piano per un sistema coerente ed espandibile per la gestione di colpi, calibri, proiettili, danni, esplosioni, e anche per la coassiale»;
- «La demolizione degli edifici dovrebbe trattarli come edifici, non come blocchi di voxel casuali»;
- «Aggiungo un limite agli edifici; imponi massimo 5 piani fuori terra, con i grattacieli "tagliati" dalla guerra atomica; in questo modo la mappa é più leggibile, il numero di voxel viene ridotto e i calcoli sono più semplici».

Il piano ha tre parti:

- **A.** Gli edifici costruiti come edifici e demoliti come edifici.
- **B.** Un solo sistema per tutto ciò che si spara, coassiale compresa.
- **C.** Le correzioni più piccole: morti in aria, nebbia, Orda, carro sui tetti, radio.

In fondo ci sono l'ordine dei lavori e le **decisioni che spettano a te**.

---

## In breve

| Problema visto nel collaudo | Perché succede (verificato nel codice) | Dove si risolve |
|---|---|---|
| I 12 piani crollano interi al primo colpo; gli edifici bassi non crollano mai | Nessun edificio ha una struttura. I muri non sono dimensionati per l'altezza: i 12 piani sono **già sovraccarichi da intatti** (carico/portata circa 1,15-1,2), così il primo controllo li fa cadere qualunque cosa li abbia colpiti. Gli edifici bassi sono al 10-50% e i buchi a quote diverse non si sommano mai | A0 (massimo 5 piani, grattacieli tagliati), poi A |
| Macerie a piramide a gradini | La regola che versa le macerie sposta ogni voxel solo verso un vicino più basso in croce: pendenza fissa a 45°, gradini da 25 cm, nessuna diagonale né casualità. I mucchi partono da una griglia di punti ogni 4 m: coni sovrapposti, cioè creste a dente di sega | A |
| Il proiettile del cannone attraversa l'uomo; l'AP non uccide mai un fante | **I proiettili non possono colpire gli uomini**: si fermano solo su voxel, alberi e mezzi. Dopo il punto mirato frenano e cadono ("overfly"), e scoppiano 2-3 m dietro | B |
| Coassiale: spara sul più vicino alla linea, attraversa i muri, si ferma a 46 m in aria | Non è un'arma che spara proiettili: è un tiro di dado su un bersaglio scelto. Lo stesso vale per i fucili della fanteria. Solo le raffiche dell'Orda volano davvero | B |
| Morti per esplosione e relitti sospesi | Alla morte l'altezza del corpo (e del relitto) si congela. Il cratere scavato subito dopo gli toglie il terreno da sotto | C1 |
| Mezzi e edifici visibili sul nero della nebbia; buchi neri sui tetti | I mezzi dell'Orda non leggono mai la nebbia. Un edificio diventa tutto visibile se ne è stata vista una sola cella. I tetti piatti oltre il parapetto non risultano mai "visti" | C2 |
| Mezzi dell'Orda fermi finché il carro non è a 38 m; r_spg su un punto vecchio | I mezzi senza banda non sentono gli spari: si svegliano solo vedendo il carro entro 38 m o venendo colpiti. L'allarme non scade mai | C3 |
| Carro sui tetti e sulle macerie | La ricerca del punto guarda solo che la superficie sia piana, non che sia terreno | C4 |
| "Coassiale surriscaldata!" ripetuta | Un ciclo di calore dura più dei 4 s tra un avviso e l'altro, e la radio non raggruppa i messaggi uguali | C5 |

---

# Parte A — Edifici come edifici

## A.1 Come sono fatti oggi

Il generatore (`world/house.rs`) **posa voxel** e basta:

- muri perimetrali di mattoni, intonaco, cemento o lamiera, spessi 50 cm, con finestre e architravi;
- un solaio di cemento da 50 cm pieno su tutta l'impronta a ogni piano;
- un tetto piano o a falde;
- **nessun muro interno, nessun tramezzo, nessun pilastro** negli edifici delle mappe disegnate. Il telaio in cemento armato esiste nel codice, ma le mappe disegnate non lo usano mai.

Del risultato il gioco ricorda soltanto il **box** dell'edificio e le **quote dei solai**. Quando un colpo toglie dei voxel, la statica ripassa i voxel e **riscopre** cosa poggia su cosa, cercando lo strato più debole di ogni piano. Non sa cos'è un muro portante, un tramezzo o un solaio: vede solo voxel "costruiti" appoggiati ad altri voxel.

Da qui vengono le incoerenze:

1. **Nessun dimensionamento.**
   - Un muro di 50 cm regge un edificio di 3 piani con margine e uno di 12 no.
   - I 12 piani nascono già oltre il limite (carico/portata circa 1,15-1,2). Nessuno li controlla finché un colpo non li "sveglia", e allora vanno giù tutti.
2. **I buchi non si sommano.**
   - Un piano cede solo se il suo strato più debole perde quasi tutto (50-90% del perimetro alla stessa quota).
   - Venticinque buchi a quote diverse lasciano un colabrodo in piedi.
   - Gli edifici di un piano non possono cedere affatto, perché il controllo richiede almeno un piano sopra.
3. **Il muro "appeso".** Un pezzo di muro sopra un buco resta appeso al solaio per sempre: la regola lo considera sorretto da sopra.
4. **Il crollo è tutto o niente.** Quando un piano cede, tutti quelli sopra cadono come un blocco unico e schiacciano quelli sotto fino a terra. Non esiste un crollo di un angolo o di una campata.
5. **Le macerie sono versate con una regola a 45° in croce**, da una griglia di punti: ne escono le piramidi a gradini.

## A.2 La proposta: ogni edificio è un insieme di elementi

Il generatore, mentre posa i voxel, scrive anche **la distinta dell'edificio**, cioè gli elementi costruttivi con i loro rapporti di appoggio. È lo schema che hai chiesto:

| Elemento | Cosa fa | Esempi |
|---|---|---|
| **Fondazione** | sta nel terreno, non cede mai; è la base di tutto | platea o cordolo sotto i muri e i pilastri |
| **Struttura verticale portante** | porta i carichi a terra | muri portanti (muratura), pilastri (telaio in c.a. o acciaio) |
| **Orizzontamenti** | portano i carichi del piano e li danno alla struttura verticale | solai divisi in **campi** tra appoggio e appoggio, travi, cordoli |
| **Tamponamenti** | chiudono il telaio, **non portano** | la muratura fra i pilastri di un edificio a telaio, la lamiera di un capannone |
| **Tramezzi** | dividono le stanze, **non portano** | pareti interne sottili (nuove: oggi non esistono) |
| **Copertura** | tetto piano o a falde, con la sua orditura | travetti e tavolato, capriate d'acciaio |
| **Scale e vani** | collegano i piani; sono un nucleo rigido | il vano scala in c.a. di un edificio a telaio |

Ogni elemento ha:
- il tipo;
- il materiale;
- i voxel che occupa (un box o pochi box);
- **su cosa appoggia**;
- **il carico che porta**, calcolato una volta alla generazione scendendo dal tetto alla fondazione: peso proprio più quanto gli scarica sopra, ripartito per aree d'influenza.

Ogni voxel sa a quale elemento appartiene. Basta una griglia per edificio: non serve memoria per voxel.

**Il generatore dimensiona.** Ogni elemento portante nasce con la portata pari a circa **2 volte il carico** (`margine`, un numero solo). Così un edificio di 5 piani ha muri più spessi o pilastri più fitti di uno di 2, come nella realtà, e da intatto non è mai al limite.

### Il limite: 5 piani fuori terra

Decisione del direttore, 2026-12-10. **Nessun edificio supera 5 piani fuori terra**: circa 15-17 m più il tetto o il parapetto.

Un edificio che nei dati (OSM o mappa disegnata) ne ha di più è un **grattacielo tagliato dalla guerra atomica**. Si costruisce solo fino al quinto piano, e il quinto è il moncone:

- **la cima è spezzata e irregolare**: il solaio del quinto piano è rotto e in parte crollato, i pilastri e i ferri sporgono di 1-3 m a altezze diverse, i tamponamenti sono strappati in alto;
- **è bruciato e annerito** verso la cima, come le rovine di oggi (`RuinEvent::Fire`), e si legge subito come diverso dagli edifici bassi intatti;
- **ai piedi c'è un campo di macerie** della parte che è caduta: blocchi di c.a. e lastre intorno all'impronta, dal lato dello scoppio, con la stessa regola del cumulo di A.4;
- **è sempre a telaio in c.a.**: un vero grattacielo lo era, e il moncone si demolisce tagliando i pilastri, come gli altri edifici a telaio.

Cosa se ne guadagna:
- **Mappa più leggibile**: niente torri che coprono strade e unità alla vista isometrica.
- **Meno voxel**: un 12 piani da 16×18 m ne contava circa 150.000; a 5 piani al massimo sono meno della metà.
- **Calcoli più semplici**: al più 5 livelli di elementi da propagare, e crolli a catena brevi.
- **L'altezza del mondo non cambia di molto**: resta 64 m. Il rilievo arriva a 37 m, e un 5 piani in cima a una collina tocca circa 56 m. Il risparmio vero è nei voxel degli edifici, e l'altezza del mondo non costa memoria dove è aria.

### Le tipologie

Il `kind` della mappa sceglie la tipologia, non solo il colore del muro:

| Tipologia | Da quali `kind` | Struttura | Come si demolisce |
|---|---|---|---|
| **Muratura** | house, residential, church, "yes" fino a 4 piani | muri portanti perimetrali **e uno o due muri di spina interni**, solai in campi da muro a muro | si buca il muro; quando un tratto di muro portante cede, cade **la campata di solaio** che vi appoggiava, e sopra ciò che vi stava |
| **Telaio in c.a.** | apartments, office, hospital, school, commercial, ogni edificio di 5 piani e ogni grattacielo tagliato | pilastri ogni 4-5 m, travi, solai, tamponamenti non portanti, vano scala | i tamponamenti si sfondano senza crolli; per far cadere qualcosa bisogna **tagliare i pilastri**; un pilastro perso fa cedere i campi intorno, due o tre allineati fanno cedere una fascia |
| **Acciaio e lamiera** | warehouse, industrial, hangar, barn, shed | portali d'acciaio, lamiera di tamponamento e copertura | la lamiera si strappa a ogni colpo; il portale si piega quando ne cedono le colonne, e la copertura cala da quel lato |
| **Legno** (nuovo) | cabin, hut, shack, barn di legno, ricoveri | pali o pareti di tronchi, solaio e tetto di tavole | si sfonda e brucia facilmente; tre o quattro colpi la riducono a tavole |

Il legno si aggiunge come materiale di muro (`Wall::Wood`) e come tipologia. È l'unico modo di provare la demolizione del legno che chiedevi.

## A.3 Come si danneggia e come cede

1. **Il colpo toglie voxel**, come oggi, col modello di carica: il foro dipende da kg di esplosivo e materiale.
2. **Ogni elemento colpito ricalcola la sua sezione resistente**: la parte che resta nella sua sezione più stretta. Per un muro è la lunghezza netta nella fascia più bucata; per un pilastro, l'area residua; per un campo di solaio, le strisce che toccano ancora gli appoggi.
3. **Cede quando la portata residua scende sotto il carico che porta.**
   - Muro: portata = sezione residua × resistenza del materiale. Con il margine 2 deve perdere circa metà della sezione in una fascia. I buchi vicini nella stessa fascia si sommano, quelli lontani no, come in un muro vero.
   - Tamponamenti, tramezzi e lamiera **non portano**: si bucano e basta. Quando ne resta meno di un terzo, il resto cade a pezzi.
   - Campo di solaio: cede se perde un appoggio e la luce libera supera quella che il materiale regge (sbalzo 1,5 m per mattoni e intonaco, 3 m per il c.a.), oppure se ci cade sopra un peso maggiore della sua portata.
4. **Il cedimento si propaga lungo la distinta.** Un elemento che cede toglie l'appoggio a ciò che portava. Quegli elementi si ricontrollano, e la catena va avanti finché tutto ciò che resta è appoggiato. Questo dà **crolli parziali proporzionati**: un angolo, una campata, una fascia di piani, oppure tutto, se si tagliano tutti gli appoggi o il crollo innesca il "pancake" (sotto).
5. **L'impatto di ciò che cade.** Un solaio che cade su quello sotto gli dà un carico d'urto (peso × fattore dinamico, 2 come oggi). Se il solaio sotto non lo regge, cede anche lui. È il crollo a catena dei grattacieli, che però parte solo da un danno serio, non da un colpo qualsiasi.
6. **Il muro appeso non esiste più.** Ciò che sta sopra un buco è un pezzo dello stesso elemento: si regge se l'elemento ha abbastanza sezione ai lati (effetto arco o architrave, entro la luce del materiale), altrimenti cade.

Tutto questo è un calcolo su poche decine o centinaia di elementi per edificio, non su centinaia di migliaia di voxel. È più leggero di oggi e soprattutto **leggibile**: si potrà vedere, con un tasto di debug, ogni elemento colorato per quanto è vicino al cedimento.

## A.4 Come cade e cosa lascia

- **Pezzi che cadono.** Cadono gli elementi o i loro tronconi: un pannello di muro, un campo di solaio, un pilastro, un tratto di copertura. Non cadono più blocchi spessi un piano intero.
- **All'arrivo si rompono per materiale:**
  - mattoni e intonaco in cocci piccoli;
  - c.a. in lastre e blocchi, con i ferri che sporgono (il codice li ha già per le rovine);
  - lamiera in fogli piegati;
  - legno in tavole e travi.
- **Il cumulo.** Il volume caduto × 1,4 (rigonfiamento delle macerie, il numero c'è già) si distribuisce sull'impronta e intorno, con un **angolo di riposo per materiale**: cocci circa 35°, blocchi di c.a. circa 40° ma irregolari, tavole basse e sparse. La regola di versamento guarda anche le diagonali, aggiunge una piccola casualità e parte dal punto dove ogni pezzo è arrivato, non da una griglia. Un edificio di 3 piani crollato del tutto lascia un cumulo di circa un metro e mezzo, uno di 5 piani di circa 2-3 m, irregolare.

## A.5 Bersagli di taratura (da approvare, poi diventano test)

Col 105 FRAG, carro fermo a 30 m:

| Edificio | Bersaglio proposto |
|---|---|
| Casa in muratura di 2 piani | 4-6 colpi sullo stesso angolo fanno cadere quell'angolo; 12-18 colpi ben distribuiti la riducono a cumulo |
| Chiesa in muratura di 3 piani | 8-10 colpi per aprire una campata; 25-35 per il crollo |
| Edificio a telaio di 5 piani | i colpi sui tamponamenti non fanno crollare nulla; 2-3 colpi su un pilastro lo tagliano; 3 pilastri allineati fanno cedere una fascia |
| Grattacielo tagliato (moncone di 5 piani a telaio) | **nessun crollo per un colpo solo**; il moncone in cima perde pezzi a ogni colpo; 8-12 colpi mirati ai pilastri del piano terra da un lato lo fanno cedere da quel lato, poi il crollo a catena |
| Capannone in acciaio e lamiera | la lamiera si strappa a ogni colpo; 4-6 colpi su una colonna abbassano la copertura da quel lato |
| Baracca di legno | 2-4 colpi |

Il giocatore automatico (`RUSTLINE_SANDBOX_QA_SCENARIO=demolizione`) diventa il test di questi bersagli. Ogni edificio della mappa sandbox ne ha uno, e ci si aggiungono un grattacielo tagliato e una baracca di legno.

## A.6 Passi della parte A

Ogni passo si chiude con test verdi, una prova in gioco con foto e un commit.

| Passo | Contenuto | Fatto quando |
|---|---|---|
| **A0. Limite di 5 piani** | Nessun edificio oltre 5 piani fuori terra; quelli più alti nei dati diventano grattacieli tagliati: moncone a telaio, cima spezzata e bruciata, campo di macerie ai piedi. Si può fare subito, prima della distinta, perché toglie da sola i crolli interi dei 12 piani | la torre e l'ufficio a 12 piani della prova escono come monconi di 5; nessun edificio della mappa supera il quinto piano |
| **A1. Distinta** | Il generatore scrive gli elementi e i loro appoggi accanto ai voxel. Muratura con muri di spina; telaio con pilastri, travi e tamponamenti; tipologia dal `kind`. Il comportamento non cambia ancora | ogni edificio della sandbox ha la sua distinta; un tasto di debug colora gli elementi per tipo |
| **A2. Dimensionamento** | Carichi dall'alto in basso; muri e pilastri dimensionati col margine 2 | nessun edificio intatto oltre il 50% della portata |
| **A3. Danno sugli elementi** | Sezione residua per elemento; cedimento quando la portata scende sotto il carico; propagazione lungo la distinta; carico d'urto | i bersagli di A.5 nei test del motore del crollo |
| **A4. Pezzi e macerie** | Cadono gli elementi; si rompono per materiale; nuova regola del cumulo con angolo di riposo | il cumulo di un 12 piani è irregolare e basso; nessun dente di sega |
| **A5. Legno** | Materiale, tipologia, una baracca nella sandbox | si demolisce in 2-4 colpi e brucia |
| **A6. Taratura** | Il giocatore automatico demolisce tutto e confronta coi bersagli | tutti i bersagli rispettati, foto prima, durante e dopo |

Il lavoro del crollo progressivo (`design/collapse-progressive.md`) non si butta: ne restano il fattore dinamico, il blocco che cade e il carico d'urto. Cambia la base: elementi invece di strati di voxel.

---

# Parte B — Un solo sistema per tutto ciò che si spara

## B.1 Oggi: tre mondi separati

| Cosa | Come funziona oggi | Problema |
|---|---|---|
| Proiettili dei cannoni del carro | volano, si fermano su voxel e mezzi | **non colpiscono gli uomini**; dopo il punto mirato frenano e cadono |
| Coassiale, fucili e mitragliatrici della fanteria | **tiro di dado**: si sceglie un bersaglio, si tira la probabilità, si disegna il tracciante fino a lui o a ±1,5 m | non esistono proiettili: niente muri, niente dispersione, gittata che taglia il tracciante in aria |
| Raffiche dell'Orda | volano a piccoli passi con la gravità, si fermano su voxel, carro e mezzi, colpiscono i nostri uomini entro 0,74 m | è l'unico modello vero, ma solo per loro |

Il modello di carica (passo C2 di `piano-armi.md`) è già unico per le esplosioni. Il resto no.

## B.2 La catena unica

Ogni sparo, di qualunque arma e di chiunque, passa per gli stessi sei anelli. Ognuno legge i suoi numeri dai file di dati.

1. **Arma** (`weapons.toml`): chi spara, cosa e come.
   - Classe: cannone, mitragliatrice, fucile, lanciagranate, mortaio o obice, razzo.
   - Calibro (mm), velocità alla bocca, cadenza o raffica, **dispersione** (un cono in milliradianti, che cresce in movimento e col calore), **gittata utile** (oltre cala la precisione) e **gittata massima** (oltre il colpo cade), Colpi ammessi.
   - Montaggio: torretta, coassiale, casamatta, a mano.
2. **Colpo** (`rounds.toml`, come oggi): massa dal calibro, penetrazione (cinetica, chimica o nessuna), `fill` e `frag` del modello di carica, **spoletta** (a impatto, a ritardo per sfondare un muro e scoppiare dentro, di prossimità, nessuna) ed effetti come il fuoco.
3. **Volo**, uno solo per tutti: retta più gravità, a piccoli passi.
   - Il colpo si ferma sul **primo** ostacolo: voxel, uomo (una sagoma a capsula), mezzo, oggetto, albero.
   - Niente frenata dopo il punto mirato: prosegue finché tocca qualcosa o arriva alla gittata massima.
   - La dispersione si applica alla partenza, come angolo.
   - Le pallottole sono lo stesso volo, solo più veloce: si risolve in un passo con un raggio, e il tracciante si disegna per dove è passata davvero.
4. **Impatto**: cosa ha toccato.
   - **Uomo**: danno cinetico dell'arma (una pallottola ferisce, un proiettile di cannone uccide), poi la spoletta.
   - **Mezzo**: il modello delle piastre (passo B): perfora, graffia o rimbalza.
   - **Voxel**: la penetrazione contro i mm del materiale. L'AP scava il tunnel, la spoletta a ritardo scoppia dentro.
5. **Effetto**: il modello di carica, invariato. Foro e cratere da kg ed esplosivo, portata sugli uomini, onda d'urto sui mezzi, schegge, fuoco.
6. **Danno**: sugli uomini (pv, soppressione), sui mezzi (pv e moduli), **sugli edifici attraverso i loro elementi** (parte A), sugli oggetti.

**Aggiungere un'arma** significa una riga in `weapons.toml` e la scelta dei Colpi.
**Un potenziamento** cambia un numero con un senso:
- canna lunga: velocità +15%, dispersione −20%;
- stabilizzatore: dispersione in movimento ×0,5;
- testata migliore: `fill` ×1,2;
- nastro più lungo: raffica +50%.

Le regole sono fissate dai test: FRAG > HEAT > AP sui muri, calibro più grande fa di più, il muro ferma la pallottola, il colpo si ferma sul primo bersaglio, l'AP del 105 sfonda il primo bersaglio a metà danno.

## B.3 La coassiale, rifatta

La coassiale diventa una mitragliatrice vera, 7,62 mm, che usa la catena unica:

- **Spara dalla torretta**, dalla sua bocca accanto al cannone, non dal centro dello scafo.
- **Ogni pallottola vola**: si ferma sul primo muro, uomo o mezzo che incontra. Contro un muro fa scintille e polvere. Non attraversa più gli edifici.
- **Dispersione**: un cono che si allarga col calore e in movimento. A 30 m le pallottole cadono in un cerchio di circa 1 m, a 100 m di circa 3 m.
- **Gittata leggibile**: nessun taglio a mezz'aria. Oltre la gittata utile la dispersione cresce e il danno cala. Il cursore cambia colore quando il punto è oltre la gittata utile, e un cerchio la mostra mentre si tiene il tasto destro.
- **Dove punta**: vedi la decisione D2.
- **Il calore** resta. La radio dice "surriscaldata" una volta per ciclo e i messaggi uguali si raggruppano.

## B.4 Le altre armi sulla stessa catena

Per gradi, ognuno col suo test:

1. **Cannoni del carro**: niente frenata; il proiettile colpisce gli uomini; la spoletta a ritardo per l'AP che sfonda i muri.
2. **Coassiale** (B.3).
3. **Fanteria, nostra e dei predoni**: fucili, mitragliatrici e cecchini sparano pallottole vere. **I muri riparano davvero**, perché le pallottole si fermano sui voxel. La probabilità di colpire non è più un tiro di dado ma dispersione, distanza e sagoma esposta.
4. **Orda**: le raffiche passano al volo comune; i colpi dei suoi cannoni colpiscono anche i nostri uomini e gli edifici come quelli del carro.
5. **Tiro curvo, razzi, armi speciali** (passi E-H di `piano-armi.md`): entrano come righe di dati con la loro classe di volo (parabola alta, razzo che accelera, guida).

## B.5 Passi della parte B

| Passo | Contenuto | Fatto quando |
|---|---|---|
| **B1. Volo comune** | Un solo modulo di volo (voxel, uomini, mezzi, oggetti); i cannoni del carro ci passano; via la frenata | un AP mirato al petto colpisce l'uomo; un colpo corto oltre il bersaglio prosegue |
| **B2. Dati delle armi** | `weapons.toml` con classe, velocità, dispersione, gittate, montaggio; `rounds.toml` con la spoletta | ogni arma del carro legge i suoi numeri; un'arma nuova si aggiunge senza codice |
| **B3. Coassiale** | B.3 per intero | dietro un muro la coassiale non colpisce; a 100 m sparge circa 3 m; il cursore mostra la gittata |
| **B4. Fanteria** | Le armi leggere su pallottole vere | un predone al riparo di un muro sopravvive al fuoco frontale |
| **B5. Orda** | Raffiche e cannoni dell'Orda sulla catena | i colpi dell'Orda colpiscono uomini ed edifici come i nostri |
| **B6. Armi base (ex passo D)** | 25 mm a raffica di 3, 75 mm con ricarica breve dopo un colpo a segno, 105 mm con l'AP che sfonda | i tre scafi sparano la loro arma col foglio |

---

# Parte C — Le correzioni più piccole

### C1. Morti e relitti in aria
- I caduti continuano a seguire il terreno: a ogni passo la loro altezza si rilegge e, se il terreno sotto è sceso (cratere, solaio crollato), **cadono** con la gravità.
- Lo stesso per i relitti, compreso quello del deposito, che oggi esplode dopo che la sua altezza si è congelata.
- Un uomo su un solaio che crolla cade col solaio (parte A).

### C2. Nebbia di guerra
- I mezzi dell'Orda e le loro sagome in trasparenza si nascondono dove la nebbia non mostra (come si fa già per i predoni a piedi). Nelle zone ricordate si vede solo il relitto.
- Un edificio si mostra **per le celle viste**, non tutto intero da una cella sola. Oppure, se preferisci la leggibilità, si scopre anche il terreno intorno all'edificio visto: vedi D6.
- **Buchi neri sui tetti**: il tetto prende lo stato dei muri che lo chiudono, per ogni edificio e non solo per quelli registrati come zona di crollo. Con la distinta (A1) ogni edificio sa qual è il suo tetto.

### C3. Orda e predoni attivi
- I mezzi **sentono gli spari** come le bande (cannone fino a 90 m, motore fino a 35 m), e un mezzo che sente si muove verso il rumore o si mette in posizione.
- L'**allarme scade**: dopo N secondi senza nuove notizie il mezzo torna a cercare. L'obice smette di sparare su un punto dove nessuno è stato visto e si sposta per riprendere la vista.
- Nella sandbox, a nemici attivi, i mezzi ricevono un percorso di pattuglia.
- **I predoni** si spingono oltre il guinzaglio di 40 m quando hanno un bersaglio, e le armi corte (fucile 21 m, mitragliatrice 25 m) tornano a gittate sensate con la parte B. Che il fucile faccia 1 pv al carro è giusto: contro il carro contano lanciarazzi e cariche. Va rivisto il loro "coraggio": vedi D5.

### C4. Il carro non va su tetti e macerie
Il punto dove rimettere il carro deve stare sul **terreno**, non su un edificio o un cumulo: si confronta con la quota del terreno nudo e con la sagoma dello scafo (`fits`). Vale per F7, per il cambio scafo e per l'inizio di una missione.

### C5. Radio e HUD
- I messaggi uguali in fila si raggruppano ("Coassiale surriscaldata! ×3").
- HEAT non compare più come «HE» nella barra.

---

## Ordine dei lavori proposto

1. **C1, C4, C5 e A0**: piccoli e subito visibili (morti a terra, carro a terra, radio pulita, nessun edificio oltre 5 piani con i grattacieli tagliati). Circa una giornata.
2. **B1**: il volo comune per i cannoni, senza frenata, con gli uomini colpibili. È la base di tutto il resto della parte B.
3. **B3**: la coassiale vera, il difetto che il giocatore nota per primo.
4. **A1 → A2 → A3 → A4**: gli edifici come edifici. È il lavoro più grande; ogni passo si vede col tasto di debug e col giocatore automatico.
5. **C2, C3**: nebbia e Orda.
6. **B2, B4, B5, B6, A5, A6**: dati delle armi, fanteria e Orda sulla catena, armi base, legno, taratura finale.

---

## Decisioni per te

Una alla volta; per ciascuna c'è la mia proposta.

| # | Domanda | Proposta |
|---|---|---|
| **D1** | **Velocità dei proiettili.** Il foglio dice 750-900 m/s: a quella velocità non si vedono. Oggi volano a 70 m/s | Velocità di gioco: cannoni 180-250 m/s, pallottole 400 m/s, con una scia luminosa che resta visibile un attimo. Il colpo arriva quasi subito ma si vede partire e arrivare |
| **D2** | **Dove spara la coassiale.** (a) Coassiale vera: spara dove punta il cannone, quindi segue la torretta e il suo ritardo. (b) Libera: spara al cursore, dalla torretta | (a): è realistica e rende la torretta una scelta tattica; il cursore mostra dove andranno le pallottole |
| **D3** | **Tipologie.** Edifici di 5 piani e grattacieli tagliati a telaio in c.a.; muratura fino a 4; capannoni in acciaio; legno nuovo. Il limite di 5 piani è già deciso | Sì, come in tabella A.2 |
| **D4** | **Quanti colpi per demolire**: i bersagli della tabella A.5 | Approvarli o correggerli |
| **D5** | **Aggressività dei predoni attivi** quando hanno un bersaglio: tenere la posizione o avanzare fino alla loro gittata | Avanzare a sbalzi da riparo a riparo fino alla gittata, tranne cecchini e mortai |
| **D6** | **Nebbia ed edifici**: mostrare solo le parti viste, oppure l'edificio intero più il terreno intorno | Solo le parti viste: la nebbia resta coerente |
