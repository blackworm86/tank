# Ratti del Deserto: scafi, super specialisti e moduli nuovi

Descrizioni del direttore del 2026-12-23. **Schede approvate dal direttore lo stesso giorno** («Approvo»), proposte comprese.
Niente è ancora costruito. In ogni scheda, «Deciso» è quello che ha scritto il direttore; «Proposta» è del coordinatore,
approvata come punto di partenza: i numeri si ritoccano giocando.

Questo documento sostituisce la riga di `fazioni.md` §3.5 che vietava armature potenziate ed esoscheletri.

## 1. Scafi da pilotare

Sono sbloccabili, e i Ratti li schierano anche in combattimento. Come si sblocca ognuno si decide più avanti: **per ora
tutti gli scafi si scelgono a inizio campagna**, così il direttore può provarli (2026-12-23).

| | Mech bipede | Hovertank d'assalto | Carro modulare |
|---|---|---|---|
| Slot modulo | 4 | fino a 4 | fino a 6 |
| Modulo di partenza | Jump Jets, solo suo | Scudo a impulsi | Sistema d'arma robotizzato |
| Armi principali | 2 insieme | 1 | fino a 3, una alla volta |
| Coassiale | no | come gli altri scafi | come gli altri scafi |
| Truppe, vano di livello 0 / 1 / 2 / 3 | nessuna, vano non migliorabile | 0 / 2 / 4 / 6 | 2 / 4 / 6 / 8 |
| Punto debole | non trasporta, il salto lo danneggia | arretra a ogni sparo | poco corazzato |

**Armi principali, regola per tutti e tre** (il direttore, 2026-12-23: «devono essere compatibili con le armi principali
che il giocatore può installare; il mech ne deve montare due, anche diverse, una per braccio»). Ogni scafo nuovo monta
tutte le 21 armi principali del gioco (`assets/models/arma_*.glb`) a misura vera sull'attacco standard, senza che
tocchino scafo, torretta, braccio o terreno. Sul mech ogni braccio sceglie la sua arma da solo; sul carro modulare vale
per l'arma in tiro e per le due di riserva.

**Proposta: i numeri degli scafi in gioco** (2026-12-24, con il codice; nei dati `hull.<id>` di
`data/base/upgrades.toml`, `hull_<id>_*` di `rules/tank.toml`, `armour.<id>` di `armour.toml`). Integrità, velocità e
sterzata sono multipli del carro da battaglia, come per gli altri scafi; la corazza è in millimetri, fronte / fianco /
retro.

| | Mech bipede | Hovertank d'assalto | Carro modulare |
|---|---|---|---|
| Integrità | 0,7 (980) | 0,6 (840) | 0,5 (700) |
| Velocità | 1,0 | 1,4 | 1,25 |
| Sterzata | 1,0 | 1,3 | 1,1 |
| Corazza | 110 / 60 / 30 | 90 / 45 / 25 | 40 / 20 / 15 |
| Arma di partenza | 75 mm | 75 mm | 75 mm |
| Acqua | guada fino a 2 m (gambe alte) | vola anche sull'acqua profonda | guada fino a 1,3 m |

Il carro modulare è il meno corazzato dei carri: solo l'APC (30 / 15 / 10) ha piastre più sottili. Il vano del mech non
si migliora (`locked = ["bay"]`).

**Colori: chi lo guida, non il file** (il direttore, 2026-12-24: «assicurati che i nuovi scafi dei Ratti, se sono usati
dal giocatore, abbiano i colori del giocatore, non dei ratti!»). Un modello solo per scafo, letto due volte. Guidato
dal giocatore, il mech, l'hovertank e il carro modulare, interi e relitti, prendono la tavolozza degli scafi nostri con
le stesse parti: lamiera grigia → oliva `paint`, rosa → secondo oliva `paint2`, anelli e portelli → oliva scuro `paint3`,
giunti → `gunmetal`, nero catrame → `rubber`; sui relitti il rosa sporco → `paint3` e la ruggine → `stock`. La
mezzaluna dei Ratti (`finsegna`) sparisce e al suo posto c'è la nostra striscia verde (`nstriscia`), che i Ratti non
mostrano. I mezzi dei Ratti restano rosa con la mezzaluna. Le armi principali montate restano quelle degli altri scafi.
Nel codice `Paint` e `VehicleModels::for_player` (`src/presentation/vehicle_model.rs`); il visore mostra la versione
nostra sotto «Nostri / mezzi» e quella dei Ratti sotto «Fazioni / ratti / mezzi»; la prova è `tests/players_paint.rs`.

### 1.1 Mech bipede con doppia arma principale

**Deciso.** Ispirato ai mech di MechWarrior. Le due armi principali puntano sempre nella stessa direzione: una spara con
il tasto sinistro, l'altra con il destro. Parte con i **Jump Jets**, che non si ottengono in altro modo e non si montano
su altri scafi.

Com'è fatto, deciso dal direttore (2026-12-23): come un mech di MechWarrior, «con il tronco superiore indipendente
dalle gambe e i due attacchi per le due armi principali sul braccio destro e sul braccio sinistro».

La misura, decisa dal direttore sul foglio di confronto (2026-12-23): «4,4 metri» di altezza. Il modello
(`assets/models/ratti_mech.glb`) è largo 5,46 m con le braccia e le armi, 4,1 m ai piedi, lungo 6,4 m dalle bocche dei
cannoni al retro. Gli attacchi standard delle armi (0,8 × 0,6 × 0,35 m) restano a misura vera, sulle capsule larghe
0,84 m e alte 0,81 m. Con le braccia passa nei varchi da 5,5 m dei muri, ma di misura: restano 4 cm.

Le armi sulle due braccia (**proposta**, con il codice; 2026-12-23): le armi non sono simmetriche e sporgono da un lato
solo, così sul braccio sinistro andrebbero verso l'esterno (fino a 5,76 m con la gat40). Il gioco specchia l'arma
montata sul braccio sinistro: le parti che sporgono vanno verso il busto su tutti e due i bracci e gli attacchi restano
dove sono. Misurato con l'arma sinistra specchiata, su tutte le 21 e in sei coppie: nessun contatto, largo 5,46 m con
quasi tutte; superano comunque i 5,5 m dei varchi la gas (5,55 m), la c120 e la rl (5,51 m), e due gas insieme fanno
5,64 m. Come passa nei varchi con queste armi si decide con il codice.

La camminata, decisa dal direttore (2026-12-23): l'animazione «deve essere fluida, con camminata a velocità bassa e
alta, deve adattarsi alle curve che fa il giocatore e al terreno».

Come si fa (**proposta**, con il codice):
- il passo segue la velocità vera: piano passi corti e lenti, forte falcate lunghe con più molleggio; fra i due si passa
  senza scatti, anche in partenza, in frenata e in retromarcia;
- il piede a terra resta fermo dove si è posato: non scivola mai più di 5 cm;
- in curva il piede esterno fa il passo più lungo e i piedi si girano a ogni passo; da fermo il mech si gira a piccoli
  passi, non ruota sul posto come una torretta. Il busto resta libero di mirare altrove;
- ogni piede si posa all'altezza vera del suolo e ne prende la pendenza; il bacino sale, scende e si inclina di
  conseguenza, su pendii, gradini, macerie e crateri;
- salto dei Jump Jets: gambe piegate prima, raccolte in volo, molleggio all'atterraggio.

