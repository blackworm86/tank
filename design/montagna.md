# Montagna: la mappa e i sistemi che la rendono giocabile

**Stato:** bozza del 2026-12-12; **M0-M3 approvati** dal direttore il 2026-12-12 («Approvo, non fermarti finché non c'è un prototipo che io possa testare»); M4-M10 e S1-S6 in prova nel prototipo. **Passi 1 e 2 costruiti** il 2026-12-12, **passi 3, 4 e 5** il 2026-12-13 (vedi «Stato del prototipo» in fondo).
**Fonti:** il direttore il 2026-12-12 («le mappe di montagna mi sembrano molto "piatte"… ogni bioma dovrebbe proporre
delle sfide tattiche diverse… la montagna colline e montagne, pendii, cercare di assumere una posizione sopraelevata,
oppure trovare il modo di assaltare un nemico che si trova più in alto, o demolire una diga per travolgere il campo
nemico»; «serve VARIETÀ… ripari chiari, pericoli evidenti, diversi modi di attraversare la mappa… il sistema a lotti
mutuato da Xcom… di pari passo col sistema di movimento, coperture, assalto e tenuta degli edifici, demolizioni»);
[regole-mappe.md](regole-mappe.md) R0; [piano-generatore-mappe.md](piano-generatore-mappe.md);
`reports/Mappe tattiche modulari procedurali.md`.

**Perché un documento nuovo.** L'aspetto «montagna innevata» (commit 7596cf8) cambia solo i valori della campagna:
terrazze più alte, pareti ai lati, neve. Si gioca come una pianura. La montagna ha bisogno di una grammatica sua,
e di sistemi che oggi mancano (vedi S1-S6): la pendenza non rallenta nessuno, un gradino di roccia di 1-3 m non è un
riparo, stare in alto non dà vantaggi, non esistono cariche da demolizione e la piena non fa danni alle unità.

---

## M0. Principi

1. **La mappa è il gioco.** Ogni lotto dice chiaramente chi ci passa, dove ci si ripara e cosa è pericoloso.
   Un giocatore che guarda la tappa dall'alto deve leggere le vie, i ripari e i pericoli senza provarli.
2. **Più modi di attraversarla.** Dall'ingresso all'obiettivo ci sono almeno tre vie di carattere diverso (M3).
3. **Varietà.** Quattro impianti diversi (M1), lotti scelti dal seme dentro ciascuno, neve e boschi che cambiano.
   Due tappe di montagna dello stesso impianto non si somigliano più di due tappe di campagna.
4. **Lotti alla XCOM.** La tappa resta una griglia di lotti da 32 m. In montagna ogni lotto ha una **quota** e
   quattro **bordi** dichiarati (M2): è il bordo, non il caso, a decidere chi passa da un lotto all'altro.
5. **Mappa e sistemi insieme.** Una regola di mappa che si appoggia a un sistema nuovo lo nomina (S1-S6), e il
   sistema arriva nella stessa iterazione della mappa che lo usa. Nessuna mappa promette ciò che il gioco non fa.
6. **Natura curva, opere geometriche** (regola del direttore): pendii, creste e canaloni senza linee dritte;
   strade, muri, diga, forte geometrici anche in rovina.

## M1. Impianti

Il seme sceglie uno dei quattro impianti, ciascuno con il suo peso. L'impianto fissa la forma della tappa e dove
stanno l'ingresso, l'obiettivo e le quote; i lotti lo riempiono.

| Impianto | Forma | Dislivello | La sfida |
|---|---|---|---|
| **Salita al passo** | allungata, ingresso in fondovalle, uscita su una sella | 25-35 m | salire sotto il tiro di chi sta sopra; tornanti esposti contro canaloni coperti |
| **Altura fortificata** | quadrata, uno sperone al centro o di lato | 20-30 m sopra la valle | prendere la posizione dominante: fuoco di copertura dal basso, assalto da un lato coperto |
| **Gola e diga** | allungata, gola stretta in basso, valle laterale in alto | 15-25 m tra lago e gola | scegliere tra l'assalto al campo nella gola e la diga da far saltare per travolgerlo |
| **Altopiano a gradoni** | quadrata, 3-4 ripiani da 6-10 m | 20-30 m | combattere di gradino in gradino: ogni ciglio è una linea da prendere e tenere |

## M2. Quote e bordi dei lotti

- Ogni lotto ha una quota, in passi di 2 m. Il suo terreno può pendere dentro il lotto, ma ai bordi raggiunge la
  quota dichiarata.
- Ogni bordo tra due lotti è di uno di questi tipi:

| Bordo | Chi passa | Come si vede |
|---|---|---|
| **Aperto** | tutti (pendio sotto il 25%) | prato o bosco che sale piano |
| **Ripido** | solo la fanteria, lenta (S1) | pendio erboso o ghiaione al 25-60% |
| **Parete** | nessuno; gli scalatori (cecchini, esploratori) fino a 12 m | roccia nuda, gradoni |
| **Strada** | tutti, alla pendenza della strada | tornante, asfalto rovinato o sterrato |
| **Scala o canalone** | solo la fanteria | scalini nella roccia, solco coperto |

- Il generatore assegna prima le quote e i bordi, poi i lotti che li rispettano: un lotto «canalone» sta solo dove
  serve un passaggio di fanteria tra due quote.

### Il vocabolario dei lotti

| Lotto | Ripari | Pericoli | Chi passa |
|---|---|---|---|
| **Tornante** | pochi: muretti di sostegno, un relitto | esposto all'altura | tutti |
| **Pascolo in pendio** | muretti a secco, massi sparsi | aperto | tutti, lenti in salita |
| **Ghiaione** | massi grandi | lento, frane (S6) | fanteria |
| **Parete** | nessuno ai piedi, salvo gli speroni | caduta | scalatori |
| **Canalone** | continuo: è un solco | sbocchi sotto tiro | fanteria |
| **Sperone o altura** | bunker, sacchi, rocce | — | dalla sua rampa o dal canalone |
| **Cresta** | rocce affioranti | si staglia contro il cielo | fanteria, carro solo sulla rampa |
| **Sella o passo** | ruderi del valico, massi | incrocio di linee di tiro | tutti |
| **Bosco d'abeti** | tronchi, massi | vista corta | tutti, lenti |
| **Malga** | casa e stalla in pietra, muri | — | tutti |
| **Borgo di montagna** | case di pietra a gradoni, vicoli in salita | — | tutti; il carro sulle vie larghe |
| **Forte o bunker** | cemento, feritoie | campo minato segnato (dopo) | dall'ingresso |
| **Lago** | — | acqua profonda | nessuno |
| **Diga** | il coronamento | la piena (S4) | fanteria sul coronamento |
| **Gola** | massi, rocce in alto | la piena; tiro dall'alto | tutti sul fondo |
| **Ponte sospeso** | — | si può far crollare | fanteria |
| **Frana** | blocchi enormi | — | fanteria tra i blocchi; il carro no |

## M3. I modi di attraversare la mappa

- Dall'ingresso all'obiettivo dell'impianto (il passo, l'altura, il campo nella gola, l'ultimo ripiano) ci sono
  **almeno tre vie**, a 40 m almeno l'una dall'altra per buona parte del percorso:
  1. **la strada**: il carro e i mezzi; veloce, a tornanti, esposta all'altura per almeno metà della sua lunghezza;
  2. **la via coperta**: canalone, bosco o gola laterale; solo fanteria, ripari continui, sbocca a meno di 30 m
     dall'obiettivo in un angolo morto (che l'obiettivo non vede);
  3. **l'aggiramento**: cresta, sella o pascolo lontano; più lungo, aperto, porta sopra o di fianco all'obiettivo.
