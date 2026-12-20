# Deserto: la mappa e i sistemi che la rendono giocabile

**Stato:** bozza del 2026-12-13, da approvare. Il passo 1 è costruito come prototipo (vedi «Stato del prototipo» in
fondo), come per la montagna.

Il direttore, 2026-12-12: *«il deserto: spazi ampi e poche coperture, in cui manovrare coi carri»*. L'aspetto
«deserto» di oggi è la campagna ricolorata (campi irrigati, fattorie, prati di sterpaglia): si gioca come la
campagna. Il deserto ha bisogno di una grammatica sua, come la montagna (design/montagna.md M0).

## D0. Principi

1. **Il carro è il re, ma è nudo.** Si vede lontano e si spara lontano: le distanze di tiro sono le più lunghe del
   gioco. Il carro vive di manovra e di posizioni a scafo coperto; la fanteria vive di pieghe del terreno.
2. **Il riparo è il terreno, non gli oggetti.** Creste di duna, uadi, rocce, relitti. Pochi, grandi, leggibili
   dall'alto. Tra un riparo e l'altro c'è campo aperto vero (fino a 80 m), non 40 m come in campagna.
3. **Il fondo conta.** Sabbia molle sulle dune (lenta), ghiaia dura tra le dune (veloce): la strada più breve non è
   la più rapida. Il carro sceglie il percorso, non solo la direzione.
4. **Ogni cresta è una linea.** Chi sta sulla cresta vede e spara; chi ci passa sopra si staglia contro il cielo.
5. **Mappa e sistemi insieme**, come in montagna: una regola di mappa che chiede un sistema nuovo lo nomina (D1-D5).

## D1. Impianti

| Impianto | Forma | La sfida |
|---|---|---|
| **Mare di dune** | quadrata; 4-6 cordoni di dune di traverso alla marcia, alti 2-5 m, tra loro corridoi di ghiaia; un uadi asciutto che li taglia | avanzare di cresta in cresta: ogni cresta è una posizione a scafo coperto, ogni corridoio un campo di tiro; l'uadi è la via coperta |
| **Piana e mese** | quadrata; una piana di ghiaia aperta con 3-5 mese (isole di roccia di 6-15 m a pareti ripide) | manovrare tra le isole di riparo; le mese sono i posti dei cecchini e dei cannoni anticarro |
| **Uadi** | allungata; un letto asciutto profondo 3-5 m attraversa la tappa con i suoi rami, sopra la piana piatta | sopra si è esposti a tutto, dentro si è coperti ma ciechi e gli sbocchi sono sorvegliati |
| **Oasi** | quadrata; un villaggio di mattoni crudi con palmeto e pozzi in mezzo al vuoto | un nodo di combattimento ravvicinato in mezzo al campo aperto: prenderlo, o passarci intorno sotto il suo tiro |

## D2. Il vocabolario dei lotti

| Lotto | Ripari | Pericoli | Chi passa |
|---|---|---|---|
| **Cordone di dune** | la cresta (scafo coperto), il versante sottovento | sabbia molle (D1), chi sta in cresta si vede da lontano | tutti, lenti |
| **Corridoio di ghiaia** | quasi nessuno: un relitto, un masso | campo di tiro aperto | tutti, veloci |
| **Uadi** | le sponde (2-5 m), massi sul fondo | sbocchi sorvegliati | tutti sul fondo; il carro entra ed esce dalle rampe |
| **Roccia o mesa** | pareti, massi ai piedi | — | la fanteria sale dove c'è un canalone; il carro no |
| **Relitti di una battaglia** | carcasse di carri e camion bruciati | — | tutti |
| **Accampamento predone** | sacchi, container, tende, un pozzo | — | tutti |
| **Villaggio di mattoni crudi** | muri spessi, tetti piani, cortili | vicoli stretti | la fanteria ovunque, il carro sulle vie |
| **Palmeto** | tronchi, canali d'irrigazione | vista corta | tutti |

## D3. I modi di attraversare la mappa