Le giunture del modello, misurate (2026-12-23): la coscia è una forcella e lo stinco ci gira in mezzo, largo quasi come
nel modello approvato; la caviglia è una sfera seduta in un collare tondo sul piede, alto davanti e ai lati. Libere senza
che un pezzo entri in un altro: l'anca da −95° a +45° avanti e indietro, ±20° di rotazione e di rollio; il ginocchio da
−40° a +120°; la caviglia da −40° a +25° col piede a terra, ±30° di rollio, ±85° di rotazione.
Dentro questi limiti il mech fa un passo di 2 m, posa un piede 1 m più in alto dell'altro, si accovaccia di 0,6 m per
il salto, gira di 20° a ogni passo e sta su pendii di 25° in ogni direzione, alzando o abbassando il bacino fino a
0,4 m. Su un pendio di sbieco in salita le canne toccano il suolo davanti: le braccia le alzano di qualche grado. I
numeri sono nel modello (`walker` dello scafo: lunghezze, limiti, pose provate).

**Deciso, mech ridisegnato (2026-12-24).** Il direttore, provato in gioco: «le animazioni sono grossolane, il salto non
sembra un salto, la geometria del mech é poco sexy. Voglio ridisegnarlo, in particolare zampe e "piedi", che devono essere
articolari». Fra tre tipi di gamba ha scelto «A», la zampa a tre segmenti: coscia in avanti, stinco all'indietro fino al
tallone alzato, terzo segmento in avanti fino alla caviglia; piede con tre dita davanti e una dietro, ognuna di due pezzi.
La tavola nuova è il Passo 174 dello Studio; quella del Passo 164 è superata. Restano altezza, attacchi delle armi, busto
che gira, moduli e colori. Il modello, le giunture misurate e la camminata descritti qui sopra sono quelli vecchi: valgono
finché il modello nuovo non è approvato.

**Deciso, torso compatto (2026-12-24).** Il direttore ha scartato la prima tavola: «il torso/torretta è troppo allungato e
simile ai mezzi a ruote dei Ratti; voglio che sia più compatto, in modo da non coprire troppo il movimento delle gambe
viste dalla prospettiva dall'alto del gioco!». Misure della sagoma allegata al Passo 174 (**proposta**): torso lungo 2 m,
largo 1,9 m, alto 1,5 m, come un casco chiuso; le gambe stanno fuori dal torso, nel vuoto fra il torso e i cannoni, a
1,4 m dal centro, così dall'alto ginocchia, talloni e dita si vedono sempre.

**Deciso, stile militare e gondole vicine (2026-12-24).** Scartata anche la seconda tavola: «vorrei fosse più affine ai
mech di mechwarrior, un po' meno semplice, più "industrial" e militare, con le gondole per le armi principali meno
distanziate dal corpo». Queste misure sostituiscono quelle qui sopra (**proposta**, sagoma del Passo 174): torso 2,1 × 2 ×
1,6 m a più masse, cabina piccola e bassa fra due blocchi laterali, piastre sovrapposte, radiatore dietro; gondole a 10 cm
dal torso, centro dell'arma a 1,5 m dal centro del mech, largo 3,9 m in tutto; gambe massicce a 1,36 m dal centro. Le parti
delle armi che sporgono da un lato vanno verso l'esterno su tutti e due i lati, non più verso il busto. La telecamera
guarda fra 33° e 56°, quindi le gambe restano in vista sotto le gondole.

**Deciso, modello approvato (2026-12-24).** Il direttore ha scelto la quarta tavola (`ratti_mech-c04.png`) e approvato il
modello ricalcato: «Approvo, procedi». La barra in metri della tavola è sbagliata: la scala viene dai 4,4 m di altezza (58,6
px per metro). Misure: lungo 4,88 m, largo 4,13 m alle gondole e 4,49 m ai piedi, attacchi delle armi a ±1,64 m, gambe a
1,44 m; intero 6036 triangoli. Resta da approvare il movimento; fino ad allora in gioco c'è il mech di prima.

Come si anima quello nuovo (**proposta**): cicli fatti a mano in Blender (piano, forte, curva, giro sul posto, partenza,
frenata, retromarcia) mescolati secondo la velocità vera, e sopra una correzione che posa ogni piede e ogni dito sul suolo.
Il salto ha cinque tempi: si carica, spinge, vola, tocca, ammortizza. Ogni giuntura si prova su tutta la corsa, senza che
un pezzo entri in un altro.

I Jump Jets:
- il giocatore sceglie un punto entro 50 m e il mech ci salta. «Solo a terra» (2026-12-23): il punto è terreno libero, largo
  abbastanza per il mech, mai un edificio; muri ed edifici in mezzo li scavalca;
- **deciso, mai sugli alberi (2026-12-28).** Il direttore: «no, mai sugli alberi. il mech rischierebbe di rimanere
  incastrato in un bosco, schiacciando alcuni alberi ma rimanendo circondato da altri!» Un punto con un albero è rifiutato;
- schiaccia i soldati su cui atterra e fa danni da impatto ai veicoli nemici;
- subisce il 50% del danno inflitto;
- ricarica 1 minuto.

**Proposta.**
- Il tasto destro è già libero: guidando oggi spara la coassiale, che il mech non ha. Con squadre scelte resta l'ordine.
- L'aspetto e le insegne sono nostri; di MechWarrior si prende il tipo di macchina, non un modello.
- Il danno da impatto parte da 300, come un colpo del 105. Il mech ne subisce quindi 150.

<!-- rats3: mech -->
**Proposta, con il codice (2026-12-24).** I numeri sono in `hull.mech` e `system.jump_jets` (data/base/upgrades.toml).
- Le due armi: la sinistra è l'arma principale del carro, la destra una seconda arma con ricarica, calore, colpi e
  mirino suoi (un anello più piccolo con la D e i colpi rimasti). Partono tutte e due col 75 mm. Le bocche stanno a
  2,3 m dalla linea della torretta, una per lato, e mirano lo stesso punto.
- Nel menu K ogni braccio ha il suo riquadro e prende qualunque arma, pesanti comprese. Due armi uguali si possono
  montare (il direttore, 2026-12-28: «non è possibile installare due armi principali dello stesso tipo sul Mech»): un'arma
  posseduta va su tutti e due i bracci senza comprarla di nuovo. Ogni braccio ha la sua ricarica, il suo calore, la sua
  carica, i suoi segni della salva, il suo missile filoguidato e il suo colpo scelto. «Scambia i bracci» cambia di posto
  due armi diverse; con due uguali è spento.
- Il colpo si sceglie per ogni braccio (il direttore, 2026-12-28: «maiusc+tab, oppure cliccando direttamente»): Tab o un
  clic sulla riga di sopra per il sinistro, Maiusc+Tab o un clic sulla riga di sotto per il destro, anche in pausa
  tattica. Il cannone lanciagas cambia così gas e fumo. La scelta resta se cambia l'arma, quando la nuova carica quel
  colpo; a ogni tappa i due bracci ripartono dal primo.
- Il salto: 0,4 s accovacciato, 1,6 s in volo, 0,5 s piegato all'atterraggio. L'arco sale almeno 6 m sopra la linea
  dritta e passa 1,5 m sopra quello che c'è sotto, al massimo 60 m.
- Il punto d'atterraggio è buono se, per 3 m intorno, è nella mappa, non è un edificio, un tetto o macerie, l'acqua è
  più bassa di quella che il mech guada (2 m) e il suolo non sale né scende più di 1,5 m. Un marciapiede è suolo: ci si
  atterra (il coordinatore, 2026-12-28). Altrimenti il salto è rifiutato con un messaggio che dice che cosa c'è lì, e la
  ricarica non parte. Un punto oltre 50 m è riportato a 50 m.
- All'atterraggio: i soldati entro 2,5 m dal centro sono schiacciati (1000 di danno), i veicoli nemici il cui fianco è
  entro 2,5 m prendono 300, penetrazione 400 mm; il mech perde 150 per ogni veicolo colpito, niente se non ne colpisce.
<!-- rats3: mech end -->

### 1.2 Hovertank d'assalto