- Gli scalatori (cecchini, esploratori: salgono pareti fino a 12 m) hanno sempre almeno una **parete** che
  accorcia una delle vie: la loro scorciatoia.
- Il carro arriva all'obiettivo solo dalla strada o da una rampa. Ha sempre almeno **una posizione di tiro** a
  scafo coperto (dietro un ciglio di 0,8-2,2 m, come vuole il sistema che esiste già) da cui vede l'obiettivo entro
  la gittata del cannone.

## M4. Ripari chiari

- **Pesanti:** massi grandi (oltre 1,5 m), speroni di roccia, muri di pietra di malghe e borghi, bunker, tronchi
  abbattuti grossi, gradini di roccia da 1 a 3 m (diventano riparo con S3).
- **Leggeri:** muretti a secco, cataste di legna, recinti, ruderi bassi.
- **Solo nascondere:** mughi, cespugli, neve alta (non fermano i colpi, come oggi i cespugli).
- **Dove:**
  - lungo la via coperta un riparo ogni 8 m al massimo, come nel fitto della campagna (R6);
  - lungo la strada un riparo ogni 25-40 m: è la via esposta, deve sembrarlo;
  - in cima all'altura e sui cigli dei ripiani una linea di riparo continua: chi la tiene è forte.
- Ogni riparo si legge dall'alto: massi e muri hanno un colore e un'ombra che li stacca dal prato e dalla neve.

