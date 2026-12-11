# Regole delle mappe: campagna temperata

**Approvate dal direttore il 2026-12-11**, strato per strato (R0-R10). È il seguito di [piano-generatore-mappe.md](piano-generatore-mappe.md),
approvato il 2026-12-10: prima lo schema tattico in 2D, poi il terreno che lo rispetta. Le decisioni di partenza sono in
[mappe.md](mappe.md) e nella sezione 8 del piano.

Queste regole riprendono dalle regole precedenti (`terrain-rules.md`, `bridge-rules.md`) solo ciò che il direttore ha
deciso con parole sue: la natura curva e le opere geometriche, le città in pianura, la gerarchia delle strade, i ponti
e i guadi sull'asse della strada. Il resto delle regole precedenti è superato.

Ogni regola ha una **misura** e una **soglia**. Le soglie sono provvisorie (approvate il 2026-12-11) e stanno nei file
di dati, non nel codice. Si regolano guardando le tavole dell'atlante (passo G1).

---

## Revisione 1 (2026-12-11, dopo la prima prova di G3)

Il direttore ha giocato le prime tappe (commit fd6ede1) e le ha giudicate irrealistiche, piatte e schematiche: le mappe
devono essere **realistiche, piacevoli da vedere e piene di spunti tattici**. Le sue decisioni (2026-12-11):

- **rilievo:** scarpate e crinali che bloccano i mezzi, e anche colline più alte, non tutte, con un intervallo di
  altezze;
- **strade:** su una griglia più stretta, ortogonali o a 45°; possono essere asfaltate, ma l'ambientazione è
  post-apocalittica, quindi rovinate, sbiadite, danneggiate in vari punti;
- **fiume:** può non esserci; se c'è, può biforcarsi, cambiare sezione e fare anse.

Le regole sotto sostituiscono le parti di R1-R5 che contraddicono.

### Rv1. La tappa riempie la mappa (sostituisce parte di R1)

- Il mondo del gioco è quadrato: la tappa ne occupa **tutto** il quadrato, da bordo a bordo. Niente fasce vuote.
- La tappa **allungata** è un corridoio nel quadrato: ai lati il terreno sale dietro una scarpata o un crinale lungo il
  viaggio, con boschi e campi. Si vede e si raggiunge a piedi, ma i mezzi restano nel corridoio.

### Rv2. Le vie sono strade vere, da bordo a bordo (sostituisce parte di R2.1 e R5)

- Ogni via entra dal **bordo d'ingresso** ed esce dal **bordo d'uscita**, ognuna nel suo punto: niente ventaglio da un
  solo ingresso. La via Strada è quella da cui entra il carro.
- Ogni strada è fatta di **rettilinei a 0°, 45° o 90°** rispetto al viaggio, raccordati da **archi** (raggio 20-30 m la
  principale, 10-15 m la secondaria, 6-10 m la pista). È un'opera dell'uomo: geometrica.
- La **strada principale è continua** da bordo a bordo, sempre in asfalto; le altre si innestano su di lei con incroci a
  T o a croce. Le **traverse** sono rettilinei a 90° (o 45°) fra due vie; alcune proseguono fino al bordo laterale.
- **Strade rovinate:** l'asfalto è sbiadito, la mezzeria a tratti cancellata; ci sono buche, crepe, rattoppi, tratti
  senza asfalto, crateri, e ai bordi l'erba che avanza. Il danno varia lungo la strada, a chiazze. La carreggiata resta
  percorribile (R5).
- **Misure:** ogni strada tocca due bordi o un bordo e un incrocio; segmenti entro 2° da 0, 45 o 90; distanza fra le vie
  ≥ 60 m (ora anche ai bordi).

### Rv3. Rilievo che blocca (sostituisce R2.5 e R3)