Com'è fatto, deciso dal direttore (2026-12-23), che ha scartato la prima tavola e il suo modello: «quel radome posteriore
impedisce alla torretta di girare»; dev'essere «più massiccio, una specie di T90 senza cingoli e con reattori posteriori».
Quindi scafo basso e pesante, grosse piastre laterali al posto dei cingoli, due reattori incassati nel retro e il ponte
vuoto intorno alla torretta, che gira di 360° con qualsiasi arma. Lo Scudo a impulsi esce da quattro piastre piatte a filo
del ponte (**proposta**).

Le misure del modello (2026-12-23): 7,66 × 3,90 m senza il cannone, 2,46 m al tetto della torretta, il ventre a
0,34 m sopra la base del modello (in gioco vola più alto: sotto). La torretta sta 0,24 m più alta che nella tavola, perché tutte le 21 armi girino per 360° senza
toccare lo scafo; i suoi fianchi scendono fin quasi al ponte e coprono l'anello. Approvato dal direttore (2026-12-24).

**Deciso, quota di volo (2026-12-24).** Il direttore, provato in gioco: «è troppo attaccato al terreno, dovrebbe
fluttuare leggermente a circa 50cm dal terreno». Fra il suolo (o la superficie dell'acqua) e il punto più basso dello
scafo restano 0,5 m d'aria, mai meno di 0,3 m. Segue il terreno morbido, su molle, sopra un piano che passa per il suolo
sotto tutta la pancia: scavalca gradini, solchi e bordi di cratere senza ricalcarli. Oscilla di pochi centimetri su due
onde lente e scollegate, mai a tempo fisso; si inclina poco in partenza, in frenata, in curva e a ogni colpo. L'ombra si
stacca dallo scafo. La cima di un muro accanto, più di 1,5 m sopra il piano dello scafo (`climb_m`), non lo solleva.
Numeri in `[tank_model] hover` di config/game.toml (`gap_m` 0,5, `floor_m` 0,3, `bob_m` 0,03),
codice in src/presentation/suspension.rs; l'extra `hover` del modello dice solo che vola.

**Deciso.** Scafo veloce. Passa su ogni terreno senza perdere velocità e sale i pendii medi senza malus; non scala
scogliere né pareti verticali. A ogni sparo arretra nel verso opposto al tiro, tanto più quanto è potente l'arma.
Parte con lo Scudo a impulsi. «Solo l'acqua» (2026-12-23): attraversa anche fiumi e laghi profondi, ma le mine esplodono
sotto di lui come sotto gli altri scafi.

> Nel testo c'è «non vola sopra a qualsiasi tipo di terreno senza penalità»: è letto come «vola sopra».

**Proposta: arretramento per arma.** I valori seguono la spinta reale dei calibri, ridotti per restare guidabili. Le armi
a razzo e a energia non spingono quasi nulla. Il gioco non ha un 130: il più grosso è il 120.

| Arma | Arretra a ogni sparo |
|---|---|
| Laser, arco elettrico, lancia-mine | 0 |
| Lanciarazzi, filoguidato, missile a ricerca | 0,1 m |
| Cannone a gas, lanciafiamme | 0,2 m (il lanciafiamme ogni secondo) |
| 25 mm | 0,3 m a raffica |
| Lanciarazzi multiplo | 0,4 m a salva |
| Lanciagranate da 40 | 0,4 m a raffica |
| Super Gatling 40 | 0,6 m ogni secondo di fuoco |
| Alta velocità 60, 75 mm | 1,2 m |
| Mortaio, tamburo 80 | 1,5 m |
| Doppia canna 85 | 1,7 m per canna |
| 105 mm | 2,5 m |
| Obice, railgun a piena carica | 3,5 m |
| 120 mm | 3,5 m |

Contro un muro o un albero si ferma: non lo attraversa e non subisce danni.

**Proposta, con il codice (2026-12-24).** I numeri della tabella sono in `hull.hovertank.recoil_m`
(`data/base/upgrades.toml`). La spinta va contro la direzione del colpo e dura un quarto di secondo
(`recoil_push_s`). Una raffica del 25 mm o del lanciagranate e una salva del lanciarazzi multiplo spingono una volta
sola: i colpi a meno di 0,6 s l'uno dall'altro sono la stessa raffica (`recoil_group_s`). Lanciafiamme e Super Gatling
spingono per il tempo di fuoco: ogni colpo vale i secondi dal precedente, al massimo 0,25 s. Il tamburo 80 spinge a
ogni colpo, come dice la tabella: sei colpi di fila fanno 9 m. Se dietro c'è un muro, un albero o un altro mezzo, la
spinta si ferma lì e il resto si perde. Sulla terra lo scafo non perde velocità né sulla sabbia molle né in salita;
scogliere e pendii oltre il 60 % lo fermano come gli altri. Sull'acqua profonda va a piena velocità, in superficie.

**Deciso, il volo che si vede** (il direttore, 2026-12-25: «Medio», fra il bagliore medio e il forte;
`src/presentation/hover_fx.rs`, `[tank_model] hover_fx`). Sotto l'hovertank, il nostro e quello dei Ratti, un velo basso
di polvere esce da tutto il giro dello scafo: poca da fermo, di più quando parte, frena, gira o spara. Sull'acqua
spruzzi e schiuma. Sotto la pancia un bagliore azzurro che pulsa piano da fermo e cresce in moto; sulla sabbia si
legge azzurro, i muri vicini si illuminano ma restano del loro colore. Non lascia strisce di cingoli né gli sbuffi di
polvere degli altri mezzi (`[treads] unmarked_hulls`, `own_dust_hulls`). I numeri del bagliore forte restano annotati
sopra la riga in `config/game.toml`.

### 1.3 Carro modulare

**Deciso.** Monta fino a 3 armi principali, da scegliere nell'officina (menu K, da modificare). Il modulo **Sistema d'arma
robotizzato** passa all'arma successiva anche in combattimento; ricarica 10 secondi. Il suo punto debole è la corazza:
«è poco corazzato» (2026-12-23). Non è detto lento.

Com'è fatto, deciso dal direttore (2026-12-23): «una via di mezzo tra un Bradley e un autoblindo, con otto ruote al posto
dei cingoli». Niente cassa dietro la torretta, che deve poter girare; la truppa sta dentro lo scafo.

Le misure del modello, approvato dal direttore (2026-12-24): 7,79 m di lunghezza col cannone (lo scafo 7,6 m), 3,73 m
di larghezza sui mozzi delle ruote (lo scafo 2,8 m, sui parafanghi 3,2 m), 2,8 m al tetto della torretta e 3,11 m in
cima al braccio ripiegato; ruote di 1,28 m, larghe 0,57 m. La torretta sta 0,24 m più alta che nella tavola, perché
tutte le 21 armi girino per 360° e scendano a −8° in ogni direzione; i suoi fianchi scendono fino a 3 cm dal ponte e
coprono l'anello. Le due armi di riserva stanno su un portapacchi aperto dietro la torretta, fissato a lei, e puntano
indietro sopra il ponte; il braccio, più lungo che nella tavola, sta su una ralla più avanti, così raggiunge le due
riserve e l'attacco in tiro (la prova delle armi, 2026-12-23 e 24).

**Deciso, sospensioni (2026-12-24).** Il direttore, provato in gioco: «le ruote non seguono il terreno con le
sospensioni, va cambiato». Ognuna delle otto ruote sale e scende per conto suo e tocca il suolo vero (rampe, gradini di
voxel, macerie, bordi di cratere) dove lo toccherebbe una ruota tonda: sul bordo di un gradino lo sale, non salta. Corsa
di ±0,25 m da mezzo fuoristrada pesante. Sopra le ruote i parafanghi lasciano solo 3 cm, quindi le molle tengono lo
scafo 0,22 m sopra la sua posizione nel modello: le ruote pendono di tanto e hanno spazio per salire. Una ruota che
arriva al parafango alza lo scafo; una buca più profonda della corsa (un cratere da cannone) la lascia sospesa, come su
un camion vero. Lo scafo si posa sulla media delle ruote con molla e smorzamento, beccheggia in partenza e in frenata e
rolla in curva. Le ruote girano secondo la strada fatta, anche in retromarcia; i due assi anteriori sterzano. La guida
non cambia. Quello che sta più di 1,5 m sopra il piano dello scafo (`climb_m`, la cima di un muro accanto) non è suolo:
le ruote non ci salgono. Numeri in `[tank_model] sprung` di config/game.toml, codice in src/presentation/suspension.rs.

**Proposta.**
- È l'eccezione alla regola di `carro.md` §9, per cui le armi si cambiano solo fuori dal combattimento.
- Il modulo occupa uno dei 6 slot. I sistemi attivi oggi usano i tasti 1-4: per montarne di più servono anche 5 e 6.

<!-- rats4: modular -->
**Proposta, con il codice (2026-12-24).** I numeri sono in `hull.carro_modulare` e `system.robot_arm`.
- Per montare le armi, finché Interfaccia non disegna il menu K a tre armi: nel K si sceglie un'arma e va in tiro;
  quella che c'era passa prima fra le riserve; con tre armi la più vecchia esce (resta comprata e si rimonta).
- Il tasto del Sistema d'arma robotizzato passa alla prima riserva; l'arma tolta va in fondo, così il tasto fa il giro
  delle tre. Il braccio impiega 3 s a cambiarle (`swap_s`) e intanto l'arma principale non spara; il tasto torna
  pronto 10 s dopo averlo premuto.
- Ogni arma tiene i suoi colpi, la ricarica e il calore mentre sta in riserva; un'arma mai usata nel settore arriva
  con le rastrelliere piene. A ogni settore nuovo tutte ripartono piene, come l'arma principale.
- Senza riserve il tasto dice che le armi si montano nel menu K e la ricarica non parte.
<!-- rats4: modular end -->

## 2. Super specialisti

**Deciso.** Sono soldati dei Ratti, che li schierano in battaglia. Alcune missioni dei Ratti permettono di averne nelle
proprie squadre in due modi: un soldato dei Ratti già formato, oppure un «addestramento speciale» per un nostro soldato.

**Deciso, chi sceglie tra i due** (il direttore, 2026-12-24, alla domanda «Super specialista dopo una missione dei Ratti:
chi decide tra uomo formato e addestramento?»): «Lo decide la missione». Ogni missione offre uno solo dei due premi e il
giocatore lo vede prima di partire.

**Deciso, le due missioni** (il direttore, 2026-12-24: «Approvo»; `src/campaign/gifts.rs`, numeri `factions.gift_*`):

- **Il relitto conteso**, prototipo consegnato intatto ai Ratti: l'**addestramento speciale** di un nostro soldato.
  Basta non essere loro ostili. Riparte dal primo livello e tiene nome e volto.
- **L'assedio dell'enclave** rotto con il carro sul posto: un **loro soldato già formato**, al primo livello, solo se
  sono già nostri amici.
- Ogni premio si ha **una volta per campagna**, dalla terza colonna della mappa in poi. Quale dei due specialisti dia
  ciascuna missione lo decide il seme della campagna: sempre uno per tipo. Si legge nel riquadro del settore prima di
  partire.
- Il prototipo consegnato **richiama l'Orda**: assedia l'enclave dei Ratti più vicina davanti a noi, una mossa più tardi
  di un assedio normale. L'operazione è subito segnata sulla mappa.
- Il soldato si sceglie in una finestra sulla tappa. «Non ora» lo fa aspettare: si sceglie più tardi a un'enclave dei
  Ratti, oppure in caserma (C) tra un settore e l'altro. L'uomo formato entra in una squadra con un posto libero o in una
  nuova; solo con tutte le squadre piene prende il posto di un uomo scelto dal giocatore.
- **Morto, è perso per la campagna** (proposta in uso, in attesa del direttore: `gift_dead_for_good`; con 0 la sua
  missione si riapre).

**Deciso, i due specialisti in battaglia** (il direttore, 2026-12-24: «Approvo»; `src/campaign/rats_men.rs`):

- Amici dei Ratti combattono **con noi**, ostili **contro di noi**, neutrali non si vedono.
- In una tappa c'è **un mezzo oppure uno specialista, mai tutti e due**. I Ratti si incontrano quanto prima: delle tappe
  in cui schiererebbero un mezzo, il 40% ha uno specialista (`factions.specialist_share`), metà delle volte l'uno e
  metà l'altro.
- L'armatura ha con sé due tecnici (`armour_mates`); l'operativo è solo.
- **Alleati**: scendono vicino al carro, non prendono ordini e gli restano intorno. Tengono i colori dei Ratti, grigio e rosa.
- **Nemici**: l'armatura aspetta verso l'uscita, dove starebbe un mezzo; l'operativo sul punto più alto entro 28 m dalla
  strada (`operative_reach_m`) che ne vede il tratto finale: cerca riparo intorno, ma non insegue
  oltre 30 m dal suo posto. Non obbediscono al Generale dell'Orda. La radio avvisa all'inizio della tappa, in tutti e due i casi.
- Se i Ratti diventano ostili durante la tappa, lo specialista alleato si volta contro di noi.

**Deciso, l'operativo nemico è leale** (il coordinatore, 2026-12-24: «avviso alla radio, un segno quando spara, si vede
da vicino», «un colpo solo non deve togliere più di circa un quarto della vita di un carro sano»; prove
`tests/rats_operative.rs`):

