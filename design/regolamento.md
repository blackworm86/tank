# RUSTLINE COMMANDER — Regolamento

## stato del gioco al 17 dicembre 2026

*Questo regolamento descrive ciò che il gioco fa oggi, non il progetto desiderato. Dove il progetto dice altro, il caso lo dichiara con [SOLO DOC]. Dove un numero è un valore di partenza ereditato o mai giocato, il caso lo dichiara con [DA TARARE]. Ogni caso porta il suo stato. Le sezioni A–E in fondo elencano ciò che manca, ciò che va tarato, ciò che esiste solo nella prova delle mappe, le contraddizioni tra documenti e gioco, e le fonti.*

*Documento di design pensato per essere letto da persone. Nessun codice lo importa. Nessun altro file raccoglie le regole in un unico posto.*

---

### LEGENDA

| Tag | Significato |
|---|---|
| **[IN GIOCO]** | Presente oggi nella campagna, usato dalla corsa. |
| **[SOLO SVILUPPO]** | Costruito, ma visibile solo nella prova mappe (menu «Sviluppo: mappe»), non nella campagna. |
| **[SOLO DOC]** | Progettato in un documento, non costruito. |
| **[PARZIALE]** | Costruito a metà: una parte della regola c'è, una parte manca o è diversa. |
| **[MANCA]** | Buco chiaro: la regola è attesa, ma nel gioco non c'è. |
| **[DA TARARE]** | Valore segnaposto o sbilanciato, spesso ereditato invariato dal prototipo JS. |

Convenzioni: unità in metri (m), secondi (s), punti vita (PV), rottami (moneta unica). Il **carro** è il carro comando del giocatore. Le **squadre** sono le nostre unità di fanteria. **Predoni** e **Orda** sono i nemici. Una **tappa** è uno scontro su una mappa; una **corsa** è l'intera partita.

Numerazione: sezioni 1.0–12.0; casi 1.1, 1.2 … 1.11. Gli esempi di gioco sono nei blocchi «ESEMPIO DI GIOCO»; le note di progetto sono nei blocchi «NOTA DEL DESIGNER».

---

## 1.0 INTRODUZIONE E CONCETTI

### 1.1 Il gioco in breve [IN GIOCO]

Il giocatore comanda un carro armato, che guida in prima persona con la torretta, e fino a quattro squadre di fanteria, che comanda via radio. Il carro è stato separato dal proprio esercito; deve ricongiungersi con esso attraversando una regione occupata dall'**Orda**, una forza di predoni e mezzi che avanza alle sue spalle.

La corsa si gioca su una **carta della regione** (ventiquattro nodi). Ogni nodo è una **tappa**: una mappa tridimensionale su cui si combatte in tempo reale. Tra una tappa e l'altra si torna alla carta, alla caserma e all'officina.

### 1.2 Scala [IN GIOCO]

Il mondo è misurato così:

| Grandezza | Valore | Stato |
|---|---|---|
| 1 unità di gioco | 1 metro | [IN GIOCO] |
| 1 voxel (cubetto del terreno) | 25 cm | [IN GIOCO] |
| Altezza massima del mondo | 64 m | [IN GIOCO] |
| Lato della mappa di tappa, campagna | 160, 192, 208 o 224 m (a seconda della forma); 176 m nell'ultima difesa | [IN GIOCO] |
| Lato della mappa a moduli (prova) | 288 m quadrata, o rettangolare 384–416 × 224–256 m | [SOLO SVILUPPO] |

### 1.3 Tempo [IN GIOCO]

Il combattimento è **in tempo reale**: il tempo scorre mentre il giocatore guida e comanda. Il gioco concede tre modi per fermarlo o rallentarlo:

1. **Pausa tattica** (Spazio): il tempo si ferma; il giocatore può dare ordini a squadre e mezzi, e spostare la camera.
2. **Mappa grande** (M): il tempo si ferma mentre la mappa è aperta.
3. **Radio** (F tenuto): il tempo scorre al 40% della velocità; si danno ordini senza fermare il gioco.

Il menu di pausa (Esc) ferma tutto. Le regole dettagliate sono al caso 3.5.

### 1.4 Cosa si vince e cosa si perde [IN GIOCO]

- Una tappa si **vince** raggiungendo l'uscita con il carro, a meno di 10 m dal punto d'uscita (caso 12.1).
- Una tappa si **perde** quando i PV del carro scendono a zero. Il carro è l'unico pezzo la cui perdita chiude la corsa. Squadre distrutte con il carro vivo **non** sono una sconfitta (caso 12.2).
- Una corsa si **vince** respingendo l'ultima difesa (caso 12.3). Una corsa si **perde** quando il carro muore in una tappa (caso 12.4).

### 1.5 Valori in gioco [IN GIOCO]

Le grandezze che il giocatore vede e amministra:

| Valore | Dove si vede | Caso |
|---|---|---|
| PV del carro | barra del carro e pannello STATO CARRO | 4.11 |
| PV di ogni soldato | scheda della squadra (barra) | 5.8 |
| Rottami | moneta, mostrata in officina, caserma e carta | 11.7 |
| Colpi del cannone | caselle AP, HEAT, FR, IN | 4.6 |
| Gradi ed esperienza (XP) | pallini sulla scheda, soglie 25 / 55 / 110 | 5.3 |
| Soppressione (0–100) | barra sopra l'uomo | 7.3 |
| Morale (per uomo) | sotto il simbolo (livelli) | 7.4 |
| Contatore di avvistamento | l'occhio di rilevamento sopra squadre e carro | 8.3 |
| Orologio dell'Orda | barra della tappa | 9.7 |
| Fronte dell'Orda | carta della regione | 11.2 |

---

## 2.0 COMPONENTI

### 2.1 Il carro: scafi [IN GIOCO] salvo dove indicato

Lo scafo si sceglie all'inizio della corsa e resta fisso fino alla fine. Il gioco ha tre scafi; il progetto ne prevede otto. Il primo scafo, l'APC, è sempre aperto. Il carro leggero e il carro da battaglia si sbloccano con i traguardi (caso 11.11).

| Scafo | Arma di serie | Slot sistemi avanzati | PV | Velocità avanti (calcolo) | Retromarcia (calcolo) | Virata | Posti fanteria | Sblocco |
|---|---|---|---|---|---|---|---|---|
| **APC** (trasporto) | cannoncino 25 mm | 4 | 700 | 8,4 m/s | 4,2 m/s | 66°/s | 4 | sempre aperto |
| **Leggero** | cannone 75 mm | 3 | circa 800 | 8,75 m/s | circa 4,4 m/s | 75°/s | 2 | «Oltre metà strada» (settore 4) o «Sfasciatecniche» (mai ottenibile, caso 11.11) |
| **Pesante** (carro da battaglia, MBT) | cannone 105 mm | 2 | 1400 | 6,85 m/s | circa 3,5 m/s | 60°/s | 0 | «L'Orda respinta» o «Terra bruciata» |

Gli scafi hanno anche questi valori fisici:

| Scafo | Peso dell'arma sulla velocità | Raggio dell'ingombro | Corazza fronte / fianco / retro (mm) | Corazza tetto / fondo (mm) |
|---|---|---|---|---|
| APC | 1,0 | 2,5 m | 30 / 15 / 10 | 5 / 5 |
| Leggero | 0,5 | 2,4 m | 60 / 30 / 20 | 10 / 10 |
| Pesante | 0,15 | 2,75 m | 160 / 90 / 40 | 20 / 20 |

- **Squadra di partenza**: l'APC parte con fucile, mitragliere ed esploratore [PARZIALE] (la composizione reale in campagna non è stata verificata a fondo).
- **Moduli iniziali** [IN GIOCO] (il direttore, 18 dicembre): ogni scafo inizia la corsa con dei sistemi avanzati già montati nei suoi slot, gratis. L'APC ha l'Unità medica e il Lanciafumogeni (gli restano 2 slot liberi); il leggero ha l'Iniettore NOS; il Pesante ha la Lama apripista. Sono sistemi come gli altri (caso 4.10): si smontano e restano in magazzino. Dati: `hull.<id>.start` in `data/base/upgrades.toml`.

> **NOTA DEL DESIGNER — corazza dell'APC.** L'APC ha la corazza più sottile di tutti (30 mm di fronte, la metà del leggero) pur essendo descritto come carro a corazza media. Il leggero ha il doppio della corazza dell'APC e solo il 14% di PV in più. Tutti questi valori vengono dal prototipo JS e non sono mai stati ribilanciati.

> **NOTA DEL DESIGNER — il Pesante quasi immune.** Di fronte il Pesante ha 160 mm, più del cannone 75 mm (che perfora 110 mm a 0 m). Solo il cannone 105 mm lo fronteggia: ha pen 140.

#### Abilità degli scafi (passive) — [IN GIOCO]

Ogni scafo ha un'abilità propria, sempre attiva (il direttore, 18 dicembre). Sostituisce le tre del vecchio progetto (Sbarco, Mordi e fuggi, Fortezza). Dati: `hull_<scafo>_*` in `data/base/rules/tank.toml`; codice: `src/systems/hull_ability.rs`.

| Scafo | Abilità | Effetto | Valori |
|---|---|---|---|
| APC | **Veicolo di Comando** | i nostri soldati entro 15 m dal carro si muovono più in fretta e sono colpiti meno spesso | velocità ×1,25; copertura 50%: riparo minimo |
| Leggero | **Torretta Robotizzata** | il cono di dispersione del cannone si stringe più in fretta; l'Orda impiega di più ad avvistare il carro | tempo di mira ×0,75 (1,1 → 0,825 s); contatore d'avvistamento sul carro ×0,75 (fattore del carro 4 → 3, caso 8.3) |
| Pesante | **Torretta Fortificata** | fermo da almeno 2 s, prende meno danni e la torretta gira più in fretta | danni ×0,75; torretta ×1,3; «fermo» = sotto 0,2 m/s |

- **Veicolo di Comando.** Il bonus vale per ogni nostro uomo a piedi entro 15 m dal centro del carro, in ogni passo; uscito dal raggio, lo perde subito. La velocità si moltiplica con l'andatura, il grado e la formazione. La copertura è un **riparo minimo** (il direttore, 18 dicembre): chi è entro 15 m conta almeno come al riparo ×0,5. All'aperto (×1) e dietro un riparo leggero (×0,65) la probabilità di essere colpito scende a ×0,5; dietro un riparo pesante (×0,35) resta la sua. Vale contro i predoni a piedi e contro le armi dei loro mezzi.
- **Torretta Robotizzata.** «La velocità di riduzione del cono è ridotta del 25%» si legge come un vantaggio: il tempo che il cono impiega a stringersi scende del 25%, quindi il cerchio si chiude un quarto più in fretta.
- **Torretta Fortificata.** Lo sconto vale per ogni danno al carro: colpi diretti, schegge, fuoco, mine, lanciafiamme. Il conto dei 2 s riparte appena il carro si muove. La prima volta la radio dice che cosa guadagna.

### 2.2 Il carro: tipi di colpo, armi e sistemi [IN GIOCO]

Le armi principali e i sistemi sono descritti nei casi 4.4–4.10. Qui il quadro delle unità.

### 2.3 Le squadre e i mestieri [IN GIOCO]

Ogni soldato nostro ha **100 PV** e nasce **Recluta**. Ogni mestiere ha un'arma e prestazioni proprie (caso 5.2).

| Mestiere | Costo (rottami) | Arma | Portata (m) | Danno | Intervallo (s) | Precisione base | Vista (m) | Specialità |
|---|---|---|---|---|---|---|---|---|
| Recluta | 20 | fucile leggero | 19,8 | 15 | 1,32 | 0,375 | 34 | spendibile; ogni nuovo soldato è recluta |
| Fuciliere | 30 | fucile | 22 | 20 | 1,20 | 0,50 | 34 | assalto a edifici con flashbang |
| Esploratore | 40 | carabina da ricognizione | 20,9 | 17 | 1,20 | 0,50 | **54** | ricognizione; sale rocce fino a 12 m |
| Mitragliere | 55 | mitragliatrice | 25 | 13,3 | **0,16** | **0,30** | 34 | soppressione di settore; nido |
| Cecchino | 60 | fucile di precisione | **80** | **93,3** | 3,4 | **0,85** | **54** | copertura di settore; resta a 24 m dal nemico |
| Medico | 50 | pistola | 14 | 13,3 | 1,4 | 0,45 | 34 | cura; salva dalla morte |
| Geniere | 50 | carabina | 18,7 | 16 | 1,08 | 0,475 | 34 | ripara veicoli; sacchi di sabbia; carica da demolizione; granata |
| Radiofonista | 45 | carabina | 18,7 | 16 | 1,08 | 0,475 | 34 | ponte radio a 18 m |
| Anticarro | 110 | bazooka | 34 | **316,7** | 8,0 | — (razzo) | 34 | razzo contro i mezzi |

> **NOTA DEL DESIGNER — mitragliere.** Il mitragliere fa 13,3 danni ogni 0,16 s: circa 83 danni al secondo sulla carta, circa 25 al secondo con la precisione. Il fucile ne fa circa 8. La mitragliera domina chiunque. Costo, cadenza e precisione sono ereditati dal JS [DA TARARE].

> **NOTA DEL DESIGNER — cecchino.** Ha portata 80 m, ma vista 54 m: senza un esploratore che lo guidi, il cecchino spara a qualcosa che non vede. Due colpi (93,3 su 100 PV) uccidono un nostro soldato [DA TARARE].

> **NOTA DEL DESIGNER — anticarro.** Costa 110 rottami, il prezzo più alto della fanteria. Il razzo fa 316,7 danni e ricarica in 8 s: un colpo uccide qualunque fante [DA TARARE].

> **NOTA DEL DESIGNER — radiofonista e medico.** Le armi del geniere, del radiofonista e del medico (pistola, carabina) sono state inventate durante il porting, non vengono dal JS. Il medico, nel codice, evolve in radiofonista; il progetto dice il contrario (caso 5.2).

### 2.4 Mezzi di supporto alleati [IN GIOCO] salvo dove indicato

| Mezzo | Posti | PV | Velocità | Arma | Costo al campo (rottami) |
|---|---|---|---|---|---|
| Jeep (trasporto) | 4 | 250 | 10,5 m/s | mitragliera leggera (25 m) | 140 |
| Semicingolato | 6 (solo 4 usabili) | 600 | 8 m/s | mitragliera pesante (27,5 m) | 220 |
| Carro leggero alleato | — | 800 | 5,5 m/s | cannone (200 danni) | 340 |
| Cacciacarri alleato | — | 800 | 5 m/s | cannone (566,7 danni, 55 m) | 360 |
| Tecnica, camion, carro di supporto | — | — | — | — | [SOLO DOC] (soldati.md) |

- I mezzi alleati hanno munizioni infinite [IN GIOCO].
- Chi è su un mezzo distrutto scende; la caduta non fa danni [IN GIOCO] (il progetto parla di feriti: vedi caso 5.8).

> **NOTA DEL DESIGNER — semicingolato.** Ha sei posti ma la squadra ne ha quattro: due posti restano sempre vuoti [DA TARARE].

> **NOTA DEL DESIGNER — cacciacarri e carro leggero alleati.** I mezzi si comprano al campo ma nel gioco non c'è un ordine per portarli in campo con affidabilità [PARZIALE], e il carro di supporto dichiarato nel progetto non esiste [SOLO DOC].

### 2.5 Le unità dell'Orda [IN GIOCO] salvo dove indicato

#### Fanteria nemica

| Unità | PV (base) | Velocità (m/s) | Arma | Note |
|---|---|---|---|---|
| Predone fuciliere | 90 | 3,86 | fucile (20 danni, 1,4 s) | base di tutte le bande; il capo è sempre un fuciliere |
| Mitragliere | 112,5 | 3,57 | mitragliatrice (13,3 danni, 0,176 s) | arco di tiro 40°, brandeggio 70°/s; non aggira |
| Lanciarazzi | 90 | 3,86 | razzo (233 danni, ogni 6 s) | penetra 120 mm |
| Cecchino | 81 | 3,57 | fucile di precisione (74,7 danni, 4,25 s) | sale su posti alti entro 14 m dalle case |
| Mortaista | 81 | 3,36 | mortaio (120 danni, 7,8 s) | resta entro 5 m dalla casa |
| Lanciafiamme | 126 | 3,99 | fiamma (36,7 danni, 0,3 s; cono 0,45 rad) | si avvicina a 6,5 m |
| Kamikaze | 54 | 6,3 | bomba (400 danni, scoppio 2,3 m) | carica il carro entro 45 m; esplode anche se ucciso al 60% |
| Marmaglia | 49,5 | 4,41 | pistola (12 danni, 1,6 s) | morale base 40; carica quando il bersaglio è soppresso |
| Cane | 45 | 8,4 | morso (30 danni, 0,9 s), solo uomini | caccia entro 60 m, fiuta entro 25 m |

I nostri soldati hanno 100 PV e camminano a 4,2 m/s. Il predone fuciliere è circa il 10% più fragile e più lento.

> **NOTA DEL DESIGNER — la fanteria nemica è innocua contro il carro.** Il proiettile della fanteria perfora 4 mm; contro qualunque piastra di almeno 5 mm fa solo il 5% del danno. Solo il razzo, il kamikaze e i mezzi fanno danno sul serio al carro [IN GIOCO].

> **NOTA DEL DESIGNER — mitragliere e lanciafiamme.** Il mitragliere fa 75 danni al secondo sulla carta, il lanciafiamme 122, contro 14 del fuciliere. I numeri «non sono tarati», dichiara la revisione del 17 dicembre [DA TARARE].

#### Mezzi dell'Orda

| Mezzo | PV (base) | Velocità (m/s) | Arma | Corazza fronte / fianco / retro / tetto (mm) | Tratti |
|---|---|---|---|---|---|
| Moto | 150 | 11 | molotov (86,7 danni) | 5 / 5 / 5 / 0 | gira attorno (raggio 18 m); torretta a 400°/s |
| Buggy | 250 | 10 | mitra (13,3) | 5 / 5 / 5 / 0 | gira attorno; torretta a 240°/s |
| Tecnica (technical) | 300 | 8,5 | mitra (13,3) | 5 / 5 / 5 / 5 | gira attorno con intelligenza |
| Camion blindato | 500 | 6,5 | mitra | 15 / 10 / 10 / 5 | scarica fino a 6 uomini entro 26 m dal combattimento |
| Carro rottame (r_tank) | 1000 | 4,0 | cannone (170 danni) | 100 / 60 / 30 / 15 | tiene la distanza di 26 m; perfora 75 mm |
| Semovente | 700 | 3,2 | obice (233,3 danni, scoppio 2,6 m) | 60 / 30 / 20 / 10 | tiene 60 m; scarto di 5 m |
| Carro del Capo | 3000 | 2,6 | cannone (283,3 danni, scoppio 2,3 m) | 220 / 120 / 60 / 30 | barra di vita grande; perfora 90 mm |
| Deposito | 1200 | 0 | — | 12 / 12 / 12 / 8 | inerte; distrutto, esplode 4 volte da 300 danni, raggio 3 m |

- I PV dei mezzi crescono con il livello del settore: moltiplicatore radice di (1 + 0,25 × (livello − 1)). Al livello 2 è ×1,118; al livello 3 è ×1,225 [IN GIOCO].
- La carcassa di un mezzo resta per 40 s [IN GIOCO].
- Il mezzo del capo banda: nel primo settore di livello 2 o più il capo viaggia su un carro rottame; negli altri casi su un tecnico. Il capo ha 1,6 volte i PV del mezzo base [IN GIOCO].

> **NOTA DEL DESIGNER — il Carro del Capo.** Ha 3000 PV e 220 mm di fronte. Il cannone 75 mm (perfora 110 mm) lo ferisce solo dal retro; il cannone 105 mm (perfora 140 mm) lo ferisce di lato. Con l'arma di partenza, il giocatore non può vincere l'ultima difesa di fronte [DA TARARE].

> **NOTA DEL DESIGNER — il carro rottame.** Con 100 mm di fronte, il cannone HEAT da 75 mm (pen 99) non lo perfora di fronte: il colpo cade un millimetro sotto la soglia. Il cannone AP da 75 mm lo perfora solo entro circa 90 m [DA TARARE].

> **NOTA DEL DESIGNER — moto.** La moto ha 5 mm di corazza su ogni lato con una torretta a 400 gradi al secondo. È un segnaposto [DA TARARE].

#### Tre razzi e il carro

Quanti colpi servono per distruggere uno dei nostri carri di fronte, con il razzo dell'Orda (233 danni, di tipo HEAT, che su mezzi moltiplica per 1,3):

| Nostro carro | PV | Colpi di razzo | Colpi del cannone del carro rottame | Colpi del Carro del Capo |
|---|---|---|---|---|
| APC | 700 | 3 | — | — |
| Leggero | 800 | 3 | — | — |
| Pesante | 1400 | 58 | 4 | — |

(Per il cannone del carro rottame il numero di colpi è 3 contro l'APC e 4 contro il Pesante; per il Carro del Capo, 2 contro l'APC e 3 contro il leggero, 71 contro il Pesante. Calcolo di revisione, 17 dicembre [IN GIOCO].)

> **NOTA DEL DESIGNER — il razzo.** Tre razzi distruggono l'APC e il leggero. È il punto più sbilanciato del gioco: un razzo ogni 6 s, da un lanciarazzi di fanteria, basta per cinque secondi di combattimento contro un carro intero.

### 2.6 Il tabellone: mappe, biomi, lotti [IN GIOCO] salvo dove indicato

La campagna usa il **generatore di mappe v3** (due volte più vecchio del generatore a moduli). Il generatore a moduli, con edifici a isolati e lotti modulari, è disponibile solo nella prova mappe [SOLO SVILUPPO].

| Elemento | Campagna (v3) | Prova mappe (moduli) |
|---|---|---|
| Biomi | deserto, bosco, ghiaccio, cenere | verde, deserto, allagato, città, montagna |
| Layout di zona | selvaggio (4 capanne), rurale (6 fattorie), villaggi (2 fattorie + 3 villaggi), città (strade, rocce, foresta) | 12 impianti in 4 grammatiche: campagna, deserto, montagna, città |
| Geografie | creste, fiume (con 2 guadi), altopiano, colline | gola, dune, uadi, altura |
| Forme | aperta (160–208 m), valle (224 m, con pareti di roccia alte 14 m), conca | a tessere 32 m |
| Lotti | 24 m, con striscia di 5 m, entro 60 m da una strada | tessere da un lotto |

- Il **bioma** cambia la tattica in un solo modo: nel deserto può arrivare la tempesta di sabbia, in una tappa su due (caso 10.7). Il resto del bioma è colore e un coefficiente di combustibilità [IN GIOCO]. Il progetto vuole che ogni bioma cambi la tattica [MANCA] (caso 10.9).
- **Colline a terrazze**: rimandate dal direttore [SOLO DOC].

> **NOTA DEL DESIGNER — i biomi.** La carta della campagna ha quattro biomi, la prova mappe cinque aspetti. Sono due elenchi diversi, e il gioco ne usa solo uno alla volta [PARZIALE].

---

## 3.0 SEQUENZA DI GIOCO

### 3.1 La corsa, passo per passo [IN GIOCO]

1. **Titolo.** Il giocatore sceglie lo scafo (se sbloccato) e avvia una nuova corsa. Una corsa salvata si riprende con il tasto C dal titolo. Un nuovo avvio sovrascrive il salvataggio.
2. **Carta della regione.** Il giocatore vede i ventiquattro nodi, il fronte dell'Orda e le fazioni. Sceglie una strada verso un nodo.
3. **Tappa.** Il carro entra nella mappa. Si combatte in tempo reale (caso 3.5).
4. **Uscita.** Quando la missione è compiuta o il carro arriva all'uscita, il giocatore esce con Invio.
5. **Officina e caserma.** Sulla carta del viaggio, o all'officina d'uscita: si compra, si ripara, si reclutano soldati (caso 11.8, 11.9).
6. Si ripete fino all'ultima difesa al campo dell'esercito.

Il salvataggio avviene all'ingresso della tappa e sulla carta del viaggio. Una tappa ripresa riparte dal suo ingresso: non si salva a metà tappa [IN GIOCO].

### 3.2 La carta della regione [IN GIOCO]

| Elemento | Valore |
|---|---|
| Nodi | 22 settori + partenza + campo dell'esercito = 24 |
| Strade | collegamenti tra nodi vicini, mai incrociati; massimo quattro uscite per nodo |
| Profondità (colonna) | da 0 a 7; la difficoltà cresce con la colonna |
| Presenza nemica | da 1 a 3 campi (1 + colonna/3, poi un dado: +1 con probabilità 0,4, −1 con probabilità 0,25) |
| Rottami | da 1 a 3 per nodo |
| Tappa di partenza | presenza nemica 1, rottami 2, fazione coloni tranquilla; missione «soccorso» |
| Campo dell'esercito (finale) | presenza 3; missione «ultima difesa» |

### 3.3 La tappa [IN GIOCO]

Una tappa comincia quando il carro entra nella mappa. Il giocatore:

- guida il carro (WASD o frecce, mouse per la torretta);
- comanda le squadre via radio (ordini col mouse, con o senza pausa);
- può salire a bordo di un mezzo, di un edificio o del carro;
- deve completare la missione della tappa e raggiungere l'uscita.

Il tempo scorre. L'orologio dell'Orda parte all'ingresso (caso 9.7).

### 3.4 Caserma e officina [IN GIOCO]

Tra le tappe, il giocatore può:

- **Officina (tasto K)**: tre schede. *Mezzo* (livelli, arma, sistemi avanzati, colpi); *Caserma* (squadre); *Riparazioni*. Funziona anche in pausa.
- **Caserma sulla carta**: reclute, rimpiazzi dei caduti, mezzi alleati.

L'officina dal campo mostra i sistemi avanzati in due soli posti alla volta (caso 4.10).

### 3.5 Il tempo, la pausa, la mappa, il piano [IN GIOCO]

#### Comandi dell'interfaccia (versione 03)

Questi sono i tasti validi oggi. Nei documenti più vecchi ci sono tasti diversi (V per il piano, N per l'andatura, B per salire, R per l'agguato): sono superati.