- **Scarpate:** gradini naturali di **2-4 m**, curvi, troppo ripidi per i mezzi (pendenza ≥ 70%), lunghi da un bordo
  all'altro o che si esauriscono dolcemente. Da **1 a 3** per tappa, di traverso al viaggio. Si passano solo dove una
  strada le taglia in trincea o dove hanno un **varco** (una rampa naturale). Ogni scarpata ha **almeno 2 passaggi**: ogni
  passaggio è un punto di controllo.
- **Crinali:** una fascia rialzata di **3-6 m**, larga 15-40 m, con fianchi ripidi; le strade la tagliano in trincea.
  Al massimo 1 per tappa.
- **Colline:** da **0 a 3**, alte da **4 a 12 m** (intervallo nel file del bioma). Le più alte hanno fianchi che il
  carro non sale da tutti i lati. Ognuna ha uno scopo (R2.5 resta valida su questo).
- **Fondo:** le ondulazioni dolci restano.
- Il **dislivello totale** sale a **16 m** al massimo. Lungo le vie la pendenza resta entro il **10%**: dove una via
  incontra una scarpata, la strada scende in trincea o sale in rilevato.
- **Borghi in pianura** (resta valido): nessuna scarpata attraversa un borgo.
- **Misure:** dislivello ≤ 16 m; pendenza lungo le vie ≤ 10%; ogni scarpata con ≥ 2 passaggi; colline nell'intervallo;
  borghi spianati entro 1 m; natura curva.

### Rv4. Il fiume (sostituisce parte di R2.6 e R4)

- **Facoltativo**, come prima (probabilità nel file del bioma).
- Se c'è: **anse** marcate, **sezione variabile** (si stringe e si allarga lungo il corso, ±35%), e a volte un **ramo**:
  si biforca e si riunisce attorno a un'isola, oppure riceve un affluente da un lato.
- Corre da bordo a bordo, mai interrotto. Ogni via attraversa ogni ramo una volta, su un ponte o un guado.
- **I ponti sono a quota della strada:** la strada sale all'impalcato con le sue rampe, senza gradini.

**Seconda revisione (2026-12-11: «sembrano curve seno/coseno»).** Il corso non si disegna più con anse alternate: si
fa crescere.
- **Valle:** un asse che attraversa la tappa, inclinato fino a 15° e piegato dolcemente (0-25 m).
- **Meandri per erosione** (regola di Howard e Knutson, la stessa di meanderpy): un canale quasi diritto lungo l'asse
  migra per qualche centinaio di passi. Ogni sponda arretra secondo la curvatura locale e, di più, secondo quella a
  monte, che pesa sempre meno con la distanza. Ne vengono anse di misura diversa, asimmetriche, tratti quasi diritti
  e anse a collo d'oca. Il terreno è più o meno erodibile a chiazze, così alcuni tratti divagano e altri no.
- **Fascia dei meandri:** larga da 3 a 6 volte il canale per parte, mai oltre il 17% della tappa.
- **Lanche:** un'ansa il cui collo si stringe sotto 1,3 larghezze viene tagliata e resta come acqua ferma, con i
  capi interrati. Circa un corso su cinque ne lascia una in vista (su 100 tappe di prova: 11 lanche su 58 corsi).
- **Isola:** a volte un canale secondario taglia il collo di un'ansa.
- **Golena:** la fascia dei meandri è una piana quasi orizzontale, 0,6-1,2 m sopra l'acqua. Le scarpate della golena
  (fino al 35%) salgono al terreno intorno con un bordo irregolare. Colline e scarpate restano fuori dalla golena.
- **Larghezza:** varia di ±30% in modo irregolare, su tratti di circa cinque larghezze.
- **Strade:** ogni via cerca una corsia che attraversi il canale una volta sola, ad almeno 50°. Nessuna strada tocca
  una lanca.
- **Misure:** se il terreno di uno schema fallisce tutte le sue prove, si ridisegna lo schema (fino a 6 volte).
- **Profondità (prova del 2026-12-11):** un fiume ha 1,8-2,4 m d'acqua, più di quanto qualsiasi scafo guadi (1,3 m):
  si passa solo sui ponti e sui guadi delle strade. Un ruscello resta guadabile (0,4-0,7 m).