- In mimetica lo vediamo come un uomo fermo in un cespuglio: un soldato da circa 11 m, il carro da 16, un esploratore da
  22 (36 con il binocolo), con il visore termico fin dove arriva la vista. Finché nessuno dei nostri lo vede, non gli
  sparano né i soldati, né la coassiale, né la torretta automatica, né i mezzi dei Ratti alleati (`Battle::veiled`).
- A ogni colpo la radio dice a che ora e a che distanza, sul campo resta la sagoma dov'era e sulla minimappa un cerchio
  rosso per 8 s (`factions.operative_mark_s`). Per 5 s si vede come chiunque.
- Vede come ogni nemico a piedi, circa 32 m: il railgun arriva a 90, ma non spara a chi non ha visto.
- Le armi pesanti dei nemici (plasma, railgun) valgono con la loro perforazione, sul nostro carro e sui nostri mezzi. Un
  colpo di un uomo toglie al massimo un quarto del carro intero (`damage.man_shot_max_k`). Lo scudo a impulsi lo ferma.

| Railgun nemico, un colpo | Fronte | Fianco | Retro |
|---|---|---|---|
| Leggero (700) | 80, 11% | 140, 20% | 175, 25% (al limite) |
| Medio (1400) | 80, 6% | 140, 10% | 200, 14% |
| Trasporto (560) | 80, 14% | 140, 25% (al limite) | 140, 25% (al limite) |

- Due operativi mimetizzati, uno per parte, in campo aperto: il nostro trova il loro da 35 m (da 54 m col visore termico),
  il loro trova il nostro da 8 m.

| | Soldato in armatura potenziata | Operativo mimetico |
|---|---|---|
| Unisce | Fuciliere e Mitragliere, tutte le abilità | Esploratore e Cecchino, tutte le abilità |
| Arma | mitragliatore al plasma: danni ingenti a strutture e veicoli poco corazzati | railgun di precisione: ignora ogni copertura, perfora anche i veicoli molto corazzati |
| Tratto unico | esoscheletro: corre a 1,5 volte la velocità di ogni altra truppa, salute 150% | mimetica ottica: quasi invisibile finché non spara |