## M5. Pericoli evidenti

| Pericolo | Come si vede | Cosa fa |
|---|---|---|
| **Strada sotto tiro** | l'altura con le sue feritoie guarda la strada | i tornanti si fanno sotto il fuoco |
| **Dirupo** | ciglio di roccia, parapetto rotto | chi cade oltre 3 m si ferisce (oggi la fanteria non scende oltre 3 m) |
| **Ghiaione** | pietrisco grigio | lento (S1), può franare sotto l'HE (S6) |
| **Neve alta** | neve fresca, senza tracce | lenta per la fanteria (S1) |
| **Diga e piena** | crepe sulla diga, paratoia arrugginita, il campo in basso nella gola | se salta, la piena travolge la gola (S4) |
| **Ponte sospeso** | funi, assi | crolla sotto i colpi |
| **Gola** | pareti alte ai lati | chi sta sul fondo è sotto tiro dall'alto (S2) |

## M6. L'altura e il suo assalto

- L'altura nemica (in «Altura fortificata», e il passo in «Salita al passo») sta **20-30 m sopra** la via
  d'accesso, con bunker, sacchi e una postazione per un'arma pesante.
- Dall'altura si vede almeno il **60%** della strada entro la vista.
- Ha almeno **due accessi**: la rampa della strada (lunga, esposta) e la via coperta che sbocca in un angolo morto a
  meno di 30 m.
- Dal basso esiste una **posizione di fuoco** per il carro (M3) e una per la fanteria (un ciglio con riparo pesante)
  da cui coprire l'assalto.
- L'Orda la presidia come un edificio (il presidio esiste: fino a 6 uomini, colpiti ×0,55) e la rinforza dalla
  strada: tagliare la strada (ponte, frana) la isola.

## M7. La diga e la piena

- In «Gola e diga» un **lago** in una valle laterale in alto è chiuso da una **diga** di cemento sulla gola.
  Sotto, nella gola, sta il **campo nemico**.
- La diga ha un **punto debole visibile** (paratoia, crepa), molto meno resistente del resto: lo apre una carica
  da demolizione del genio (S5) o qualche colpo di HE ben piazzato; il resto della diga regge.
- Il generatore **prova la piena**: con la simulazione dell'acqua del gioco apre il punto debole e controlla che il
  campo resti sotto almeno 0,6 m d'acqua per qualche secondo, e che la partenza del giocatore resti all'asciutto.
  Se non succede, la tappa viene rifatta.
- La piena (S4) travolge i soldati e i mezzi leggeri, spegne i fuochi e porta via tende e casse. È l'alternativa
  all'assalto: ottenerla costa raggiungere la diga, che è sorvegliata.

## M8. Edifici di montagna