| Tasto o gesto | Effetto |
|---|---|
| W / S (o frecce su / giù) | avanti / indietro |
| A / D (o frecce) | gira lo scafo |
| Bloc Maiusc (Caps Lock) | cambia la velocità del carro: passo della fanteria (3,8 m/s) o velocità piena |
| Mouse | muove la torretta |
| Click sinistro | fuoco del cannone |
| Click destro tenuto mentre si guida | fuoco della coassiale (caso 4.8) |
| Tab | cambia colpo (AP, HEAT, FR, IN) |
| 1 – 4 | sistemi attivi del carro (compaiono solo se montati) |
| K | officina |
| M | mappa grande (mette in pausa) |
| R | pannello radio |
| T | coni di vista dei predoni |
| Q / E | ruota la vista |
| Spazio | pausa tattica |
| F tenuto | ordini radio senza pausa (tempo al 40%) |
| Ctrl tenuto | piano: gli ordini si accodano e partono tutti al rilascio (caso 6.4) |
| G | formazione delle squadre che seguono il carro |
| F1 – F4 | seleziona una squadra (Maiusc aggiunge alla scelta) |
| H | seleziona tutte le squadre |
| Z | andatura |
| X | regole d'ingaggio |
| C | seguimi (e fermi) |
| V | sali / scendi da un mezzo, carro o edificio |
| Click destro tenuto (0,3 s) | menu degli ordini: agguato, al riparo, fermi qui, speciali dei ruoli |
| Esc | menu di pausa |

- L'**agguato**, **al riparo** e **fermi qui** sono solo nel menu degli ordini [IN GIOCO].
- Gli **speciali dei ruoli** (flashbang, sorveglianza, ricognizione, cura, agguato ai mezzi, carica da demolizione) sono solo nel menu [IN GIOCO].
- Backspace in battaglia non è più un ordine: nella versione 03 serve solo nell'officina, per tornare alla scheda precedente [IN GIOCO].

> **NOTA DEL DESIGNER — tasto F.** Con il tasto F tenuto, il clic sinistro non spara finché non viene rilasciato e riprende il tiro. La torretta resta ferma sulla mira. Il tempo al 40% non è una pausa, ma è più lento: il giocatore vede poco.

> **NOTA DEL DESIGNER — il tasto H e le squadre.** Il progetto nelle vecchie tabelle usa i tasti Alt+1–9 per selezionare e spostare le squadre. La versione 03 usa F1–F4. Il regolamento segue la versione 03.

#### Il piano (Ctrl) [IN GIOCO]

Tenendo Ctrl, gli ordini dati alle squadre si accodano senza partire. Il cursore mostra «PIANIFICA · Ctrl». Al rilascio di Ctrl, tutte le squadre con un ordine in attesa partono insieme, ciascuna con il suo primo ordine e gli altri in coda. Se nessuna squadra aspetta, la radio dice «Nessuna squadra aspetta il via».

---

## 4.0 IL CARRO

### 4.1 Scafi, movimento e pendenze [IN GIOCO]

Il carro non può salire una pendenza che superi il limite in nessuna direzione. I limiti sono:

| Regola | Valore |
|---|---|
| Pendenza longitudinale (beccheggio) massima | 60% |
| Pendenza laterale (rollio) massima | 45% |
| Pendenza sopportabile in qualunque direzione | circa 75% |
| Gradino massimo (tra punti vicini dello scafo) | 1,5 m |
| Dislivello massimo sotto l'ingombro | 5,5 m |
| Scarpata (parete) | da 3 m in su: mai guidata |
| Rampa naturale | 2 celle per 1 voxel (circa 27°) |

**Rallentamento in salita:** il carro perde velocità a partire dal 10% di pendenza, di 1,2 unità di velocità per ogni unità di pendenza. A 40% va al 64%; il minimo è il 35%. Se l'angolo supera il limite, il carro non sale.

**Sabbia molle (dune):** la velocità scende al 60%.

**Accelerazione:** 6 m/s²; con l'inversione di marcia va al doppio.

**Retromarcia:** la velocità in retromarcia è circa metà di quella in avanti.

**Torretta:** brandeggio 50°/s; allineata entro 2°; elevazione da +35° a −8°, a 30°/s. Il motore può muovere la torretta più lentamente dello scafo: la torretta mantiene la mira quando lo scafo gira, ma a 50°/s non tiene il passo di uno scafo che gira a 60–75°/s.

**Sbloccaggio:** se il carro spinge fermo per 0,8 s, scivola via. Gli spigoli a 70° lo fanno «strisciare» a 70°/s.

**Schiacciamento della fanteria:** sopra i 2 m/s il carro schiaccia i predoni sotto lo scafo, con un margine di 0,35 m.

**Arbusti e siepi:** lo scafo li schiaccia (caso 10.6).

> **NOTA DEL DESIGNER — velocità della fanteria.** La fanteria cammina a 3,15 m/s di default (Passo), non a 4,2 m/s come dice il valore base. Un carro al passo della fanteria (3,8 m/s) è più lento della propria velocità piena. Il gioco lo presenta come «passo della fanteria» [DA TARARE].

#### Visibilità del carro [IN GIOCO]

- Vista dell'equipaggio: 50 m. Con il visore termico: 70 m (×1,4).
- Radio: 28 m base (caso 8.9).

### 4.2 Guadi, acqua e profondità [IN GIOCO]

| Regola | APC | Leggero | Pesante |
|---|---|---|---|
| Guado: da profondità di | 0,12 m (velocità ×0,6) | 0,12 m (×0,6) | 0,12 m (×0,5) |
| Acqua profonda: blocco a | 1,3 m | 1,3 m | 0,8 m |
| Nuota | sì, velocità ×0,35, pescaggio 1,1 m | no | no |

- Chi è in acqua profonda non si muove. Solo l'APC può nuotare.
- Nella campagna i ponti non esistono: le strade attraversano i corsi d'acqua con guadi [IN GIOCO]. I ponti sono nella prova mappe [SOLO SVILUPPO].

### 4.3 Le due velocità [IN GIOCO]

Con Bloc Maiusc il carro passa tra due velocità:

- **Passo** della fanteria: 3,8 m/s.
- **Velocità piena**: la velocità dello scafo (caso 4.1).

In avanti si va alla più bassa tra le due. La retromarcia è sempre alla velocità di retromarcia.

Il peso dell'arma abbassa la velocità: il cannone 75 mm pesa 0,7 e il railgun 1,2. Con il leggero, il railgun toglie 0,6 m/s rispetto al cannone 75; con il Pesante solo 0,07 m/s.

> **NOTA DEL DESIGNER — il carro in passo.** Il Passo della fanteria fa muovere il carro più lentamente di quanto il suo scafo permetterebbe. Il giocatore lo sceglie solo quando serve un tiro più preciso. Il valore è ereditato dal JS [DA TARARE].

### 4.4 Il cannone principale: armi [IN GIOCO]

Il carro monta un'arma principale, scelta in officina.

| Arma | Tipo | Prezzo (rottami) | Danno | Ricarica (s) | Gittata (min–max, m) | Penetrazione (mm) | Colpi | Calibro (mm) | Dispersione | Peso |
|---|---|---|---|---|---|---|---|---|---|---|
| Cannoncino 25 mm (ac25) | autocannone, raffica di 3 (5 al livello 2, 7 al 3) per un Colpo | 0 (serie APC) | 40 a proiettile | 1,0 | 55 | 35 | 60 | 25 | 0,25 | 0 |
| Lanciagranate (gl) | tiro curvo, 4 granate a Colpo, solo FRAG e IN | 180 | 90 a granata | 2,5 | 50,6 (8); 53,7 al livello 2, 56,4 al 3 | 10 | 40 | 40 | 1,3 | 0,2 |
| **Cannone 75 mm (c75)** | cannone | 280 | 180 | 3,0 (1,5 se il colpo precedente ha colpito) | 55 (5) | **90** | 30 | 75 | 1,0 | 0,7 |
| Lanciarazzi | razzo HEAT | 380 | 433,3 | 2,6 | 55 | **180** | 14 | 90 | 0,8 | 0,4 |
| Cannone 105 mm (c105) | cannone; l'AP trapassa il primo uomo, o il mezzo di cui perfora la piastra, e prosegue al 50% | 460 | 300 | 5,0 | 55 | 120 | 20 | 105 | 1,15 | 1,0 |
| Super Gatling 40 mm (gat40) | tenuta: da 2 a 10 colpi/s in 2 s, 5 proiettili a Colpo; 6 s di fuoco la fermano per 4 s | 360 | 50 a proiettile | da 0,5 a 0,1 | 52 | 45 | 30 | 40 | 0,7 | 0,6 |
| Doppia canna (twin) | 2 spari a 0,3 s per Colpo, uno per canna | 480 | 220 a sparo | 7,0 | 55 | 100 | 24 | 85 | 1,0 | 0,9 |
| Caricatore a tamburo (drum) | 6 colpi a 0,5 s, poi ricarica lunga | 440 | 200 | 15 | 55 | 100 | 30 | 80 | 1,05 | 0,9 |
| Cannone 120 mm liscio (c120) | 375 m/s; lo sparo riapre la mira ×4 e la tiene aperta 1 s, scuote la visuale | 540 | 380 | 6,0 | 58 | 160 | 18 | 120 | 0,9 | 1,1 |
| Cannone ad alta velocità (hv) | 750 m/s, nessuna caduta, poca esplosione | 560 | 220 | 4,0 | 62 | 140 | 24 | 60 | 0,6 | 0,8 |
| Lanciafiamme | getto continuo fino al mirino, cono 12° ma al più 3 m per lato, 10 s di carburante che torna in 10 s (vuoto, riparte a un quarto); dove cade il napalm si spande a 1,5 m e le chiazze colpite di nuovo bruciano 2 s in più (fino a 20 s) e più forti (fino a ×4) | 200 | 200 al secondo | continuo | 30, +5 a livello dell'arma (45 al livello 3) | — | illimitati | — | — | 0,3 |
| Railgun | carica fino a 3 s (×2,3 in movimento); tenuta max 2,5 s; perfora 7 m di solido, 2 m per veicolo; −20% dopo ogni ostacolo | 650 | da 150 a 900 con la carica, su ogni unità in linea | 4 (3,2 al livello 2, 2,5 al 3) | 68 | da 80 a 300 | illimitati | — | 0,3 | 1,2 |
| Laser | raggio continuo, 150/s; surriscalda in 8 s e si raffredda in 10 s | 520 | 150/s | 0 | 45 | 10 | illimitati | — | 0 | 0,6 |
| Arco elettrico (arc) | fulmine al nemico più vicino al mirino, poi di nemico in nemico: 3 entro 8 m (5 entro 16 m al livello 2, 7 entro 24 m al 3); i mezzi restano spenti 3 s | 480 | 120 agli uomini | 5 | 30 | — | illimitati | — | 0 | 0,6 |
| Cannone a gas (gas) | nube di 8 m per 20 s: fumo (blocca la vista) o gas (+20 soppressione e 5 danni al secondo ai predoni dentro); Tab sceglie | 320 | — | 5 | 52,2 | — | 20 | — | 1 | 0,5 |
| Obice | tiro indiretto, volo 4 s, errore 4 m, da fermo, su punti visti (al livello 3 anche non visti), scafo fermo 1,5 s | 500 | 500 | 10 | 67 (22) | 60 | 12 | — | 0 | 1,4 |
| Mortaio da torretta (mortar) | parabola altissima, anche in movimento, su punti visti | 300 | 250 | 4 | 58,5 (30) | 30 | 24 | — | 1,2 | 0,5 |
| Lancia-mine (minelayer) | un Colpo semina 5 mine nostre in un campo di 6 m (9 al livello 2, 12 al 3); le fa saltare solo il nemico | 340 | 300 a mina | 12 | 48,8 (8) | 80 da sotto | 10 | — | 0 | 0,6 |
| Lanciarazzi multiplo (mlrs) | salva su 6 punti fermi (9 al livello 2, 12 al 3), ricarica 25 s da vuoto e da fermo | 420 | 200 a razzo, raggio 4 | 0,16 | 58,5 (10) | 40 | 6 a salva | — | 0 | 0,8 |
| Missile filoguidato (atgm) | segue il mouse fino all'impatto, uno alla volta | 520 | 600 | 12 | 62,5 | 250 | 6 a tappa | — | 0 | 0,5 |
| Missile a ricerca (seeker) | aggancio tenendo il mirino su un mezzo 2,5 s (2 al livello 2, 1,5 al 3); insegue e scavalca gli ostacoli | 600 | 450 | 10 | 61 | 180 | 8 a tappa | — | 0 | 0,5 |

- Il **cannone 25 mm** è la dotazione dell'APC: non si compra, si cambia gratis una volta acquistata.
- Le armi si comprano in officina una volta sola; poi si cambiano senza costo [IN GIOCO].
- Le armi senza colpi contati (lanciafiamme, railgun, laser, arco elettrico, lanciarazzi multiplo) non usano colpi. I due missili hanno i loro, rifatti a ogni tappa. Obice, mortaio, lancia-mine e cannone a gas consumano i Colpi della rastrelliera. *Questo vale solo con il limite di colpi acceso: vedi la prova qui sotto.*

#### Prova: armi senza limite di colpi [IN GIOCO] [DA TARARE]

Il direttore, 20 dicembre: «Vorrei provare a togliere il limite di proiettili alle armi. Lo gestiremo con diversi cooldown». Di base **nessuna arma del carro conta i colpi**: cannoni, armi pesanti e missili sparano quanto vogliono, e li frena solo la loro cadenza. La coassiale resta com'era, frenata dal calore (4.8). Le armi dei soldati non hanno mai avuto munizioni: sparano a tempo di ricarica.

- **L'interruttore.** `rules.tank_weapons.ammo_limited` in `data/base/rules/tank_weapons.toml`: **0** (di base) è la prova; **1** riaccende il limite com'era prima, con rastrelliere, acquisto e recupero.
- **La cadenza al posto dei colpi.** Ogni arma tiene la sua ricarica, le sue raffiche, il tamburo del caricatore e il calore della Gatling, e cresce con l'«Arma principale» come prima. Le armi pesanti diventano più lente: la ricarica si moltiplica per `free_reload_k` dell'arma (`data/base/weapons.toml`). Per cambiare il valore a ogni livello basta la lista `free_reload_k_lv`, quattro valori dal livello 0 al 3.

| Arma | Ricarica con il limite (s) | × senza limite | Ricarica senza limite (s), livello 0 |
|---|---|---|---|
| 25 mm, lanciagranate, 75 mm, tamburo, Gatling | 1,0 · 2,5 · 3,0 · 15 · a giri | ×1 | uguale |
| Lanciarazzi | 2,6 | ×1,25 | 3,25 |
| Cannone 105 mm | 5,0 | ×1,15 | 5,75 |
| Cannone 120 mm | 6,0 | ×1,15 | 6,9 |
| Doppia canna | 7,0 | ×1,15 | 8,05 |
| Alta velocità | 4,0 | ×1,1 | 4,4 |
| Mortaio | 4 | ×1,25 | 5 |
| Cannone a gas | 5 | ×1,25 | 6,25 |
| Obice | 10 | ×1,5 | 15 |
| Lancia-mine | 12 | ×1,5 | 18 |
| Missile filoguidato | 12 | ×1,5 | 18 |
| Missile a ricerca | 10 | ×1,5 | 15 |

- Il moltiplicatore vale anche sulla ricarica breve dopo un colpo a segno (il 75 mm: 1,5 s).
- **Cosa cambia intorno.** Le caselle dei colpi restano: Tab e il clic scelgono il tipo, ma il numero non si vede più. L'officina scrive «senza limite, a ricarica» e non vende colpi. La «Rastrelliera extra» sparisce da officina, bottino e insediamenti. I depositi nascosti, le casse dei campi e i relitti non danno più colpi. Gli insediamenti non offrono colpi da comprare. I missili non si contano più: la riga dice «Missile pronto» o «Missile in ricarica». I prezzi dei colpi restano nei dati, intatti.
- **Niente è cancellato.** Con l'interruttore a 1 torna tutto come prima: rastrelliere, conti, acquisti, recuperi, rack extra e testi delle armi. Le descrizioni senza colpi stanno in `weapon.<id>.desc_free` (`data/base/locale/it.toml`).
- **Il banco.** Il confronto prima e dopo è in `production/qa/evidence/senza-limite/banco.md`.
- Tutte le venti armi del foglio del direttore (`design/armi-principali.xlsx`, 2026-12-10) sono in gioco, con i loro numeri e i loro livelli (production/piano-armi.md, passi D-H) [IN GIOCO].