Le abilità arrivano **a livelli** (il direttore, 2026-12-23), ognuna al livello che ha nel suo mestiere (`soldati.md` §5):

| Livello | Armatura potenziata | Operativo mimetico |
|---|---|---|
| 1 | Assalta l'edificio, Sopprimi | Ricognizione, Colpo antimateriale |
| 2 | Flashbang, Munizioni antifanteria | Binocolo, Munizioni .50 |
| 3 | Granate | Visore termico |

L'esoscheletro è «più simile all'esoscheletro del film Aliens, ma militare, non civile» (il direttore, 2026-12-23, dopo
la prima tavola, troppo sottile): una macchina d'acciaio aperta e pesante con braccia e gambe sue, il pilota in piedi
dentro e visibile davanti, due pinze al posto delle mani, piastre corazzate, niente aspetto da cantiere. La sagoma è
nostra.

Come tiene il mitragliatore al plasma, deciso dal direttore (2026-12-23): «voglio che il soldato imbracci la
mitragliatrice con il braccio destro. Il sinistro impugna una impugnatura orizzontale, come i soldati brandeggiavano la
MG42 impugnando il bipiede in orizzontale». L'arma sta sotto il braccio destro, contro il fianco; la maniglia sporge
dalla canna «di traverso, verso sinistra». Si brandeggia girando il busto con l'arma. Le pose e l'arma di prima, retta
dalle due pinze davanti, sono bocciate.

L'operativo mimetico è «un cecchino tecnologico con una tuta mimetizzante» (il direttore, 2026-12-23, dopo la prima tavola:
«sembra un motociclista»): cappuccio largo e mantellina a grandi pannelli grigi che piegano la luce, un oculare di mira
sull'occhio destro, niente casco né visiera.

**Proposta.**
- L'armatura potenziata è alta 2,7 m e larga 1,8 m (un soldato è alto 1,8 m); il mitragliatore al plasma è lungo 2 m.
  Se passa dalle porte e come usa i ripari si decide con il codice.
- Occupano un posto in squadra come tutti: massimo quattro uomini.
- Chi esce dall'addestramento speciale entra al livello 1, come chi prende un mestiere nuovo. L'arma e il tratto unico li
  ha da subito.
- Il railgun ignora già ogni copertura: le Munizioni .50 all'operativo aggiungono solo il voxel di riparo distrutto.
- L'operativo che spara resta visibile per 5 secondi, poi sparisce di nuovo.
- Come ogni essere umano del gioco, i modelli partono dal GLB Meshy del direttore, poi il ricalco.

**Nel gioco, tappa 1 (2026-12-24, Proposta: numeri provvisori da provare giocando).** Nel codice sono `exo` (armatura) e
`cloak` (operativo); i numeri stanno in `data/base/units.toml` e `data/base/weapons.toml`.
- Si scelgono nella sandbox, nel pannello delle squadre (F4), come gli altri mestieri. Per creare l'uomo già formato o
  per l'addestramento speciale di un nostro soldato ci sono `jobs::formed` e `jobs::special_training` (livello 1).
- L'armatura corre a 6,3 m/s, cioè 1,5 volte il passo delle nostre truppe (4,2 m/s; l'esploratore va a 5,25). Ha 150
  di salute contro i 100 di un soldato, e il 150% resta a ogni livello.
- Il mitragliatore al plasma (`plasma_mg`) ha questi numeri:
  - portata 30 m, 20 danni ogni 0,25 s, precisione 0,4;
  - perfora 30 mm, quindi passa le piastre dei mezzi leggeri (15 mm al massimo) ma non quelle di un carro;
  - fa 3 volte il danno sui mezzi e sulle strutture;
  - un colpo su un muro o su un edificio ne porta via una palla di 0,5 m.
- Il railgun (`rail_rifle`; quello del carro resta `railgun`) ha questi numeri:
  - portata 90 m, 200 danni ogni 4,5 s, precisione 0,9;
  - perfora 250 mm, quindi passa anche il fronte del carro dell'Orda (100 mm);
  - fa 2 volte il danno sui mezzi;
  - nessun riparo lo ferma, nemmeno la finestra di un edificio. Serve comunque la linea di tiro: un muro pieno ferma il
    colpo.
- La mimetica funziona così:
  - il nemico vede l'operativo solo entro un quarto della sua vista, cioè 8 m per il predone a piedi, che vede a 32;
  - vale per ogni occhio dell'Orda, a piedi, sui mezzi e nei mestieri;
  - dopo che ha sparato è visibile come chiunque per 5 secondi;
  - chi si arrende non è più mimetizzato.
- Per il giocatore, l'operativo mimetizzato è disegnato semitrasparente (35%), tinto d'azzurro pallido e senza il filtro
  pixel: si riconosce a colpo d'occhio, col filtro acceso o spento e alla qualità bassa. Dietro un muro ha la sagoma
  verde come tutti.
- L'icona sulla carta è provvisoria: l'armatura ha quella del mitragliere, l'operativo quella del cecchino, finché il
  direttore non disegna le loro.
- **Colori: di chi li possiede, non del file** (il direttore, 2026-12-24, alla domanda «Che colori hanno i super
  specialisti quando sono nelle tue squadre?»: «I miei colori»). Un modello solo per ciascuno, letto in due modi, come
  gli scafi dei Ratti guidati dal giocatore:
  - nelle squadre del giocatore l'armatura, l'operativo e le loro armi hanno i colori dei nostri soldati
    (`soldier_model.players_wear`): il grigio delle piastre e la tuta del pilota il verde della divisa, il rosa il
    secondo verde, il grigio chiaro il colore delle cinghie, il nero catrame il cuoio degli scarponi. L'acciaio, la
    pelle e il calcio restano come nel modello;
  - sull'armatura del giocatore non c'è la mezzaluna dei Ratti sullo zaino. Resta rosa solo la camera tonda del plasma,
    perché è la luce dell'arma (`soldier_model.players_marks`);
  - quelli dei Ratti restano grigi e rosa, con la mezzaluna;
  - vale a ogni distanza, per l'uomo a terra e per l'arma che lascia cadere.
- I due modelli non hanno una clip di resa: chi si arrende resta in piedi e lascia l'arma.
- I due modelli sono in metri veri e il gioco li disegna così, come tutti gli uomini (dal 2026-12-28). Le loro altezze
  sono in `soldier_model.real_h_m`.

**Nel gioco, tappa 2 (2026-12-24): le abilità a livelli.**
- In `data/base/units.toml` ognuno dei due ha `joins`, i mestieri che unisce: l'armatura `["rifle", "mg"]`, l'operativo
  `["scout", "sniper"]`. I poteri di quei mestieri sono suoi, ognuno al livello che ha nel suo mestiere, senza copiarli:
  è la tabella qui sopra.
- Sulla sua carta compaiono i tasti dei due mestieri, chiusi fino al livello che li apre; «Solo lui» li dà a lui solo.
  Il menu del tasto destro dà alla sua squadra le righe speciali dei due mestieri, chiuse allo stesso modo.
- Ha anche gli occhi e le orecchie dei suoi mestieri:
  - l'operativo sente il carro ovunque, come l'esploratore e il cecchino;
  - vede lontano come un cecchino e scopre i nascosti come un esploratore, col binocolo dal livello 2 e col visore
    termico dal livello 3;
  - il suo railgun si sente solo come direzione, come il fucile del cecchino;
  - il mitragliatore al plasma dell'armatura sopprime come una mitragliatrice.
- Le Munizioni .50 all'operativo tolgono a ogni colpo il voxel del riparo dietro cui sta il bersaglio. Il riparo non
  ferma comunque il railgun.