- Malghe, baite, borghi di pietra a gradoni, rifugi, forti e bunker. Tutti presidiabili e assaltabili con i sistemi
  che esistono (presidio, assalto con flashbang).
- I borghi stanno a gradoni sul pendio: le case alte di un lato guardano sopra i tetti dell'altro. Prendere la casa
  più alta conta (S2).
- Si demoliscono come gli altri edifici (crollo progressivo). Un muro di sostegno che crolla fa crollare la casa
  che ci sta sopra.

## M9. Aspetto

- Neve sopra una linea che cambia da tappa a tappa (da quasi niente a tutta la tappa), boschi d'abete più o meno
  fitti, roccia grigia a strati, torrenti stretti e veloci.
- Le pareti hanno speroni, cenge e canaloni: mai un muro dritto.

## M10. Misure (la tappa viene rifatta se non le passa)

| Misura | Soglia |
|---|---|
| Dislivello tra ingresso e obiettivo | almeno 20 m (15 m in «Gola e diga») |
| Terreno in pendenza oltre il 15% | almeno il 40% della tappa |
| Vie dall'ingresso all'obiettivo | almeno 3 (strada, coperta, aggiramento), a 40 m l'una dall'altra |
| Il carro raggiunge l'obiettivo | sì, dalla strada |
| La via coperta | riparo ogni 8 m al massimo, sbocco in un angolo morto a meno di 30 m |
| La strada vista dall'altura | almeno il 60% |
| Posizione di fuoco del carro sull'obiettivo | almeno una |
| Tratto allo scoperto sulla via coperta | al massimo 20 m |
| La piena (solo «Gola e diga») | il campo sotto almeno 0,6 m, la partenza asciutta |
| Scorciatoia degli scalatori | almeno una parete sotto i 12 m su una via |

---

## S. I sistemi da adeguare insieme alla mappa

| | Oggi | Proposta |
|---|---|---|
| **S1. Pendenza e fondo** | nessun rallentamento in salita né per il carro né per la fanteria; il carro sale ogni pendio senza gradini sopra 1,5 m | velocità ridotta con la pendenza (dal 10%); il carro non sale oltre il 60%; la fanteria rallenta oltre il 25% e non sale oltre il 100%; ghiaione e neve alta rallentano. Valori in `config/`. |
| **S2. Altura** | stare in alto aiuta solo a vedere sopra gli ostacoli; nessun bonus di vista o di mira | vista più lunga in proporzione all'altezza sul bersaglio (con un tetto); mira migliore tirando verso il basso; chi spara da almeno 4 m più in alto vede oltre i ripari bassi (tiro dall'alto). La regola vale anche per l'Orda. |
| **S3. Ripari naturali** | un gradino di 1-3 m di roccia o terra non è un riparo (contano solo le pareti di 3-8 m) | un gradino di 1-3 m è un riparo pesante per chi sta ai suoi piedi, contro chi spara dall'altra parte; i massi del generatore sono ripari pesanti. Da verificare anche il conteggio dei cespugli nel controllo dello scoperto: oggi sembrano entrare a 0 m d'altezza. |
| **S4. Piena** | la simulazione dell'acqua gira e allaga, ma l'acqua non fa nulla alle unità | la corrente spinge e ferisce la fanteria, ferma o trascina i mezzi leggeri, chi resta nell'acqua profonda annega; porta via tende, casse e fuochi. Un avviso sullo schermo quando la diga cede. |
| **S5. Cariche da demolizione** | nessuna carica: il genio posa sacchi, lancia granate, ripara | carica del genio come ordine speciale del menu contestuale: si posa su un muro, una diga, un ponte o un pilastro e scoppia dopo un tempo; abbastanza forte per il punto debole della diga. |
| **S6. Frane** (dopo) | il terreno naturale non crolla mai | l'HE su un ghiaione o su una parete segnata stacca una frana che rotola a valle: chiude una strada o travolge chi sta sotto. |

## Ordine di costruzione proposto