**Livelli.** Ogni arma cresce con il sistema standard «Arma principale»: ricarica, danno e dispersione con le tre formule (§4.3). In più valgono i livelli 2 e 3 del foglio, scritti arma per arma nella tabella qui sopra e in `design/armi-in-gioco.md` (raffica del 25 mm, gittata del lanciagranate, campo del lancia-mine, razzi della salva, aggancio del missile a ricerca, ricarica del railgun, salti dell'arco). Dove il foglio non dice nulla restano gli effetti di oggi (alette del railgun, radiatori, lente e doppio raggio del laser, obice al livello 3) [IN GIOCO].

**Gittate.** Le gittate oltre i 40 m del foglio sono compresse nella visuale (g = 70 − 30·e^(−(s−40)/115)): 100 m → 52,2, 150 → 58,5, 200 → 62,5, 300 → 67; fino a 40 m restano uguali [DECISO: il direttore, 2026-12-18, «Comprimi le gittate»].

Il limite di «magazzini» per scafo (quante armi si possono tenere) non esiste: il gioco accetta quante armi si vogliono [MANCA].

> **NOTA DEL DESIGNER — lanciarazzi.** Ha penetrazione 180 mm e ricarica 2,6 s, e batte il cannone 75 mm (280 rottami, penetrazione 90, ricarica 3) in ogni confronto contro i veicoli. Costa solo 100 rottami in più [DA TARARE].

> **NOTA DEL DESIGNER — railgun.** A carica piena fa 900 danni con penetrazione 300 mm. Buca qualunque cosa dell'Orda: il Pesante nemico (160 mm), il Carro del Capo (220 mm). Ogni ostacolo attraversato toglie il 20%. È il prezzo più alto e l'arma più forte [DA TARARE]. Il prezzo (650) è ereditato dal JS.

> **NOTA DEL DESIGNER — cannone 105 mm.** Ha 20 colpi e dispersione in movimento di 1,6 volte: il suo vantaggio sta nella penetrazione, non nella precisione [DA TARARE].

### 4.5 Dispersione e mira [IN GIOCO]

Il cerchio di dispersione davanti al mirino cresce con il movimento del carro e della torretta, e si chiude nel tempo.

- **Fermo e assestato:** raggio di 0,012 radianti. A 30 m il cerchio ha un raggio di 0,36 m.
- **A piena velocità:** raggio di circa 0,0885 radianti. A 30 m: circa 2,7 m (calcolo).
- **Sterzo dello scafo:** +0,0425.
- **Rotazione della torretta:** +0,03.
- **Ogni colpo:** +0,04, che poi si chiude.
- **Chiusura:** il cerchio si chiude con costante di tempo di 1,1 s (circa 63% in 1,1 s).
- **Apertura iniziale:** 0,09.
- **Forma:** il cerchio diventa un'ellisse lunga 1,6 volte nella direzione del tiro.
- **Stabilizzatore:** la dispersione in movimento scende del 20% per livello; il tempo di mira del 10% per livello.

**Gittata:** il mirino colora il bersaglio: **verde** se il colpo perfora, **giallo** al limite, **rosso** se non perfora. Oltre la gittata di mira (55 m per il 75 mm) il colpo cade alla gittata e il cerchio è grigio. Il proiettile continua a volare fino alla gittata massima (600 m) [IN GIOCO].

**Gittata minima:** 5 m.

**Velocità del proiettile:** 200 m/s, gravità 14 m/s² [IN GIOCO].

> **NOTA DEL DESIGNER — velocità del proiettile.** Il prototipo JS usava 70 m/s; la scheda tecnica del cannone 75 mm dice 750–900 m/s. Il gioco usa 200 m/s, una velocità di gioco scelta nel porting [DA TARARE].

> ESEMPIO DI GIOCO — **Un colpo da 40 m, a carro fermo.** Il carro è fermo e la torretta è assestata da più di un secondo: il cerchio ha raggio 0,012 × 40 = 0,48 m. Il giocatore allinea il mirino sul predone e spara il cannone 75 mm, che fa 367 danni. Il predone ha 90 PV: il colpo diretto lo uccide. Il cerchio è stretto anche dopo il colpo, che apre la dispersione di 0,04. Il giocatore che sposta il carro durante la mira ha una dispersione molto più ampia (vedi sopra). Il riparo leggero del predone non entra nel calcolo di un colpo del cannone (caso 7.2): se il muro basso lo fermi è un punto da verificare sul campo.

### 4.6 I colpi (munizioni) del cannone principale [IN GIOCO]

Ogni arma con colpi contati ha una **rastrelliera**: la scorta che il carro porta. Il giocatore ne sceglie il tipo con Tab o con un clic sulla casella.

*Con la prova senza limite (di base, 4.4) la rastrelliera dice solo quali tipi l'arma carica: non si svuota, non si compra e non si raccoglie. Quote, costi e recuperi qui sotto valgono con `ammo_limited` = 1.*

| Colpo | Quota della rastrelliera | Costo (rottami a colpo) | Danno (×) | Penetrazione (×) | Perdita di penetrazione ogni 100 m | Danno agli uomini (×) | Quota di carica | Schegge | Spoletta | Tipo di danno |
|---|---|---|---|---|---|---|---|---|---|---|
| **AP** (perforante) | 30% | 7 | 1,0 | 1,0 | 10% (min. 40% della penetrazione) | 0,5 | 1% | 0 | ritardata: scoppia in fondo al tunnel | ap |
| **HEAT** (carica cava) | 30% | 7 | 0,8 | 0,9 | 0 | 0,7 | 4% | 0 | a impatto | heat |
| **FR** (frammentazione) | 20% | 7 | 1,0 | 0,25 | 0 | 1,5 | 15% | 1 | a impatto | frag |
| **IN** (incendiario) | 20% | 7 | 0,5 | 0,2 | 0 | 1,0 | 5% | 0 | a impatto | fuoco |
| *HE (esplosivo)* | *fuori rastrelliera* | 5 | 1,0 | 1,0 | 0 | 1,1 | 15% | 0 | a impatto | he |

- Le quattro quote in uso (30 + 30 + 20 + 20) fanno 100%.
- **Il colpo HE esiste nei dati ma non è nella rastrelliera.** Con HE la somma sarebbe 150%, e il gioco rifiuta le quote oltre 100%. Nell'interfaccia le quattro caselle leggono AP, **HE**, FR, IN, ma la casella «HE» è il colpo **HEAT** [IN GIOCO] (vedi caso 4.6 a fine).
- Rastrelliera piena con il cannone 75 mm (30 colpi): AP 9, HEAT 9, FR 6, IN 6 (calcolo). Con il cannone 105 mm (20 colpi): 6, 6, 4, 4.
- Il **rack extra** (sistema avanzato) moltiplica i colpi per 1,5: 30 diventano 45.
- Cambiare colpo col Tab costa 0,8 s. Se il tipo scelto è vuoto, l'equipaggio ne carica un altro: 1,0 s. Se tutte le scorte sono finite, il cannone va «a secco» per 0,4 s.
- **Acquisto:** in officina, a rottami, a colpo (5 per il HE, 7 per gli altri). Le rastrelliere piene non costano nulla [IN GIOCO].
- **Recupero colpi:** le casse di munizioni (una per mappa, 6 colpi); l'8% dai relitti; il 15% da un mezzo nemico distrutto; il 35% da un campo ripulito [MANCA]. Nella campagna queste probabilità valgono 0: il catalogo della campagna non legge l'area `tank_weapons`, quindi nessun relitto, mezzo o campo lascia colpi (verificato nel codice, 20 dicembre). Il deposito nascosto (+6) e il deposito della pista funzionano.

> **NOTA DEL DESIGNER — due casse o una.** Il regolamento dice una cassa per mappa, con 6 colpi (caso 4.6). I documenti dicono anche due casse nascoste per mappa, da 45 rottami e 6 colpi. Le due voci sono in contraddizione (appendice D).

> **NOTA DEL DESIGNER — il colpo HE.** Il documento dei tasti chiama la casella HE: il colpo in gioco è HEAT. Va cambiato il nome nel documento [DA VERIFICARE].

### 4.7 Effetti dei colpi [IN GIOCO]

La carica esplosiva di un colpo è la sua massa per la quota di carica. La massa del proiettile è 15 kg × (calibro/100)³: 0,23 kg per 25 mm, 6,3 kg per 75 mm, 17,4 kg per 105 mm. Il raggio contro gli uomini è 3,8 × radice cubica della carica × (1 + schegge) metri.

Per il cannone 75 mm:

| Colpo | Carica (kg) | Raggio contro gli uomini (m) | Cratere nella terra | Penetrazione a 0 m (mm) | Penetrazione a 200 m (mm) | Danno diretto |
|---|---|---|---|---|---|---|
| AP | 0,06 | circa 1,5 | scava un tunnel (perfora i voxel per materiale) | 110 | 88 | 367 |
| HEAT | 0,25 | circa 2,4 | piccolo | 99 | 99 | 293 |
| FR | 0,95 | circa 7,4 | grande, ma penetrazione 27,5 mm: debole contro i muri | 27,5 | 27,5 | 367 |
| IN | 0,32 | circa 2,6 | nessun cratere; accende il fuoco nel raggio | 22 | 22 | 183 |

- **AP:** perfora le piastre; ha poco effetto sulla fanteria (0,5) [IN GIOCO].
- **HEAT:** perfora bene a ogni distanza; esplosione contenuta [IN GIOCO].
- **FR:** le schegge hanno raggio ampio, ma la penetrazione è debole. Il progetto dice che demolisce gli edifici: nei fatti ha la stessa carica dell'HE e pochissima penetrazione [DA TARARE].
- **IN:** il progetto dice che attraversa i muri leggeri e incendia l'interno. Nel gioco non c'è cratere, il fuoco nasce sul bersaglio e sul terreno. «Attraversa i muri leggeri» non è verificato [PARZIALE].

**Danno ai veicoli per tipo** (moltiplicatore del danno diretto sui mezzi): proiettile 1,0; frammenti 0,3; HE 0,6; AP 1,4; HEAT 1,3; fuoco 0,15 [IN GIOCO].

**Esplosione vicina:** il raggio di uno scoppio vicino è il raggio dell'esplosione × 1,8. Lo scoppio AP fa 0,4 di quello che farebbe; le schegge sui veicoli fanno il 45% (il 40% se la carica è AP o HEAT).

**Confronto utile:** il HEAT del 75 mm (penetrazione 99) non perfora il carro rottame di fronte (100 mm) né il Carro del Capo (220 mm). L'AP del 75 mm perfora il carro rottame solo fino a circa 90 m. Contro i mezzi con 60 mm di fronte, tutti i colpi perforano tranne FR e IN.

> **NOTA DEL DESIGNER — la quota degli uomini.** La quota di carica del colpo AP è 1%: il colpo perfora ma ha poca carica. Il progetto vuole che il colpo AP «poco effetto sulla fanteria» sia così, ma la quota dell'HE è al 15% e gli uomini subiscono più danni dal colpo di frammentazione che da quello esplosivo. Da riconfermare [DA TARARE].

### 4.8 Mitragliatrice coassiale [IN GIOCO]

La coassiale è una mitragliatrice affiancata al cannone. Dal 11 dicembre **spara solo quando il giocatore tiene il tasto destro mentre guida**. Non spara mai da sola, a nessun livello. (Il codice conserva due campi, `coax_auto`, che non sparano; sono residui morti.)

| Parametro | Valore |
|---|---|
| Comando | click destro tenuto mentre si guida |
| Danno per colpo | 16,7 |
| Cadenza | 0,09 s tra i colpi (circa 11 al secondo) |
| Gittata | 46 m; oltre, il danno cala a metà fino a 150 m |
| Cono (mezza ampiezza) | 15 millirad (circa 1 m a 30 m); ×2 in movimento; +70% a pieno calore |
| Calore | 3,2 s di fuoco continuo, poi blocco; raffredda 0,28 al secondo dopo 0,35 s di pausa; si sblocca a 0,3 |
| Mira | al petto di un predone entro 1,5 m dal mouse; altrimenti sul terreno sotto il mirino |
| Contro i veicoli | colpisce lo scafo entro 1,6 m dal centro; il proiettile (penetrazione 4 mm) è quasi inutile contro la corazza |

- **Livelli della coassiale:** la resistenza al calore sale di (1 + 0,6 × livello); il raffreddamento di (1 + 0,3 × livello); la cadenza del 7,2% per livello.
- Il progetto dice che la coassiale non spara mai da sola, a nessun livello. Il gioco è ora coerente con questo (dopo il commit del 11 dicembre).
- La **mitragliatrice pesante dell'APC** (danno 37, cadenza 0,13) non è collegata al gioco: l'APC ha la stessa coassiale del leggero [MANCA].

> **NOTA DEL DESIGNER — coassiale contro fucili.** Con 16,7 danni a colpo e 11 colpi al secondo, la coassiale fa circa 183 danni al secondo sulla carta: più di quattro squadre di fucilieri messe insieme (quattro fucilieri, 20 danni ogni 1,2 s, precisione 0,5: circa 33 al secondo). Contro i veicoli è quasi inutile. Il gioco la rende comunque il miglior tiro contro la fanteria [DA TARARE].

### 4.9 Sistemi standard: nove sistemi, livelli 0–3 [IN GIOCO] salvo dove indicato

Ogni sistema standard ha tre livelli. Il livello n costa 50 × n rottami: il primo 50, il secondo 100, il terzo 150. Per tutti e nove i sistemi, al massimo, si spendono 2700 rottami.

| Sistema | Effetto per livello | Valori (leggero, livello 1 / 2 / 3) |
|---|---|---|
| Torretta | brandeggio ×(1 + 0,35 × livello) | 67,5 / 85 / 102,5°/s |
| Stabilizzatore | dispersione in movimento ×(1 − 0,2 × livello) (min. 0,2); tempo di mira ×(1 − 0,1 × livello) (min. 0,5) | −20 / −40 / −60% |
| Cannone | ricarica ×(1 − 0,06 × livello) (min. 0,4; mai sotto 0,3 s); danno ×(1 + 0,048 × livello); dispersione ×(1 − 0,048 × livello) | ricarica 2,07 / 1,94 / 1,80 s; danno 384 / 402 / 420 |
| Coassiale | calore sopportato, raffreddamento, cadenza (caso 4.8) | fuoco continuo 5,1 / 7,0 / 8,96 s |
| Corazza | danni dal fronte e dal fianco ×(1 − 0,12 × livello); dal retro ×(1 − 0,06 × livello) (min. 0,2); +187 PV di integrità per livello | −12 / −24 / −36% (retro: metà); +187 / +374 / +561 PV |
| Motore | velocità ×(1 + 0,1 × livello); accelerazione ×(1 + 0,4 × livello) | 9,6 / 10,5 / 11,4 m/s |
| Cingoli | virata ×(1 + 0,1 × livello); salita +0,15 m per livello | 82,5 / 90 / 97,5°/s |
| Baia (posti) | +2 posti per livello | +2 / +4 / +6 |
| Radio | raggio ×(1 + 0,35 × livello) | 37,8 / 47,6 / 57,4 m |

> **NOTA DEL DESIGNER — costo uguale per tutti.** Ogni sistema costa 50, 100, 150. Il progetto aveva deciso di differenziare i costi per sistema, ma i numeri non sono mai stati scritti [DA TARARE].

> **NOTA DEL DESIGNER — la corazza.** La corazza standard moltiplica il danno ricevuto; non aggiunge millimetri alle piastre. I millimetri aggiunti per livello (8 mm), le lame (25 mm), le gonne e la corazza reattiva sono scritti nei dati ma non sono letti da nessuna regola: sono valori morti [SOLO DOC].

> **NOTA DEL DESIGNER — cingoli al livello 3.** Il livello 3 dà 0,45 m in più di salita, ma il gradino massimo è 1,5 m: il valore di salita non cambia la regola sui gradini. Nel prototipo JS era un valore sotto la soglia della scarpata [DA TARARE].

#### Caratteristiche non a livelli

Arma, colpi e sistemi avanzati non si alzano di livello. Il fuoco, il visore e altri aspetti non hanno livelli [IN GIOCO].

### 4.10 Sistemi avanzati: passivi e attivi [IN GIOCO] salvo dove indicato

I sistemi avanzati occupano gli **slot** dello scafo: APC 4, leggero 3, Pesante 2. Si comprano in officina (170 rottami i passivi, 230 gli attivi). Si montano in uno slot libero. Si smontano restano in magazzino, senza costo.

L'officina mostra solo **due** sistemi alla volta, sempre i primi due del catalogo non posseduti, nello stesso ordine [PARZIALE: il progetto prevede un sorteggio per garage, non ancora costruito].

#### Passivi

| Sistema | Effetto | Valore | Stato |
|---|---|---|---|
| Gabbia antirazzo (cage) | riduce il danno dei razzi sul carro | −45% | [IN GIOCO] |
| Minigonne (skirts) | riducono il danno su fianchi e retro | −30% | [IN GIOCO] |
| Corazza reattiva (era) | «annulla i primi 3 colpi pesanti di ogni settore» | nessun effetto | [MANCA]: acquistabile, nessun codice lo legge |
| Visore termico (thermal) | vista ×1,4 | 50 → 70 m | [IN GIOCO] |
| Kit autoriparante (autorep) | +1,5 PV al secondo dopo 6 s senza danni | — | [IN GIOCO] |
| Rastrelliera extra (rack) | colpi trasportati ×1,5 | 30 → 45 (cannone 75) | [IN GIOCO] solo con il limite di colpi acceso; nella prova senza limite è nascosta (4.4) |
| Radar di scoperta (radar) | mostra la mappa fino a 95 m; punti nemici entro 85 m ogni 5 s | — | [IN GIOCO] |

#### Attivi (tasti 1–4)

I sistemi attivi si attivano con il loro tasto, nell'ordine di montaggio. Con due, tre o quattro slot non servono più di quattro tasti. Il codice ammette fino a sei [IN GIOCO].

| Sistema | Tasto | Ricarica | Effetto | Stato |
|---|---|---|---|---|
| Lanciafumogeni (smoke) | tasto, poi clic sinistro sul punto (destro: annulla) | 2 min | granata fino a 20 m dal carro; nube bianca di raggio 10 m per 15 s; nessuno vede attraverso | [IN GIOCO] |
| Iniettore NOS (turbo) | 1–4 | 2 min | velocità ×1,5; accelerazione ×2 per 10 s | [IN GIOCO] |
| Unità medica (medbay) | 1–4: accende e spegne | 2 min da scarica | i soldati entro 15 m dal carro recuperano 5 PV al secondo finché dura la carica di 200 PV [DA TARARE: la capienza è una proposta]; scarica, si spegne e si ricarica; spenta prima, tiene la carica che resta. Una barretta al piede del riquadro mostra la carica | [IN GIOCO] |
| Lama apripista (blade) | 1–4 | 2 min | per 10 s il carro sfonda alberi, ostacoli ed edifici davanti al muso: ogni 0,15 s toglie i voxel costruiti in una fascia profonda 1,2 m, da un gradino sopra i cingoli fino a 3,5 m; gli ostacoli lì davanti si distruggono interi, gli alberi cadono in avanti; il terreno resta. I bonus passivi di prima (−25% di danni frontali, +0,5 m di salita) sono tolti (il direttore, 18 dicembre) | [IN GIOCO] |

> **NOTA DEL DESIGNER — costi dei moduli iniziali.** Unità medica e Lama sono diventate attive ma costano ancora 170 rottami, come i passivi; gli attivi costano 230. Non li ho cambiati: il direttore non ne ha parlato [DA TARARE].
| Saldatrice automatica (repair) | 1–4 | 60 s | ripara il 35% dello scafo in 4 s (280 PV sul leggero) | [IN GIOCO] |
| Impulso radar (ping) | 1–4 | 40 s | mostra tutti i predoni entro 140 m per 6 s | [IN GIOCO] |
| Lanciarazzi a salve (salvo) | tasto, Maiusc, fino a 4 punti | 20 s | 4 razzi da 233 danni; intervallo 0,25 s; gittata 60 m; dispersione 1,2 m; raggio 1,5 m | [IN GIOCO] |

> **NOTA DEL DESIGNER — saldatrice.** Ripara 280 PV in 4 s, ricarica 60 s, costa 230 rottami una volta. Riparare in officina costa 0,5 rottami a PV: 280 PV valgono 140 rottami, ogni volta. La saldatrice è più economica di qualunque riparazione, e il progetto non la prevede [DA TARARE].

> **NOTA DEL DESIGNER — lanciafumogeni.** Il fumo blocca la vista del carro ma non il conteggio dei predoni: chi è nascosto dal fumo viene comunque notato per via del rumore [MANCA: il fumo nel contatore].

### 4.11 Danni, componenti e morte del carro [IN GIOCO] salvo dove indicato

#### Il calcolo del danno

Il modello in uso è semplice. Il danno di un colpo è:

> danno dell'arma × effetto di penetrazione × moltiplicatore della faccia (moduli e livelli) × moltiplicatore per tipo di colpo sui mezzi

- **Faccia colpita:** fronte entro 45° dal muso; retro entro 45° dal retro; il resto è fianco. Il tetto vale solo per i mortai (×1,4) [IN GIOCO].
- **Spessore:** le piastre dello scafo (caso 2.1).
- **Effetto di penetrazione:** se la penetrazione è ≥ lo spessore, il colpo fa tutto il danno. Altrimenti: AP 5%; HEAT 8%; HE il maggiore tra 5% e 30% del rapporto penetrazione/spessore; proiettili il maggiore tra 5% e il quadrato del rapporto. Il fuoco ignora la corazza.

Penetrazione delle armi dell'Orda contro il nostro carro: cannone nemico 90 mm; razzo 120 mm; bomba, mortaio, HE 15 mm; proiettile 4 mm; mitragliatrice pesante 18 mm; schegge 4 mm.

Esempi di calcolo: il proiettile (4 mm) su un leggero (60 mm) fa il 5% del danno. Il razzo (120 mm) perfora tutto tranne il fronte del Pesante (160 mm). Il cannone nemico (90 mm) perfora l'APC e il leggero ovunque, il Pesante solo di fianco (90 mm, pareggio) e di retro.

**Carro coperto (scafo nascosto):** fermo dietro una cresta, il carro subisce solo una parte del danno dal lato coperto (`hull-down`). La radio avvisa la prima volta [IN GIOCO] ma l'effetto è generico, non è la regola «Fortezza» [SOLO DOC].

**Armi leggere contro il carro:** il graffio minimo al 5% [IN GIOCO].

**Mine e colpi dal basso:** la faccia di fondo del progetto è [SOLO DOC].

> **NOTA DEL DESIGNER — modello completo.** Il progetto approvato il 2 dicembre (modello della corazza) prevede piastre inclinate, angolo di impatto, rimbalzi, overmatch e millimetri per modulo. Nel gioco c'è solo la versione semplice, e tutti gli angoli dati valgono zero [SOLO DOC].

#### Componenti: il colpo che tira un critico

Solo un colpo **diretto** di un veicolo o di un'arma nemica che **perfora** può tirare un componente. Probabilità: 0,4. Il componente dipende dalla faccia e dall'altezza del colpo [IN GIOCO].

| Componente | Effetto sul nostro carro | Durata |
|---|---|---|
| Cingolo rotto | velocità ×0,4 (il carro non si ferma) | 8 s, poi si rimette (per i nemici: 20 s e fermi) |
| Motore colpito | velocità ×0,4; 25% di prendere fuoco | fino a fine tappa |
| Serbatoio colpito | 60% di prendere fuoco | — |
| Fuoco | 20 PV al secondo per 8 s | — |
| Cannone colpito | inceppato per 5 s: il grilletto non fa nulla | 5 s |
| Pilota ferito | sterzo ×0,6 (al quadrato se grave); velocità 0,5 + 0,5 × 0,6 | fino a fine tappa |
| Cannoniere ferito | torretta più lenta ×0,6 | fino a fine tappa |
| Capocarro ferito | la radio arriva meno lontano | [PARZIALE]: mostrato nel pannello, ma il raggio radio non lo legge (caso 8.9) |
| Munizioni | si perde un terzo dei colpi; esplosione 0% | — |

- Un colpo che **non** perfora non rompe moduli.
- Motore e cannone non si distruggono mai.
- Equipaggio morto o sostituito: [MANCA].
- Riparazione dei cingoli da parte del geniere sul carro del giocatore: [MANCA].
- Il progetto dice che il carro ripara da sé i componenti danneggiati, piano, da fermo (§3.9 del design): [MANCA]. I componenti ripartono integri a ogni tappa.

> **NOTA DEL DESIGNER — il critico «gentile».** Il critico cade solo sui colpi diretti che perforano. Con tutto il resto che non perfora (quasi tutti i colpi dei predoni), il carro non si rompe mai. È la versione più gentile possibile e rende quasi impossibile che un componente si rompa in una tappa normale [DA TARARE].

#### Fuoco e acqua

- **Fuoco a terra o incendio:** 14 PV al secondo sugli uomini entro 1,3 m. Sui veicoli: ×0,15. Il fuoco sul carro scatta entro 1,8 m [IN GIOCO].
- **Acqua profonda:** blocca il carro (caso 4.2).

> **NOTA DEL DESIGNER — fuoco.** I documenti dicono 47 PV al secondo, il gioco ne fa 14. Il valore di 47 è in un file dati che nessun codice legge. Il regolamento assume 14 [IN GIOCO] (appendice D).

#### Morte del carro [IN GIOCO]

Se i PV del carro scendono a zero, la tappa è **persa** e con essa la corsa. Il messaggio è «Il carro comando è perso · tappa N», e il salvataggio viene cancellato.

- Non c'è una seconda vita, né recupero, né perdita parziale.
- Nessuna esplosione delle munizioni sul carro del giocatore (0%).
- La scena della distruzione non è stata verificata sul campo.

### 4.12 Riparazione [IN GIOCO]

- **Costo:** 0,5 rottami per PV. I pulsanti «Ripara 50» e «Ripara tutto»: se i rottami non bastano, ripara quello che può.
- **Esempi:** leggero, 800 PV = 400 rottami; Pesante, 1400 PV = 700 rottami; APC, 700 PV = 350 rottami.
- **Quando:** solo tra una tappa e l'altra (scheda Riparazioni dell'officina o caserma di campo). Il carro non si ripara da solo fra una missione e l'altra.
- **Altre fonti:** saldatrice automatica (35% in 4 s, ricarica 60 s); kit autoriparante (1,5 PV al secondo dopo 6 s senza danni); cache di missione (+30% dei PV massimi); geniere (le sue riparazioni sono sui soldati, non sul carro; l'effetto sul carro non è verificato) [PARZIALE].
- **In tappa:** il carro entra con i PV con cui è uscito dalla tappa precedente, come quota dei PV massimi.

> **NOTA DEL DESIGNER — riparazione contro reddito.** Riparare il Pesante costa 700 rottami. Una tappa media rende da 80 a 190 rottami (caso 11.7). Un Pesante danneggiato è quasi impossibile da riparare entro la corsa [DA TARARE].

### 4.13 Il carro: radio [IN GIOCO]

Vedi caso 8.9.

---

## 5.0 LA FANTERIA

### 5.1 Squadre [IN GIOCO]

| Regola | Valore |
|---|---|
| Squadre massime | **4** |
| Soldati per squadra | **massimo 4** |
| Totale sul campo | 16 uomini (quattro squadre da quattro) |
| Numerazione | le squadre hanno numeri 1–4; il doppio clic sul nome lo cambia (Invio conferma, Esc annulla) |
| Composizione | libera: qualunque mestiere, quanti se ne vuole, fino a quattro uomini (per esempio quattro cecchini o quattro medici) |

> **NOTA DEL DESIGNER — quattro e sei.** Il tetto è quattro per squadra. Il vecchio sei è abolito dal direttore il 14 dicembre. Il prototipo JS, la caserma e il rifugio dei sopravvissuti restano coerenti con quattro; l'edificio dà posto a sei uomini (caso 7.5) [DA TARARE].

I vecchi limiti di composizione sono aboliti dal direttore il 21 dicembre: un cecchino con al più un compagno, un solo medico, geniere e anticarro, due mitraglieri. Anche il cecchino nuovo resta nella sua squadra: non esce più in una squadra propria. Resta solo il massimo di quattro uomini (`economy.squad_max_size`) [IN GIOCO].

**Spostare soldati** (caso 5.1): si trascina la scheda sul «+» di un'altra squadra (entra); su un soldato di squadra piena (scambio); su un «+» vuoto (nasce una squadra nuova). Con Maiusc e F1–F4 si scelgono più squadre [IN GIOCO].

**Raggio radio:** le squadre rispondono entro 28 m dal carro (caso 8.9). Fuori dal raggio non ricevono ordini. Esploratori e cecchini hanno una radio propria e sono sempre raggiungibili [IN GIOCO]. Il progetto dice che l'esploratore ha «copertura completa»: non verificato [PARZIALE].

**Equipaggio di un mezzo:** una squadra guida il suo mezzo; da sola non si muove [PARZIALE].

### 5.2 Mestieri [IN GIOCO] salvo dove indicato

Ogni mestiere ha costo, arma e prestazioni (caso 2.3). Ecco le specialità.

**Medico**

- Cura **6 PV al secondo** ai feriti entro 6 m; va dai feriti entro 16 m.
- Ha una **borsa di 100 PV per settore**.
- Salva un uomo morto con probabilità **0,5** entro 10 m. Costa 25 della borsa. Il salvato torna al **30%** dei PV. Ogni soldato può essere salvato al massimo **due volte per settore**.
- Esperienza: 0,1 per PV curato; +4 per salvataggio.
- Cura solo fuori dal fuoco.
- Livelli 2 (*Stimolanti*) e 3 (*Sangue freddo*): [SOLO DOC].

**Geniere**

- Ripara i nostri veicoli entro 4 m, a **4 PV al secondo**, solo dopo 5 s fuori dal fuoco. Costa **0,064 rottami per PV** (la riparazione normale costa 0,5).
- Sacchi di sabbia ogni 7 s (metà se c'è un geniere).
- Granata ogni 9 s: portata 16 m, danno 133, scoppio 1,6 m.
- Carica da demolizione (*Satchel*): carica 8 kg, miccia 10 s, danno **160** agli uomini al centro (raggio circa 7,6 m), **220** ai veicoli e agli ostacoli. Apre muri, pilastri e paratoie della diga.
- Livelli 2 (*Cassetta attrezzi*) e 3 (*Cariche cave*): [SOLO DOC].

> **NOTA DEL DESIGNER — carica da demolizione.** Il progetto dice 10 m di raggio, come una granata a frammentazione; il dato dice 7,6 m. Non coincidono [DA TARARE].

**Mitragliere**

- Si ferma **4 s** (metà tempo se c'è un geniere) e costruisce un **nido**: una mezzaluna di sacchi, con un arco di ±75°, a 2 m davanti a sé.
- Dentro il nido la cadenza è più bassa; la soppressione dura **1,6 volte** di più.
- Ordine *Sopprimi il settore* (45°, 80 m): fuoco continuo senza vedere; chi è entro 5 m dalla punta del settore è inchiodato (caso 7.3) [IN GIOCO].
- Livello 2–3: [SOLO DOC] (precisione −50% in cambio di morale −50% nel cono; munizioni antifanteria al 75%).

> **NOTA DEL DESIGNER — cadenza del nido.** Nel dato la cadenza nel nido è un moltiplicatore, non un tempo. Il regolamento segue il dato: va chiarito [DA VERIFICARE].

**Cecchino**

- *Copri settore* (30°, 150 m): si appostano e sparano solo su chi entra nel settore.
- Sceglie il posto più alto (preferenza per la quota di 30 m dentro un edificio).
- Resta **a 24 m o più** dal nemico.
- Livelli: *colpo antimateriale* (rallenta un mezzo del 50% per 10 s) e *.50* (ignora i ripari leggeri, distrugge i voxel) [SOLO DOC].

**Esploratore**

- *Ricognizione*: va avanti in silenzio senza sparare, guarda e torna. Si tiene 30 m davanti al carro; riparte ogni 8 m di avanzata del carro; riprende dopo 12 s senza contatti.
- Binocolo (+50% di vista) e visore termico: [SOLO DOC].

**Fuciliere**

- *Assalta con flashbang*: vedi caso 7.5.
- Livelli 2 e 3 (flashbang −50% morale; granate): [SOLO DOC].

**Anticarro**

- *Agguato ai mezzi* (60°, 60 m): si nasconde e spara solo sui mezzi. Il razzo parte solo se la traiettoria è libera entro 2 m dal bersaglio. In un edificio cerca una finestra da cui il razzo esce.
- Campi minati (10 m): [SOLO DOC].

**Radiofonista**

- Fa da ponte radio: 18 m. Una squadra con il radiofonista guadagna morale ×1,5 [PARZIALE: il morale no].

**Mestieri evolvono così** (caso 5.3): tutti nascono recluta, al livello 0. Al livello 1 la recluta sceglie fra il fuciliere e un altro mestiere estratto a sorte: 50% esploratore, 25% geniere, 25% medico (`job.recruit.keep`, `draw`, `draw_odds`). Il mestiere nuovo, base o avanzato, parte dal suo livello 1 (il direttore, 2026-12-21); un mestiere al livello 2 può specializzarsi (fuciliere → mitragliere; esploratore → cecchino; geniere → anticarro; medico → radiofonista) [IN GIOCO].

**Restare nel mestiere** (2026-12-21): quando gli si offre il mestiere avanzato, il soldato può scegliere l'ultima riga, «Resta [mestiere]». Tiene mestiere, livello ed esperienza, sale nel suo mestiere fino a Élite e non gli si offre più nulla; la scelta passa da una tappa all'altra. La recluta non può restare: prende sempre un mestiere. La carta di un soldato pronto mostra una freccia dorata; un clic sulla carta apre la scelta, anche se il soldato è in un edificio o in un mezzo [IN GIOCO].

**La scelta nella base** (2026-12-21): fra una tappa e l'altra, nella caserma (tasto C), la sezione «Promozioni» elenca i soldati pronti con gli stessi bottoni: un mestiere offerto o «Resta». Chi non ha scelto in battaglia non perde l'occasione. Il direttore: «Sì, anche nella base» [IN GIOCO].

> **NOTA DEL DESIGNER — il progetto contraddice il gioco sulle evoluzioni.** Il progetto dice che la recluta sceglie fuciliere più uno degli altri tre, e che il medico non evolve e il radiofonista è eliminato. Il gioco offre quattro mestieri e il medico evolve in radiofonista (appendice D).

### 5.3 Gradi ed esperienza [IN GIOCO]

| Grado | XP necessaria | Bonus (per i non reclute) |
|---|---|---|
| Recluta | 0 (si ferma al grado 1) | — |
| Grado 1 (Base) | 25 | — |
| Grado 2 (Esperto) | 55 | velocità +6%; mira +10% (tetto 0,97); PV +10%; intervallo tra i colpi −7% |
| Grado 3 (Veterano) | 110 | — |
| Elite | oltre 110 (il progetto: grado 3) | velocità +18%; mira +30%; PV +30%; intervallo −21% |

*Nota: la tabella riassume il grado 3 come Veterano ed Elite. Nel gioco i gradi visibili sono Base, Esperto, Veterano, Elite, con pallini gialli da 0 a 3 sulla scheda (appendice D).*

**Esperienza guadagnata:**

| Fonte | XP |
|---|---|
| Uccisione | 10 × potenza del nemico × fattore (la potenza cresce con i PV; un predone vale circa 10, un veicolo di più) |
| Calo per uccisioni facili | −25% per ogni livello di scala (0–9) in cui il soldato supera il nemico |
| Colpo a segno | 1 |
| Campo ripulito | 8 a ogni vivo |
| Settore completato | 15 a ogni soldato che esce dal settore con il carro (8 settori = 120) |
| Primo avvistamento | 2 (esploratore o cecchino: ×2) |
| Medico | 0,1 per PV curato; +4 per salvataggio |
| Geniere | 0,05 per PV riparato; +2 per sacchi di sabbia |

- **Morale:** +8 per grado; i veterani perdono il 10% in meno di morale per grado [PARZIALE: non verificato].
- **Intelligenza delle bande (nemici):** con grado 4 o più, la squadra occupa da sola un edificio entro 14 m (caso 7.5).
- **Veterani trovati** sulla strada: si possono trovare soldati già con mestiere (dal quarto settore, con probabilità 0,3).
- **Perdita:** un veterano caduto è perso. Non c'è resurrezione.

> **NOTA DEL DESIGNER — curva dell'esperienza.** Con 10 XP per uccisione e 15 XP per settore, un fante sopravvissuto diventa Elite in circa quattro o cinque settori. Il progetto dice che l'elite si ottiene entro la corsa, ma la curva è molto più veloce della corsa media [DA TARARE].

### 5.4 Andature (tasto Z) [IN GIOCO]

L'andatura si sceglie per squadra e resta finché non cambia. Un clic destro semplice non la cambia.

| Andatura | Quota della corsa | Velocità (m/s) | Rumore (udibile dai predoni) | Contatore di avvistamento | Effetto sul tiro |
|---|---|---|---|---|---|
| **Corsa** | 1,0 | 5,25 | 25 m | ×2,0 | precisione ×0,7 in movimento (in più del ×0,5 da tiratore in movimento) |
| **Passo** (normale) | 0,6 | 3,15 | 12 m | ×1,0 | — |
| **Avanzata lenta** (chini, da riparo a riparo) | 0,35 | 1,84 | 6 m | ×0,5 | il primo colpo senza penalità di movimento [MANCA] |
| **Furtiva** (striscia) | 0,2 | 1,05 | 2 m | ×0,25 | quasi invisibili in un velo |

- Il menu degli ordini ha l'andatura in fondo (si cambia con un clic sulla riga).
- Sotto il fuoco valgono le regole della soppressione, non l'andatura (caso 7.3).
- **In salita:** oltre il 15% di pendenza la squadra perde 0,9 di velocità per ogni unità di pendenza (a 60%: ×0,6); il minimo è ×0,4.
- **Guado** (0,12–1,3 m): ×0,55. **Sabbia soffice:** ×0,75. **Acqua profonda** (1,3 m o più): non si cammina; si annega.
- **Passi:** salto in basso massimo 3 m; gradino massimo 1 m.

> **NOTA DEL DESIGNER — il Passo.** Nel progetto la velocità base della fanteria è 4,2 m/s e la corsa è più veloce. Nel gioco di oggi il Passo è l'andatura normale, a 3,15 m/s; tutte le squadre partono al Passo. I tempi delle missioni e dei test vanno ritarati [DA TARARE].

> **NOTA DEL DESIGNER — la Corsa in cifre.** La Corsa fa 25 m di rumore (quasi la portata di vista dei predoni, 32 m): una squadra che corre a 25 m dalle spalle di una banda la mette in allarme [DA TARARE].

### 5.5 Regole d'ingaggio (tasto X) [IN GIOCO]

| Regola | Effetto |
|---|---|
| **Fuoco libero** (predefinita) | spara a ogni nemico a portata e visto |
| **Rispondi al fuoco** | spara solo se la squadra è stata colpita nelle ultime 8 s |
| **Non sparare** | non spara mai di propria iniziativa; spara solo sul bersaglio ordinato (Attacca, Sopprimi) |

- Un bersaglio ordinato (Attacca) si colpisce **sempre**, qualunque sia la regola.
- Un nemico entro 10 m è risposto anche fuori dal settore tenuto.
- Il tiro cieco: gli ordini Sopprimi sparano anche senza vedere, sulla punta del settore, a 5 m di raggio.
- Il vecchio «Aggressiva» e «Vai senza sparare» sono aboliti. «Furtiva + Non sparare» li sostituisce.

> **NOTA DEL DESIGNER — due enum.** Nel codice ci sono due enum duplicati per la stessa cosa (regole d'ingaggio e postura). È un debito tecnico, non una regola: il regolamento ne tiene una sola.

### 5.6 Formazioni (tasto G) [PARZIALE]

Il tasto G cicla sei formazioni per le squadre che seguono il carro:

| Formazione | Disposizione | Effetto dichiarato | Stato |
|---|---|---|---|
| **Libera (Protezione)** | cinque posti attorno allo scafo (fronte sinistro, fronte destro, retro, fianco sinistro, fianco destro); girano col carro | nessun bonus. A carro fermo per 1,2 s le squadre prendono il riparo più vicino al posto, rivolte alla minaccia | [IN GIOCO] la geometria |
| **Colonna** | uno dietro l'altro (passo 1,8 m) | più veloce in marcia (×1,1) | [PARZIALE]: il bonus di velocità non è portato |
| **Riga** | affiancati | più fuoco in avanti (mira ×1,1), più esposti ai fianchi (danno ×1,15 di fianco e da dietro) | [PARZIALE]: i bonus non sono portati |
| **Cuneo** | a V dietro al capo | mira ×1,05 | [PARZIALE] |
| **Scaglione dx / sx** | diagonale indietro | copre il fianco; mira ×1,05 | [PARZIALE] |

Le distanze: 1,8 m tra uomini; 5 m tra veicoli di una squadra; 9 m tra squadre che seguono il carro; la riga tiene le squadre a 3 m dallo scafo. La formazione sta entro 0,55 del raggio radio. Chi è a più di 8 m dal suo posto accelera ×1,3. Il capo cammina a ×0,85 e aspetta chi è più di 3 m indietro. A meno di 7 m dalla fine del percorso, la formazione si scioglie.

- **Marcia come un corpo** [IN GIOCO]: su un ordine di movimento, il primo uomo vivo guida; gli altri tengono un cuneo dove il terreno è aperto e fanno fila (1,4 m) dove non lo è (varco, porta, gradino di 1,1 m o più).
- **Avanzata a balzi** [IN GIOCO]: una squadra che muove sotto il fuoco avanza a balzi: metà corre per 5 s mentre l'altra spara.

> **NOTA DEL DESIGNER — formazioni.** Sei pulsanti, ma solo la Libera ha effetti. I bonus numerici di colonna, riga, cuneo e scaglione non sono portati dal prototipo: cinque formazioni su sei sono quasi solo estetiche [PARZIALE].

### 5.7 Trasporto e «Seguimi» [IN GIOCO]

**Vano truppe del carro:** posti = scafo (leggero 2, APC 4, Pesante 0) + baie montate (2 per livello). Si sale entro 3 m dallo scafo. Chi è a bordo è invisibile, non spara e non viene colpito. Chi scende lo fa dietro lo scafo.

**Trasporti alleati:** il jeep ha 4 posti; il semicingolato 6 (4 usabili). Chi è su un mezzo è seduto, visibile, spara con la sua arma (peggio in corsa), senza riparo, e può essere colpito. Se il mezzo è distrutto, scende.

**Ordini ai mezzi:** muovi, muovi e guarda, attacca, segui, fermo. Non entrano in edifici, non assaltano, non fanno agguati.

**Seguimi (tasto C):** la squadra segue il carro a 6 m dietro. Se è ingaggiata (ha combattuto negli ultimi 6 s), resta nel suo riparo. Guarda verso il predone più vicino entro 60 m. Ricalcola i posti se il carro si sposta di 0,6 m o gira di 0,12 rad. Con il carro fermo da 1,2 s, va al riparo più vicino. Un cecchino in «Seguimi» tiene un posto alto a 14 m dietro il carro.

**Ritirata sul carro (ripiega):** corre al carro senza sparare, si ripara dal lato opposto ai nemici entro 45 m: scafo a 4 m, velocità ×1,25. Una squadra che perde il 50% dei suoi uomini, o ha 2,5 nemici vicini per uomo (×3 se sono veicoli), ripiega da sola, con decisione al massimo ogni 20 s [IN GIOCO].

**Fuori dal raggio radio:** chi è fuori dal raggio a fine settore resta indietro. Chi è a bordo o dentro il raggio passa al settore successivo [IN GIOCO].

### 5.8 Morte, cura, salvataggio [IN GIOCO] salvo dove indicato

| Regola | Valore |
|---|---|
| Morte | PV ≤ 0: il soldato è perso per sempre. Sulla scheda il caduto è barrato per 4 s, poi sparisce. Il posto vuoto è un quadrato nero. L'animazione del caduto è [SOLO DOC]. |
| Salvataggio | vedi il medico (caso 5.2): probabilità 0,5, entro 10 m, al 30% dei PV, massimo due volte per settore |
| Ferite fra un settore e l'altro | i soldati tornano a piena salute, «guariscono in marcia» (1,0) |
| Barella, soccorso, posto di medicazione | scartati nel progetto; [SOLO DOC] |
| Cura in campo | solo il medico, con la borsa (100 PV per settore), e solo quando la squadra non è sotto il fuoco |
| Fuoco amico | **disattivato**: nessuno è colpito dai propri, né proiettili, né esplosioni, né fuoco. Scelta del direttore [IN GIOCO] |
| Annegamento | acqua profonda oltre 1,3 m: si annega; guado 0,12–1,3 m: velocità ×0,55 |
| Piena (diga) | acqua oltre 0,5 m sui piedi trascina; corrente oltre 0,5 m/s toglie 8 PV al secondo; annega oltre 1,3 m, −20 PV al secondo |
| Schiacciamento | uno scafo schiaccia i cespugli e, nel JS, gli uomini; raggio scafo + 0,35 m [PARZIALE] |
| Reclutare o sostituire | recluta 20 rottami; un prigioniero salvato entra in squadra [IN GIOCO]. Una banda arresa e presa paga rottami ed esperienza ma non dà reclute [IN GIOCO] (`design/ia-generale.md` §2.5) |

> **NOTA DEL DESIGNER — la ferita che «guarisce in marcia».** Un soldato che esce con 20 PV dalla tappa rientra al cento per cento. Il medico non cura da solo. Questo rende il medico inutile tra le tappe [DA VERIFICARE].

---

## 6.0 ORDINI

### 6.1 Gesti [IN GIOCO]

| Gesto | Come |
|---|---|
| **Clic** (sinistro sul terreno o sul bersaglio) | ordine semplice |
| **Trascina** | clic, trascina, rilascia: punto e direzione = settore. Il trascinamento parte oltre 1,5 m |
| **Tieni** (destro tenuto per 0,3 s) | menu degli ordini: agguato, al riparo, fermi qui, speciali |
| **Tasto** | ordine con un tasto dedicato (C, V) |
| **Maiusc** | ordine accodato: tappa in coda |

**Regola generale:** l'ordine va alle squadre scelte. Conta cosa c'è sotto il cursore, con precedenza: nemico, edificio, carro, trasporto, posto di scorta, compagno, terreno. Un ordine nuovo **cancella** il precedente (compito, coda, settore, percorso, ricognizione, «seguimi»), salvo con Maiusc. Il cursore mostra l'ordine prima del clic [IN GIOCO].

**Dal 15 dicembre** i comandi funzionano sempre, guidando e comandando. Il progetto di prima chiedeva la pausa o il tasto F: la versione 03 ha cambiato [PARZIALE: la documentazione più vecchia non è allineata] (appendice D).

**Settori per ruolo:** fucilieri 90° × 50 m; mitraglieri 45° × 80 m; cecchini 30° × 150 m. Una squadra mista prende il settore più stretto. Senza questi ruoli, l'ordine ha il suo arco (90° × 60 m).

### 6.2 Tabella degli ordini [IN GIOCO] salvo dove indicato

In tutto **31 ordini**. Gli speciali di ruolo sono nel menu (tenere il destro), non su un tasto.

| Ordine (nome nel menu) | Gesto | Bersaglio | Ruoli | Veicoli | Settore | Effetto |
|---|---|---|---|---|---|---|
| Vai qui, al riparo | clic | terreno, compagno | tutti | sì | — | vanno e si mettono dietro il riparo migliore (cerca entro 3 m dal punto, max 1 m oltre la freccia), rivolti alla freccia o al nemico |
| Presidia il settore | trascina | terreno, compagno | tutti | sì | 90° × 60 m | tengono il settore; sparano a chi entra; mira ×1,15 |
| Assalto fin qui | tieni | terreno, compagno | tutti | no | — | avanzano sparando, senza riparo. Non si fermano |
| Imboscata qui | tieni (menu) | terreno, compagno | tutti | no | — | tacciono al riparo finché il nemico entra entro 0,6 × la gittata, o uno dei loro è colpito; poi aprono insieme, mira ×1,6 per 4 s. I predoni vedono l'imboscata non scattata solo entro 8 m |
| Sopprimi il settore | trascina | terreno | mitragliere | no | 45° × 80 m | fuoco continuo sulla punta, anche senza vedere; chi è entro 5 m resta inchiodato |
| Scorta: {x} | tieni | compagno | tutti | no | — | restano 5 m dietro quell'unità e la seguono |
| Tappa: vai | Maiusc (coda) | terreno | tutti | no | — | tappa del percorso, via più breve |
| Tappa: vai al riparo | Maiusc (coda) | terreno | tutti | no | — | tappa con riparo |
| Tappa: assalto | Maiusc (coda) | terreno | tutti | no | — | tappa d'assalto |
| Attacca: {x} | clic | nemico | tutti | sì | — | si avvicinano finché lo vedono a tiro (0,9 × gittata; poi nuova via ogni 2,5 s) e sparano, qualunque sia la regola |
| Soppressione su: {x} | tieni | nemico | tutti | no | — | a tiro (0,75 × gittata); fuoco continuo anche senza vederlo; ogni colpo sopprime |
| Entra nell'edificio | clic | edificio libero o nostro | tutti | no | — | entrano, sparano dalle finestre, protetti finché l'edificio sta in piedi |
| Entra e guarda quel lato | trascina | edificio | tutti | no | 90° × 60 m | come sopra, con il lato rivolto alla freccia |
| Assalta l'edificio | clic | edificio nemico | tutti | no | — | alla porta un flashbang, poi entrano |
| Esci dall'edificio | tieni | edificio, terreno, carro, nemico, compagno | tutti | no | — | escono dalla porta e si fermano |
| Esci e scendi | tieni | come sopra | tutti | no | — | esce chi è in edificio, scende chi è su un mezzo |
| Seguimi | clic | carro | tutti | sì | — | tasto C; seguono il carro dietro; se ingaggiati, combattono dal riparo (caso 5.7) |
| Sali sul carro ({x} posti) | tieni | carro | tutti | no | — | tasto V; salgono nel vano truppe |
| Scende dal carro | tieni | carro, terreno | tutti | no | — | scende chi è nel carro |
| Ripiega sul carro | tieni | carro, terreno, nemico, edificio | tutti | no | — | corrono al carro senza sparare, si riparano dietro lo scafo (caso 5.7) |
| Sali su {x} | clic | trasporto | tutti | no | — | salgono finché ci sono posti; sparano dai finestrini |
| Scendi dal mezzo | clic | trasporto | tutti | no | — | scende chi è a bordo |
| Scorta: {x} / Prendi il posto | clic | posto del carro | tutti | no | — | prendono il posto attorno al carro e lo tengono mentre il carro si muove |
| Assalta con flashbang | clic (menu) | edificio nemico | fuciliere | no | — | flashbang di 4 s, 2 per squadra per settore |
| Copri il settore | trascina (menu) | terreno | cecchino | no | 30° × 150 m | si appostano e sparano solo su chi entra |
| Ricognizione | clic (menu) | terreno, compagno | esploratore | no | — | silenzio, senza sparare; guardano e tornano |
| Cura qui | clic (menu) | terreno, compagno | medico | no | — | vanno, il medico cura, restano al riparo vicino |
| Agguato ai mezzi | trascina (menu) | terreno | anticarro | no | 60° × 60 m | si nascondono e sparano solo sui mezzi |
| Carica da demolizione | clic (menu) | terreno, edificio, edificio nemico | geniere | no | — | piazzano la carica e tornano; esplode dopo 10 s; apre muri, pilastri, paratoie |
| Fermi qui | key | nessuno | tutti | sì | — | si fermano e tengono; in edificio restano dentro |

> **NOTA DEL DESIGNER — il tasto del fermo.** «Fermi qui», come agguato e al riparo, si dà solo dal menu degli ordini: lo ha deciso il direttore il 15 dicembre 2026, con l'interfaccia v03.

> **NOTA DEL DESIGNER — il tasto E.** Il file degli ordini cita E per gli speciali armati. La documentazione dei tasti dice che E ruota la vista. Dal 12 dicembre gli speciali sono solo dal menu: E non arma più nulla [PARZIALE].

#### Ordini nel progetto, non nel gioco [SOLO DOC]

| Idea | Stato |
|---|---|
| Attacca senza inseguire | [SOLO DOC] |
| Assedia: circonda e sopprimi | [SOLO DOC] |
| Lancia fumogeno (menu) | [MANCA]: i valori ci sono (raggio 22 m, granata 4,5 m, 25 s, 2 per squadra per settore), ma nessun codice li usa |
| Lancia carica da demolizione (menu) | [IN GIOCO] come «Carica da demolizione» |
| Clic-trascina senza ordine definito | [SOLO DOC] |
| Postura «prudente», «normale», «aggressiva» | obsoleta: ora ci sono tre regole d'ingaggio |
| Colpo antimateriale, RPG come comando, mine, stimolanti | [SOLO DOC] |

### 6.3 Speciali per mestiere [IN GIOCO] salvo dove indicato

Gli speciali sono nel menu degli ordini, tenendo il destro. Il gioco li elenca nella tabella 6.2. Il regolamento li riassume qui:

| Mestiere | Speciale | Effetto |
|---|---|---|
| Fuciliere | Assalta con flashbang | flashbang di 4 s, 2 per squadra per settore; stordisce chi è dentro |
| Cecchino | Copri il settore | 30° × 150 m |
| Esploratore | Ricognizione | silenzio; guarda e torna |
| Medico | Cura qui | cura entro 6 m |
| Anticarro | Agguato ai mezzi | 60° × 60 m, solo mezzi |
| Geniere | Carica da demolizione | esplode dopo 10 s |
| Mitragliere | Sopprimi il settore | 45° × 80 m, fuoco continuo |

### 6.4 Il piano (Ctrl) [IN GIOCO]

Tenendo Ctrl, gli ordini si accodano senza partire. Le squadre dicono «Pronti, aspettiamo il via (Ctrl)». Al rilascio di Ctrl, partono tutte: ciascuna con il primo ordine, gli altri come tappe in coda, con «Via!». Se nessuna squadra aspetta, la radio dice «Nessuna squadra aspetta il via».

- Il piano non ha limite di tappe in coda.
- Una squadra che combatte da sola abbandona il compito dato dopo 40 s.
- L'imbarco e l'ingresso in edificio durano al massimo 40 s.

### 6.5 Code e tappe [IN GIOCO]

Con Maiusc, un ordine si accoda come tappa del percorso. Le tappe si eseguono in ordine. Non c'è un limite dichiarato al numero di tappe [PARZIALE].

---

## 7.0 COMBATTIMENTO

### 7.1 Tiro della fanteria [IN GIOCO]

La probabilità di colpire di un uomo che spara è:

> precisione × fattore di distanza × (0,5 se chi spara si muove) × (0,8 se il bersaglio si muove) × fattore di riparo × (1,7 se il bersaglio è un veicolo)

- **Fattore di distanza:** da 1,25 a 0,35, scende linearmente con la distanza rispetto alla gittata.
- **Fattore di riparo:** pesante 0,35; leggero 0,65 (caso 7.2).

Il proiettile vola davvero: si ferma sul primo muro o uomo che incontra. La cadenza di ogni arma varia del ±15% a caso.

**Mira prima del colpo** (il direttore, 19 dicembre 2026). Un uomo spara solo quando la sua arma punta su ciò a cui spara (entro 6°) ed è alzata. Prima di sparare a un bersaglio nuovo si gira e alza l'arma, le due cose insieme: mezzo giro richiede 0,4 s (meno, se deve ruotare meno), alzare un'arma abbassata 0,2 s. L'arma resta alzata 1,5 s dopo l'ultima mira; abbassata, torna verso dove l'uomo guarda. Finché tiene lo stesso bersaglio la cadenza è quella dell'arma: il tempo di mira pesa solo sul primo colpo di ogni scontro, al più 0,4 s. Vale per entrambi i lati e per ogni arma della fanteria: fucili, mitragliatrici, razzi, mortaio, lanciafiamme. Il colpo si vede partire dalla bocca dell'arma, nel fotogramma in cui la clip di fuoco spara. Valori in `data/base/rules/combat.toml` (`aim_max_s`, `aim_raise_s`, `aim_ready_deg`, `aim_hold_s`). [IN GIOCO] [DA TARARE]

> ESEMPIO DI GIOCO — **Fuoco di un fuciliere nemico contro un nostro fuciliere.** Il predone (precisione 0,40; per l'esempio la gittata del suo fucile è presa uguale a quella del nostro, 22 m) spara da 10 m: fattore di distanza 1,25 − 10/22 × 0,6 = circa 0,98. Il nostro uomo è fermo e dietro un muro di legno (leggero, 0,65). La probabilità di colpire è 0,40 × 0,98 × 0,65 ≈ 0,25. Ogni colpo a segno fa 20 PV, quindi 5 colpi su 100 PV bastano. Il predone spara ogni 1,4 s circa: un nostro uomo muore in circa 7 s di fuoco al 100% della probabilità, o in circa 28 s al 25% (calcolo, con il fattore di riparo solo per il bersaglio).

### 7.2 Copertura [IN GIOCO] salvo dove indicato

**Livelli di copertura:** 0 nessuna; 1 leggera; 2 pesante. La copertura moltiplica la probabilità di essere colpiti: pesante 0,35; leggera 0,65.

**Come si determina:** tra le otto celle vicine, rivolte verso la minaccia, si sceglie quella che sale da 1 a 8 m sopra i piedi. Materiale duro = pesante. Materiale morbido (legno, macerie, sacchi, rottami) = leggera. Terreno nudo con uno scalino di almeno 1 m = pesante. Un edificio conta a qualunque altezza, fino a 9,25 m. Per la mira si valutano tre celle a 1,1 m verso chi spara.

**Lo scafo come riparo:** un uomo a 2,2 m oltre il raggio di un veicolo, con lo scafo tra lui e il tiratore, ha riparo pesante [IN GIOCO].

**Tiro dall'alto:** +3% di mira per metro sopra il bersaglio, fino a +30% (a 10 m). Da 4 m sopra, si tira sopra i ripari bassi (copertura −1 livello). La vista guadagna 3% per metro, fino a ×1,5.

**Cerca il riparo:** ogni 3 s, un uomo ricontrolla; si sposta solo se il nuovo riparo supera di 4 punti quello attuale. Cerca entro 5 celle; lo spot deve essere a 1,4 m o più.

**Scudi di copertura sulla scheda:** uno scudo per squadra, che mostra il grado di riparo contro il nemico più vicino. Lampeggia per 2,5 s quando il riparo crolla [IN GIOCO].

**Cespugli e siepi:** alti 2 m. Un uomo (1,8 m) dentro è nascosto; si vede attraverso solo entro 7 m. Uno scafo li schiaccia [IN GIOCO].

**Riparo che si scheggia:** un colpo mancato scheggia un voxel morbido con probabilità 0,15 [MANCA].

**Riparo contro esplosioni:** danno ×0,55 (pesante, dal lato dello scoppio); ×0,8 (leggero) [MANCA]: il valore non è agganciato.

> **NOTA DEL DESIGNER — ripari che non si scheggiano.** Il riparo di legno, di sacchi o di macerie resta intatto per tutta la tappa. La regola per scheggiarlo è scritta ma non agganciata [MANCA].

> ESEMPIO DI GIOCO — **Il carro contro un predone dietro un riparo leggero.** Il carro spara il cannone 75 mm a 40 m contro un predone che sta dietro una balla di fieno (riparo morbido). Il cannone non ha un fattore di riparo: il colpo parte come in caso 4.5, con dispersione assestata 0,48 m, e il riparo entra solo se il proiettile lo incontra prima del bersaglio [da verificare sul campo]. Se il colpo arriva, fa 367 danni: il predone muore. Il riparo non riduce il danno dell'esplosione, perché la riduzione dietro riparo non è agganciata [MANCA].

### 7.3 Soppressione (0–100, per uomo) [IN GIOCO]

La soppressione è una barra per uomo, uguale per amici e nemici.

| Voce | Valore |
|---|---|
| Accumulo: un colpo che passa entro 1,5 m o colpisce | fucile +4; mitragliatrice +7; granata, razzo o mortaio +25 × vicinanza; cannone +40 × vicinanza (entro 2 volte il raggio di scoppio); fuoco accanto +10 al secondo |
| Riparo | pesante ×0,5; leggero ×0,75; −10% per grado |
| Recupero | 12 al secondo, dopo 1,5 s senza colpi |
| **Soppresso** (da 35) | mira ×0,6; passo ×0,7; cerca un riparo |
| **Inchiodato** (da 75) | a terra; non si muove; in campo aperto striscia al riparo più vicino a ×0,3, una volta sola; spara solo entro 10 m; perde 5 morale al secondo |
| Radio | quando la media di una squadra supera 75: «Siamo inchiodati!» |
| Mitragliere (Sopprimi) | raggio 5 m dalla punta del settore; nel nido ×1,6 di durata |

> **NOTA DEL DESIGNER — soppressione dei predoni.** Il contatore di soppressione dei predoni e il nostro sono uguali. Non è stata verificata la taratura su un combattimento reale [DA TARARE].

### 7.4 Morale (per uomo) [IN GIOCO] salvo dove indicato

Il morale parte da **65** per i nostri (reclute 55), più **8 per ogni grado**.

| Evento | Effetto |
|---|---|
| Ferita | −40 × (danno / PV massimi) |
| Compagno caduto entro 12 m | −15 |
| Caduta del capo squadra | −40 a tutta la squadra [PARZIALE: non verificato per i nostri] |
| Nemico caduto entro 12 m | +4 |
| Inchiodato | −5 al secondo |
| Calma (4 s senza perdite, non inchiodato) | +4 al secondo; ×1,25 al riparo |
| Granata flash | −25 |
| Lasciare un edificio in fiamme | −10 [SOLO DATO] |
| **Scosso** (sotto 50) | mira ×0,75 |
| **Rotto** (sotto 25) | corre e non spara [MANCA per i nostri] |
| Ripresa (sopra 45) | [MANCA] |
| Aura del carro | ×1,5 di recupero entro 15 m dal carro; ×3 per i rotti dietro lo scafo; ×1,5 con un radiofonista [MANCA] |
| Resa | una banda in rotta con uno dei nostri entro 7 m per 6 s si arrende; così anche una banda che deve ripiegare quando l'Orda non ha più strutture in piedi. Mai le ondate, la qualità 5, kamikaze e cani [IN GIOCO] (`design/ia-generale.md` §2.5) |
| Veterano che cade indietro | 10 m dal nemico [MANCA] |

> **NOTA DEL DESIGNER — morale a metà.** Ferita, morte, inchiodamento, calma e scosso funzionano. Rotto, ripresa, resa e aura del carro sono nei dati ma non nel gioco. Un soldato che sta per fuggire non fugge.

### 7.5 Edifici [IN GIOCO]

| Regola | Valore |
|---|---|
| Capienza | 6 soldati per edificio (il tetto di squadra è 4: entrano al più una squadra e mezza) |
| Posto | ogni cella dentro i muri; scelta per mestiere e quota: cecchino in alto (30 m); anticarro a 4,5 m (uno o due piani); mitragliere a 1,5 m (basso); fuciliere a 3 m; medico e geniere alla porta. Ogni metro di scarto costa mezzo punto; si ricalcola ogni 3 s |
| Dentro | mira ×1,2; chi è dentro è bersaglio ×0,55; ciò che arriva passa al ×0,7 (muri) |
| Finestre | cercano nemici entro 60 m; si fanno sparare da 1,5 m sopra il pavimento |
| Escono da soli | al fuoco: 2 incendi dentro; muri sotto lo 0,7 e sotto tiro; edificio sotto lo 0,45 dei muri (rovina): li butta fuori |
| Danno da crollo | 40 PV a ciascun espulso |
| **Assalto** (nemico dentro) | alla porta, entro 4 m, un flashbang con miccia di 1,2 s; stordimento 4 s (non sparano); raggio 4 m, anche per chi è fuori; −25 morale; 2 flash per squadra per settore; poi irruzione. Tempo massimo 40 s |
| **Corpo a corpo dentro** | ogni tick, probabilità 0,45 di colpire (×1,8 su chi è stordito); danno **100** (un colpo uccide un soldato da 100 PV) |
| Scelta autonoma | una squadra che combatte da sola, di grado medio 4 o più, con nemici entro 30 m, prende da sola un edificio libero entro 14 m, al massimo ogni 20 s |
| Distruzione | gli edifici hanno muri voxel e crollano piano per piano; massimo cinque piani (vedi 10.5) |
| Presidio nemico | solo bande addestrate (qualità superiore a 1) che pinzano o accerchiano, entro 18 m; lasciano l'edificio a 1,4 × la gittata [IN GIOCO] |

> **NOTA DEL DESIGNER — corpo a corpo.** Un colpo di corpo a corpo uccide un soldato. È una lotteria: 0,45 di probabilità per tick, un colpo, morte [DA TARARE].

> **NOTA DEL DESIGNER — capienza.** Un edificio tiene sei uomini; una squadra ne ha quattro. Due squadre non ci stanno (caso 5.1) [DA TARARE].

> ESEMPIO DI GIOCO — **Una squadra che assalta una casa.** La squadra di fucilieri, comandata con «Assalta l'edificio», va alla porta. Il flashbang ha miccia di 1,2 s e stordisce per 4 s: chi è dentro non spara e il raggio arriva anche a chi è fuori entro 4 m. Ogni flash costa 25 di morale. La squadra irrompe. Se un nemico è ancora vivo e in piedi, la lotteria del corpo a corpo decide: 45% a tick, 100 danni. Su un nemico stordito, la probabilità sale a 81%. Il tempo massimo è 40 s.

### 7.6 Esplosioni e crateri [IN GIOCO]

Il colpo scava un cratere in base alla sua carica e alla resistenza del materiale. Il raggio è la radice cubica della carica (vedi 4.7). I muri crollano per piani quando le fondamenta cedono (10.5).

- **Danni strutturali:** 3,444 di danno per colpo, con esponente 0,7; l'AP perfora con moltiplicatore 1,6 [IN GIOCO].
- **Cariche da demolizione:** 8 kg; 160 agli uomini, 220 ai mezzi e agli ostacoli [IN GIOCO].
- **Mine:** AT 467 danni nel raggio di 2,4 m (carro entro 2,35 m); AP 140 danni nel raggio di 1,6 m (uomo entro 0,9 m). L'ingegnere le vede a 10 m e le disinnesca in 3 s [IN GIOCO]. Il carro che non va oltre 1,5 m/s vede la terra smossa di una mina a 6 m e la segna. I genieri dell'Orda posano mine sulla strada maestra (12 s l'una, al massimo 4 per tappa) e dall'allarme la sbarrano con due ricci di ferro (20 s), prima sui ponti e sui guadi a portata; in crisi all'accesso del posto radio. La nostra radio ne intercetta gli ordini, e una mina posata sotto gli occhi di un nostro nasce segnata. In quiete fanno un nido di sacchi; dal livello 3 mettono una carica (8 kg, 10 s di miccia) 2 m prima dei nostri al riparo, e la radio avvisa «Carica sul muro!»; in crisi cablano il ponte della via del giocatore e lo fanno saltare quando i nostri sono a 80 m, mai con il carro sopra (`design/ia-generale.md` §2.9) [IN GIOCO].

### 7.7 Fuoco e fumo [IN GIOCO]

- **Fuoco:** tick di 0,5 s; consumo 0,12 al secondo (un'asse dura circa 8 s); diffusione 0,08 per tick (verso l'alto ×2, verso il basso ×0,5); massimo 400 fuochi. Danno 14 PV al secondo a chi sta a 1,3 m. Chi brucia scappa per 6 m.
- **Fuoco a terra:** chiazza di 1,25 m, dura 6 s, massimo 40, si propaga con probabilità 0,16, tre generazioni. Facilità: erba e bosco 1,2–1,6; terra 0,35; sabbia 0,12; duna 0,05. Le incendiarie: 24 celle al massimo, probabilità 0,35.
- **Alberi:** bruciano 16 s e si propagano a 3,2 m con probabilità 0,06. Un bosco in fiamme fa uno schermo di fumo di 4 m. Un albero cade con un colpo HE o tre AP/FR. Il Pesante spinge il 27% degli alberi vivi (sottili).
- **Fumo:** il fumo blocca la vista. Il lanciafumogeni del carro ha raggio 13 m, 25 s, gittata 40 m, ricarica 30 s [IN GIOCO].

> **NOTA DEL DESIGNER — due valori per il fuoco.** Il gioco legge 14 PV al secondo; il file dei dati ne dichiara 47, ma nessun codice lo legge. Il regolamento assume 14 (appendice D).

### 7.8 Fuoco amico [IN GIOCO]

Il fuoco amico è **disattivato**. Nessuno è colpito dai propri: né proiettili, né esplosioni, né fuoco. Nessuno trattiene il tiro per un amico. È una scelta del direttore (dal 170 in poi) e non è modificabile in gioco.

> **NOTA DEL DESIGNER — fuoco amico.** Con il fuoco amico spento, il giocatore può far esplodere una carica da demolizione accanto alle proprie squadre senza conseguenze. Il regolamento lo registra come scelta, non come bug.

---

## 8.0 PERCEZIONE E INFORMAZIONE

### 8.1 I coni di vista [IN GIOCO]

Il cono decide chi si avvista (uomini e mezzi), non il terreno: la nebbia resta a 360° attorno a ogni occhio nostro.

| Stato dell'occhio | Ampiezza del cono | Direzione |
|---|---|---|
| In marcia | 120° | direzione di marcia |
| A riposo o al posto | 120° | ruota, un giro in 20 s |
| Sospetto o in ricerca | 180° | verso il punto sospetto; la testa ruota ±60° in 8 s |
| In combattimento | 180° | verso il contatto |
| In ritirata | 120° | direzione di fuga |
| In agguato | 180° | verso la strettoia |
| Carro e mezzi | 360° | l'equipaggio guarda tutto |

- Entro 4 m si vede in ogni direzione, con linea di vista.
- Le nostre squadre: in movimento, in marcia; ferme da 5 s senza aver sparato, a riposo; altrimenti in combattimento.
- Con un settore (Presidia, cecchino), il cono è l'ampiezza del settore, al massimo 180°.

> **NOTA DEL DESIGNER — il cono del predone.** La tabella dei coni è scritta, ma i valori (120°, 180°, 20 s) sono di partenza e non sono stati giocati [DA TARARE].

### 8.2 Portate di vista [IN GIOCO] salvo dove indicato

| Occhio | Portata | Stato |
|---|---|---|
| Predone a piedi | 32 m, più 2 m per grado | [IN GIOCO] |
| Predone cecchino | 55 m | [SOLO DOC]: nessuna logica lo legge |
| Equipaggio di un mezzo predone | 38 m | [SOLO DOC]: non collegato davvero |
| Nostro soldato | 34 m | [IN GIOCO] |
| Nostro esploratore | 54 m | [IN GIOCO] |
| Nostro cecchino | 54 m | [IN GIOCO] |
| Equipaggio del carro | 50 m (il visore termico lo porta a 70 m) | [IN GIOCO] |

- **Altura:** +3% di portata per metro sopra il bersaglio, fino a ×1,5 (+50%). Vale per entrambi i lati [IN GIOCO].
- **Tempesta di sabbia:** la portata scende a 11 m (×0,32). Chi tira oltre 8 m colpisce ×0,6. Il contatore dei predoni va al ×0,5 [IN GIOCO] (caso 10.7).
- **Fumo:** blocca la linea di vista dell'occhio. Non blocca il contatore [MANCA].
- **Linea di vista:** i raggi attraversano il terreno a 1 m di risoluzione. Edifici con finestre: chi è dentro vede e si fa vedere dalle finestre.
- **Notte o luce:** [MANCA]. Non esistono regole di notte nel gioco.

### 8.3 Il contatore d'avvistamento (dei predoni) [IN GIOCO]

Ogni banda di predoni ha, per ogni squadra, per il carro e per ogni mezzo nostro, un contatore da **0 a 100**. Si aggiorna con una frequenza di circa 0,35–0,5 s.

- Se un nostro occhio è in vista e fresco (meno di 0,6 s): il contatore sale.
- Altrimenti, dopo 1 s senza chi guardi, il contatore scende di 10 punti al secondo.
- **35 o più = sospetto.** La banda va a guardare con 1–2 uomini. Il suo punto di riferimento è sbagliato di 6 m.
- **100 = visto.** Contatto vero: la banda è in ingaggio. Finché qualcuno guarda, resta a 100. Poi 8 s senza vedere porta alla ricerca, poi 20 s di ricerca, poi la banda torna al suo compito.
- **Avvistamento immediato (100):** il bersaglio ha sparato da meno di 3 s ed è in cono, portata e vista; oppure è entro 4 m con vista, in qualunque direzione. Eccezione: una squadra nostra con l'ordine Imboscata, ferma e che non ha sparato, è vista solo entro 8 m.

**Formula:** ogni aggiornamento somma (100 / 6) × fattore di distanza × fattore di andatura × fattore di riparo × fattore di luce × fattore di bersaglio × fattore di allerta. Sotto 2 punti al secondo, il contatore non sale.

| Fattore | Valori |
|---|---|
| Base | 6 s per riempire (un uomo che cammina allo scoperto, al bordo della vista) |
| Distanza | 1 al bordo della portata; 6 a distanza zero; lineare (3,5 a metà) |
| Andatura in moto (corsa, passo, lenta, furtiva) | 2,0 / 1,0 / 0,5 / 0,25 |
| Andatura da fermo (le stesse) | 0,6 / 0,6 / 0,3 / 0,12 |
| Riparo (scoperto, leggero, pesante, velo) | 1,0 / 0,7 / 0,5 / 0,3 (vale il più basso) |
| Luce | 1,0; in tempesta 0,5 |
| Bersaglio (uomo, esploratore, cecchino fermo, cecchino in moto, mezzo, carro) | 1 / 0,5 / 0,25 / 0,75 / 3 / 4 |
| Allerta della banda (tranquilla, sospettosa o in ricerca, in ingaggio) | 1,0 / 1,5 / 2,0 (in ritirata 1,5) |

**Tempi di riempimento attesi** (portata 32 m, banda tranquilla, misurati nei test):

| Andatura | Allo scoperto, al bordo | Allo scoperto, a metà | In siepe |
|---|---|---|---|
| Corsa | 3 s | 0,9 s | — |
| Passo | 6 s | 1,7 s | — |
| Avanzata lenta | 12 s | 3,4 s | — |
| Furtiva | 24 s | 6,9 s | mai (23 s per l'esploratore furtivo: 46 s) |

> **NOTA DEL DESIGNER — la furtiva è troppo severa.** Il contatore arriva da 12 a 100 in 1,4 s, con una lenta che va a 1,4 m/s. La furtiva a 0,3 m/s è praticamente inutile contro un predone al bordo: il furtivo è sbilanciato rispetto al resto [DA TARARE].

> **NOTA DEL DESIGNER — il carro si vede da lontano.** Il carro al passo fa riempire il contatore in 1,5 s al bordo. Il carro è il bersaglio più visto del gioco, ×4 [DA TARARE].

> ESEMPIO DI GIOCO — **Una squadra in Avanzata lenta sotto l'occhio di una pattuglia.** Una pattuglia di predoni in campo aperto vede la squadra a 16 m, a metà della portata di 32 m. Il fattore di distanza è 1 + 5 × (32 − 16) / 32 = 3,5. L'andatura lenta in moto vale 0,5; il terreno è scoperto (1,0); il bersaglio è un uomo (1,0); la banda è tranquilla (1,0). Il contatore sale di (100 / 6) × 3,5 × 0,5 = 29,2 punti al secondo. Sospetto (35) dopo 1,2 s: la banda manda uno o due uomini a guardare. Visto (100) dopo 3,4 s: la banda entra in ingaggio. Se la squadra passa al Passo (fattore 1,0), il tempo si dimezza: 58 punti al secondo, visto in 1,7 s. Se si ferma, il fattore da fermo è 0,3 per la lenta e il tempo sale a 6,7 s (calcolo).

### 8.4 Rumore e udito [IN GIOCO] salvo dove indicato

Chi sente è la banda (uno dei suoi uomini entro la portata). Ogni tipo di rumore arriva al massimo ogni 0,5 s. Un rumore dà un punto con errore: un sospetto o un contatto non visto.

| Rumore | Si sente a | Errore sul punto |
|---|---|---|
| Cannone del carro | 90 m | 12 m |
| Mitragliatrice e coassiale | 55 m | 8 m |
| Motore del carro, sopra il passo | 35 m | 6 m |
| Polvere del carro su terreno secco | 90 m | 15 m |
| Fucile | 40 m | 8 m |
| Cecchino | come il fucile; direzione con errore di 20°; silenzioso oltre 30 m | direzione ±20° |
| Passi: corsa / passo / lenta / furtiva | 25 / 12 / 6 / 2 m | 4 m |
| Grido d'allarme di una banda tranquilla | 25 m, da banda a banda | — |
| Colpo ricevuto da chi non è visto | direzione con errore | 12 m |

- Un tiro del predone rivela la sua posizione ai nostri per 1,5 s.
- **Il «?» rosso** per uno sparo sentito fuori vista resta 8 s, anche sulla minimappa [IN GIOCO].
- **Rumore dei nostri verso il giocatore:** non c'è un orecchio generico. Il giocatore vede il «?» solo per i colpi dei predoni fuori vista (sopra) e per le intercettazioni radio (8.8) [IN GIOCO].

> **NOTA DEL DESIGNER — la corsa a 25 m.** La corsa è rumorosa quanto la portata di vista dei predoni (25 contro 32): una squadra che corre dietro una banda la mette in allarme prima che la veda [DA TARARE].

### 8.5 Nebbia di guerra (cosa vede il giocatore) [IN GIOCO]

- Il giocatore vede i predoni solo se un nostro occhio li vede: il carro (50 m), ogni uomo dentro l'anello radio, esploratori e cecchini (sempre «sentiti»).
- **Terreno mai esplorato:** nero. **Già visto ma non osservato ora:** colore ridotto della metà, meno saturo, più freddo, con un bordo chiaro. Una tasca con sei vicini su otto esplorati conta come esplorata.
- **Radar e impulso radar** mostrano tutti i predoni per un po'; mostrano il terreno senza linea di vista.
- Il giocatore vede lo stato e il cono dei predoni visti. Dopo 30 s dall'ultima vista, resta una **sagoma grigia** («ultima posizione nota»).
- **Scheda della banda:** dopo 3 s di osservazione da un esploratore, il giocatore vede uomini, armi, radio e compito della banda [IN GIOCO] (il segnaposto grafico non è finito).
- **Raggi X:** sagome piatte delle unità dietro colline, alberi e muri [IN GIOCO].

**Stati della banda** (ciò che il giocatore legge):

| Stato | Simbolo | Colore |
|---|---|---|
| Sospettosa | punto interrogativo (?) | bianco |
| In ricerca | punto interrogativo (?) | rosso |
| In ingaggio | punto esclamativo (!) | bianco |
| In ritirata | freccia | bianco |
| Inchiodata | simbolo di inchiodamento | bianco |
| Con radiofonista | antenna con tre onde | — |

I simboli si vedono solo se un uomo della banda è visto.

**L'occhio di rilevamento** [IN GIOCO]: sopra ogni nostra squadra e sopra il carro c'è un occhio che mostra il contatore più alto tra le bande. Si apre a scatti ogni 25%: chiuso (0–24%), poi un passo a ogni quarto, fino a spalancato e rosso al 100%, con un suono di avvistamento. Non ci sono barre né tacche. L'arco di 30° attorno alla squadra mostra da dove viene la vista, sempre. Una linea sottile verso il predone compare solo se visto.

> **NOTA DEL DESIGNER — l'occhio.** Nel progetto c'era una tacca a 35, ma la versione attuale dell'occhio non ha tacche: la soglia di 35 resta solo nella logica dei predoni.

### 8.6 Informazione dell'Orda [IN GIOCO]

La catena è questa: una banda sa solo ciò che i suoi uomini vedono o sentono; la lavagna dell'Orda riceve solo i rapporti arrivati; il comandante legge solo la lavagna. Il comandante non vede la mappa vera.

| Mezzo | Chi | Tempo | Errore | Si interrompe se |
|---|---|---|---|---|
| Radio | banda con radiofonista (il secondo uomo) | 8 s | 10 m | il radiofonista è morto o inchiodato (non se corre) |
| Voce o grido | banda tranquilla al primo contatto | subito | 0 | bande entro 25 m diventano sospettose |
| Staffetta | banda senza radio, di tre uomini o più; è l'ultimo uomo vivo | tempo di corsa fino alla radio più vicina, più 8 s; consegna a 4 m | 15 m | staffetta morta o inchiodata da più di 10 s |

- Un rapporto vale 30 s sulla lavagna, poi diventa «ultima zona nota».
- Chi muore prima di riferire non avverte nessuno; restano i rumori.
- **Quante bande hanno la radio:** dipende dal livello del comandante (caso 8.7). Gli accampamenti e il posto radio la hanno sempre.
- **Silenzio radio e appello:** [SOLO DOC]. La chiave esiste ma nessun codice la usa.
- **Falle chiuse** [IN GIOCO]: ondate e sbarchi nascono tranquilli; le ondate entrano dal bordo sulla strada; un colpo dal buio dà una direzione con errore di 12 m; le minacce si vedono solo se viste; i kamikaze sono noti solo se visti; i simboli solo se visti; la ritirata parte dal punto noto; i mezzi passano dal contatore; il bersaglio solo se a 100.

> **NOTA DEL DESIGNER — regole vecchie ancora nei dati.** Il prototipo JS aveva regole di rinforzo (la banda chiama la più vicina tranquilla, 0,3 di perdita, 90 m, 8 s di ritardo) e di ritirata (0,6 di perdita). Coesistono con i rapporti e il comandante. Non si sa quale prevale [DA VERIFICARE].

### 8.7 Il comandante dell'Orda [IN GIOCO] salvo dove indicato

Ogni tappa ha **una sola mente**: il comandante. Parla dal **posto radio**, un mezzo dell'Orda chiamato «POSTO RADIO», nel campo più lontano dall'ingresso o nel luogo di maggior valore vicino all'uscita. Si distrugge con il cannone o con la carica del geniere. Senza posto radio, niente ordini per la tappa.

| Livello | Bande con radio | Pensa ogni | Ordini insieme | Riserva | Appello radio | Aggirare e seconda linea | Agguati |
|---|---|---|---|---|---|---|---|
| 1 | 25% | 12 s | 1 | 0% | no | no | 1 |
| 2 | 40% | 9 s | 2 | 15% | no | no | 1 |
| 3 | 55% | 6 s | 3 | 20% | 60 s [SOLO DOC] | sì | 2 |
| 4 | 70% | 4 s | 4 | 25% | 45 s [SOLO DOC] | sì | 2 |
| 5 (capo, battaglia finale) | 85% | 3 s | 5 | 30% | 30 s [SOLO DOC] | sì | 3 |

Il livello segue la colonna della campagna (`gen_level_cols`: 1, 1, 2, 2, 3, 3, 4, 5) ed è 5 nella battaglia finale. Il livello 4 si raggiunge alla settima colonna [IN GIOCO].

- **Sa:** la mappa e i luoghi; le bande e i compiti; solo i rapporti arrivati, con ritardo ed errore. Sa dove il giocatore entra e vuole uscire, non dove e quando sarà.
- **Luoghi:** campi, avamposti, posti d'agguato (solo nelle tappe a moduli), ponti e guadi della strada maestra, posti di blocco, diga, villaggi (tre o più case entro 30 m), alture (4 m sopra un anello di 24 m, al massimo sei). Il valore dei luoghi cala con la distanza dalla strada tra partenza e uscita [PARZIALE]: in campagna mancano strettoie e punti di vista.
- **Compiti:** Tieni, Agguato, Vedetta, Pattuglia, Blocca, Proteggi, Riserva, Rinforza, Caccia, Aggira, Ripiega.
- **Schieramento:** posto radio, campi, agguati, vedette sulle alture, blocchi, depositi e dighe e villaggi, pattuglie. La riserva resta al campo migliore.
- **Sei regole a ogni pensiero** (vale la prima che si applica): (1) sfondamento: un contatto entro 30 m da un luogo tenuto manda la riserva più vicina a rinforzare; (2) carro avvistato: la banda libera più vicina con anticarro lo caccia; (3) sbarramento: con due contatti a 10 m o più, si stima la via del giocatore e una banda blocca la strettoia successiva; (4) aggiramento (livello 3 o più): una banda ingaggiata da più di 20 s viene aggirata da un'altra, a 20 m, sul lato più coperto; (5) seconda linea (livello 3 o più, una volta per tappa): a perdite del 50% o più, le bande più lontane dall'uscita ripiegano sul 34% dei luoghi più vicini all'uscita; (6) calma: 60 s senza rapporti, le bande libere tornano al compito iniziale.
- **Gli ordini viaggiano:** per radio (3 s) alle bande con radio; a voce se una banda con radio è entro 25 m; altrimenti per staffetta. Senza nessuno, la banda resta al compito.
- **Ondate:** dal bordo, sulla strada, a caccia dell'ultimo rapporto sul carro; senza rapporti risalgono la strada luogo per luogo.
- **Posto radio distrutto:** nessun ordine, nessuna intercettazione; le bande tengono l'ultimo compito e si avvisano a voce; le ondate entrano lo stesso, ignare. Nella tappa dopo i cacciatori arrivano 90 s più tardi [IN GIOCO].
- **Posto radio preso intatto:** nessun difensore entro 14 m e uno dei nostri a piedi entro 6 m per 5 s (barra bianca sopra l'apparecchio). Le strutture dell'Orda ancora in piedi vengono segnate sulla mappa; il comandante continua a trasmettere. O l'uno o l'altro: distrutto non si prende più, preso non serve più distruggerlo (`design/ia-generale.md` §4.1) [IN GIOCO].
- **Deposito dell'Orda:** uno in ogni cortile-deposito della mappa, con la sua guardia. Si prende come il posto radio (20 rottami e una cassa di colpi), oppure si fa saltare (ogni ondata successiva della tappa ha un mezzo in meno, e le scorte del cortile bruciano). Finché è in piedi, chi ripiega ci si raccoglie [IN GIOCO].
- **Base dell'Orda:** dalla terza colonna, in quattro tappe su dieci (mai nell'ultima battaglia), l'avamposto dei predoni, dove la mappa ne ha uno, è una base: muro con un solo cancello, due torri con una vedetta ciascuna, il palo della radio, un deposito, un mezzo almeno e tre bande. Il posto radio del comandante e la riserva stanno lì. Cade come un campo. Caduta: 60 rottami (100 se non teneva prigionieri), una volta su due un sistema da raccogliere, i prossimi cacciatori della tappa tardano 120 s, il fronte dell'Orda perde una mossa (`design/ia-generale.md` §4.1) [IN GIOCO].
- **Contrattacco (livello 4 o più):** quando un campo, un deposito o il posto radio vengono presi o cadono, due bande libere vanno a riprenderseli, una volta per struttura; non in crisi, e non verso uno scontro in pausa dopo un attacco respinto. La struttura resta persa [IN GIOCO].
- **Prigione dell'Orda:** nella tappa del «soccorso» due prigionieri, e in una base su due da uno a tre (l'ultimo è uno specialista, che liberato entra al livello 1; le reclute al livello base), stanno in una gabbia accanto al campo dei predoni. Le basi senza prigionieri tengono un bottino: 40 rottami in più alla caduta. La gabbia si apre come si prende un deposito (nessun difensore entro 14 m, uno dei nostri a piedi entro 6 m per 5 s) o quando il campo cade: i prigionieri diventano una squadra nostra. Con la tappa in allarme da 90 s, il posto radio in funzione e un difensore alla gabbia, l'Orda li porta via (la radio avverte a metà). Dove la mappa non ha la gabbia il «soccorso» resta: il campo cade, due reclute si uniscono (`design/ia-generale.md` §4.1) [IN GIOCO].
- **Obiettivi nascosti:** oltre alla missione ogni tappa ne ha fino a 2 (3 dalla tappa di livello 2, 4 dal livello 3), scelti tra base, prigione, depositi dell'Orda, posto radio, depositi nascosti, relitti con un sistema e campi; il campo e la gabbia della missione solo se la tappa non ha altro, già scoperti e senza un secondo segno. Nascosto: niente sulla mappa. Voce: un cerchio dorato di 40 m con un «?», l'obiettivo è lì dentro. Scoperto: un rombo dorato sul punto, e nome, premio e distanza nella lista sotto la minimappa. Si scoprono vedendoli; con un'intercettazione che nomina un luogo entro 15 m (voce con la radio di base, scoperto con quella potenziata); prendendo in consegna una banda arresa (una struttura dell'Orda); liberando i prigionieri (prima depositi e relitti); distruggendo o prendendo il posto radio (tutte le strutture dell'Orda); tenendo un'altura (una voce per ognuno entro 80 m); assoldando gli esploratori di un borgo (quello più vicino al borgo) (`design/ia-generale.md` §4.2) [IN GIOCO].
- **Operazioni dell'Orda e pressione:** a ogni mossa sulla carta l'Orda avvia un'operazione su un settore davanti al carro, entro due mosse: avamposto in costruzione, convoglio di prigionieri o di rifornimenti (2 mosse), rinforzo del fronte, caccia al carro, ponte radio (1 mossa). Arrivata alla fine alza di 1 la pressione dell'Orda (da 0 a 5). La pressione scende di 1 se cade una base dell'Orda o se un'operazione è fermata; per ora un'operazione si ferma compiendo la missione della tappa dove è ancora in corso. Ogni punto di pressione: cacciatori 40 s prima, un uomo in più per ondata, tetto d'impegno del comandante +0,2. Sulla carta si vedono solo le operazioni scoperte (posto radio preso intatto, banda arresa presa in consegna, prigionieri liberati), in rosso sopra il settore con le mosse rimaste. Il rinforzo del fronte, arrivato alla fine, dà al suo settore la metà di pattuglie in più (tre diventano quattro, nove tredici; almeno tre), finché il settore non è giocato o superato per un'altra strada. La caccia al carro, arrivata alla fine, segue il carro: in ogni tappa i cacciatori arrivano 120 s prima (mai sotto i 60 s in tutto) e con la prima ondata entra il capo della caccia, un predone con un nome nel suo mezzo; vederlo scopre la caccia, distruggerlo la ferma (pressione −1). L'assedio a un insediamento è tra i tipi solo quando davanti c'è un insediamento di Popoli Liberi, Culto, Ratti o Disertori da prendere (prima quelli in crisi): la fazione amica lo segnala subito, quella neutrale lo fa sapere come voce; riuscito, l'insediamento è occupato dall'Orda e la sua tappa ha una base; nella sua tappa, se la milizia sta dalla nostra parte, due bande e un mezzo attaccano il borgo: la milizia a terra, il borgo è dell'Orda subito; l'attacco rotto (60% dei suoi uomini a terra) o il borgo tenuto 150 s, l'assedio è fermato (pressione −1, borgo tranquillo) e, se il carro o uno dei nostri è arrivato a 60 m, la fazione dà +20 di reputazione; con una fazione ostile lo ferma la missione della tappa. A ogni mossa le fazioni amiche dicono le operazioni sui loro settori o accanto. Il ponte radio, arrivato alla fine, coordina il suo settore e quelli collegati da una strada: lì i cacciatori arrivano 60 s prima (due ponti vicini contano una volta; mai sotto i 60 s in tutto). La sua tappa ha un'antenna alta 20 m accanto al campo dell'avamposto e il posto radio lì, con il nome «PONTE RADIO»: distrutto o preso intero, il ponte è abbattuto (pressione −1) e per le due tappe dopo i cacciatori arrivano 120 s più tardi; con il ritardo del posto radio distrutto non si somma, vale il più lungo. L'accordo dei Ratti zittisce i ponti per le sue tappe. L'avamposto in costruzione mette nella tappa il cantiere accanto al campo dell'avamposto, con una banda di genieri: uccisi tutti i genieri, o caduto il campo, l'avamposto è fermato (pressione −1) e il fronte dell'Orda perde una mossa. Finito, l'avamposto è una base sul suo settore; lì e sui settori accanto il comandante ha un livello in più (mai oltre il 4) e la tappa un campo in più; se la sua base cade, l'avamposto non c'è più. Il convoglio di prigionieri mette nella tappa un camion blindato dell'Orda con due moto, che 60 s dopo l'inizio parte dal capo della strada verso l'uscita e la percorre fino all'altro capo: preso intero (uno dei nostri a 10 m, nessuno dell'Orda vivo entro 25 m) libera due reclute, o uno specialista se il primo colpo al convoglio è arrivato quando il camion non sapeva di noi (un agguato), e la loro fazione guadagna 10 di reputazione; distrutto, ferma il convoglio ma i prigionieri muoiono; arrivato in fondo, è passato. Preso o distrutto, il convoglio è fermato (pressione −1); sulla carta va un settore indietro a ogni mossa, e la missione della tappa non lo ferma più. Il convoglio di rifornimenti è lo stesso camion: riuscito, nelle due tappe dopo le ondate dei cacciatori hanno il 20% di razzi in più; preso, il carico è dei Mercanti, che da amici pagano 50 rottami di riscatto e ci stimano di più (+15), altrimenti lo teniamo (70 rottami e una cassa di colpi, reputazione −10 con loro); distrutto, il carico brucia. Pagato il pedaggio ai Mercanti, la prossima tappa sulla strada grande ha le sue pattuglie senza quelle in più del fronte rinforzato.
- **Santuario ed enclave:** sulla tappa del Culto o dei Ratti nessuna banda dell'Orda sosta a meno di 70 m dal loro luogo, e il comandante non tiene luoghi più vicini di così (campi e depositi a parte) [IN GIOCO].

> **NOTA DEL DESIGNER — comandante inerte.** Al livello 1 la riserva è zero e un solo ordine ogni 12 s. Nei primi settori il comandante è quasi inerte. Livelli e quote sono valori di partenza, mai giocati [DA TARARE].

### 8.8 Intercettazioni [IN GIOCO] salvo dove indicato

- **Ascoltatori:** il carro vivo entro 120 m; ogni esploratore nostro a piedi entro 60 m. Si sente se un ascoltatore è entro la portata da chi trasmette o da chi riceve.
- Si intercetta ciò che passa per **radio**: l'ordine alla partenza, il rapporto del radiofonista quando si apre. Non voce, non staffetta in corsa. Con il posto radio distrutto, nulla.
- **Radio di base** (livello 0): una riga sul pannello radio, per esempio «Intercettato: banda a nord-est, ordine: bloccare».
- **Radio potenziata** (livello 1 o più): aggiunge la distanza («banda a nord, 45 m, rapporto»), un segno sul terreno, un anello sulla minimappa. Cerchio di errore di 10 m; sbiadisce in 30 s.
- **Radiogoniometria** (una linea di 20 s dal carro al posto radio, con ±15°): [SOLO DOC], non costruita.

### 8.9 Radio del giocatore: portata e comando [IN GIOCO] salvo dove indicato

**Portata radio del carro:** base **28 m**. Ogni livello di radio la moltiplica per (1 + 0,35 × livello): 37,8 / 47,6 / 57,4 m.

- **Comandante ferito:** la portata scende a ×(0,5 + 0,5 × efficienza dell'equipaggio). Il comandante ferito accorcia il raggio: il pannello lo mostra, il raggio lo legge [PARZIALE: vedi caso 4.11].
- **Radiofonista:** un anello proprio di 18 m. Relay in catena, fino a 2 × 18 m tra radiofonisti; un relay si aggancia se è entro radio + 18 m dal carro.
- **Esploratori e cecchini:** sempre raggiungibili.
- **Una squadra è in radio** se almeno un suo uomo vivo è entro l'anello, o dentro un relay, o è esploratore o cecchino.
- **Fuori portata:** gli ordini non partono; la squadra dice «Fuori portata radio: non vi sentiamo». Le squadre fuori dall'anello non danno vista alla nebbia (solo il carro e gli uomini nell'anello lo fanno) e non vengono selezionate dagli aiuti. Una squadra sola fuori radio è preferita dai predoni (×0,8).
- **Formazione di scorta:** dentro 0,55 della portata.
- **Anelli radio:** disegnati sul terreno (trasparenza 0,6; 1,0 durante gli ordini) [IN GIOCO].

> **NOTA DEL DESIGNER — il giocatore vede più lontano di quanto comanda.** La portata radio (28 m) è molto minore della vista del carro (50 m) e dei predoni (32 m). È una scelta di design, ma il giocatore vede squadre che non può ancora comandare.

> **NOTA DEL DESIGNER — squadra fuori radio.** Nessuna regola di autonomia: l'ordine semplicemente non parte. Le squadre fuori radio restano ferme, senza cercare l'iniziativa [MANCA].

---

## 9.0 L'ORDA

### 9.1 Bande e stati [IN GIOCO]

Le bande sono gruppi di predoni comandati dall'IA. Ciascuna banda ha uno stato:

| Stato | Simbolo | Significato |
|---|---|---|
| Calma | — | al posto o in ronda; avanza al prossimo punto quando tutti ci sono |
| Sospetto | ? giallo | sente o intravede: si ferma, copre, manda fino a 2 uomini; dura 12 s |
| Ingaggio | ! rosso | contatto reale |
| Ricerca | ? rosso | 8 s senza vedere (poi 20 s di ricerca); poi la banda torna |
| Ritirata | freccia bianca | caso 9.6 |

Le posture delle bande: campo (al suo posto), fortino, agguato, pattuglia, libera (caccia o rinforzo). Ogni postura ha un guinzaglio: la distanza massima dal proprio punto (campo 30 m; fortino 15 m; agguato 18 m; pattuglia 40 m). Caccia e rinforzi non hanno guinzaglio; una banda di campo o di pattuglia ingaggiata insegue ×3.

### 9.2 Dottrina: trova, inchioda, aggira, finisci [IN GIOCO]

| Qualità | Dottrina |
|---|---|
| 1 | inchioda e carica |
| 2 | più la ricerca a coppie |
| 3 | più la base di fuoco e la manovra a balzi |
| 4 | più l'aggiramento sui due lati e il fumo |
| 5 | più il contrattacco d'élite [MANCA] |

- Due nuclei (base di fuoco e manovra) da 4 uomini; spaziatura a cuneo di 2,5 m.
- La marmaglia carica quando il bersaglio è soppresso, o dopo 9 s.
- **Aggiramento:** quattro punti per lato; arco di 70–130° dal fronte; raggio di 10–26 m; cammino massimo 25 s; balzi di 8 m da copertura a copertura. Niente aggiramento se il morale della banda è sotto 50.
- **Fuoco di soppressione cieco:** la base di fuoco spara al massimo 14 s sull'ultimo punto noto.
- **Contrattacco d'élite** (gittata 45 m, perdite 33%, 30 s, attesa 40 s): [MANCA]. Nessun codice lo usa.
- **Dispersione della marmaglia** (0,3): [MANCA]. Non è letta.

### 9.3 Composizione delle bande [IN GIOCO]

Il primo uomo è sempre un fuciliere (il capo). Dal secondo, si scorre una riga di sette posti:

| Qualità | Composizione (dal secondo uomo) |
|---|---|
| 1 | marmaglia, fuciliere, marmaglia, marmaglia, fuciliere, marmaglia, marmaglia |
| 2 | mitragliere, fuciliere, lanciarazzi, fuciliere, fuciliere, fuciliere, lanciarazzi |
| 3 | mitragliere, fuciliere, fuciliere, lanciarazzi, fuciliere, mitragliere, fuciliere |
| 4 | mitragliere, fuciliere, lanciarazzi, **cecchino**, fuciliere, lanciarazzi, mitragliere |
| 5 | mitragliere, **lanciafiamme**, lanciarazzi, fuciliere, lanciarazzi, cecchino, fuciliere |

**Dottrine delle fazioni** cambiano la composizione: i Ratti hanno il 40% dei fucilieri trasformati in marmaglia e 2 cani in più (60%); il Culto trasforma fucilieri in kamikaze (30%, qualità 3 o meno) o in lanciafiamme (25%, qualità 3 o più).

**Dimensione:** la banda è decisa dal chiamante (campo, imboscata, pattuglia, ondata). Il progetto dice da 3 a 8 uomini; il gioco ne fa da 4 a 5 nelle imboscate e fino a 14 nei campi. Non c'è un tetto come quello delle nostre squadre [IN GIOCO].

**Qualità della banda:** tier + un tiro (+1 con 25%, −1 con 25%) + la correzione della dottrina, nei limiti della dottrina. Il prototipo aggiungeva 1 dalla colonna 6: tolto il 18 dicembre (`tactics.foe_q_late_col` = 0), perché l'Orda cresce di numero e il settore 7 sale già di livello.

| Dottrina | Qualità (min–max) | Correzione |
|---|---|---|
| Orda | 1–5 | 0 |
| Ratti | 1–3 | −1 |
| Culto | 2–5 | 0 |
| Disertori | 3–5 | +1 |
| Milizia (mercanti, coloni) | 2–3 | 0 |

**Effetti reali della qualità:** morale di partenza 40 / 55 / 65 / 75 / 90; attesa del nuovo capo 12 s (qualità 1) fino a 3 s (qualità 5); perdita di morale alla caduta del capo ×1,6 / 1 / 0,7 / 0,4 / 0,25 [IN GIOCO].

**Bonus di grado dei nemici:** letto dal catalogo, ma **non applicato** a PV, mira o cadenza dei predoni [PARZIALE].

### 9.4 Campi [IN GIOCO]

- **Numero per tappa:** 2 (tappa 1) fino a 4, cioè presenza nemica più 1.
- **Livello del campo i-esimo di n:** livello della tappa + i × 2 / n, massimo 3. I campi più vicini alla partenza vengono per primi.
- **Uomini per campo:** 9 (livello 1), 11 (livello 2), 14 (livello 3), più una vedetta.
- **Extra:** metà di un branco di (2 + livello) cani; kamikaze con probabilità (30 + 15 × livello)%; cecchino con (35 + 15 × livello)%; dal livello 2, sempre un mortaista, e un lanciafiamme nel 60% dei casi.
- **Vedetta:** un uomo a (+3, −7) m dal centro; mitragliere dal livello 2; fuciliere sotto; postura fortino.
- **Mezzi del campo:** dal livello 2, due moto (50%) o un buggy (il resto del 40%). Dal livello 3, carro rottame o camion (50/50), e semovente al 40%.
- **Postura:** ogni uomo al suo posto sull'anello. Le guardie lasciano il posto solo se il nemico è entro 26 m dal centro.
- **Cattura:** anello di 9 m. Un nostro soldato da solo e nessuno loro per 20 s cattura. +25% per soldato in più, fino a ×2. La barra scende a ×0,5 senza nostri. Un bunker con meno del 45% delle pareti = campo distrutto.

### 9.5 Pattuglie [IN GIOCO]

- **Prima pattuglia:** tre fucilieri di qualità 1, quattro punti su un cerchio di 12 m, a metà strada tra carro e uscita.
- **Pattuglie vaganti:** 8 × [0, 0,35, 0,7, 1,1] secondo la presenza nemica, cioè circa 0, 3, 6 o 9 pattuglie. Mai entro 50 m dalla partenza. Due uomini più da 0 a 2.
- **Tipo di pattuglia** (in ordine, secondo un tiro): banda di moto (due moto, più un buggy dal livello 2); fuciliere più cani; fuciliere più marmaglia; assalto (dal livello 2: due fucilieri, lanciafiamme, kamikaze, lanciarazzi); carro rottame più due fucilieri (dal livello 3); altrimenti squadra del livello con uno in più.

### 9.6 Imboscate [IN GIOCO]

- Dal livello 2: un gruppo (livello 2) o due (livello 3) sui migliori punti di strozzatura. Nessuna nel primo livello. Massimo tre.
- **Composizione:** due fucilieri e un mitragliere; più un lanciarazzi dal livello 2; più un fuciliere dal livello 3 (quattro o cinque uomini).
- **Scatto:** fuoco trattenuto fino a 26 m; scatta al 60% della gittata; vista solo entro 8 m.

### 9.7 Ritirata e morale della banda [IN GIOCO]

**Morale individuale:** parte da 40 / 55 / 65 / 75 / 90 secondo la qualità. Perde 40 × quota di PV per ferita, 15 per compagno caduto entro 12 m, 6 al secondo se inchiodato, 5 al secondo se il carro è entro 14 m. Guadagna 4 per nemico caduto. Sotto 50 è scosso (mira ×0,75); sotto 25 è spezzato (fugge, non spara); sopra 45 si riprende.

**Morale di banda** = media dei vivi, con il capo contato doppio:

| Soglia | Effetto |
|---|---|
| Sotto 50 | niente aggiramento |
| Sotto 30 | ripiega al punto di raduno |
| Sotto 15 | rotta: corre, non spara |
| Perdite del 60% o più | ritirata |

- **Punto di raduno:** il waypoint più lontano dal contatto, o a 30 m; se non sa nulla, il bordo più vicino.
- **Riorganizzazione:** dopo 15 s al raduno senza colpi, la banda difende lì (postura fortino). Una banda in rotta vista da bande entro 25 m: +10 morale, al massimo ogni 10 s.
- **Capo caduto:** la banda tiene la posizione per 12 s (qualità 1) fino a 3 s (qualità 5); poi il primo vivo prende il comando. Il capo ha 1,3 volte i PV.
- **Resa:** [IN GIOCO] dal passo G3c del generale (`design/ia-generale.md` §2.5). Gli arresi si prendono stando entro 6 m per 4 s: 2 rottami per uomo, 5 per lo specialista, l'esperienza di un'uccisione, un'informazione sulla mappa. Ignorati per 45 s, scappano. Chi spara sugli arresi non vede più rese nella tappa. Manca la posa a mani alzate [MANCA].

> **NOTA DEL DESIGNER — rinforzi dal prototipo.** Le regole di rinforzo e di ritirata del JS (0,3 di perdita, 90 m, 8 s; 20 s) non sono lette dal gioco, che usa il comandante. Il rinforzo vive come compito «Rinforza» del comandante [PARZIALE].

### 9.8 Ingresso delle ondate: la regola del 18 m [IN GIOCO, DIFETTO]

Il codice fa così: l'ondata entra nel punto della strada principale più lontano dall'uscita, tra i punti entro **12 m dal bordo** della mappa. Se la strada non arriva al bordo, entra dal punto di bordo più vicino alla fine della strada, sei metri dentro. **Non c'è nessun controllo della distanza dal carro o dalle squadre.** Il carro può trovarsi a pochi metri dall'ondata appena entra.

> **NOTA DEL DESIGNER — il caso dei 18 m.** Nella corsa di prova del 17 dicembre, la prima ondata (cinque cacciatori di qualità 2) è entrata dal bordo a 18 m dal carro. Tre razzi a 20, 20 e 4 m hanno distrutto il carro in 22 s; cinque uomini su otto sono caduti, e due predoni sono stati abbattuti. La scena è forzata: il carro era al 61% e l'orologio era anticipato; ma la regola è reale [MANCA: distanza minima di comparsa].

> **NOTA DEL DESIGNER — il progetto del prototipo.** Il prototipo JS faceva entrare le ondate a 58–72 m dal carro, da una direzione casuale. Il commento nel codice dice ancora «58–72 m»: è rimasto da quella regola ed è falso nel porting [MANCA].

- [MANCA] distanza minima di comparsa dal carro e dalle squadre.
- [MANCA] tempo di grazia prima dell'ingresso.

### 9.9 Orologio e ondate [IN GIOCO]

| Valore | Numero |
|---|---|
| Tempo prima dei cacciatori | **420 s**, meno 40 s per punto di pressione dell'Orda (la metà se il settore è già invaso dal fronte) |
| Intervallo tra ondate | 45 s |
| Uomini nell'ondata n | 10 + n + 0,25 × colonna: la prima 11 al settore 1, 12 dal settore 3, 13 dal settore 7; poi una in più a ogni ondata (nessun tetto) |
| Livello dell'ondata | 1 + (1 se n > 3): non sale lungo la corsa (`wave_tier_cols` = 8), i cacciatori crescono di numero |
| Qualità | secondo il livello (caso 9.3) |
| Razzi | il 60% dei cacciatori porta il lanciarazzi: prima i fucilieri, poi la marmaglia; il capo tiene il fucile |
| Aggiunte per «sapore» | cani (3 + livello) / marmaglia (4 + 2 × livello) / lanciafiamme; mezzi: due moto, camion, buggy (livello 2) o carro rottame (livello 3) |
| Orologio | corre solo mentre il settore è giocato |

- La banda entra calma e senza contatto, con il compito di caccia verso il rapporto più fresco (meno di 30 s) sulla lavagna; altrimenti su per la strada principale, a punti ogni 20 m. Radio: «L'Orda è entrata nella mappa». «L'Orda ci ha trovati» solo quando un rapporto sul carro arriva alla lavagna.

> **NOTA DEL DESIGNER — la prima ondata.** `wave_size` è la base, a cui si somma una crescita per ondata: con 10 la prima ondata è di 11 uomini. Il direttore ha chiesto i primi settori più duri (18 dicembre): erano 8.

> **NOTA DEL DESIGNER — ondate senza tetto.** Ogni ondata aggiunge un uomo, all'infinito. Le tappe lunghe diventano impossibili [PARZIALE].

> **NOTA DEL DESIGNER — velocità della tappa.** Un settore attraversato in 1–2 minuti dall'Orda contro il design di 12–15 minuti per tappa. Il progetto e il gioco non concordano sul ritmo [DA TARARE].

### 9.10 Ultima difesa [IN GIOCO] salvo dove indicato

| Valore | Numero |
|---|---|
| Ondate | 5; l'ultima porta il Capo |
| Preparazione | 60 s |
| Intervallo | 70 s; se un'ondata è respinta con più di 12 s rimasti, la prossima arriva in 12 s |
| Uomini nell'ondata k | 9, 10, 11, 12, 13 (55 in tutto; nel prototipo 78 in sei ondate) |
| Livello | 2, 3, 3, 3, 3 |
| Mezzi | un technical dall'ondata 3; il Carro del Capo con l'ultima, a 5 m davanti |
| Ingresso | dal cancello dell'Orda (uscita della mappa) verso il campo dell'esercito |
| Vittoria | battute tutte le ondate e il Capo: «L'Orda si ritira» |

- La tappa finale: 176 m, nessun campo, cinque relitti, colline, livello del comandante 5.
- **Squadre:** quattro più quattro durante l'ultima difesa (arriva l'esercito).
- [MANCA] unità speciali del finale. Il Capo come personaggio con nome e voce [SOLO DOC].

> **NOTA DEL DESIGNER — il Capo.** Il Carro del Capo ha 3000 PV e 220 mm di fronte, e arriva con undici uomini e un technical. Un giocatore con il leggero non lo ferisce di fronte. La revisione del 17 dicembre dice che il finale non è mai stato giocato per intero [DA TARARE].

### 9.11 Ricompense dei nemici [IN GIOCO]

| Evento | Ricompensa |
|---|---|
| Predone ucciso | 1 rottame |
| Mezzo distrutto | 8 rottami, da recuperare con il carro; 15% per tre colpi di munizioni; 6% per un sistema |
| Campo | 15 × livello (×1,5 se catturato; ×0,6 se distrutto); 8 XP ai vivi; 35% per colpi di munizioni |
| Relitto di mappa | 6 rottami; 2% per un sistema; 8% per colpi |
| Deposito dell'Orda preso intero | 20 rottami e una cassa di 6 colpi (se i colpi sono contati); distrutto non paga |
| Missione di tappa | 25 rottami; cache +15 |
| XP | 10 per uccisione (×3 per un mezzo); 1 per colpo |
| Uomini e mezzi delle ondate dell'orologio (i «cacciatori») | niente: né rottami, né relitto da recuperare, né XP, e non contano per gli incarichi «uccidi N predoni» (`design/ia-generale.md` §4.3). Le ondate dell'ultima resistenza pagano come gli altri |

> **NOTA DEL DESIGNER — il predone vale poco.** Un predone dà 1 rottame. Un razzo che buca l'APC toglie circa 300 PV, cioè circa 150 rottami di riparazione. Il premio per uccidere è quasi nullo rispetto al danno subito [DA TARARE].

### 9.12 Difficoltà lungo la corsa [IN GIOCO]

| Colonna | Livello | Campi | Pattuglie | Qualità |
|---|---|---|---|---|
| 0–2 | 1 | 2–3 | 0–3 | 1 |
| 3–5 | 2 | 3–4 | 3–6 | 2 |
| 6–7 | 3 | 4 | 6–9 | 2–3 |

Il PV non cresce più col livello (decisione D-2: l'Orda cresce di numero; nel prototipo ×1,0 / 1,25 / 1,5 per i fanti). Il livello del comandante è il livello del settore: satura a colonna 6. Le ultime colonne non aggiungono più una qualità (caso 9.3).

---

## 10.0 IL TERRENO

### 10.1 Pendenze [IN GIOCO]

Il carro e la fanteria hanno limiti diversi: vedi il caso 4.1 per il carro e il caso 5.4 per la fanteria. Riassunto:

| Regola | Carro | Fanteria |
|---|---|---|
| Gradino massimo | 1,5 m | 1,0 m; discesa massima 3 m |
| Pendenza | 60% in avanti, 45% di lato | oltre 100% blocca |
| Rallentamento in salita | dal 10%, −1,2 per unità | dal 15%, −0,9 per unità; minimo ×0,4 |
| Sabbia molle | ×0,6 | ×0,75 |
| Rocce | — | solo cecchino ed esploratore, fino a 12 m, a 1,1 m/s |

> **NOTA DEL DESIGNER — dislivello.** Il dislivello totale dell'altura nel progetto è 6–8 m; nel generatore di mappe della campagna il dislivello massimo è 11 m, con terrazze di 4 m. La regola del progetto non è applicata [PARZIALE].

### 10.2 Acqua, guadi e ponti [IN GIOCO] salvo dove indicato

| Corso d'acqua | Campagna (generatore v3) | Prova (moduli) [SOLO SVILUPPO] |
|---|---|---|
| Fiume: mezza larghezza | 4,2 m (+3,2 se largo) | 9–17 m (deserto 6–11; allagato 13–20) |
| Fiume: profondità | 2,6 m al centro; guado 0,7 m | 2,4 m |
| Torrente | 0,5–1,7 m di profondità; larghezza 1,2–2,6 m | 0,7 m; 3–4,5 m di larghezza |
| Stagno | profondità massima 1,6 m; massimo tre per mappa | 1,8 m al centro; 0,35 m in palude |
| Canali | mezza larghezza 3 m; profondità 1,4 m | 1,0 m; murati; né mezzo né uomo |

- **Ponti:** nella campagna non ci sono (`bridges_on = 0`): le strade attraversano con i guadi [IN GIOCO]. Nella prova: ponte di pietra (40%, una corsia), ponte crollato (50%), passerella a piedi (70%, 1,2 m) [SOLO SVILUPPO].
- **Piena (diga):** l'acqua oltre 0,5 m sui piedi trascina gli uomini (caso 5.8).
- **Un guado in piena** non produce danni e il giocatore non vede su carta quali scafi guadano [MANCA come regola leggibile].

### 10.3 Alture [IN GIOCO]

- Mira: +3% per metro sopra il bersaglio, fino a +30% (a 10 m). Da 4 m sopra il riparo, si tira sopra i ripari bassi.
- Vista: +3% per metro, fino a ×1,5 (32 m → 48 m da 17 m).
- **Postazioni d'altura tattiche** (nella campagna): fino a cinque, a 40 m l'una dall'altra, prominenza di 2,5 m. Restando 1,5 s in cima si rivelano 85 m.

### 10.4 Distruzione del terreno e dei voxel [IN GIOCO]

Tutto è distruttibile. Ogni materiale ha una resistenza (integrità, PV del voxel) e uno spessore equivalente (mm):

| Gruppo | Materiale: integrità / spessore (mm) |
|---|---|
| Terreno | terra, erba, fango 6 / 8; sabbia 6 / 6; duna 5 / 5; roccia 63 / 50; roccia rossa 73 / 45; acqua 0 / 50; fondo indistruttibile |
| Strade | asfalto 10 / 12; usurato 8 / 10; sterrata 6 / 8 |
| Muri | cemento 60 / 60; mattone 40 / 40; intonaco 30 / 25; adobe 25 / 25; legno 12 / 12 (combustibile 1,0); pavimento 45 / 40; asfalto armato 50 / 50 |
| Strutture | acciaio 70 / 40; trave 35 / 15; solaio 35 / 15; macerie 15 / 20; vetro 3 / 2; tela 5 / 1 |
| Ripari | sacchi 40 / 30; fieno 15 / 5; rottami 20 / 15; pneumatici 40 / 20 |

- **Cratere:** raggio = radice cubica (carica × 24,6 / integrità). Un FR da 105 mm (2,6 kg) scava 2,2 m nella terra, 1,2 m nel mattone, 1,0 m nel cemento [IN GIOCO].
- **Danno strutturale:** 3,444 per colpo, esponente 0,7. L'AP perfora con ×1,6.
- **Cadute:** crollo a piani: leva dei solai; danno dei pezzi 267 per metro cubo (×0,35 sui mezzi leggeri, ×0,1 sui carri). Una torre di 12 piani cade a 1,19–1,48 volte la caduta libera [IN GIOCO; molti valori sono proposte da tarare].

> **NOTA DEL DESIGNER — i valori dei materiali.** Il progetto dice che un colpo di fucile fa sei volte la sua dolcezza al muro, e che le truppe scheggiano i muri morbidi. Il primo è sul modello, il secondo non è verificato [DA TARARE].

### 10.5 Edifici: massimo cinque piani, crolli [IN GIOCO]

- **Massimo cinque piani.** Un grattacielo di sei, sette o otto piani è costruito come moncone di cinque, «tagliato dalla guerra atomica».
- Torre di città: probabilità 0,2 per lotto largo; il 40% è sparato a scheletro.
- **Dimensioni:** piano di 3,0 m; muri di 0,5 m; finestre 1,0 × 1,25 m; porta 1,5 × 2,25 m.
- **Ruderi:** 25% bruciati, 15% crollati, 20% abbandonati, il resto colpito.
- **Moduli città** (prova): 2–5 piani; rovina 35%; crollo a cumulo 10%; palazzi di 10–12 × 9–15 m [SOLO SVILUPPO].

> **NOTA DEL DESIGNER — massimo quattro piani.** Il vecchio documento cita quattro piani per gli scenari spike. È un valore di prova, superato dal progetto [DA VERIFICARE].

### 10.6 Cespugli, siepi e ripari [IN GIOCO]

**Cespugli e siepi basse:** 2 m di altezza; nascondono un uomo; l'occhio entro 7 m vede attraverso; uno scafo li schiaccia entro metà della sua lunghezza più 0,3 m. Gli alberi vivi fermano i mezzi (il Pesante spinge i sottili).

**Ripari (ostacoli):**

| Ostacolo | PV | Riparo | Note |
|---|---|---|---|
| Relitto d'auto | 400 | pesante | blocca; non schiacciabile |
| Riccio anticarro | 733 | leggero | blocca |
| Balla di fieno | 50 | leggero | blocca; schiacciabile; non lascia nulla |
| Cassonetto | 200 | pesante | — |
| Fusto | 66,7 | leggero | non blocca; schiacciabile |
| Fusto di carburante | 40 | — | scoppia: raggio 5 m, 45 danni, cratere 1 m |
| Pompa | 100 | — | — |
| Lampione | 83 | — | — |
| Cartello | 33 | — | — |
| Pozzo | 133 | — | — |

- **Riparo:** gradino di 1 m o più = pesante; materiale morbido (durezza 0,5 o meno) = leggero.
- **Fattore dei colpi in riparo:** ×0,35 (pesante), ×0,65 (leggero). **Danno da scoppio:** ×0,55 (pesante), ×0,8 (leggero) [MANCA: non agganciato].
- Gli ostacoli sono poligoni, non voxel: il carro ne schiaccia alcuni.

> **NOTA DEL DESIGNER — siepi come ripari.** La siepe bassa nasconde e non ripara. Nella prova c'è un argine di 1,75–2 m che nessuno scavalca; un muretto di 1 m che la fanteria scavalca e il carro no [SOLO SVILUPPO].

### 10.7 Tempesta di sabbia [IN GIOCO]

Solo nelle tappe di bioma deserto della campagna, e non in tutte: ogni tappa desertica tira a sorte una volta, col suo seme, se avrà tempeste (`[storm] chance` in `config/game.toml`). Conta il bioma del settore, non l'aspetto della mappa: le terre bruciate vestono l'aspetto del deserto ma non hanno tempeste.

| Regola | Valore |
|---|---|
| Tappe desertiche con tempeste | 1 su 2 (`chance` 0,5) |
| Primo avviso | 70–130 s dall'inizio, solo nelle tappe che ce l'hanno |
| Poi | ogni 150–240 s, solo in quelle tappe |
| Avviso radio | 6 s prima |
| Crescita | in 8 s, piena dopo 60 s, cala in 10 s |
| Vista | ×0,32 (34 m → 11 m) |
| Tiri oltre 8 m | ×0,6 (vale per tutti, anche per l'Orda) |
| Contatore dei predoni | ×0,5 |

> **NOTA DEL DESIGNER — tempesta in ogni mappa (corretto 2026-12-21).** Prima la tempesta seguiva il bioma dell'aspetto della mappa: le terre bruciate usano l'aspetto «deserto», e così avevano sempre la tempesta, come ogni tappa desertica. Ora segue il bioma del settore e c'è in metà delle tappe desertiche (`tests/storm_sectors.rs`) [IN GIOCO].

> **NOTA DEL DESIGNER — la tempesta.** Il progetto del deserto è scritto per le mappe a moduli. L'effetto nella campagna è unico per bioma e non cambia la geografia [PARZIALE].


### 10.8 Diga, frane, mine [SOLO SVILUPPO] salvo dove indicato

I tre elementi sono costruiti nella prova a moduli.

- **Diga:** lago di raggio 26–30 m, profondità 5 m, a 15–22 m sopra la gola; diga di cemento di 2 m; paratoia di acciaio 4 × 3 m. Cede quando manca più dell'8% dell'acciaio (una carica di 8 kg nella nicchia dà l'11%: un HE ben piazzato). Il campo sotto la diga va sott'acqua con 0,6 m dopo 26 s, con 1,06 m dopo 2 minuti.
- **Frane:** massimo due per tappa. Un HE o una carica entro 5 m dalla cima con cratere di 0,5 m o più. Cicatrice di 10 m, profondità 1,5 m; cumulo di 12 m × 2,8 m + 6 blocchi; danno di 150 agli uomini e 180 ai mezzi. Il carro non supera il cumulo finché un HE non lo scava.
- **Mine:** AT 467 danni (raggio 2,4 m); AP 140 (raggio 1,6 m). Nella prova, campo minato di 30 × 10 m davanti al campo, con 5 AT e 8 AP. **Nella campagna** ci sono mine e IED lungo le strade (467 e 233 danni) [IN GIOCO].
- **Carica da demolizione del geniere** contro una diga o un argine: solo nella prova; nella campagna va bene come ordine, ma il bersaglio tipico non c'è.

### 10.9 Biomi: quanto cambiano la tattica [PARZIALE]

| Bioma (campagna) | Cosa cambia | Stato |
|---|---|---|
| Deserto | alberi quasi assenti (0,12); mesa; sabbia; tempesta; polvere dei cingoli; capanne di adobe | [IN GIOCO] |
| Bosco | più alberi e arbusti (1,0); più fuoco; fuoco 1,0 | [IN GIOCO] |
| Ghiaccio | neve sui tetti; quasi non brucia (combustibilità 0,15); laghi | [IN GIOCO] |
| Cenere | terra bruciata; luce spenta; culto | [IN GIOCO] (la luce non cambia nulla) |

Il progetto vuole che ogni bioma abbia una tattica propria: scoperto il deserto, ripari hedge il bocage, urbano la città, alture la montagna [SOLO DOC]. La prova a moduli ha questo; la campagna no [MANCA].

> **NOTA DEL DESIGNER — biomi di carta.** Nella campagna, un bioma cambia il colore e il combustibile; il tiro e il movimento restano uguali. La revisione del 17 dicembre lo dice: i biomi sono «ancora vecchi» [PARZIALE].

---

## 11.0 CAMPAGNA ED ECONOMIA

### 11.1 La carta della regione [IN GIOCO]

- **Nodi:** 24 (22 settori, la partenza, il campo dell'esercito).
- **Posizioni:** i nodi sono distribuiti sulla carta; la distanza minima tra due nodi è 0,24.
- **Strade:** collegano nodi vicini senza incrociarsi; al massimo quattro uscite per nodo.
- **Profondità** (colonna): da 0 a 7, a partire dalla partenza.
- **Presenza nemica:** da 1 a 3.
- **Rottami:** da 1 a 3 per nodo.
- **Avamposto:** probabilità 0,30 per nodo [IN GIOCO] (nei dati: non attivo).
- **Strada principale:** il percorso più corto tra partenza ed esercito. Lungo questa strada passano i mercanti.
- **Città:** due nodi, più i vicini con probabilità 0,5.
- **Pozzi e passi:** tre di ciascuno. I pozzi non stanno in città; i passi non stanno in città né nei pozzi.
- **Forma della tappa:** un passo è una valle; altrimenti aperta 55%, valle 15%, conca 30%.
- **Lato della tappa:** valle 224 m; altre 160, 192 o 208 m; campo dell'esercito 176 m.
- **Seconda geografia:** probabilità 0,4 se compatibile.
- **Tappa di partenza:** presenza 1, rottami 2, fazione dei coloni tranquilla, nessun avamposto, missione soccorso, layout rurale o villaggi.
- **Campo dell'esercito:** presenza 3, avamposto, missione ultima difesa.

> **NOTA DEL DESIGNER — la lunghezza della corsa.** Il progetto dice otto tappe per la via corta e quattordici per la via lunga, circa 3 ore di gioco e 12–15 minuti a tappa. Il gioco non ha un numero fisso: il giocatore sceglie la strada, e la corsa finisce dove finisce la strada [PARZIALE/diverso dal progetto].

### 11.2 Il fronte dell'Orda [IN GIOCO]

- Il fronte è una linea verticale curva sulla carta, a un limite che avanza a ogni mossa del giocatore.
- **Velocità del fronte:** un passo per mossa, alla velocità del carro lungo il cammino più corto. Il fronte parte circa tre mosse dietro la partenza: sul percorso più corto, il giocatore ha sempre circa tre mosse di vantaggio.
- **Settore dietro il fronte:** perso per sempre. Non si può tornare in un settore che il fronte raggiunge con la mossa.
- **Settore raggiunto prima dal fronte** («invaso»): il timer dei cacciatori dimezza, 420 → 210 s. Il progetto dice: ondate subito [PARZIALE].
- **Rallentare il fronte** con missioni, sabotaggi o accordi: [MANCA]. Solo un insediamento fiorente può trattenere il fronte per una mossa.
- Il giocatore non muore sulla carta. La tappa è l'unico luogo di sconfitta.

> ESEMPIO DI GIOCO — **Una mossa sulla carta.** Il giocatore è a tre nodi dalla partenza su un percorso di quattro strade. Il fronte si muove di un passo, come il carro. Il settore davanti al fronte diventa invaso: il timer scende a 210 s. Se il giocatore torna indietro verso un settore già superato dal fronte, non può: quel settore è perso.

### 11.3 Fazioni e insediamenti [IN GIOCO]

Cinque fazioni: mercanti, coloni, disertori, culto, ratti (più l'Orda).

| Regola | Valore |
|---|---|
| Radicamento | coloni sui nodi con pozzi; mercanti sulla strada principale; culto nel deserto e nella cenere; ratti nelle città; disertori nei passi |
| Zona iniziale | almeno 3 nodi (+1 con probabilità 0,5); forza iniziale da 2 a 4 |
| Stati di un insediamento | fiorente, tranquillo, in crisi, occupato, distrutto |
| Crisi | un insediamento di coloni, culto, ratti o disertori in crisi non cade da solo: lo prende solo l'assedio dell'Orda (`design/fazioni.md` §4.2); i banchi dei mercanti in crisi, dopo 2 turni, sono presi da un vicino forte o bruciati |
| Espansione | fazione di forza 4–5: probabilità 0,35 per turno |
| Ritirata | fazione di forza 1 cede un settore di confine con probabilità 0,30 |
| Sconto fiorente | −15% sui prezzi |
| Forza persa | −1 ogni due settori che il fronte toglie; un insediamento già preso dall'Orda con l'assedio non conta di nuovo, e nessuna fazione lo razzia |
| Pedaggio dei mercanti | sulla strada principale, prezzi ±15% (meno per gli amici) |
| Guerra | battaglia in corso nel settore con probabilità 0,5; 150 s per respingere l'assalto prima della crisi |
| Reputazione | amico da +30 (scala da −100 a +100); sconto massimo 35% |
| Lavoro per una fazione | +45 rottami; pedaggio dei disertori 40; raid sui coloni dopo 30 s; ricognitori dei ratti a 60 m |

> **NOTA DEL DESIGNER — la politica è di prova.** I numeri della politica sono ereditati dal JS e mai tarati (35%, 30%, 15%, 0,25 + 0,08 per forza) [DA TARARE].

Notizie: le ultime 24 righe sono sulla carta del viaggio [IN GIOCO].

### 11.4 Tipi di missione [IN GIOCO]

Ogni nodo ha una missione, pescata una volta sola (con peso). Una missione prima della colonna minima vale un'alternativa.

| Missione | Peso | Colonna minima | Obiettivo | Paga (rottami) |
|---|---|---|---|---|
| Campo | 0,17 | — | un campo cade (preso o ripulito) | 25 |
| Soccorso | 0,13 | — | liberare i prigionieri; due si uniscono come reclute | 25 |
| Cache | 0,12 | — | il carro arriva sul posto | 25 + 15 = 40 |
| Tenere il punto | 0,12 | — | tenere il punto (raggio 16 m) per 120 s; attacchi ogni 28 s di 4 + n uomini; l'uscita resta chiusa | 25 |
| Scorta | 0,12 | — | 5 profughi seguono il carro, tutti vivi all'uscita | 10 × profugo (50) |
| Sabotaggio | 0,12 | 2 (invece di Campo) | far saltare il deposito di carburante (4 scoppi da 300 danni, raggio 3 m) | 25 |
| Caccia | 0,10 | 2 (invece di Cache) | uccidere il signore della guerra (mezzo con ×1,6 PV) | 25 |
| Uscita | 0,12 | ripiego | solo arrivare all'uscita | 0 |
| Ultima difesa | — | — | solo nel nodo finale | — |

- **Missione completata:** Invio lascia subito la tappa [IN GIOCO].

> **NOTA DEL DESIGNER — la missione Cache.** Il premio della missione Cache è 25 + 15, ma la cassa nascosta trovata in mappa dà 45 rottami e 6 colpi. Due voci con lo stesso nome (appendice D).

**Piste** (catene di missioni su più tappe): tre piste (il colonnello scomparso, la mappa del deposito, il Macellaio). Due iniziano a inizio corsa. Premi: colonnello (scorta promossa, +60 rottami); deposito (riparazioni, rastrelliere piene, un sistema, +80); Macellaio (+140, ogni fazione +10, un sistema) [IN GIOCO; il passo «sabotaggio» è solo «un punto da raggiungere» finché il deposito non c'è: PARZIALE].

**Incontri su strada:** una o due persone per tappa; finestra di 7 m; visti a 46 m. Ventuno schede. Esempi: sopravvissuti (reclute), cecchino (60 rottami), medico (30), guardia con mitragliera (80), riparazione dei mercanti (50, +50% integrità), modulo gratis (90), contrabbando (40: con probabilità 0,6 dà +65; con 0,4 esplode), deposito sepolto (0,6 dà +35; 0,4 è una mina), segnale radio (30) [IN GIOCO].

### 11.5 Dentro la tappa: l'orologio e le missioni [IN GIOCO] — vedi capitoli 9.9 e 9.10

Il timer dell'Orda, le ondate e l'ultima difesa sono descritti al capitolo 9.

### 11.6 Esito della tappa [IN GIOCO]

- **Vinta:** il carro arriva a meno di 10 m dall'uscita; il giocatore preme Invio per uscire. Con la missione compiuta basta Invio; con una missione non compiuta, Invio non esce (eccetto il tenere il punto, che chiude l'uscita).
- **Persa:** i PV del carro scendono a zero. La corsa finisce. Le squadre distrutte con il carro vivo non sono una sconfitta.
- Non esiste una sconfitta a tempo: l'Orda sale di ondate, ma non annienta da sola.

### 11.7 Rottami: entrate e uscite [IN GIOCO] salvo dove indicato

**Partenza:** 40 rottami.

**Entrate (faucet):**

| Fonte | Valore |
|---|---|
| Predone a piedi ucciso | 1 |
| Veicolo nemico distrutto | 8 (pagato come relitto) |
| Campo ripulito | 15 × livello (15 / 30 / 45) |
| Campo preso | ×1,5 (22 / 45 / 68) |
| Campo distrutto | ×0,6 (9 / 18 / 27) |
| Relitto raccolto | 6 (da 0 a 3 relitti per tappa) |
| Cassa nascosta | 45 più 6 colpi (vedi nota 11.4) |
| Missione di tappa | 25 (cache +15; scorta 10 × 5) |
| Premio di pista | +60 / +80 / +140 |
| Eventi su strada | +20 (armi dei disertori), +35 (deposito), +65 (contrabbando al 60%) |
| Lavoro per una fazione | +45 |
| Moduli da bottino | campo 12%; tecnica 6%; relitto 2% |

**Stima:** una tappa media rende circa 170–260 rottami se si ripulisce tutto (calcolo: tre campi di livello 2, 2 e 3: 105; circa 25 predoni; relitti circa 12; missione 25; cache da 0 a 90). La revisione stima 80–190 per tappa e 640–1500 per una corsa di otto tappe [DA TARARE].

**Uscite (sink):**

| Voce | Costo (rottami) |
|---|---|
| Recluta (ogni nuovo soldato) | 20 |
| Soldato arruolato su strada | fucile 30; cecchino 60; mitragliere 55; medico 50; geniere 50; radiofonista 45; esploratore 40; anticarro 110 |
| Mezzi | jeep 140; semicingolato 220; carro leggero 340; cacciacarri 360 |
| Rimpiazzo di un caduto | 20 (recluta); mezzo al prezzo del mezzo |
| Riparazione del carro | 0,5 per punto di integrità (a blocchi da 50, o tutto) |
| Sistema standard | livello n costa 50 × n: 50, 100, 150 = 300 a sistema; 2700 per tutti e nove |
| Sistema avanzato passivo | 170 |
| Sistema avanzato attivo | 230 (170 × 1,35) |
| Arma principale | cannone 75 mm 280; 105 mm 460; lanciagranate 180; lanciarazzi 380; lanciafiamme 200; railgun 650; laser 520; obice 500; lanciarazzi multiplo 420; cannoncino 25 mm gratis |
| Colpi | 5 (HE) o 7 a colpo; riempire il 75 mm (30 colpi) costa circa 210 |

> **NOTA DEL DESIGNER — 2700 contro 80–190.** Per tutti i sistemi servono 2700 rottami. Una corsa media, con 8 tappe, rende meno di un livello 3 di tutto. Quasi tutto va in riparazioni e colpi [DA TARARE].

> **NOTA DEL DESIGNER — una recluta vale meno di un predone.** La recluta fa 3,5 danni al secondo; il predone comune 4,7. La recluta costa 20; il predone frutta 1. L'economia non compensa le perdite della fanteria [DA TARARE].

### 11.8 La caserma [IN GIOCO]

- **Reclute:** 20 rottami ciascuna. Fino a quattro squadre da quattro uomini (otto nell'ultima difesa).
- **Rimpiazzi:** ogni caduto è rimpiazzato da una recluta, 20 rottami.
- **Mezzi alleati:** jeep, semicingolato, carro leggero, cacciacarri (caso 2.4).
- **Riparazione:** 0,5 rottami per punto di integrità.
- **Sulla carta del viaggio:** c'è solo la caserma; l'officina è all'uscita della tappa [PARZIALE].

> **NOTA DEL DESIGNER — doppio punto d'acquisto.** L'officina (dopo la tappa) e la caserma sulla carta (tasto C) fanno le stesse cose. La scheda Caserma dell'officina rimanda alla carta [PARZIALE].

### 11.9 L'officina [IN GIOCO]

Tre schede: Mezzo (livelli, arma, sistemi avanzati, colpi); Caserma (squadre); Riparazioni.

- **Sistemi avanzati:** solo due alla volta (caso 4.10). Il progetto dice che l'officina dovrebbe avere un garage sorteggiato, non ancora costruito [PLACEHOLDER].
- **Colpi:** acquistabili a rottami, a colpo (caso 4.6).
- **Carro tutto al massimo** (con arma): circa 4000 rottami, contro 40 di partenza.

> **NOTA DEL DESIGNER — la scelta dei sistemi.** La scelta dei sistemi è così stretta (due alla volta, sempre gli stessi) che il giocatore non sceglie mai. Il regolamento lo registra come placeholder [DA TARARE].

### 11.10 Persistenza tra le tappe [IN GIOCO]

| Elemento | Cosa passa |
|---|---|
| Carro | integrità come quota dei PV massimi; rientra con il massimo tra 1 e la quota arrotondata. Non si ripara da solo |
| Rottami | tutti |
| Equipaggiamento | livelli, arma, sistemi e colpi nelle rastrelliere |
| Soldati | solo i vivi che sono entro 28 m dal carro (o a bordo); i morti vanno in «caduti» e la caserma li rimpiazza; quelli fuori portata restano indietro (perduti) |
| Salute dei soldati | **non** passa: tornano al 100% («guariscono in marcia») |
| Esperienza e grado | passano; +15 a ogni soldato vivo che esce col carro |
| Nomi | passano, con il loro volto |
| Mezzi di squadra | un trasporto distrutto nella tappa va perso |
| Tra corse | solo gli sblocchi; nessuna forza passa |

### 11.11 Sblocchi tra le corse [PARZIALE]

**Progressi che restano tra una corsa e l'altra** (salvati a parte): si sblocca uno scafo alla volta.

| Traguardo | Richiesta | Apre |
|---|---|---|
| Oltre metà strada | raggiungere il settore 4 | Carro leggero |
| Sfasciatecniche | distruggere sei tecniche in una corsa | Carro leggero |
| L'Orda respinta | vincere l'ultima difesa | Carro da battaglia |
| Terra bruciata | ripulire sei campi in una corsa | Carro da battaglia |

> **NOTA DEL DESIGNER — un traguardo è impossibile.** Il traguardo «Sfasciatecniche» non si può ottenere: il calcolo delle tecniche distrutte è sempre a zero. Il carro leggero si sblocca quindi solo con «Oltre metà strada» [MANCA: bug].

- Solo i due scafi si sbloccano. Armi, soldati e fazioni non si sbloccano [MANCA].

### 11.12 Fine della corsa [IN GIOCO] — vedi 12.3–12.4

---

## 12.0 CONDIZIONI DI VITTORIA E SCONFITTA

### 12.1 Vittoria di una tappa [IN GIOCO]

Il carro raggiunge l'uscita (meno di 10 m) e il giocatore preme Invio. Se la missione non è compiuta, l'uscita si apre ugualmente, salvo la missione «tenere il punto», che la chiude. Si passa alla carta del viaggio; il salvataggio viene scritto.

### 12.2 Sconfitta di una tappa [IN GIOCO]

I PV del carro scendono a zero. La tappa è persa; la corsa finisce. Messaggio: «Il carro comando è perso · tappa N». Il salvataggio viene cancellato.

**Non è una sconfitta:** le squadre distrutte con il carro vivo.

### 12.3 Vittoria della corsa [IN GIOCO]

L'ultima difesa: si battono tutte e sei le ondate e il Capo. Messaggio: «L'Orda è respinta!». Il salvataggio viene cancellato.

> **NOTA DEL DESIGNER — la fine.** Vittoria e sconfitta usano lo stesso pannello di numeri. Non c'è un punteggio [PARZIALE].

### 12.4 Sconfitta della corsa [IN GIOCO]

Il carro muore in una tappa. Non c'è seconda vita, né recupero, né perdita parziale. Il salvataggio viene cancellato.

### 12.5 Cosa non esiste [MANCA]

- Sconfitta a tempo: non esiste.
- Punteggio di fine corsa: non esiste.
- Pannello distinto per vittoria e sconfitta: non esiste.

---

## APPENDICE A — COSA MANCA

Ogni caso [MANCA] e [SOLO DOC] del regolamento, raggruppato per sezione.

**Sezione 2 (componenti)**
- 2.1: cinque scafi su otto (hovercraft, mech e altri) [MANCA].
- 2.1: abilità degli scafi — Mordi e fuggi (leggero) [MANCA]; Fortezza (pesante) [MANCA]; Sbarco (APC) [PARZIALE].
- 2.4: tecnica, camion, carro di supporto alleati [SOLO DOC].
- 2.4: un APC o trasporto corazzato nemico [MANCA].
- 2.4: semicingolato, due posti inutilizzati (non è un caso mancante, ma un dato da correggere) [DA TARARE].
- 2.5: lanciarazzi e cecchino — livelli [SOLO DOC].
- 2.3 (mestieri): livelli 2 e 3 di medico (Stimolanti, Sangue freddo), geniere (Cassetta attrezzi, Cariche cave), mitragliere, cecchino (antimateriale, .50), esploratore (binocolo, termico), fuciliere (flashbang −50%, granate) [SOLO DOC].
- 2.3: radiofonista, morale ×1,5 (aura) [MANCA].
- 2.6: colline a terrazze [SOLO DOC]; lotti più vari e punti d'interesse per bioma [MANCA]; 2–4 impianti della città [MANCA]; biomi con tattica propria nella campagna [MANCA].

**Sezione 3 (sequenza di gioco)**
- 3.1: salvataggio a metà tappa: non esiste (scelta) [IN GIOCO].

**Sezione 4 (carro)**
- 4.4: limite di magazzini per scafo [MANCA]; armi del progetto, dieci su venti (Super Gatling, cannone 120 liscio, doppia canna, tamburo, alta velocità, mortaio, lancia-mine, filoguidato, a ricerca, arco elettrico, cannone a gas) [MANCA].
- 4.4: tutte le armi del foglio e i loro livelli in gioco (2026-12-18); manca il limite di armi per scafo [MANCA].
- 4.6: quarto colpo HE nella rastrelliera: non c'è (scelta) [DA VERIFICARE].
- 4.7: «attraversa i muri leggeri» per l'incendiario [PARZIALE]; «demolisce edifici» per le schegge [DA TARARE].
- 4.8: mitragliatrice pesante dell'APC [MANCA].
- 4.9: corazza reattiva, lame, gonne, millimetri per livello: valori morti [SOLO DOC].
- 4.10: corazza reattiva (era) [MANCA].
- 4.10: garage sorteggiato per l'officina [PARZIALE].
- 4.11: modello completo della corazza (piastre inclinate, angolo, rimbalzi, overmatch, millimetri per modulo, tetto, fondo, mine) [SOLO DOC].
- 4.11: Fortezza, Sbarco, Mordi e fuggi: vedi sezione 2.
- 4.11: il carro ripara da sé i componenti (§3.9 del progetto) [MANCA].
- 4.11: equipaggio morto o sostituito [MANCA]; riparazione dei cingoli da parte del geniere [MANCA].
- 4.11: capocarro ferito → raggio radio [PARZIALE].
- 4.11: scena della distruzione del carro [non verificata].
- 4.12: effetto del geniere sul carro [non verificato].
- 4.2: ponti in campagna [SOLO SVILUPPO].

**Sezione 5 (fanteria)**
- 5.1: colori delle squadre [SOLO DOC] (non verificati nel codice).
- 5.1: capo squadra per le nostre squadre [non verificato].
- 5.1: esploratore con «copertura completa» [PARZIALE].
- 5.2: mestieri, livelli 2 e 3 [SOLO DOC] (vedi sezione 2).
- 5.2: cadenza del nido del mitragliere [DA VERIFICARE].
- 5.4: il primo colpo senza penalità di movimento della lenta [MANCA].
- 5.6: bonus numerici di colonna, riga, cuneo, scaglione [PARZIALE].
- 5.7: squadra fuori radio: regola di autonomia [MANCA].
- 5.8: barella, soccorso, posto di medicazione [SOLO DOC]; animazione del caduto [SOLO DOC]; resa dei nemici [IN GIOCO], la posa a mani alzate [MANCA].
- 5.8: ferita che guarisce in marcia: da verificare [DA VERIFICARE].

**Sezione 6 (ordini)**
- 6.2: attacca senza inseguire [SOLO DOC]; assedia [SOLO DOC]; lancia fumogeno nel menu [MANCA]; clic-trascina senza ordine [SOLO DOC]; colpo antimateriale, RPG come comando, mine, stimolanti [SOLO DOC].
- 6.2: tasto E per gli speciali armati [PARZIALE].

**Sezione 7 (combattimento)**
- 7.2: riparo che si scheggia [MANCA]; riduzione dei danni da esplosione dietro riparo [MANCA].
- 7.4: morale — rotto (sotto 25) [MANCA per i nostri]; ripresa [MANCA]; aura del carro [MANCA]; resa [MANCA]; veterano che cade indietro [MANCA]; lasciare un edificio in fiamme [SOLO DATO].
- 7.7: fumo nel contatore dei predoni [MANCA].
- 7.5: la lotteria del corpo a corpo: da tarare (vedi appendice B).

**Sezione 8 (percezione)**
- 8.1: cono dei predoni con valori di partenza [DA TARARE].
- 8.2: portata del cecchino predone 55 m e del mezzo predone 38 m [SOLO DOC].
- 8.2: notte e luce [MANCA].
- 8.2: fumo che blocca la vista ma non il contatore [MANCA].
- 8.5: segnaposto grafici della scheda banda [PARZIALE].
- 8.6: silenzio radio e appello [SOLO DOC].
- 8.7: radiogoniometria [SOLO DOC]; comandante, livelli 3–5, appello [SOLO DOC]; luoghi di campagna senza strettoie [PARZIALE].
- 8.8: radiogoniometria [SOLO DOC].
- 8.9: capocarro ferito e raggio radio [PARZIALE]; squadra fuori radio [MANCA].
- 8.9: visore termico dell'esploratore [MANCA].

**Sezione 9 (Orda)**
- 9.2: contrattacco d'élite [MANCA]; dispersione della marmaglia [MANCA].
- 9.3: rango dei nemici (bonus) [PARZIALE].
- 9.4: presidi pre-collocati nelle case [MANCA]; modulo di bottino dai campi [MANCA].
- 9.7: resa dei prigionieri [MANCA].
- 9.8: distanza minima di comparsa dell'ondata [MANCA]; tempo di grazia prima dell'ingresso [MANCA].
- 9.9: ondate senza tetto [PARZIALE].
- 9.10: unità speciali del finale [MANCA]; il Capo come personaggio con nome e voce [SOLO DOC].
- 9.11: la finta del livello 5 del comandante [MANCA].

**Sezione 10 (terreno)**
- 10.2: ponti nella campagna [SOLO SVILUPPO]; un guado in piena non ha regole leggibili [MANCA].
- 10.1: dislivello dell'altura 6–8 m (progetto) non applicato [PARZIALE].
- 10.6: scoppio dietro riparo, fattore dei colpi in riparo [MANCA].
- 10.9: biomi con tattica propria, nella campagna [MANCA].

**Sezione 11 (campagna)**
- 11.1: numero di tappe, durata, via corta e lunga [PARZIALE].
- 11.2: rallentare il fronte con missioni e sabotaggi [MANCA]; ondate subito sui settori invasi [PARZIALE].
- 11.4: piste, passo del sabotaggio [PARZIALE].
- 11.7: prezzi dei sistemi (costo uguale per tutti) [DA TARARE]; colpi sulla carta [PARZIALE].
- 11.8: officina e caserma duplicate [PARZIALE].
- 11.9: garage sorteggiato [PARZIALE].
- 11.10: cosa resta tra le corse: solo gli sblocchi [MANCA].
- 11.11: sblocchi di armi, soldati, fazioni [MANCA]; traguardo «Sfasciatecniche» [MANCA: bug].
- 12.5: sconfitta a tempo, punteggio, pannello di fine corsa [MANCA].

---

## APPENDICE B — VALORI DA TARARE

| # | Valore | Dove (caso) | Perché è sospetto |
|---|---|---|---|
| 1 | Mitragliere: 13,3 danni ogni 0,16 s, precisione 0,30 | 2.3, 2.5 | circa 25 danni al secondo contro 8 del fucile: domina la fanteria |
| 2 | Cecchino: portata 80 m, vista 54 m, 93,3 danni | 2.3 | serve un esploratore per usarlo; due colpi uccidono un nostro soldato |
| 3 | Anticarro: 110 rottami, razzo da 316,7 danni, ricarica 8 s | 2.3 | un colpo uccide qualunque fante; è il mestiere più caro |
| 4 | Lanciarazzi a 380 rottami, penetrazione 180 mm, ricarica 2,6 s | 4.4 | batte il cannone 75 mm in ogni confronto contro i mezzi |
| 5 | Railgun: 900 danni, penetrazione 320 mm, prezzo 650 | 4.4 | buca qualunque cosa dell'Orda; è l'arma più forte al prezzo più alto |
| 6 | Velocità del proiettile: 200 m/s (JS 70; scheda 750–900) | 4.5 | valore di gioco scelto nel porting |
| 7 | Coassiale: 16,7 danni a 11 colpi al secondo | 4.8 | circa 183 danni al secondo sulla carta: domina le squadre |
| 8 | Saldatrice: 280 PV per 230 rottami, ricarica 60 s | 4.10 | più economica della riparazione in officina (140 rottami per 280 PV) |
| 9 | Costo uguale per i nove sistemi (50, 100, 150) | 4.9, 11.7 | non c'è scelta dove spendere |
| 10 | Il Pesante con 160 mm di fronte | 2.1 | quasi immune al 75 mm; solo il 105 mm lo ferisce di fronte |
| 11 | Carro rottame con 100 mm di fronte | 2.5 | il HEAT da 75 mm non lo perfora di fronte (99 contro 100) |
| 12 | Carro del Capo: 3000 PV, 220 mm di fronte | 2.5, 9.10 | un giocatore con il leggero non lo ferisce di fronte |
| 13 | Razzo dell'Orda: 233 danni ogni 6 s | 2.5 | tre colpi distruggono l'APC e il leggero |
| 14 | Moto: 5 mm di corazza e torretta a 400°/s | 2.5 | segnaposto |
| 15 | Fanteria nemica: 4 mm di penetrazione | 2.5 | innocua contro il carro: il carro non teme i fanti |
| 16 | Carica da demolizione: raggio 7,6 m contro 10 m nel progetto | 5.2 | il progetto e il dato non coincidono |
| 17 | Contatore del predone: furtiva a 0,3 m/s; da 12 a 100 in 1,4 s | 8.3 | la furtiva è inutile contro un predone al bordo |
| 18 | Carro fermo visto da 16 m a 1,5 s | 8.3 | il carro è il bersaglio più visto |
| 19 | Corsa a 25 m di rumore, a 32 m di vista | 5.4, 8.4 | una squadra di corsa mette in allarme prima di essere vista |
| 20 | Corpo a corpo in un edificio: 100 danni, 45% a tick | 7.5 | un colpo uccide un soldato |
| 21 | Capienza dell'edificio: 6 uomini contro squadre da 4 | 7.5 | due squadre non ci stanno; il progetto dice quattro |
| 22 | Recluta: 3,5 danni al secondo; predone comune 4,7 | 11.7 | una recluta vale meno di un predone; costa 20 |
| 23 | Predone: 1 rottame di premio | 9.11 | un razzo che buca l'APC costa circa 150 rottami di riparazione |
| 24 | Sistemi: 2700 rottami per tutti e nove, contro 80–190 di entrate a tappa | 11.7 | una corsa media non paga nemmeno il livello 3 di tutto |
| 25 | Riparazione del Pesante: 700 rottami | 4.12 | più di una tappa intera di entrate |
| 26 | Crescita dell'esperienza: Elite in quattro o cinque settori | 5.3 | la curva è più veloce della corsa |
| 27 | Orologio dei cacciatori: 420 s; ondate ogni 45 s senza tetto | 9.9 | una tappa dura 1–2 minuti; il progetto dice 12–15 |
| 28 | Ondata che entra a 12 m dal bordo, senza controllo del carro | 9.8 | il caso dei 18 m: il carro può essere distrutto subito |
| 29 | Mezzi del campo: moto da 150 PV con la torretta | 2.5, 9.4 | segnaposto |
| 30 | Cadenza di ricarica del nido: moltiplicatore nel dato, tempo nel progetto | 5.2 | non è chiaro cosa sia |
| 31 | Politica delle fazioni (35%, 30%, 15%, 0,25 + 0,08 per forza) | 11.3 | ereditati dal JS, mai tarati |
| 32 | Il comandante al livello 1: riserva zero, un ordine ogni 12 s | 8.7 | quasi inerte nei primi settori |
| 33 | Il livello 2 del sorteggio dei mestieri: fucilieri dal livello 2 | 9.3 | composizione «dura» per le squadre dei predoni |
| 34 | Il fuoco: 14 PV al secondo, o 47 nel dato | 4.11, 7.7 | il dato da 47 non viene letto |
| 35 | La coassiale e il fuoco amico spenti | 4.8, 7.8 | scelta del direttore: da confermare |
| 36 | Armi senza limite di colpi: cadenze `free_reload_k` (armi pesanti ×1,25–×1,5) | 4.4 | punto di partenza mai giocato. Al banco il 75 mm vince ogni corsa anche a 9 s di ricarica: P7–P9 rossi per troppa facilità (`production/qa/evidence/senza-limite/banco.md`) |

---

## APPENDICE C — SOLO NELLA PROVA MAPPE

Tutto ciò che esiste solo nella prova a moduli (menu «Sviluppo: mappe»), e non nella campagna. Il menu avvia un nuovo processo; la prova non ha campagna, officina, missione di settore né economia: è uno scontro singolo.

- **Generatore a moduli:** tessere di 32 m; 9 × 9 tessere (288 m); allungata con probabilità 0,4 (12–13 tessere lunghe × 7–8 larghe, 384–416 × 224–256 m).
- **Aspetti:** verde (peso 0,5); deserto (0,25); allagato (0,25); città (0,25); montagna (0,25).
- **Grammatica campagna (3 impianti):** Bocage (0,45); Campi e fiume (0,25); Cascina a corte (0,30). Argine di 1,75–2 m; muretto di 1 m; siepe bassa; cancelli di 5,5 m; varchi a piedi di 1,5 m ogni 18 m; carrareccia incassata di 0,5 m.
- **Grammatica deserto (4 impianti):** Mare di dune, Piana e mese, Uadi, Oasi (0,25 ciascuno). Spazio aperto, tratti scoperti fino a 80 m; dune di sabbia molle (carro ×0,6, fanti ×0,75); uadi profondo 2,5–5 m; tempesta; campi minati nell'Oasi.
- **Grammatica montagna (4 impianti):** Altura fortificata, Salita al passo, Gola e diga, Altopiano a gradoni (0,25 ciascuno). Alture da prendere; strade a tornanti del 9%; canaloni solo fanti; frane; diga e piena.
- **Grammatica città (1 impianto):** Quartiere in rovina. Quattro per quattro isolati da circa 62 m; strade di 10 m; palazzi di 2–5 piani; androni di 3 m solo fanti; barricate di 1,75 m e 0,75 m; imboscate dentro i palazzi.
- **Diga:** lago di raggio 26–30 m; profondità 5 m; diga di cemento di 2 m; paratoia di acciaio 4 × 3 m; cede al di sotto dell'8% dell'acciaio; cengia di 6 m; campo sotto 0,6 m d'acqua dopo 26 s.
- **Frane:** massimo due per tappa; cumulo di 12 m; 150 danni agli uomini e 180 ai mezzi.
- **Mine:** campo minato di 30 × 10 m; 5 AT e 8 AP.
- **Ponti:** in pietra (40%, una corsia di 4 m); caduto (50%); passerella a piedi (70%, 1,2 m).
- **Fiumi, stagni, canali:** valori del caso 10.2 (colonna «Prova»).
- **Strade:** carreggiata di 4 m in un deserto; svolte a tornanti del 9%; strada secondaria del 10%.
- **Lotti:** ruderi 0,06; fattoria 0,08; bosco 0,30; campo 0,28; prato 0,28.
- **Città:** palazzi di 10–12 × 9–15 m; rovina 35%; crollo a cumulo 10%; 2–5 piani.
- **Parte dei moduli:** fiume, rovine, fattoria, avamposto, trincea, bosco, campo, prato, partenza, uscita.
- **Cariche da demolizione** contro la diga o l'argine (il bersaglio tipico).
- **Il comandante nella prova** resta a livello 1 (il comandante non comanda nel laboratorio di IA).

---

## APPENDICE D — CONTRADDIZIONI TRA DOCUMENTI E GIOCO

| # | Argomento | Documento dice | Gioco fa | Come lo tratta il regolamento |
|---|---|---|---|---|
| 1 | **Coassiale automatica** | il progetto: mai, a nessun livello | prima del 11 dicembre sparava da sola in comando; ora solo a tasto tenuto. Restano due campi morti (`coax_auto`) | il regolamento segue il gioco: solo a tasto tenuto (4.8) |
| 2 | **Fuoco** | 47 PV al secondo (dato) | 14 PV al secondo (config) | 14. Il dato da 47 non è letto da nessun codice (`rules/fire.toml` non è collegato). Verificato nel codice |
| 3 | **Colpo HE** | la casella HE è il colpo HE (documento tasti) | la casella HE è il colpo HEAT; l'HE non è in rastrelliera | HEAT. L'HE è dato morto |
| 4 | **Ingresso delle ondate** | 58–72 m dal carro (commento nel codice, progetto del prototipo JS) | 12 m dal bordo, nessun controllo del carro: il caso dei 18 m | il gioco; il commento è stantio |
| 5 | **Squadre** | sei soldati per squadra (vecchio) | quattro | quattro (direttore, 14 dicembre) |
| 6 | **Capienza dell'edificio** | sei uomini | sei (squadre da quattro) | sei; due squadre non ci stanno |
| 7 | **Cache** | la missione Cache paga 25 + 15 | la cassa nascosta in mappa dà 45 + 6 colpi; i documenti dicono due per mappa, un'altra fonte una | non risolto (vedi 4.6, 11.4) |
| 8 | **Casse di munizioni** | una per mappa, sei colpi | due per mappa | una per mappa, dal documento di base; da verificare |
| 9 | **Tasti della fanteria** | le tabelle più vecchie: Z fermi, R agguato, C riparo, B sali, E speciali, 1–9 per le squadre, V piano, N andatura | versione 03: Z andatura, X regole, C seguimi, V sali, Ctrl piano, F1–F4 squadre, H tutte | versione 03 |
| 10 | **Tasti del carro** | V per il piano (vecchio) | Ctrl (versione 03) | Ctrl; i commenti nel codice dicono ancora V |
| 11 | **Tasto G** | G è «segui» (documento degli ordini) | G è il ciclo delle formazioni; «seguimi» è C | G è formazione; C è seguimi |
| 12 | **Radiofonista** | eliminato dal progetto; il medico non evolve | il mestiere esiste; il medico evolve in radiofonista | il gioco; il progetto va aggiornato |
| 13 | **Reclute** | la recluta sceglie fuciliere più uno dei tre (esploratore 50%, geniere e medico 25%) | quattro mestieri, scelta libera | il gioco |
| 14 | **Velocità della fanteria** | 4,2 m/s (base); corsa più veloce | Passo di default, 3,15 m/s; corsa 5,25 | il gioco; i tempi vanno ritarati |
| 15 | **Corsa, «run_speed»** | run_speed 1,25 m/s (documento percezione) | 5,25 m/s (4,2 × 1,25); 1,25 è il moltiplicatore | 5,25 m/s; il documento ha un'unità sbagliata |
| 16 | **Esploratore fuori radio** | copertura completa | non verificato; esploratori e cecchini sono sempre raggiungibili | da verificare |
| 17 | **Formazioni** | sei formazioni con bonus | solo la geometria; i bonus non sono portati | solo la geometria (PARZIALE) |
| 18 | **Riparo che si scheggia** | 0,15 per colpo mancato | non agganciato | [MANCA] |
| 19 | **Fumo e predoni** | il fumo blocca la vista; i predoni non lo vedono | il fumo blocca solo la linea di vista | come il gioco |
| 20 | **Abilità degli scafi** | Sbarco, Mordi e fuggi, Fortezza | nessuna implementata; l'imbarco esiste ma non è l'APC | [SOLO DOC] |
| 21 | **Armatura** | modello completo approvato il 2 dicembre (piastre inclinate) | versione semplice; angoli a zero | semplice (SOLO DOC il resto) |
| 22 | **Mestieri** | medico, geniere, fuciliere, esploratore; radiofonista eliminato | gioco come sopra | il gioco |
| 23 | **Scheda dei gradi** | Base, Esperto, Veterano, Elite (pallini 0–3) | come il progetto | — (il caso 5.3 riassume il grado 3 come Veterano ed Elite) |
| 24 | **Orda a 420 s** | tappe da 12–15 minuti, Orda più lenta | Orda a 420 s, ondate ogni 45 s; tappa attraversata in 1–2 minuti | il gioco; da tarare |
| 25 | **Numero di tappe** | via corta 8, lunga 14; tre ore | nessun numero fisso | da decidere (PARZIALE) |
| 26 | **Mappe della campagna** | regole di mappa approvate l'11 dicembre; 300 m; generatore a moduli | generatore v3 (vecchio); 160–224 m; moduli solo nella prova | generatore v3 |
| 27 | **Tetto dei piani** | massimo quattro (vecchio spike) | massimo cinque | cinque |
| 28 | **Altura** | ai_high_max 12; high_sight 1,2 / 10 (tre valori) | high_sight del gioco (game.toml): +3%/m, ×1,5 | valori del gioco; due altri sono residui |
| 29 | **Alberi e portata** | tabella con 34 m per tutti | esploratore 54 m (nascosto a 36 m, non 22 m) | il gioco |
| 30 | **Regola dei rinforzi** | rinforzi JS (0,3 di perdita, 90 m, 8 s) e ritirata (0,6) | il comandante con i rapporti | il comandante; le regole JS sono dati sovrapposti |
| 31 | **Penetrazione dei razzi** | razzo dell'Orda 120 mm; anticarro (il nostro) 180 mm | ok | — |
| 32 | **Il cannone nemico** | 90 mm (penetrazione del cannone del carro nemico) | ok | — |
| 33 | **Carica da demolizione** | 10 m, come una granata a frammentazione | 7,6 m; 160 agli uomini, 220 ai mezzi | 7,6 m (dato) |
| 34 | **Esplosione dietro riparo** | ×0,55 (pesante), ×0,8 (leggero) | non agganciato | [MANCA] |
| 35 | **Colpo antimateriale e .50 del cecchino** | nel progetto | non nel gioco | [SOLO DOC] |
| 36 | **Campi in un nodo** | 2–4 campi | 2–4 (presenza più 1) | ok |
| 37 | **Traguardo «Sfasciatecniche»** | ottenibile | impossibile: il conteggio è sempre a zero | bug: [MANCA] |
| 38 | **Il tasto E** | E ruota la vista (documento tasti) | E arma gli speciali (documento ordini) | dal 12 dicembre gli speciali sono solo dal menu; E non arma |
| 39 | **Coassiale: danni al secondo** | 186 (documento economia) | 183 (calcolo sul dato) | 183 (calcolo) |
| 40 | **Penetrazione dei tiri** | — | il fucile dell'Orda 4 mm; il nostro cannone 110 mm | — |

---

## APPENDICE E — FONTI

Percorsi relativi alla cartella del progetto. Dove serve, il riferimento riga è tra parentesi.

| Sezione | Cosa | File principali |
|---|---|---|
| 1.0 | scala, tempo, vittoria e sconfitta | `config/game.toml` (sezioni del tempo e dell'unità); `src/systems/mission.rs:277–291`; `design/loop.md` |
| 2.1 | scafi | `data/base/upgrades.toml:7–52`; `data/base/rules/tank.toml:6–58`; `src/systems/hull.rs:109–140, 176–190`; `src/systems/loadout.rs:522–603` |
| 2.2–2.3 | armi e mestieri | `data/base/units.toml:12–109`; `data/base/weapons.toml:5–110`; `data/base/rules/soldiers.toml`; `data/base/jobs.toml` |
| 2.4 | mezzi alleati | `data/base/units.toml:111–158`; `data/base/rules/vehicles.toml:21–25` |
| 2.5 | unità dell'Orda | `data/base/units.toml:160–364`; `data/base/weapons.toml:147–289`; `data/base/armour.toml`; `data/base/rules/horde.toml` |
| 2.6 | mappe e biomi | `data/base/lands.toml`; `config/modules.toml`; `src/world/mod.rs:339, 562`; `src/main.rs:162–199`; `src/campaign/title.rs:118` |
| 3.1–3.4 | sequenza | `src/campaign/mod.rs:238, 367, 643–740`; `src/campaign/run.rs:21, 120–173`; `src/campaign/workshop.rs:206`; `src/campaign/field.rs` |
| 3.5 | comandi | `design/interfaccia-v01.md` §6 (versione 03); `design/tasti.md`; `src/presentation/tank_view.rs:151` |
| 4.1–4.3 | movimento | `config/game.toml:208–250`; `src/systems/tank.rs:471–515` |
| 4.4–4.5 | cannone e mira | `config/game.toml:251–333`; `src/systems/gunnery.rs:411–545`; `data/base/weapons.toml:309–515`; `data/base/rules/tank_weapons.toml` |
| 4.6–4.7 | colpi e cariche | `data/base/rounds.toml`; `config/game.toml:37, 186–204, 335`; `src/config.rs:704` |
| 4.8 | coassiale | `data/base/weapons.toml:46–56`; `data/base/rules/tank_weapons.toml:4–17`; `data/base/rules/combat.toml:16–31`; `src/systems/combat.rs:152–156`; commit `f38132f` |
| 4.9–4.10 | sistemi | `data/base/rules/upgrades.toml`; `data/base/upgrades.toml:6–230`; `src/systems/active.rs:3–9, 69–76`; `src/presentation/workshop.rs:34–36`; `src/systems/loadout.rs:509–684` |
| 4.11 | danni e componenti | `src/systems/combat.rs:859–862`; `src/horde/fire.rs:480–530`; `src/systems/armour.rs:485–515`; `src/systems/own_damage.rs`; `data/base/rules/damage.toml:21–92`; `data/base/rules/tactics.toml` |
| 4.12 | riparazione | `data/base/rules/economy.toml`; `src/systems/loadout.rs:732–745`; `src/campaign/barracks.rs:168–182` |
| 5.1–5.8 | fanteria | `config/orders.toml`; `data/base/rules/jobs.toml`; `data/base/rules/tactics.toml`; `data/base/rules/progression.toml`; `src/systems/jobs.rs:155–186, 358–441`; `src/systems/formation.rs:11–12, 96–124`; `src/systems/infantry.rs:441, 585, 941` |
| 6.1–6.5 | ordini | `config/orders.toml`; `src/presentation/aids.rs:850–887`; `design/interfaccia-v01.md` §6 |
| 7.1–7.8 | combattimento | `src/systems/combat.rs:794, 822–830, 1603, 1809`; `data/base/rules/combat.toml`; `data/base/rules/ai.toml:66–79`; `config/game.toml:927–940, 1381–1386`; `data/base/rules/soldiers.toml:28–33` |
| 8.1–8.9 | percezione | `design/percezione-informazione.md`; `data/base/rules/ai.toml:102–146`; `data/base/rules/sight.toml`; `src/systems/fog.rs:81, 346`; `src/systems/combat.rs:771, 1426, 1770, 1905, 2901`; `src/systems/command.rs`; `src/horde/command.rs`; `src/presentation/notice_view.rs` |
| 9.1–9.12 | Orda | `src/systems/ai.rs:527`; `src/campaign/sector.rs:17, 213–306, 350–410, 628–662, 921–980`; `src/horde/mod.rs:112, 119, 158`; `src/horde/trades.rs:258–359`; `src/horde/fortress.rs`; `src/horde/command.rs`; `data/base/factions.toml:35–67`; `data/base/encounters.toml`; `data/base/rules/horde.toml` |
| 10.1–10.9 | terreno | `config/game.toml` ([tank], [infantry], [combat], [storeys], [structures], [material], [slides], [water], [flood_men], [bushes], [fire], [storm]); `data/base/rules/world.toml`; `data/base/obstacles.toml`; `src/systems/bushes.rs`; `src/world/house.rs:190`; `design/collapse-progressive.md`; `design/terrain-rules.md` |
| 11.1–11.12 | campagna | `data/base/rules/campaign.toml`; `data/base/rules/economy.toml`; `data/base/rules/missions.toml`; `data/base/rules/factions.toml`; `data/base/rules/trails.toml`; `src/campaign/region.rs:284–345, 393–455, 449–548`; `src/campaign/territory.rs`; `src/campaign/intel.rs:351–420`; `src/campaign/hull.rs:181–190`; `src/campaign/run.rs:120–160`; `src/campaign/economy.rs:10–26` |
| 12.1–12.5 | vittoria e sconfitta | `src/systems/mission.rs:277–289`; `src/campaign/mod.rs:652–684, 817–823`; `src/campaign/run.rs:172–175`; `src/campaign/sector.rs:970–975` |
| Appendici B–D | valori e contraddizioni | `production/qa/revisione-giocabilita-2026-12-17.md` (revisione); `production/qa/evidence/revisione-2026-12-17/campagna-settore/corsa.txt:19`; `production/session-state/active.md` |

*Documento generato il 17 dicembre 2026 dalle note di estrazione del regolamento; le sezioni sono verificate contro la configurazione, il codice e i documenti di design alla data della stesura.*