- Da solo cerca un posto alto con la linea di tiro, come il cecchino, e se ne va quando i nemici si avvicinano. In
  formazione di scorta («Seguimi») invece resta con la squadra, al posto che la scorta gli dà, finché non riceve un
  ordine (il coordinatore, 2026-12-24). Il cecchino resta fuori dalla scorta come prima.

**Nel gioco, tappa 3 (2026-12-24, Proposta): le misure dell'armatura e i casi.** I numeri stanno in
`data/base/units.toml`, alla voce dell'armatura.
- A bordo occupa due posti (`seats = 2`), sul mezzo e nel vano del carro. Il menu conta i posti liberi così.
- Negli edifici:
  - entra solo in quelli con entrambi i lati di almeno 8 m (`house_min_m`): palazzine e capannoni sì, case a schiera e
    avamposti no;
  - quando la sua squadra entra in un edificio piccolo, lui aspetta davanti alla porta e i compagni entrano;
  - dentro resta al piano terra: niente scale e niente tetti.
- Un riparo lo copre solo se sale almeno 1,8 m sopra i suoi piedi (`cover_min_m`): un muretto copre un soldato, non lui.
- Gli altri casi valgono come per ogni nostro soldato:
  - il medico lo cura fino alla sua salute piena, che è più alta;
  - nella campagna parte con la salute del suo mestiere, il 150%, e poi quella del livello;
  - da prigioniero non è mimetizzato;
  - morendo lascia cadere l'arma dalle pinze, come i nostri dal fucile, e chi si arrende la lascia cadere.
- Le pinze stanno al posto delle mani e tengono l'arma: la destra sull'impugnatura, la sinistra sulla maniglia di
  traverso, come nel foglio approvato. Non danno ordini nuovi.

## 3. Moduli per il carro

| Modulo | Deciso | Dura | Ricarica |
|---|---|---|---|
| **Scudo a impulsi** | una cupola protegge il carro e tutti gli amici entro 15 m | 10 s | 2 min |
| **Drone esploratore** | vola, invisibile ai nemici; si seleziona e si guida con il movimento, anche tracciando un percorso; alla fine esplode | 60 s | 2 min |
| **Torretta automatica** | si schiera cliccando un punto del terreno; attacca ogni nemico | 30 s | 2 min |

**Proposta.**
- Lo scudo ferma tutto ciò che viene sparato da fuori, cannonate comprese; chi entra a piedi nella cupola combatte
  normalmente, e da dentro si spara fuori.
- L'esplosione finale del drone è solo scenica, senza danni.
- La torretta si schiera entro 30 m dal carro; il suo modello c'è già (la torretta dei Ratti).
- Lo Scudo a impulsi si può trovare e montare su ogni scafo; l'hovertank lo ha già dall'inizio.

**Scudo a impulsi, costruito il 2026-12-24** (id `pulse_shield`, `src/systems/shield.rs`).
- Si compra e si trova come gli altri sistemi attivi; si usa col suo tasto, anche da fermo e in mischia. La cupola è
  una mezza sfera di `shield_r_m` (15 m) attorno al carro, per `shield_s` (10 s), e si sposta col carro; sotto il
  piano del carro diventa un cilindro, così chi sta poco più in basso accanto al carro è coperto.
- Un colpo si ferma quando attraversa la pelle della cupola andando verso l'interno: proiettili dei fucili, mitragliatrici
  dei mezzi, cannonate, razzi, bombe di mortaio e bottiglie. Uno scoppio fuori dalla cupola non ferisce chi sta dentro,
  e nemmeno una fiamma lanciata da fuori. Chi è dentro, amico o nemico, spara e combatte normalmente, anche verso
  fuori. Un colpo già dentro quando la cupola si sposta resta dentro.
- Si vede come una rete azzurra sottile (anello a terra, due anelli e otto meridiani), che negli ultimi 2 secondi
  lampeggia; dove un colpo si ferma, un lampo. La radio dice quando si spegne.
- **Proposta:** prezzo 230 rottami, come gli altri sistemi attivi.
- Uno scoppio fuori dalla cupola non fa nulla a chi sta dentro: né danni, né schegge, né paura (soppressione).

**Torretta automatica, costruita il 2026-12-24** (id `auto_turret`, `src/systems/auto_turret.rs`).
- Si compra e si trova come gli altri sistemi attivi. Col suo tasto si arma; poi un clic sinistro su un punto di
  terreno libero entro `turret_reach_m` (30 m) dal carro la posa, il destro annulla. Se lì non c'è terreno libero
  (acqua, edificio, ostacolo, un dislivello più alto di 2,5 m) la radio lo dice e la ricarica non parte.
- Sta in piedi `turret_s` (30 s), poi si spegne e sparisce; ricarica 2 minuti. Spara a ogni nemico che vede entro
  `turret_range_m`, il più vicino, uomo o mezzo; non spara attraverso i muri e mai ai nostri.
- I predoni la vedono come un bersaglio e le sparano; ha `turret_hp` punti; distrutta, resta il relitto
  (`ratti_torretta_distrutta.glb`) per `turret_wreck_s` (10 s).
- Quella del giocatore ha i colori del giocatore, non rosa: i materiali dei Ratti prendono i colori dei nostri scafi
  (`vehicle_model::players_colour`), la mezzaluna non si vede.
- **Proposta:** portata 40 m; 13,3 danni a colpo ogni 0,16 s (la mitragliatrice coassiale), precisione 0,6,
  soppressione 8; gira di 140° al secondo; 900 punti (2026-12-24: regge più di un razzo; contro una banda di tre fucili,
  una mitragliatrice e un razzo ogni 6 s dura circa 23 s se va a segno metà dei razzi, 12 s se vanno a segno tutti;
  quattro bande la buttano giù in circa 6 s); i proiettili dei fucili le fanno metà danno (`turret_bullet_k` 0,5);
  prezzo 230 rottami.

**Drone esploratore, costruito il 2026-12-24** (id `scout_drone`, `src/systems/drone.rs`, `src/presentation/drone_view.rs`).
- Si compra e si trova come gli altri sistemi attivi. Col suo tasto si alza dal carro e vola per `drone_s` (60 s);
  ricarica 2 minuti. Vola a `drone_alt_m` sopra ciò che ha sotto (terreno o tetto) e sale prima di un muro.
- I nemici non lo vedono e non gli sparano: non è un bersaglio né un uomo.
- Si sceglie come le squadre, in pausa tattica o con la radio: clic sinistro sul drone o sul suo anello a terra,
  oppure di nuovo il suo tasto mentre vola. Il destro lo manda in un punto; con Maiusc aggiunge una tappa al percorso.
  Scelto il drone, nessuna squadra o mezzo resta scelto, e viceversa; non prende altri ordini (niente fuoco, posture o
  tasti delle squadre).
- Mostra la nebbia attorno a sé, a tutto giro, fino a `drone_sight_m`; i nemici che vede si vedono.
- Finito il tempo esplode in aria, solo come scena (nessun danno, nessun rumore per i predoni); il relitto
  (`ratti_drone_distrutto.glb`) resta a terra `drone_wreck_s` (10 s). Le eliche girano attorno al proprio asse.
- Ha i colori del giocatore (`VehicleModels::for_player`). La sua mezzaluna nel modello è ancora nera catrame, non
  `finsegna`: finché Redesign non la cambia resta visibile.
- **Proposta:** velocità 12 m/s; quota 9 m (sopra le chiome, 7-8 m, e vicino alla sua ombra sullo schermo); sale o scende a 6 m/s; vede a 30 m; un clic lo prende entro 2,5 m dal
  corpo o dall'anello; prezzo 230 rottami.

## 4. Rimandato dal direttore

