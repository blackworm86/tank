# Regole del territorio (generazione delle mappe, terza versione)

Il 5 dicembre 2026 il direttore ha bocciato le mappe della sessione mappe-v2. I difetti erano:
- ponti posati su stradine a parte, a 45 m dal guado;
- argini a canyon;
- conche quadrate sotto siti e rampe;
- strade che finiscono nel fiume o nel nulla.

La causa era una sola: ogni elemento era piazzato da una regola locale, e nessuna controllava l'insieme. Queste regole
la sostituiscono. Vengono dalla ricerca `Generazione coerente di territori`, nella cartella locale `reports/`, non
nel repository. Fonti:
- Génevaux et al. 2013 per l'acqua;
- Galin et al. 2010 e 2011 per le strade;
- Emilien et al. 2012 per i luoghi;
- Barnes per il riempimento delle conche;
- Vanegas 2012 e Kelly 2014 per i lotti;
- XCOM 2 per i pezzi e le fasce;
- le 12 risposte del direttore dello stesso giorno.

Valgono insieme a `design/bridge-rules.md` (P1-P8), che resta com'è. Ogni numero va nei dati
(`data/base/rules/world.toml`, `config/*.toml`), mai nel codice. I numeri segnati *da provare* non hanno fonte e
si fissano in gioco.

## Principio

**La natura è curva e morbida. Le opere dell'uomo sono geometriche e dure, anche se rovinate, vecchie e distrutte.**
- **Natura** (rilievo, fiumi, rive, boschi, rocce, sentieri): contorni da distanze e rumore, mai rettilinei, angoli
  retti o bordi allineati alla griglia.
- **Opere dell'uomo** (edifici, muri, strade, ponti, canali, recinti, campi coltivati): restano planari anche da
  rovinate. Un crollo è un pezzo grande e l'ingombro dell'opera resta leggibile da lontano.
- **Dove si incontrano:** la natura copre i bordi delle opere, ma la forma geometrica sotto si legge ancora.

## T1. L'ordine delle fasi

Ogni fase rispetta quello che le fasi prima hanno deciso, e nessuna rifà il lavoro di un'altra.

0. **Misura:** metriche e verifiche su 50 semi, senza cambiare il gioco.
1. **Tipo di mappa:** scelto dalla tappa e dalla fazione (T2).
2. **Rilievo:** rumore frattale deformato da altro rumore (domain warp); la zona della città spianata (T6).
3. **Conche e drenaggio:** si riempiono le conche chiuse (Priority-Flood); restano solo i laghi dichiarati.
4. **Acqua:** fiumi, canali o niente, secondo il tipo (T3).
5. **Luoghi:** scelti con un punteggio sul terreno e un veto (T6).
6. **Rete stradale:** prima il tronco fra i luoghi principali, poi i rami (T4).
7. **Attraversamenti:** ponte o guado, sempre sull'asse della strada (T5, `bridge-rules.md`).
8. **Lotti:** solo dentro le zone costruite, con fasce fra un lotto e l'altro (T7).
9. **Fondazioni e rampe:** terreno sfumato, mai conche (T8).
10. **Natura e rovine:** vegetazione, decadimento, oggetti (T9).
11. **Siti di gioco:** caposaldi, posti di blocco, pattuglie (T10).

Le verifiche (T11) girano dopo ogni fase e sulla mappa finita.

## T2. Il tipo di mappa

Una mappa non deve per forza avere un fiume. Il tipo si sceglie dalla tappa della campagna e dalla fazione che
tiene il settore:
- **valle con un tratto di fiume;**
- **pianura** con un tratto di fiume lento;
- **pianura con una rete di canali** (opere dell'uomo, quindi geometriche);
- **collina** con un piccolo canale o niente acqua;
- **città in rovina**, sempre in pianura (T6);
- **nessuna acqua**.

Dentro il tipo cambiano i dettagli. Una verifica controlla che, su 50 semi, escano tutti i tipi previsti.

## T3. L'acqua

- **Ordine:** il fiume si decide prima delle strade. Le strade lo attraversano solo dove il costo lo permette.
- **Profilo:** il fiume è un profilo, non un canale sottratto al terreno. Ha un alveo che scende in modo monotono
  verso valle, una golena piatta e una sponda che sale con un raccordo morbido (smoothstep). L'altezza finale è il
  minimo fra il terreno e questo profilo (Génevaux: limite di pendenza contro le scogliere).
- **Rive naturali:** pendenza al massimo del **10-20%** (*da provare*). Niente argini a quota fissa.
- **Meandri:** lunghezza d'onda 7-14 volte la larghezza, raggio di curvatura 2-3 volte la larghezza (Leopold e
  Wolman; *da provare*).