- **Il corridoio di ghiaia**: veloce, aperto, sotto il tiro delle creste.
- **La cresta**: lenta (sabbia), alta, vede lontano ma si fa vedere.
- **L'uadi**: coperto per la fanteria e, dove è largo, anche per il carro; sbocca vicino all'obiettivo.
- Dall'ingresso all'obiettivo ci sono sempre almeno queste tre vie.

## D4. Ripari chiari e pericoli evidenti

- **Pesanti:** la cresta di una duna per chi sta dietro (oltre 1 m), le sponde dell'uadi, le rocce, i relitti, i muri
  di mattoni crudi.
- **Leggeri:** cespugli secchi, tende, la sterpaglia.
- **Pericoli:** il campo aperto (si legge dall'alto: ghiaia chiara e liscia), la sabbia molle (dorata), i pozzi e il
  carburante dell'accampamento, i campi minati segnati (D5, dopo).

## D5. Misure (la tappa viene rifatta se non le passa)

| Misura | Soglia |
|---|---|
| Il carro arriva all'uscita | sì |
| Gli obiettivi a piedi | tutti |
| Tratto allo scoperto sul cammino a piedi | 80 m al massimo (40 m in campagna) |
| Creste tra ingresso e obiettivo | almeno 3 |

## S. I sistemi da adeguare insieme alla mappa

| | Oggi | Proposta |
|---|---|---|
| **D1. Sabbia molle** | il fondo non conta: sabbia, terra e ghiaia sono uguali | un materiale «DUNE» sulle dune: il carro va al 60 % della velocità, la fanteria al 75 %. Valori in `config/`. |
| **D2. Il profilo sul cielo** | stare in alto aiuta a vedere (S2 della montagna) | chi è fermo su una cresta vede di più (S2 vale già); chi la passa si vede da più lontano. |
| **D3. Polvere** | nessuna | un mezzo veloce sulla sabbia alza una scia di polvere che lo tradisce nella nebbia di guerra. |
| **D4. Tempesta di sabbia** | nessuna | un evento che accorcia la vista di tutti per un minuto: il momento di attraversare il campo aperto. |
| **D5. Campi minati segnati** | nessuno | un campo minato con i suoi cartelli davanti all'accampamento; il genio lo sgombra. |

## Ordine di costruzione proposto

1. **D1** e l'impianto «Mare di dune», con l'uadi: il fondo che conta e le creste che coprono, provati sulla stessa
   tappa.
2. L'impianto «Piana e mese».
3. L'impianto «Uadi» e **D3** polvere.
4. L'impianto «Oasi» (il villaggio di mattoni crudi) e **D5**.
5. **D4**, se le prime quattro reggono.

## Stato del prototipo

- **Passo 1 (2026-12-13): D1 e «Mare di dune».** `src/world/desert.rs`, valori in `[desert]` di
  `config/modules.toml`; l'aspetto «deserto» ha ora `grammar = "deserto"` e tratti scoperti fino a 80 m.
  - 4-5 cordoni di dune alti 2-4,5 m di traverso alla marcia, il lato al vento dolce verso la partenza e quello
    sottovento più ripido (al massimo 38 %, circa 51 % dove la cresta curva: sotto il 60 % del carro), creste che
    serpeggiano, cordoni che si gonfiano, si assottigliano e a tratti si interrompono, una sella per cordone (a volte
    due), corridoi di ghiaia tra un cordone e l'altro.
  - Un uadi asciutto da un bordo all'altro, profondo 2,5-4 m, sponde al 100 % che la fanteria sale e il carro no,
    due rampe per il carro: vicino alla partenza e prima del campo.
  - Una pista di terra dalla partenza alle selle fino all'uscita: fondo duro, la via veloce del carro.
  - Il campo dei predoni sulla sponda dell'uadi in fondo alla tappa; un lotto di relitti a metà.
  - Ripari: una roccia sulle creste ogni 20-36 m, un relitto o una roccia ai lati della pista ogni 30-45 m, pochi
    altri sparsi (uno ogni 52 m), 10 massi sul fondo dell'uadi, poca sterpaglia a chiazze sulle dune.
  - D1 sabbia molle: le dune sono di materiale DUNE; il carro ci va al 60 % della velocità, la fanteria al 75 %;
    pista, corridoi e uadi sono duri.
  - Controlli: su 40 tappe 37 passano al primo colpo, 3 vengono rifatte (tratti scoperti sopra 80 m).
- **Passo 2 (2026-12-13): «Piana e mese».** Stesso modulo; il seme sceglie l'impianto, una volta su due, oppure
  `--layout dune` o `--layout mese`.
  - Una piana di ghiaia aperta con 3-5 mese, isole di roccia alte 6-15 m con raggio di 14-24 m, il contorno che si
    gonfia e rientra, almeno 30 m di terreno aperto tra l'una e l'altra.
  - Pareti a gradoni di roccia alti 3 m: né il carro né la fanteria le salgono.
  - Un canalone per mesa sul lato verso la partenza, dritto lungo un asse, largo tre celle e in salita all'80 %:
    la fanteria sale in cima, il carro no (verificato dal test con i controlli `tops`).
  - Sulla cima due nidi di sacchi verso la partenza, fuori dallo sbocco del canalone: i posti del cecchino e del
    cannone anticarro. Massi caduti al piede delle pareti.
  - Una o due file di dune basse (1-2,2 m) di sabbia molle, rotte in mucchi; la pista passa tra le mese.
  - Il campo dei predoni in fondo alla piana, accanto all'ultima mesa.
  - Controlli: su 40 tappe 35 passano al primo colpo, 5 vengono rifatte (tratti scoperti all'inizio della piana).
- **Passo 3 (2026-12-13): «Uadi», D3 polvere e le tracce dei cingoli.** Il seme sceglie tra i tre impianti, circa
  uno su tre ciascuno; `--layout uadi` lo impone.
  - Una tappa allungata (12-13 lotti di 32 m per 7-8 di larghezza), una valle chiusa ai lati da scarpate di roccia
    alte 10-14 m a gradoni di 6 m: nessuno le sale (con gradoni di 2,7 m i voxel arrotondati diventavano una scala
    presa di sbieco dalla fanteria).
  - Sopra, una piana di ghiaia piatta e quasi vuota: un riparo ogni 64 m, una o nessuna fila di dune basse.
  - Il letto: profondo 3-5 m da un bordo all'altro, il fondo largo 8-12 m e piano (ci sta il carro), sponde al
    100 % che la fanteria sale e il carro no; tre rampe per il carro (vicino alla partenza, a metà, prima del campo);
    massi sul fondo. Il fondo degli uadi (anche di quello del «Mare di dune») è ghiaia più scura: dall'alto la via
    coperta si legge come una striscia bruna.
  - 2-3 rami che partono dalla piana a 1,2 m di profondità e scendono fino al fondo del letto: le vie coperte della
    fanteria. La pista passa sulla piana dal lato del campo e scende nei rami che incontra.
  - Il campo dei predoni sulla sponda in fondo; fino a tre nidi di sacchi sulla sponda sorvegliano gli sbocchi verso
    il campo (le rampe e i rami oltre la metà).
  - Controlli: su 40 tappe 40 passano al primo colpo (il cammino a piedi passa dal letto, coperto).
  - **D3 polvere:** un mezzo (il carro, i mezzi dell'Orda, i trasporti) oltre 4 m/s alza uno sbuffo di polvere ogni
    0,25 s: nel deserto su ogni terreno asciutto, altrove solo su sabbia e piste sterrate (non dai prati); la polvere
    del carro è un rumore che l'Orda sente da 90 m.
    Valori in `[treads]` di `config/game.toml` e `ai_hear_dust` in `data/base/rules/ai.toml`.
  - **Tracce dei cingoli (il direttore: «sui vari tipi di terreno, non solo sabbia e polvere»):** ogni mezzo lascia
    due solchi su ogni terreno, con le costole dei cingoli di traverso, che svaniscono in 60 s (150 s fino al 2026-12-20: il direttore le vedeva restare). La neve fa un'ombra
    azzurra, l'erba si schiaccia e ingiallisce, sabbia, terra e ghiaia si scuriscono, l'asfalto e la roccia si
    segnano appena.
- **Passo 4 (2026-12-13): «Oasi» e D5, i campi minati segnati.** Il seme sceglie tra i quattro impianti, circa uno su
  quattro ciascuno; `--layout oasi` lo impone, e il menu «Sviluppo: mappe» lo segna NUOVO.
  - Una tappa quadrata: in mezzo alla piana aperta un villaggio di mattoni crudi su quattro lotti attorno alla sua
    piazza (il pozzo in un angolo), case di 1-2 piani a tetto piano, quasi tutte dietro il muro del loro cortile;
    nessuna chiesa. Ogni casa tiene un metro libero dai vicoli e dalla pista (sporgenze dei tetti comprese).
  - La pista entra dal vicolo sud, attraversa la piazza ed esce dal vicolo nord: il villaggio è il nodo da prendere,
    oppure da aggirare sulla piana sotto il suo tiro.
  - Attorno, il palmeto: un contorno a lobi (natura curva) a 50-60 m dalla piazza, palme alte 4-7 m un po'
    inclinate, cespugli bassi a chiazze sotto di loro. 2-3 canali d'irrigazione dritti (opera dell'uomo), profondi
    0,75 m, escono dal villaggio verso il bordo del palmeto; una pozza d'acqua di sorgente con le canne attorno; due
    pozzi alla testa dei canali.
  - L'accampamento predone sul fianco lontano del villaggio, fuori dal palmeto; davanti, verso la piana aperta, il
    **campo minato segnato (D5)**: 30 × 10 m, 5 mine anticarro e 8 antiuomo nascoste, cartelli «MINE» sui lati verso
    la partenza, la piana e il villaggio. Nessuna mina a meno di 15 m dalla pista.
  - Sulla piana: una o due file di dune basse lontano dall'oasi, i relitti di una battaglia, ripari sparsi.
  - **D5 (`src/systems/minefield.rs`, valori in `[minefield]` di `config/game.toml`):** il carro su qualsiasi mina,
    o un nostro uomo su una mina antiuomo, la fa saltare (cratere, danno a uomini e mezzi, la radio). Un uomo del
    genio vede una mina entro 10 m, se ha la linea di vista, e la segna con una croce rossa a terra. Se nessun
    predone è in vista e lui è fermo, va da solo verso una mina segnata entro 25 m e la disinnesca in 3 s.
    I predoni conoscono il loro campo e non fanno saltare nulla.
  - Controlli: su 40 tappe 39 passano al primo colpo, una viene rifatta (81 m allo scoperto).
- **Passo 5 (2026-12-13): D4, la tempesta di sabbia (`src/systems/storm.rs`, valori in `[storm]` di
  `config/game.toml`).** Solo nelle tappe del deserto. La prima arriva 70-130 s dopo l'inizio dello scontro, le altre
  150-240 s dopo la fine della precedente.
  - La radio avvisa 6 s prima; da un lato della mappa arriva un muro di polvere; in 8 s la tempesta monta, soffia piena
    per 60 s e cala in 10 s; la radio dice quando passa.
  - Al culmine **tutti** vedono il 32% della loro vista (34 m → circa 11 m): i predoni a piedi e sui mezzi, e la
    nostra nebbia di guerra. Un colpo oltre 8 m colpisce il 60% delle volte.
  - L'aspetto: foschia color sabbia che si chiude attorno al centro della vista, cielo dello stesso colore, sole al
    45%, sbuffi di polvere portati dal vento (mai a meno di 16 m dal centro, per non coprire i nostri).
  - Non ancora: le tracce dei cingoli non si cancellano prima durante la tempesta.