1. **S1 e S3** con i lotti base della montagna e l'impianto «Altura fortificata»: pendii che contano e gradini
   che riparano, provati sulla stessa tappa.
2. **S2** e l'impianto «Salita al passo»: l'altura vale qualcosa, la salita costa.
3. **S5, S4** e l'impianto «Gola e diga».
4. L'impianto «Altopiano a gradoni», la varietà e le misure M10 su tutti i semi.
5. **S6**, se le prime quattro reggono.

Ogni passo esce con foto alla distanza di gioco, le misure su 40 semi e una prova automatica in cui la fanteria e
il carro attraversano la tappa per le tre vie.

Dopo la montagna, con lo stesso metodo: **deserto** (spazi aperti, dune, uadi asciutti come vie coperte, rocce
isolate), **campagna** (siepi, muretti e strade incassate, più fitta di oggi), **città** (nuova: isolati, strade,
palazzi in rovina).

## Stato del prototipo (2026-12-12)

Passo 1 costruito: `--moduli --biome montagna` (src/world/mountain.rs, `[mountain]` in config/modules.toml).

- **Impianto «Altura fortificata»**: valle verde a sud, altopiano innevato 20-26 m più in alto a nord; la scarpata
  fra i due è parete a gradoni di roccia (3,5 m), pendio della strada (90 %) o spalla di ghiaione (80 %); lo sperone
  sporge 40-54 m sulla valle con il fortino dei predoni in cima e una linea di sacchi a terra sul ciglio.
- **Tre vie**: la strada a tornanti (2-3 gambe, 9 %), unica via del carro, sotto gli occhi del fortino; il canalone
  sul fianco dello sperone (largo 2,2 m, gradini da 0,5 m, pareti di 2 m), solo fanteria, sbocca a circa 25 m dal
  fortino; la spalla lontana, aperta e lenta. Una fila di massi copre la fanteria dalla partenza al canalone e
  sull'altopiano fino all'uscita.
- **S1**: il carro sale fino al 60 % di muso e al 40 % di fianco e rallenta in salita; la fanteria rallenta in
  salita. Il controllo automatico misura la pendenza cella per cella.
- **S3**: un gradino di terreno da 1 m in su è riparo pesante.
- **Passo 2, impianto «Salita al passo»** (`--layout passo`; il seme sceglie metà e metà): tappa allungata di
  384-416 m, valle larga 224-256 m fra due massicci di roccia a gradoni 6-10 m più alti della sella; il fondovalle
  sale di 8 m fino alla parete di testata; la strada la sale a tornanti nel mezzo; due canaloni ai lati, fra i
  tornanti e i massicci; sulla sella, 25-35 m sopra l'ingresso, il fortino accanto alla strada; massi dalla partenza
  ai canaloni e dai canaloni al fortino e all'uscita.
- **S2**: chi spara da più in alto mira meglio (+3 % al metro, al massimo +30 %); da 4 m più in alto il riparo del
  bersaglio vale un livello in meno; chi guarda dall'alto vede più lontano (+3 % al metro, al massimo +50 %), per
  l'Orda, per la nostra fanteria, i nostri mezzi e la nebbia di guerra. Valori in `[combat]` di config/game.toml.
- **Passo 3, impianto «Gola e diga»** (`--layout diga`; il seme sceglie un terzo ciascuno), 2026-12-13: tappa
  allungata; la valle si stringe in una gola larga 68-80 m, 5-7 m sotto il fondovalle, con rampe al 8,5 % per la
  strada; il campo dei predoni sul fondo della gola. Sul massiccio accanto, un lago di raggio 26-30 m e profondo 5 m,
  il fondo 15-22 m sopra la gola, chiuso da una diga di cemento di 2 m. La paratoia è una fascia d'acciaio arrugginito
  larga 4 m dal piede alla cresta, con una nicchia di 1 m al piede e una banda a strisce sopra. Davanti alla diga una
  cengia di 6 m, raggiunta da un canalone che parte dalla rampa della gola; sotto la cengia, davanti alla paratoia,
  uno scivolo porta l'acqua nella gola. Il fondovalle sale di 3 m verso la partenza e l'uscita, così la piena resta
  nella gola.
