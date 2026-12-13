# Campagna: la mappa e i sistemi che la rendono giocabile

**Stato:** approvato dal direttore il 2026-12-13. Il passo 1 è costruito come prototipo, come per montagna e deserto
(vedi «Stato del prototipo» in fondo).

Il direttore, 2026-12-12: *«la campagna piena di muretti e siepi dietro cui la fanteria avanza coprendo i carri e
viceversa»*. La campagna di oggi («Campi e fiume») ha campi con siepi di cespugli lungo i bordi dei lotti: nascondono
ma non riparano e non fermano nessuno, quindi si attraversa come una pianura. La campagna ha bisogno di una grammatica
sua, come montagna e deserto.

## C0. Principi

1. **Ogni campo è una stanza.** Il combattimento va di campo in campo: si prende un bordo, si guarda nel campo
   successivo, si attraversa, si prende il bordo dopo.
2. **Tre bordi diversi, leggibili dall'alto.**
   - **Siepe su argine** (bocage): terrapieno di terra alto 1,6-2 m con cespugli e alberi sopra. Nessuno lo scavalca,
     né il carro né la fanteria. Ripara (pesante) e nasconde. Si passa solo dai **cancelli** (5 m, per tutti) e dai
     **varchi** a piedi (1,5 m, solo fanteria).
   - **Muretto a secco**: pietra grigia alta 1 m. La fanteria lo scavalca ovunque e ci si ripara dietro (pesante). Il
     carro passa solo dai cancelli, ma vede e spara sopra il muretto.
   - **Siepe bassa**: solo cespugli. Nasconde e non ripara. Il carro la schiaccia, la fanteria la attraversa.
3. **Armi combinate per forza.** Il carro non vede oltre una siepe su argine e non sa cosa c'è dietro: la fanteria
   deve esplorare il bordo. La fanteria davanti a un argine senza cancello ha bisogno del carro o del genio per aprire
   una breccia (l'esplosivo scava la terra dell'argine).
4. **La carrareccia incassata** è la via veloce: corre tra due argini, mezzo metro sotto i campi. Coperta ai lati ma
   cieca; i cancelli sui fianchi sono i punti di imboscata.