Come si sblocca ogni scafo. Per ora si scelgono tutti a inizio campagna (§1).

La lista è completa: fuori da questo documento non c'è altro da aggiungere ai Ratti (il direttore, 2026-12-23).

## 5. I modelli, per il codice

I quattro modelli approvati (2026-12-24), in `assets/models/ratti_<id>.glb` e `ratti_<id>_distrutto.glb`, tracciati a
mano (`tools/asset-pipeline/modelli/mano_src/ratti_<id>.py`, che ne descrive il contratto in testa). Oggi stanno solo nel
visore («Fazioni / ratti / mezzi»), che li monta come gli altri mezzi: ogni nodo fuori dal contratto dei veicoli
(`vehicle_model.rs`, `is_contract`) finisce nella mesh del nodo di contratto sopra di lui, quindi gambe, eliche e braccio
stanno fermi. La partita non li usa: il mezzo dei Ratti resta il rover.

| Scafo | Nodi | Extra di HULL |
|---|---|---|
| Mech (`mech`) | HULL > PELVIS > TURRET (il busto, gira sull'anello) > ARM.L/R (si alzano attorno a X) > GUN.L/R con SOCK.gun.1/2, WEAPON.L/R (l'arma della tavola, da nascondere quando ne è montata una), FX.muzzle.L/R; PELVIS > LEG.L/R.THIGH > SHIN > FOOT; FX.jet.1-2 (busto), FX.jet.3-4 (ginocchia); SOCK.turret.roof.1-2, SOCK.side.L/R.1 | `walker`: punti di anca, ginocchio e caviglia; coscia 1,158 m, stinco 1,286 m, anca a 1,986 m, caviglia a 0,449 m; i limiti; le pose provate. `collision` 4,18 m |
| Hovertank (`hovertank`) | HULL > HULL_body, PLATE.L/R.1-5, TURRET > GUN > WEAPON.1, FX.muzzle; SOCK.gun.1; FX.shield, FX.thrust.1-4; SOCK.glacis.1, SOCK.side.L/R.1, SOCK.turret.roof.1 | `hover` (vola: la quota in gioco è `[tank_model] hover`), `collision` 4,37 m |
| Carro modulare (`carro_modulare`) | HULL > HULL_body, RAMP, WHEEL.L/R.1-4; TURRET > GUN (WEAPON.1, SOCK.gun.1, FX.muzzle), SOCK.rack.1/2 (WEAPON.2/3), SOCK.mantlet.1, SOCK.turret.roof.1; TURRET > ARM.0 (ralla, gira attorno al verticale) > ARM.1 > ARM.2 > ARM.3 > ARM.grip; FX.exhaust, SOCK.glacis.1, SOCK.roof.1, SOCK.side.L/R.1, SOCK.rear.1 | `collision` 4,13 m |
| Drone (`drone`) | HULL > BODY, ROTOR.L/R.1/2 (1 davanti, 2 dietro), CAMERA, FX.camera, FX.blast | `stand` 0,17 m (la pancia sulle zampe), `collision` 1,13 m |

I limiti delle giunture del mech, in gradi, assi glTF (x beccheggio, positivo alza ciò che sta dietro la giuntura;
y rotazione; z rollio), liberi senza che un pezzo entri in un altro:

| Giuntura | x | y | z |
|---|---|---|---|
| Anca | −95 … +45 | −20 … +25 | −40 … +30 |
| Ginocchio | −40 … +120 | — | — |
| Caviglia | −40 … +25 col piede a terra | −85 … +85 | −30 … +30, da −40 a +10 di beccheggio |

Le armi (`prova armi`, 2026-12-23 e 24): tutte le 21, ogni 15° per il giro intero, da −8° a +35°.

| Scafo | Attacchi | Esito | Largo |
|---|---|---|---|
| Mech | due bracci, l'arma del sinistro specchiata | nessun contatto | 5,46 m; gas 5,55, c120 5,51, rl 5,51; due gas 5,64 |
| Hovertank | uno, in tiro | nessun contatto | 3,90 m |
| Carro modulare | tre: in tiro e due di riserva sul portapacchi, puntate indietro | nessun contatto, anche sette terne montate insieme | 3,73 m |
| Drone | nessuno | — | 1,8 m sugli anelli |

Che cosa serve al codice (**proposta**):
- il mech cammina con le gambe dentro i limiti qui sopra (§1.1, la camminata); il gioco specchia l'arma montata sul
  braccio sinistro, senza specchio la gat40 arriva a 5,76 m; come passa nei varchi da 5,5 m con gas, c120 e rl si decide
  col codice;
- le eliche del drone girano ciascuna attorno al proprio asse verticale (glTF y) al centro del suo anello; la telecamera
  si inclina attorno a x; FX.blast è il punto dell'esplosione finale;
- l'hovertank sta sospeso a `hover` e le fiamme escono da FX.thrust.1-4;
- il braccio del carro raggiunge i tre attacchi: lunghezze 1,01 + 0,91 + 0,50 m, portata 2,41 m; provate senza contatti
  le pose «attacco in tiro» (ralla a −27°), «riserva 1» (−155°), «riserva 2» (−124°) e «ripiegato»;
- per muovere eliche, gambe e braccio serve che il contratto dei veicoli tenga quei nodi come parti proprie.

## 6. I mezzi dei Ratti in campo

Il coordinatore, 2026-12-24: sono «mezzi che i Ratti possono schierare in combattimento», contro di noi quando i Ratti
sono ostili, accanto a noi quando sono alleati, con la loro divisa rosa e la mezzaluna. Sono mezzi dell'Orda in tutto
tranne la parte (`src/horde/rats.rs`): la stessa guida, mira, corazza, relitti e radio, con `team = "ratti"` nella
loro unità. Da alleati sparano ai predoni e ai mezzi dell'Orda, i predoni sparano a loro come ai nostri trasporti, i
nostri uomini non li prendono di mira; da nemici sono un mezzo dell'Orda in più. Rari: uno solo, nelle tappe avanzate o
nei settori dei Ratti; amici ne schierano uno alleato vicino al carro, ostili uno nemico verso l'uscita, neutrali
nessuno.

Da alleato un mezzo dei Ratti porta i segni dei nostri alleati, non quelli del nemico (correzione del coordinatore,
2026-12-24): la barra della vita verde come i nostri trasporti (`unit_marks::BAR_OURS`), il pallino sulla minimappa nel
colore dei Ratti, niente tinta né contorno da nemico, e il puntatore non lo segna come bersaglio. Il corpo resta rosa e
l'icona sopra il mezzo è quella bianca di tutti i mezzi. Da nemico tiene la barra rossa (`BAR_FOES`). Vale per tutta
la flotta con `team = "ratti"` (`unit_marks::fleet_foe`), quindi anche per il carro modulare e il mech.

**Hovertank, costruito il 2026-12-24** (unità `ratti_hovertank`, lo scafo `hovertank` del giocatore con la sua c75).
- Passa sull'acqua profonda dove i mezzi dell'Orda si fermano, e ci sta sopra, non sul fondo.
- Contro il suo bersaglio va su un fianco a `standoff_m` (28 m), `flank_deg` (80°) fuori dalla linea tra il bersaglio e
  lui; un punto sull'acqua conta `flank_water_m` (25 m) più vicino, così gira dall'acqua quando c'è. Lì si ferma e
  spara; ci ripensa ogni `flank_rethink_s` (4 s).
- A ogni colpo arretra quanto dice la tabella di rinculo del suo scafo (`hull.hovertank.recoil_m`, c75 1,2 m), con la
  stessa spinta del carro del giocatore (`systems/recoil.rs`).
- Da alleato, senza nemici, sta a `ally_near_m` (14 m) dal carro e ci torna oltre `ally_far_m` (26 m).
- Nella sandbox («Prova»): J mette un hovertank nemico 45 m davanti al carro, poi uno alleato accanto, poi nessuno; F5
  li fa muovere.