- **Superficie:** l'acqua ha un solo livello su tutto il tratto della tappa (un fiume di pianura scende di pochi
  centimetri in qualche centinaio di metri) e riempie il letto fino alla riva: nessuna fascia asciutta sotto il pelo
  dell'acqua, nessun gradino sulla superficie.
- **Raccordo:** la carreggiata del ponte è larga quanto la sua strada; oltre le testate le banchine stanno alla quota
  della strada per tutta la larghezza dell'impalcato, parapetti compresi, e scendono al terreno con fianchi 1:1.
- **Ponti:** l'impalcato copre l'acqua su tutta la larghezza della carreggiata, anche quando il fiume passa di sbieco;
  la strada lo raggiunge a filo, senza gradini né fessure. Due attraversamenti della stessa strada a meno di 45 m
  (un fiume attorno a un'isola, o il collo di un'ansa) sono un solo ponte lungo a travatura d'acciaio.

---

## R0. Principi

1. **Prima il gioco, poi il paesaggio.** Ogni strato riceve lo schema tattico e lo rispetta. Nessuno strato può
   cancellare una via, chiudere un accesso o aprire una linea di vista che lo schema vieta.
2. **Ogni strato si verifica da solo.** Se una misura fallisce, lo strato riprova con un nuovo seme, fino a 8 volte.
   Poi ripara sul posto, se può, e registra il caso. Il giocatore non vede mai una mappa che non passa le misure.
3. **Natura curva, opere geometriche.**
   - La natura è curva e morbida: rilievo, acqua, boschi, rive, bordi dei prati, sentieri.
   - Le opere dell'uomo sono geometriche e dure anche da rovinate: case, muri, strade asfaltate, ponti, campi arati,
     recinti, fortificazioni.
   - Dove si toccano, la natura copre i bordi, ma la forma geometrica sotto si legge ancora.
4. **Un bioma è un file di dati.** Proporzioni, vocabolario, materiali e probabilità della campagna temperata stanno
   in un file. Un nuovo bioma è un nuovo file che passa le stesse misure.

---

## R1. Richiesta

Che cosa il viaggio chiede alla tappa.

- **Forma**, scelta dal seme e dal numero della tappa:
  - **quadrata**: da 260 a 320 m di lato;
  - **allungata**: larga da 220 a 280 m, lunga da 360 a 440 m, allungata nel senso del viaggio.
- **Ingresso e uscita** stanno su lati opposti (nella tappa allungata, sui lati corti). Ognuno è una fascia di bordo
  larga 40 m, dove il carro entra o esce.
- **Dalla carta del viaggio:** il bioma, la fazione che controlla la tappa, il numero della tappa, i punti d'interesse
  annunciati (3-5, scelti fra deposito, relitto e campo nemico).

**Misure:** lati dentro gli intervalli; ingresso e uscita su lati opposti.

---

## R2. Schema tattico (2D)

Il cuore del generatore. Tutto il resto lo riveste.

### R2.1 Le vie

- **Da 2 a 3 vie** vanno dall'ingresso all'uscita. Ogni via è una curva morbida (una spline) con 4-6 punti di
  controllo, mai un rettilineo da un capo all'altro.
- **Ogni via ha un carattere:**

  | Via | Carattere | Cosa la riveste | Fitto lungo la via |
  |---|---|---|---|
  | **Strada** | aperta, veloce, il terreno del carro | la strada principale, campi e prati ai lati | circa 25% |
  | **Borgo** | fitta, lenta, il terreno della fanteria | una strada secondaria che attraversa un borgo e una fattoria | circa 65% |
  | **Bosco** | nascosta, a volte lungo l'acqua | una pista tra boschi e siepi, con un guado o un ponte | circa 50% |

  Con due vie, una è sempre la **Strada** e l'altra è il Borgo o il Bosco.