- **Prova della piena nel generatore** (M7): il lago versato dalla cengia scende fino al punto più basso e lo riempie;
  la tappa viene rifatta se il campo resta sotto 0,6 m d'acqua o se l'acqua arriva alla partenza. Il collaudo con
  l'acqua vera del gioco (tests/dam_flood.rs) sul seme 1: 0,6 m sul campo dopo 26 s, 1,06 m dopo 2 minuti, partenza
  asciutta.
- **S5, carica da demolizione**: speciale del geniere dal menu contestuale (nessun tasto). La squadra va al punto,
  piazza la carica (8 kg) e torna da dove è partita; esplode dopo 10 s. Valori in `[charge]` di config/game.toml.
- **S4, la piena**: la paratoia cede quando le manca più dell'8 % dell'acciaio (una carica nella nicchia ne toglie
  l'11 %; un colpo HE ben piazzato basta), la spinta del lago strappa il resto e la radio avvisa. Nell'acqua più
  profonda di 0,5 m con corrente oltre 0,5 m/s un uomo è trascinato e ferito; oltre 1,3 m annega. Vale per tutte e
  due le parti. Valori in `[flood_men]`.
- **Passo 4, impianto «Altopiano a gradoni»** (`--layout gradoni`; ora il seme sceglie un quarto ciascuno), 2026-12-13:
  tappa quadrata, 3-4 ripiani da 6-10 m, 20-30 m in tutto, il forte dei predoni sull'ultimo. Ogni parete è a gradoni
  di roccia, salvo il pendio della strada, che la sale con una sola rampa al 9 % (le rampe su lati alterni: la strada
  attraversa ogni ripiano sotto gli occhi di quello sopra), una spalla di ghiaione sull'altro lato (la via lunga della
  fanteria) e un canalone in mezzo (la via coperta; i canaloni alternano anche loro). Sacchi a terra lungo ogni ciglio,
  massi ai piedi delle pareti, sui ripiani e lungo la via coperta.
- **Edifici di montagna** (M8), solo in questo impianto per ora: 2 malghe (casa e stalla di pietra, muro a secco) sui
  ripiani di mezzo e un borgo a gradoni a cavallo di un ciglio, una fila di case sotto la parete e due sopra, il vicolo
  di scalini in un canalone; le case alte guardano sopra i tetti di quelle basse (S2).
- **Passo 5, S6 frane**: il generatore segna fino a 2 frane per tappa di montagna: una sopra la salita della strada
  (dove il pendio sta almeno 4 m sopra la strada entro 18 m) e una sul ghiaione della spalla. Massi in bilico ne
  segnano la cima. Un colpo HE del cannone o una carica entro 5 m dalla cima (cratere di almeno 0,5 m: non le
  granate) la stacca: una cicatrice di 10 m profonda 1,5 m, le schegge che volano a valle, la polvere; 0,9 s dopo un
  cumulo di terra lungo 12 m e alto 2,8 m al piede, con 6 blocchi di roccia, più largo della strada. Il carro non lo
  supera finché l'HE non lo scava; la fanteria lo scavalca. Chi sta sulla sua strada, uomini e mezzi delle due parti,
  è travolto. La radio avvisa. Valori in `[slides]` di config/game.toml e in `[mountain]` di config/modules.toml.
- **Non ancora**: edifici di montagna negli altri impianti; il crollo del muro di sostegno che fa
  crollare la casa sopra; le misure M10 come controlli (oggi la tappa è rifatta per i controlli generali: il carro
  all'uscita, gli obiettivi a piedi, 40 m al massimo allo scoperto); la piena non danneggia ancora
  i mezzi, non spegne i fuochi e non porta via tende e casse; la carica non si vede piazzata; in «Altura
  fortificata» lo sperone cade quasi sempre nella stessa colonna.