- **Rami:** larghezza e profondità crescono con la portata. Il ramo maggiore è più largo, gli affluenti sono più
  stretti e bassi e si guadano più facilmente.
- **Canali:** sono opere dell'uomo. Hanno sponde dritte e murate, tratti rettilinei e angoli, e le chiuse si
  rovinano come un muro.

## T4. La rete stradale

- **Grafo con classi:** strada principale, strade secondarie, piste e sentieri (Galin 2011). Si traccia prima il
  tronco fra i luoghi principali (partenza, uscita, caposaldi), poi i rami verso i luoghi minori. Ogni ramo parte da
  una strada che esiste già.
- **Gerarchia visibile** (revisione del direttore, 6 dicembre 2026). Larghezze e materiali stanno nei dati.
  - **Strada principale:** asfalto, carreggiata di **7-9 m**, mezzeria tratteggiata e bordi chiari. È la stessa
    strada che porta il ponte, e non cambia aspetto quando ci sale.
  - **Secondaria:** asfalto consumato o brecciato, **5-6 m**, senza mezzeria o con una mezzeria sbiadita a tratti.
  - **Pista:** terra battuta, **3-4 m**.
  - **Incroci:** si vede chi ha la precedenza. La strada minore si innesta sulla maggiore, e la maggiore resta
    continua.
  - **Usura:** crepe, buche e toppe vengono dalla fazione e dallo stato di guerra, ma non cancellano mai la classe.
- **Forma, secondo la classe.** Le strade sono opere dell'uomo, ma solo la principale è geometrica.
  - **Strade principali in asfalto:** geometriche.
    - Ogni strada è una spezzata di rettilinei lunghi, con pochi cambi di direzione.
    - Le direzioni preferite sono 0° e 90°, sugli assi della mappa; 45° solo quando la strada attraversa la mappa.
    - Le curve sono archi di raggio fisso (per esempio **30 m**, *da provare*), mai serpentine.
    - Il percorso: A* a 8 vicini con un costo forte per ogni svolta, poi semplificato in rettilinei e raccordato con
      gli archi.
  - **Secondarie, piste, sentieri e camminamenti:** seguono il terreno.
    - Seguono le curve di livello, con curve morbide e continue, senza zig-zag né serpentine nervose.
    - Hanno un raggio minimo (per esempio **15 m** le secondarie e **8 m** le piste, *da provare*) e una curvatura
      che cambia con continuità: la curva è armoniosa, non tremolante.
- **Borghi e città.** Le vie interne sono in asfalto e formano una griglia ortogonale di isolati da 24 o 48 m, cioè
  i lotti di T7. I lotti si affacciano sulle vie, e la strada principale attraversa il borgo come via maestra.
  - **Mai terra battuta** (coordinatore, 6 dicembre 2026). In città le vie maestre, una per asse attraverso il mezzo
    della città, sono in asfalto con la mezzeria gialla tratteggiata. Le altre vie sono in asfalto consumato, senza
    segnaletica.
  - **Un borgo ha almeno due vie che si incrociano** sulle fasce fra i lotti. La piazza (chiesa o pozzo) sta
    sull'angolo dell'incrocio, e le case sono sui lotti lungo le vie, contro la via, con la porta sulla via.
  - Una via si posa solo dalla prima casa all'ultima. Dove la collina lascia poche case, il borgo è una fila lungo
    una via sola, mai un anello attorno al nulla.
- **Percorso:** ogni strada è un percorso a costo (A*) che somma pendenza, curvatura, acqua e vegetazione. Oltre i
  limiti il costo è infinito (Galin 2010).
- **Pendenze massime:** strada principale **8%**, secondarie **10%**, piste **15%** (*da provare*). I tratti sopra
  il 6% sono brevi.
- **Pendii:**
  - La strada principale resta dritta e il terreno si adatta a lei: trincea e rilevato lungo l'asse, con le scarpate
    dritte e i muri di sostegno geometrici dove serve.
    - Le scarpate sono piani a 0,67.
    - Dove il terreno sta più di **2,5 m** sopra o sotto la carreggiata (`road_wall_m`) c'è un muro di sostegno in
      cemento nel primo metro oltre il bordo: dalla strada al terreno in trincea, dal terreno alla strada più un
      parapetto di 0,75 m sul rilevato.
    - Gli angoli della principale si fondono in un solo rettilineo quando la via si scosta da lui di **8 m** al
      massimo (`road_jog_m`), resta asciutta per tutta la larghezza, sta nella pendenza della classe e non taglia o
      riporta più di 6 m. Così una S di svolte corte diventa un rettilineo, e un tornante resta.
  - Dove il pendio è troppo forte, la principale sale a tornanti: bracci dritti e paralleli, distanti almeno una
    larghezza e mezza più le scarpate, e curve strette ad arco. Il tornante è un'opera leggibile, non un'ansa.
  - Le secondarie e le piste salgono seguendo le curve di livello, entro la loro pendenza.