5. **Natura curva, opere geometriche:** i bordi dei campi sono dritti e spezzati (opera dell'uomo), i boschetti e le
   chiome hanno contorni morbidi.

## C1. Impianti

| Impianto | Forma | La sfida |
|---|---|---|
| **Bocage** | quadrata; 6-8 file di campi chiusi di 35-50 m, una carrareccia incassata dall'ingresso all'uscita, 2 fattorie, 1-2 boschetti, l'accampamento in fondo | di campo in campo: cancelli, varchi, brecce; la carrareccia veloce ma sorvegliata |
| **Colline a terrazze** | quadrata; un colle dolce a terrazze di vigneto chiuse da muretti alti 1-1,5 m, una strada a tornanti | salire di terrazza in terrazza al riparo dei muretti; il carro sale solo dalla strada |
| **Cascina a corte** | quadrata; una grande cascina murata in mezzo alla piana irrigua, filari di pioppi, fossi | assaltare una fortezza agricola dalla piana aperta; i fossi sono la via coperta della fanteria |
| **Campi e fiume** | quadrata o allungata; l'impianto di oggi: fiume, ponti, guado, borgo, terrazze | gli attraversamenti dell'acqua |

## C2. Il vocabolario dei lotti

| Lotto | Ripari | Pericoli | Chi passa |
|---|---|---|---|
| **Campo arato** | i bordi | campo aperto; i solchi si leggono dall'alto | tutti |
| **Campo di grano** | i bordi | campo aperto | tutti |
| **Pascolo** | alberi isolati, i bordi | campo aperto | tutti |
| **Boschetto** | tronchi, sottobosco | vista corta | la fanteria; il carro sui bordi |
| **Fattoria** | muri, fienile, silo, fieno | | tutti dall'aia |
| **Carrareccia incassata** | gli argini ai lati | imboscate ai cancelli | tutti |
| **Accampamento predone** | sacchi, container | | tutti |

## C3. I modi di attraversare la mappa

- **La carrareccia**: veloce, coperta ai lati, cieca, cancelli sorvegliati.
- **Di campo in campo**: dai cancelli per il carro, dai varchi e sopra i muretti per la fanteria; lenta ma sicura.
- **La breccia**: il carro (HE) o il genio (carica) apre un argine dove il nemico non se lo aspetta.
- Dall'ingresso all'obiettivo ci sono sempre almeno queste tre vie.

## C4. Misure (la tappa viene rifatta se non le passa)

| Misura | Soglia |
|---|---|
| Il carro arriva all'uscita e all'accampamento | sì (solo dai cancelli e dalla carrareccia) |
| La fanteria arriva all'accampamento e alle fattorie | sì |
| Nessun tratto allo scoperto lungo il cammino a piedi | oltre 40 m |
| Ogni argine è più alto di quanto il carro e la fanteria salgono | sì |
| Ogni campo ha almeno un passaggio per il carro | sì |

## S. I sistemi da adeguare insieme alla mappa

| Sistema | Oggi | Cosa serve |
|---|---|---|
| **C-S1. Ripari dei bordi** | un gradino di terreno da 1 m ripara (S3 della montagna) | già pronto: argini e muretti riparano |
| **C-S2. Siepi che nascondono** | i cespugli nascondono e si schiacciano | già pronto |
| **C-S3. Brecce** | l'HE e le cariche scavano la terra | verificare che una carica del genio apra un argine da 2 m |
| **C-S4. Imboscate dell'Orda nelle siepi** | l'Orda ha le imboscate ma non sa dove stanno le siepi | squadre anticarro appostate dietro gli argini vicino ai cancelli |

## Ordine di costruzione proposto

1. **Bocage**, con le misure C4.
2. **C-S4**: le imboscate nelle siepi, e la verifica delle brecce (C-S3).
3. **Cascina a corte**.
4. **Colline a terrazze**: rimandata dal direttore (2026-12-13) a dopo l'IA dei nemici, da non dimenticare.

## Stato del prototipo

- **Passo 1 (2026-12-13): «Bocage»** (`src/world/bocage.rs`, valori in `[campagna]` di `config/modules.toml`).
  L'aspetto «campagna verde» ha ora la sua grammatica: il seme sceglie «Bocage» circa 6 volte su 10, altrimenti
  «Campi e fiume» (il piano di prima, invariato).
  - Un reticolo di 7 × 7 campi di circa 41 m, gli angoli spostati fino a 8 m: bordi dritti e spezzati.
  - I bordi: metà siepi su argine (terra alta 1,75-2 m, cespugli e qualche albero sopra; varco a piedi di 1,5 m ogni
    18 m), un quarto muretti a secco grigi alti 1 m, un quarto siepi basse. Cancelli di 5,5 m dove servono perché il
    carro raggiunga ogni campo, più qualcuno in più.
  - La carrareccia incassata di 0,5 m dall'ingresso all'uscita lungo le linee del reticolo, tra due argini, con almeno
    un cancello su ogni fianco.
  - Campi arati (solchi scuri), di grano (oro) e pascoli con alberi isolati; 1-2 boschetti; 2 fattorie; l'accampamento
    in un campo della penultima fila, lontano dalla carrareccia.
  - Controlli: su 40 tappe 39 passano al primo colpo, una viene rifatta (41 m allo scoperto).
  - Non ancora: le imboscate dell'Orda nelle siepi (C-S4) e la verifica delle brecce (C-S3); gli impianti «Cascina a
    corte» e «Colline a terrazze».
- **Passo 2 (2026-12-13): imboscate nelle siepi (C-S4) e brecce (C-S3).**
  - Il piano segna fino a 3 posti d'imboscata (`ambushes` in `[campagna]`): dietro un argine, 2,5 m oltre il ciglio e
    7 m di lato da un cancello o da un cancello della carrareccia, sul lato lontano dalla partenza, i più lontani prima,
    almeno 40 m dalla partenza e fra loro.
  - La missione vi mette una squadra di predoni ferma (fucili e lanciarazzi, `ambush_*` in `[mission]` di
    `config/game.toml`) con l'ordine d'imboscata: aspetta nascosta e apre il fuoco quando il carro passa il cancello.
  - Brecce: una carica del genio sul ciglio di un argine da 1,75 m lo scava fino a 1,25 m sotto il campo (seme 4): il
    carro passa. Lo prova il test della tappa.
  - Non ancora: le imboscate delle campagne a settori usano ancora i passaggi stretti della mappa tattica, non questi
    posti; non provato giocando.
- **Passo 3 (2026-12-13): «Cascina a corte»** (`plan_bocage` con la corte in `src/world/bocage.rs`, valori `court_*`,
  `ditch_*`, `poplar_every_m` in `[campagna]`). Il seme sceglie fra i tre impianti con i pesi 0,45 / 0,25 / 0,3.
  - Una piana irrigua di 6 × 6 campi di 48 m, divisi da fossi larghi 3 m e profondi 2 m con un palmo d'acqua sul fondo
    (un bordo su cinque è invece una siepe bassa); un filare di pioppi lungo un lato di ogni fosso.
  - I fossi sono la via coperta della fanteria: dentro si sta al riparo e se ne esce solo dai gradini (uno ogni 18 m)
    o dai tombini. Il carro li attraversa ovunque, lento, come un carro vero un fosso di 3 m (i fianchi nei voxel sono
    a gradoni): non chiudono i campi al carro, a differenza degli argini del «Bocage».
  - Il viale: dritto dalla partenza all'uscita, al livello dei campi, fra due fossi con i loro tombini e due filari di
    pioppi; attraversa la corte dai suoi due portoni.
  - La corte: 60 × 48 m, quattro ali di edifici profonde 8 m con il retro verso l'esterno (casa padronale e fienile a
    nord, stalla a ovest, barchesse a sud e a est), i vuoti fra un edificio e l'altro murati; un portone di 8 m sul
    viale a sud e uno a nord. Un edificio su quattro è in rovina: le brecce. Dentro, l'aia lastricata, il pozzo, un
    rottame, fieno, sacchi a terra dietro i due portoni, la torre colombaia in un angolo e il campo dei predoni.
  - Una fattoria piccola nella piana; le imboscate dell'Orda giù nei fossi accanto ai tombini.
  - Controlli: su 40 tappe tutte passano al primo colpo; il tratto più lungo allo scoperto a piedi è 18 m. Il test
    misura la corte chiusa (sopra il gradino del carro) per l'88-94% del suo perimetro esterno.
  - Non ancora: provato solo nei test e nelle foto, non giocando.