- **Distanza:** due vie restano ad almeno **60 m** l'una dall'altra, oltre la vista di 34 m. Fanno eccezione i primi e
  gli ultimi 50 m, dove si aprono a ventaglio dall'ingresso e si richiudono verso l'uscita.
- **Traverse:** 1 o 2 collegamenti fra vie vicine, verso la metà della tappa, per cambiare via a metà strada.

### R2.2 Le zone fitte e aperte

- Lungo ogni via si alternano **zone fitte** e **zone aperte**. Una zona fitta è lunga 40-90 m, una aperta 40-120 m.
- Nella campagna, in media su tutte le vie, circa il **40%** della lunghezza è fitto e il **60%** aperto (±10%).
- **Una zona aperta può essere lunga, ma non nuda:** lungo la via non ci sono mai più di **40 m** senza un riparo. Dove
  la zona aperta è più lunga, ci sta un riparo isolato: un albero, una siepe, un mucchio di fieno, un relitto, un
  muretto, una rovina.
- Le zone sono aree di forma morbida. Solo il borgo ha bordi dritti, gli isolati.

### R2.3 I punti d'interesse

- **Da 3 a 5 per tappa.** Ognuno sta a meno di **40 m** da una via e ha **almeno 2 accessi**: due vie, una via e una
  traversa, oppure due lati raggiungibili dalla stessa via.
- Due punti d'interesse distano almeno 60 m.
- Il **luogo** viene dal tipo (vedi R7): il relitto in una zona aperta, il deposito in una fattoria o nel borgo, il
  campo nemico in un punto dominante della seconda metà della tappa.

### R2.4 L'Orda

- **Posizioni difensive:** una per via, nella metà della tappa verso l'uscita, in una zona fitta o su un'altura. Ogni
  posizione guarda una zona aperta che il giocatore deve attraversare. Il comandante dell'Orda sceglie quali presidiare
  (`nemici.md`).
- **Ingresso dell'Orda:** la fascia d'ingresso della tappa, allo scadere del timer (`loop.md`).

### R2.5 Le alture

- Da **0 a 2** per tappa, alte **4-5 m**.
- Ogni altura ha uno scopo scritto nello schema: domina un incrocio, un punto d'interesse o una zona aperta. Un'altura
  senza scopo non si fa.

### R2.6 L'acqua nello schema

- **Al massimo un corso d'acqua** per tappa. Il bioma sceglie fra fiume, ruscello, canale irriguo o nessuna acqua.
- Il corso attraversa la tappa di traverso, da un lato lungo all'altro, così ogni via lo incrocia una volta sola. Ogni
  incrocio fra una via e l'acqua è segnato nello schema come **ponte** o **guado** (R4).

**Misure dello schema:** 2-3 vie distinte; distanza fra le vie ≥ 60 m; tratto senza riparo ≤ 40 m; fitto 40% ± 10%;
3-5 punti d'interesse a ≤ 40 m da una via, ognuno con ≥ 2 accessi; ogni altura con uno scopo; ogni incrocio con l'acqua
segnato.

---

## R3. Rilievo

Un terreno quasi piano che segue lo schema.

- **Dislivello totale** della tappa: al massimo **8 m**.
- **Fondo:** ondulazioni dolci, lunghe almeno 80 m e alte al massimo 1,5 m. Non creano coperture: chi vede chi lo
  decidono muri, edifici e vegetazione.
- **Alture:** solo dove lo schema le chiede. Hanno una pianta morbida, ovale o a goccia, con un raggio di 25-50 m. I
  fianchi hanno una pendenza massima del 15% sul lato da cui le raggiunge la via, così il carro sale.
- **Vie in piano:** lungo ogni via la pendenza resta entro il **10%**. Una fascia larga quanto la via più 4 m per lato
  viene raccordata al profilo della via, con spalle sfumate e mai colonna per colonna.