- **Destinazioni:** ogni strada finisce su un luogo, su un incrocio o sul bordo della mappa. Un nodo con un solo
  collegamento è ammesso solo se è una destinazione. Le soste vicino ai campi diventano accessi veri ai campi.
- **Tratto fallito:** un ramo che non raggiunge il bersaglio viene scartato e non lascia monconi. Un tratto del
  tronco che fallisce fa fallire la fase (T11), non si salta.
- **Posa sul terreno:** prima il profilo lungo l'asse con la sua pendenza, poi la sezione trasversale, con una
  spalla sfumata di 2-4 m. Mai colonna per colonna.
- **Non cambia:** ponti e guadi sull'asse, con i rettilinei di P4; nessuna strada che finisce nel nulla; incroci
  lontani dalle teste dei ponti.
- **La carreggiata è libera.** Nessuna rovina, maceria o muro rotto ci sta sopra.
  - Il muro rotto di una rovina isolata è lungo al massimo 7 m e finisce prima di ogni strada.
  - Il muro dei predoni è l'unico ostacolo messo apposta. Sta lontano almeno 12 m da ogni ponte o guado e dalla
    loro rampa, dove c'è una spalla per girargli attorno.

## T5. Gli attraversamenti

- **Sull'asse:** l'acqua non sta mai sotto una strada senza un ponte o un guado sul suo asse, entro 2 m. Il ponte
  non è mai una struttura a parte, e nessuna strada laterale tocca un ponte o un guado.
- **Ponte o guado, dalla classe della strada:**
  - la strada principale ha sempre il ponte;
  - le secondarie a volte;
  - le piste guadano.
- **Il ponte:** tipo, moduli, larghezza, direzione, rettilinei e quota seguono `bridge-rules.md` P1-P5.
  - Se il fiume è troppo obliquo, il passaggio si sposta lungo il fiume o la strada gira prima.
  - Il ponte si mette dove le sponde sono stabili e il tratto è dritto (fonti di ingegneria: USDA, TxDOT).
- **Il guado:** è un tratto basso e largo del fiume, segnato come guado. Ogni scafo ha il suo limite di profondità,
  e la mappa mostra quale guado può usare lo scafo del giocatore.
- **Le rampe:** profilo lungo l'asse a pendenza limitata, raccordato al terreno. Niente trincee dritte nella riva.

## T6. I luoghi

- **Scelta:** ogni luogo (borgo, fattoria, campo, posto di blocco) ha un punteggio sul terreno: pendenza, acqua,
  accesso, difesa. Un veto lo esclude (Emilien 2012).
- **Doppio passaggio:** si scelgono i luoghi, si tracciano le strade fra loro, poi si ricalcola l'accesso.
- **Funzione e posto** (*proposta da provare*):
  - borghi lungo le strade e agli attraversamenti;
  - fattorie in pianura;
  - posti di blocco alle strettoie e alle teste dei ponti.
- **Città, solo in pianura** (decisione del direttore, 6 dicembre 2026):
  - La città sta solo dove l'area costruita ha pendenze minime: pendenza media sotto il **3%** e dislivello sull'area
    sotto **2-3 m** (*da provare*).
  - Se il rilievo non lo permette, la fase 2 spiana la zona della città prima di tutto il resto (acqua, luoghi,
    strade). Ogni zona prende una sola quota e si raccorda al rilievo intorno con un bordo morbido, mosso dal rumore.
  - Niente città sui pendii e niente gradoni.
- **Collina e campagna:** poche case, sparse: fattorie isolate, piccoli borghi di poche case, rovine. Il numero va
  nei dati per tipo di mappa. Che in collina le case calino per i limiti di fondazione (T8) va bene: non si
  recuperano.

## T7. I lotti

- **Dove:** i lotti stanno solo dentro le zone costruite, mai in mezzo alla natura.
- **Forma:** il blocco vecchio si divide seguendo la sua forma (scheletro), il blocco nuovo a griglia (Vanegas 2012,
  Kelly 2014). Taglie da XCOM 2: 24 m e 48 m.