- **Proposta:** 1200 punti; 6,5 m/s; la c75 a 40 m, 180 danni ogni 4 s; un settore dalla tappa `stage_min` (4) ne
  schiera uno con probabilità `chance` (0,1), un settore dei Ratti con `chance_rats` (0,35), a ogni tappa.
- Porta lo Scudo a impulsi del suo scafo (`hull.hovertank.start`; un'unità può darne altri con `systems`), con i
  numeri del giocatore: lo alza appena lo colpiscono, se è carico; la cupola di 15 m sta su di lui 10 s, si muove con
  lui, poi aspetta 2 minuti da quando si è alzata (`horde::rats::modules`). Ferma ciò che arriva da fuori, da nemico
  anche le nostre cannonate, i razzi dei nostri uomini e i loro proiettili; uno scoppio fuori non ferisce chi sta
  sotto, predoni o mezzi accanto a lui da nemico, i nostri uomini da alleato. Si vede con la stessa rete azzurra della
  cupola del giocatore.
- Porta anche la Torretta automatica del giocatore (**proposta**, `systems` della sua unità). Quando ha un nemico
  entro 70 m (i 30 m in cui la posa più i 40 m della sua arma) e la torretta è carica, la posa verso il nemico, a metà
  strada ma mai oltre 30 m da sé; poi aspetta 2 minuti. La torretta è un mezzo dei Ratti che non si muove
  (`ratti_torretta`, `module = "auto_turret"`): punti, arma, rotazione e durata sono quelli del giocatore
  (`turret_*`), sta in piedi 30 s e sparisce. Da nemico spara ai nostri e la colpiamo come ogni mezzo dell'Orda; da
  alleato spara ai predoni e ai mezzi dell'Orda, che la vedono come i nostri trasporti. Il suo modello è il pezzo unico
  della torretta, girato verso dove mira; distrutta, il suo relitto. **Proposta:** corazza da 5 mm come la moto.
- Porta anche il Drone esploratore del giocatore (approvato dal coordinatore, 2026-12-24), coi suoi numeri: 60 s di
  volo, poi esplode in aria senza danni come quello del giocatore; l'hovertank aspetta 2 minuti da quando l'ha alzato.
  Lo alza quando non vede nemici e il drone è carico.
  - Da alleato vola al predone più vicino in campo (se no al mezzo dell'Orda più vicino) e lo segue; il suo occhio apre
    la nostra nebbia come quello del nostro drone. La radio dice quando si alza.
  - Da nemico lo alza solo quando ci cerca o ci ha persi (sa un punto dove eravamo e non ci vede), mai subito
    all'inizio: il drone vola a quel punto e ci gira attorno. Dice a tutti i mezzi ostili dove sta il più vicino dei
    nostri che il suo occhio vede davvero, nel suo raggio, come un avvistamento che invecchia con le loro regole
    (`alert`); niente conoscenza di tutta la mappa. Le bande a piedi non lo sentono: per loro resta la loro vista
    (**proposta**). La prima volta che ci trova la radio ci avvisa, una volta sola.
  - **Deciso (il direttore, 2026-12-24): «Visibile, non colpibile».** Il drone nemico si vede volare quando non è nella
    nebbia; nessuno gli spara e non si colpisce, come il nostro per loro.
  - Si vede col modello del drone nei colori dei Ratti.

**Carro modulare, costruito il 2026-12-24** (unità `ratti_carro_modulare`, lo scafo `carro_modulare` del giocatore).
- Sta a distanza: `standoff_m` (36 m), dietro una cresta quando ce n'è una, come il carro rottame dell'Orda (la stessa
  funzione, `keep_standoff`, anche da alleato).
- Porta tre armi (`rack`): la c75 per i mezzi, l'ac25 per gli uomini allo scoperto, il lanciagranate per gli uomini al
  riparo (`rack_for`). Quando il bersaglio cambia, il braccio robotico passa all'arma giusta con le regole del giocatore
  (`system.robot_arm`: 3 s di cambio senza sparare, poi 10 s prima del cambio dopo; `systems/arsenal.rs`).
- Sul supporto si vede l'arma in uso (`Fleet::gun_of`); `Fleet::swap_state` dice a chi disegna il braccio quale arma
  toglie, quale mette e a che punto è. Il modello disegna ancora le sue armi della tavola (WEAPON.1-3) dentro i pezzi
  di contratto: con l'arma montata se ne vedono due finché il contratto non le tiene come parti da nascondere.
- **Proposta:** 1600 punti; 5 m/s; c75 180 danni ogni 4 s, ac25 40 danni ogni 0,35 s con precisione 0,45, lanciagranate
  90 danni ogni 2,5 s con scoppio di 4 m, tutte a 40 m.

**Mech, costruito il 2026-12-24** (unità `ratti_mech`, lo scafo `mech` del giocatore). Il coordinatore: la testa non
dipende dal disegno, che la sessione del mech sta rifacendo; nessuna misura del modello di oggi nel codice.
- Avanza: sta a `standoff_m` (20 m) dal nemico, più vicino degli altri (la funzione `keep_standoff` dell'Orda).
- Salta coi Jump Jets del giocatore (quelli del suo scafo, `hull.mech start`), con le sue regole e i suoi numeri:
  portata 50 m (`system.jump_jets`), arco e tempi di carica, volo e atterraggio da `hull.mech`, atterra solo dove le
  regole del giocatore lo lasciano (terreno libero, niente edifici né acqua profonda né gradini); poi aspetta il
  minuto del sistema. Salta quando sa dov'è il nemico, a più di 12 m dalla sua distanza, e la via dritta è sbarrata
  all'altezza del petto (un muro, un edificio, una cresta): verso il nemico, sul punto libero più lontano di quella
  linea entro la portata, mai oltre la sua distanza. Atterrando schiaccia gli uomini dei suoi nemici sotto di sé e
  colpisce il nostro carro (da nemico) o i mezzi dell'Orda (da alleato) entro la portata del colpo, e ne prende la
  sua parte, come il giocatore.
- Due armi diverse, una per braccio (il direttore): il sinistro la c75 per i mezzi e per gli uomini al riparo, il
  destro l'ac25 per gli uomini allo scoperto (`arm_for`). Il busto punta il nemico più vicino; spara il braccio la cui
  arma è per lui, ognuno con la sua ricarica, dal suo lato del busto (`hull.mech arm_x_m`, letto dai dati).
- Per chi disegna: `Kit::jump_of` dice dove è il salto (carica, volo, atterraggio e quanto), `arm_gun` quale arma del
  giocatore sta sul braccio destro.
- Spara dall'altezza delle bocche del mech nuovo (2026-12-25): `hull.mech gun_h_m`, 3,45 m sopra i piedi, letto dai
  dati come per il mech del giocatore; i colpi e l'alzo partono da lì. Dall'alto colpisce ancora un uomo allo scoperto
  a 5, 10 e 15 m e uno dietro un riparo basso di 1,2 m (tests/rats_vehicles.rs).
- Prova col muro: `RUSTLINE_RATTI_MURO=1` alza un muro di cemento di 4 m, lungo 90 m, 26 m davanti al carro (rats.rs
  `proof_wall`). Da nemico salta 25 m sopra il muro e si ferma a 20 m dal carro; da alleato salta 50 m verso i mezzi
  dell'Orda, che conosce per radio, e atterra su un buggy. `RUSTLINE_RATTI_QUANTI=<n>` ne mette n affiancati. La prova
  filma il primo salto, una foto ogni decimo di secondo, e scrive i tempi dei fotogrammi.
- **Proposta:** 1400 punti; 4,5 m/s.