- **Borghi in pianura:** l'area di un borgo si spiana entro 1 m. Nessun borgo sta su un pendio o a terrazze.
- **Valle dell'acqua:** un'incisione dolce, profonda 1,5-3 m, con sponde al 10-20%. Mai un canyon.
- **Griglia:** il rilievo si calcola a 1 m e diventa voxel da 25 cm.

**Misure:** dislivello ≤ 8 m; pendenza lungo ogni via ≤ 10%; borghi spianati entro 1 m; sponde naturali ≤ 20%;
nessun bordo di pendenza allineato agli assi della mappa in terreno naturale.

---

## R4. Acqua e attraversamenti

- **Tipi**, con le probabilità nel file del bioma:
  - **fiume:** largo 8-14 m, profondo 1-2 m, a meandri dolci;
  - **ruscello:** largo 2-4 m, profondo 0,5-1 m, sinuoso;
  - **canale irriguo:** dritto, con sponde murate. È un'opera dell'uomo, quindi geometrico;
  - **nessuna acqua.**
- **Solo sull'asse:** una via attraversa l'acqua solo su un ponte o un guado posato sull'asse della sua strada, entro
  2 m. Nessuna strada laterale tocca un ponte o un guado. Nessun ponte sta da solo, staccato dalla strada.
- **Ponte o guado, dalla classe della strada:**
  - la strada principale (via Strada) ha sempre un ponte;
  - la strada secondaria (via Borgo) ha un ponte o un guado;
  - la pista (via Bosco) guada.
- **Il ponte** segue `bridge-rules.md` P1-P8: tipo dalla luce, moduli, larghezza dalla strada, rettilinei d'accesso,
  distruzione, fuoco.
- **Il guado** è un tratto basso e largo, con rampe dolci sull'asse. Ogni scafo ha il suo limite di profondità, e la
  carta mostra quali guadi può usare lo scafo del giocatore. L'APC attraversa a nuoto, lentamente.
- **Mai chiusi del tutto:** ogni tappa con l'acqua ha almeno un attraversamento che **ogni** scafo può usare. Se un
  ponte crolla, sulla tappa resta almeno un altro attraversamento.

**Misure:** nessuna via interrotta dall'acqua; ogni attraversamento sull'asse; almeno un passaggio per ogni scafo;
almeno due attraversamenti se il corso è un fiume.

---

## R5. Rete stradale

Le strade nascono dalle vie, non dal caso.

- **Gerarchia visibile**, decisa dal direttore il 2026-12-06:

  | Classe | Dove | Superficie | Larghezza | Forma | Pendenza max |
  |---|---|---|---|---|---|
  | **Strada principale** | via Strada | asfalto con mezzeria tratteggiata | 7-9 m | geometrica: rettilinei lunghi, archi di raggio fisso (~30 m) | 8% |
  | **Secondaria** | via Borgo, traverse | asfalto consumato | 5-6 m | segue il terreno, curve morbide (raggio ≥ 15 m) | 10% |
  | **Pista** | via Bosco, accessi ai campi | terra battuta | 3-4 m | segue il terreno (raggio ≥ 8 m) | 15%, entro il 10% sulle vie |
  | **Sentiero** | accessi ai punti d'interesse | erba calpestata | 1,5-2 m | curvo | libera |

- **Nel borgo:** vie interne in asfalto su una griglia di isolati. La secondaria attraversa il borgo come via maestra,
  e almeno due vie si incrociano. La piazza sta su un angolo dell'incrocio.
- **Incroci:** la strada minore si innesta sulla maggiore, che resta continua. Nessun incrocio a meno di 15 m da un
  ponte o da un guado.
- **Destinazioni:** ogni strada finisce su un incrocio, su un punto d'interesse, su una fattoria o sul bordo della
  mappa. Mai nel nulla, mai nell'acqua.