- **Contenuto:** ogni lotto è un **pezzo pronto** scelto da un catalogo (casa, fattoria, officina, rovina), come in
  XCOM 2. Le varianti si generano: danni, materiali della fazione, oggetti.
- **Città:** i lotti della città stanno sulla zona spianata della fase 2 (T6), quindi stanno tutti dentro i limiti di
  fondazione senza gradoni.
- **Fasce:** fra due lotti resta una fascia di **4-6 m** di terreno sfumato, dove passa anche il carro: aia, orto,
  passaggio. Non è mai una linea dritta incisa nel terreno.

## T8. Fondazioni e rampe

- **Impronta:** ogni impronta ha un'altezza bersaglio presa dal terreno sotto. Lo spostamento è pieno dentro
  l'impronta e sfuma in 3-6 m fuori, con il contorno deformato dal rumore. Mai un quadrato spianato.
- **Limiti:** scavo massimo circa **1 m** a monte; basamento di pietra fino a circa **1,5 m** a valle (*da provare*).
- **Oltre i limiti:** l'edificio si sposta di qualche metro verso un posto più piano. Se non lo trova, non si mette,
  e il lotto diventa orto, rovina o terreno libero.
- **Controllo:** dopo ogni modifica del terreno si ricalcola il drenaggio. Una conca chiusa nuova fa rifare il
  luogo.

## T9. Natura e rovine

- **Natura:** contorni da distanze e rumore, nessun contorno allineato agli assi. La vegetazione cresce sulle
  superfici rivolte in alto e a terra, non sui muri verticali né dove serve al gioco (feritoie, porte, strade).
- **Rovine:** ogni rovina ha un evento che spiega il danno, e il decadimento dipende dal materiale (The Last of Us
  Part II). Le rovine hanno più contrasto del terreno, per leggerle da lontano (Fallout 4, Horizon).
- **Terreno vicino alle strade:** a bassa frequenza, perché il dettaglio non disturbi la lettura delle unità piccole
  (Company of Heroes 3).

## T10. Siti di gioco

- **Caposaldi:** ogni caposaldo ha **almeno due accessi**. Il posto alto e la ritirata dipendono dalla fazione e
  dal livello di fortificazione.
- **Il resto:** caposaldi, insediamenti delle fazioni, posti di blocco e caposaldo finale sono disegnati a mano.
  Avamposti (0-2 per settore) e pattuglie seguono le decisioni del 5 dicembre (decisioni 7, 8, 10).

## T11. Verifiche

Le verifiche restituiscono osservazioni (conteggi, elenchi di celle), non verdetti. Le soglie si fissano con la
fase 0.

- **Strade:**
  - una cella stradale in acqua senza ponte o guado sul suo asse;
  - un nodo di grado uno che non è una destinazione;
  - una destinazione fuori dalla componente connessa della partenza;
  - un tratto sopra la pendenza della sua classe.
  - strade principali: svolte per km e quota di lunghezza a 0° e 90°;
  - secondarie, piste e sentieri: cambi di curvatura bruschi per km;
  - archi sotto il raggio minimo della classe;
  - incroci non a T o a croce (angolo sotto 60°).
- **Ponti:** un ponte fuori dall'asse della strada, o toccato da una strada laterale.
- **Rive:** celle di riva naturale sopra il tetto di pendenza.
- **Conche:** conche chiuse non dichiarate dopo ogni fase (Priority-Flood).
- **Natura geometrica:** la quota di contorni naturali allineati a 0°, 45° o 90°.
- **Raggiungibilità:** l'uscita è raggiungibile dalla partenza da ogni scafo, per strada, per guado o per ponte.
- **Varietà:** su 50 semi escono tutti i tipi di mappa previsti (T2).
- **Città:** pendenza media e dislivello delle aree di città (T6).
- **Edifici per tipo di mappa:** un'osservazione, non un obiettivo.
- **Mappa che non passa:** si rigenera la fase sbagliata con un altro seme, per pochi tentativi. Se non basta, si
  corregge localmente e il caso si annota per migliorare le regole. Il tasso di scarto si misura.

## T12. Approvazione visiva

A ogni fase, sugli **stessi 3 semi**:
- una vista intera dall'alto, **senza interfaccia**;
- tre viste alla distanza di gioco: un attraversamento, un luogo abitato, un pendio.

Le immagini vanno in `production/qa/evidence/`. Il coordinatore le guarda tutte prima di ogni push e le manda al
direttore.