- **Carreggiata libera:** nessuna rovina, maceria o muro sta sulla strada. L'unica eccezione sono i blocchi messi
  apposta dall'Orda o dalla fazione, sempre con un passaggio attorno.

**Misure:** nessuna strada che finisce nel nulla o nell'acqua; ogni via percorsa per intero dalla sua strada; pendenze
dentro la classe; carreggiate libere.

---

## R6. Riempimento delle zone

Il vocabolario della campagna temperata. Ogni elemento è un **riparo pesante** (ferma i proiettili e i colpi leggeri),
un **riparo leggero** (nasconde e ferma poco) o un **ostacolo alla vista**.

### R6.1 Zone fitte

| Zona | Che cosa contiene | Ripari |
|---|---|---|
| **Borgo** | isolati di case da 1 a 3 piani, muri di cinta, cortili, una piazza, auto abbandonate | pesanti: case, muri di pietra; leggeri: auto, staccionate |
| **Fattoria** | una casa, 1-2 fienili o capannoni, un'aia, muretti bassi, fieno, macchine agricole | pesanti: casa, muretti; leggeri: fieno, macchine, recinti |
| **Bosco** | alberi fitti, sottobosco, radure, tronchi caduti, massi | pesanti: tronchi, massi; leggeri e vista: alberi, sottobosco |
| **Frutteto o vigneto** | filari regolari (opera dell'uomo, quindi geometrica), un capanno | leggeri: filari, che fermano anche la vista di traverso |

- **Regola del riparo:** in una zona fitta, da ogni punto della via c'è un riparo entro **8 m**.
- **Vista:** una zona fitta interrompe sempre la linea di vista lungo la via.

### R6.2 Zone aperte

| Zona | Che cosa contiene | Ripari isolati |
|---|---|---|
| **Campi arati** | appezzamenti rettangolari con solchi, separati da fossi e siepi | siepi sui bordi, fieno, una macchina agricola |
| **Prati e pascoli** | erba, bordi morbidi, alberi isolati | alberi, muretti a secco, un abbeveratoio |
| **Bordo strada** | cunette, pali, un cartello, una fermata | relitti di veicoli, crateri |

- I campi arati sono geometrici, perché sono un'opera dell'uomo. I prati hanno bordi morbidi.
- Lungo la via, un riparo isolato ogni **40 m** al massimo (R2.2).

### R6.3 La vista

- Lungo una via nessuna linea di vista supera i **120 m**. La spezzano le curve della via, le zone fitte, le siepi
  alte e le file d'alberi.
- Fra due vie vicine la vista è interrotta almeno una volta ogni 60 m. Si deve scegliere di guardare, non vedere tutto.

### R6.4 Rovine e stato di guerra

- La fazione e lo stato di guerra decidono quanto sono rovinate le case e quante macerie e crateri ci sono, ma non
  cambiano la forma del borgo.
- Una casa rovinata resta geometria rotta e non diventa un mucchio informe. La natura entra dai bordi: erba,
  rampicanti, terra.

**Misure:** riparo entro 8 m nelle zone fitte; riparo ogni ≤ 40 m sulle vie aperte; vista lungo una via ≤ 120 m.

---

## R7. Punti d'interesse

Ogni tipo ha un suo generatore. Il **contenuto** e le **difese** sono nascosti dalla nebbia finché la ricognizione non
li scopre (`mappe.md` 6). Le difese crescono con il numero della tappa e con la fazione.

| Tipo | Dove | Com'è fatto | Difese tipiche | Accessi |
|---|---|---|---|---|
| **Deposito** | in una fattoria o ai margini del borgo | un magazzino o un fienile, con casse e fusti nel cortile e un muro di cinta con 2 varchi | poche: una squadra di guardia, a volte un mezzo leggero | 2 varchi nel muro su lati diversi |
| **Relitto** | in una zona aperta, a 15-40 m dalla via | la carcassa di un mezzo militare, con pezzi sparsi attorno e 1-2 ripari vicini (un cratere, un muretto) | nessuna o una pattuglia di passaggio; il rischio è l'esposizione | aperto su tutti i lati, con un riparo verso almeno 2 direzioni |
| **Campo nemico** | in un punto dominante della seconda metà (altura o incrocio) | un recinto di sacchi a terra e reticolati, 1-2 baracche, una torretta o una postazione, un mezzo | vere: 1-2 squadre, una postazione fissa, a volte un mezzo armato | almeno 2 ingressi, con una zona fitta vicina per avvicinarsi coperti |

**Misure:** ogni punto d'interesse è raggiungibile da una via e ha almeno 2 accessi; il relitto ha almeno 2 ripari
entro 10 m; il campo nemico ha una zona fitta entro 30 m.

---

## R8. Voxel, fondazioni e oggetti

- Il terreno e le costruzioni diventano voxel da 25 cm. Gli oggetti piccoli (barili, fieno, relitti, cavalli di frisia)
  sono oggetti poligonali che si distruggono interi.
- **Fondazioni senza conche:** ogni edificio si posa sul terreno con uno scavo di al massimo 1 m e uno zoccolo di al
  massimo 1,5 m. Se non ci sta, si sposta di qualche metro; se ancora non ci sta, il lotto diventa un orto, una rovina
  o uno spazio vuoto. Mai una buca quadrata attorno a una casa, mai una collinetta sotto.
- Gli edifici hanno al massimo 5 piani; nella campagna da 1 a 3.

**Misure:** nessuno scavo oltre 1 m, nessuno zoccolo oltre 1,5 m; budget di voxel e di frame (da fissare in G3).

---

## R9. Verifica finale

Tutte le misure si ricalcolano sulla mappa finita, non sullo schema, e finiscono in una **scheda** per mappa:

| Misura | Soglia |
|---|---|
| dislivello totale | ≤ 8 m |
| alture | 0-2, alte 4-5 m, ognuna con uno scopo |
| pendenza lungo le vie | ≤ 10% |
| vie dall'ingresso all'uscita | 2-3, distanti ≥ 60 m |
| tratto di via senza riparo | ≤ 40 m |
| riparo nelle zone fitte | entro 8 m |
| linea di vista lungo una via | ≤ 120 m |
| fitto lungo le vie | 40% ± 10% |
| punti d'interesse | 3-5, a ≤ 40 m da una via, ≥ 2 accessi ciascuno |
| acqua | ≤ 1 corso; nessuna via interrotta; un passaggio per ogni scafo |
| strade | nessuna che finisce nel nulla o nell'acqua; carreggiate libere |
| fondazioni | scavo ≤ 1 m, zoccolo ≤ 1,5 m |
| natura curva | quota di bordi allineati agli assi nel terreno naturale sotto una soglia (da fissare in G1) |

Su 50 semi, ogni misura deve passare per tutte le mappe che il generatore consegna.

---

## R10. Come le guarda il direttore

- **Atlante (G1-G2):** una tavola per mappa, con lo schema (vie, zone, punti d'interesse, posizioni dell'Orda,
  alture, acqua), la mappa di calore dei ripari, le linee di vista dai punti chiave e la scheda verde o rossa. Dieci
  tavole per passo.
- **Nel gioco (da G3):** una vista dall'alto della mappa intera senza interfaccia, e tre viste alla distanza di gioco
  (un attraversamento, un borgo, una zona aperta), sugli stessi 3 semi a ogni passo.

---

## Fuori da questa versione

- Gli altri biomi: deserto, foresta, neve, rovine urbane, palude.
- I villaggi delle fazioni, gli accordi, i sabotaggi, gli avamposti fortificati.
- Le tappe invase, con l'Orda già dentro (G6).

## Da regolare guardando l'atlante

- Tutte le soglie di R9.
- Le lunghezze delle zone fitte e aperte (R2.2).
- Le probabilità dei tipi d'acqua (R4).
- La soglia della natura curva (R9).
