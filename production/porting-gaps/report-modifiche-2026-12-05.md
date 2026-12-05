# Cosa è cambiato dopo la prova di gioco del 5 dicembre 2026

Dopo la prova di gioco del direttore, cinque verifiche (`production/porting-gaps/*.md`) hanno elencato quello che il porting aveva lasciato fuori dal JS. Quattro sessioni in parallelo le hanno chiuse. Tutto è su `tank/main`, da e5aa413 a e14df11: 13 commit, 126 file, circa 8.000 righe.

**Verifica finale sul tronco** (`main` = `tank/main` e14df11):
- `cargo test --profile fast`: **733 test passati, 0 falliti**.
- Una partita automatica di campagna ha girato senza errori: regione, caserma, ingresso nel settore, scelta dei disertori, squadra sull'altura. Gli screenshot sono in `production/qa/evidence/verifica-finale-gap/`.

## 1. Partenza e mappe (e5aa413, f02f909)

- **Partenza e uscita:**
  - Il carro parte dal **sito di partenza**, rivolto lungo la strada, con la squadra dietro. Prima partiva dal centro della mappa, spesso in mezzo ai nemici. I campi nemici stanno a 50 m o più.
  - L'**uscita** sta sul suo sito, con l'anello giallo tratteggiato e quattro pali con la luce verde.
- **Elementi del JS che mancavano:**
  - il vecchio muro dei predoni di traverso sulla strada;
  - le **pattuglie vaganti**: il dato c'era, ma nessuno lo leggeva;
  - gli **insediamenti** delle fazioni (mercato, borgo, santuario, campo dei Ratti, rovine);
  - il **posto di blocco** dei disertori, con la sbarra che si alza quando si paga il pedaggio;
  - due fuochi per ogni campo;
  - la **vedetta** di ogni campo al suo posto;
  - i **relitti** che nascondono rottami, un sistema o qualche colpo.
- **Screenshot:** `mappe-avvio-*.png`.

## 2. Comandi delle squadre (16d8540, bf8d6d1)

La tabella `ui-comandi.md` è chiusa: 42 voci su 44, mentre le due del mirino sono passate alla sessione del carro.
- **Sagome attraverso i muri:** verdi le nostre, rosse i nemici.
- **Radio F:** il gioco rallenta al 40% e si danno gli ordini.
- **Tasto V:** si pianificano gli ordini e poi si dà il via.
- **Anteprime prima di muovere:** soldati fantasma e coperture.
- **Coni di tiro dipinti per ogni soldato.**
- **Backspace:** ferma la squadra.
- **Schede delle squadre trascinabili:**
  - una scheda si posa su un posto della formazione attorno al carro;
  - un soldato si trascina da una scheda all'altra o in una squadra nuova;
  - Alt+1-9 riordina, il nome si rinomina con la matita;
  - sotto ogni scheda c'è la riga d'ordine del JS.
- **Altre funzioni:** riquadro di selezione, soppressione su un settore, anello radio sul terreno, figure che crescono con lo zoom, nomi dei siti sopra la mappa.
- **Screenshot:** `porting-gap-*.png`.

## 3. Carro e puntamento (ef34923, 5c1dd4a)

- Il **mirino del cannoniere del JS** ha:
  - la croce del cannone sul mouse;
  - l'anello di convergenza con l'arco di ricarica;
  - il ritardo della torretta e gli archi di brandeggio;
  - il coassiale con il suo calore;
  - il punto d'impatto che sale sul muro che blocca il colpo.
- **Maiusc** blocca il fuoco.
- **Lanciafiamme e lettura della corazza.**
- Con la radio F o in pausa compare la freccia di comando invece del mirino.
- **Corretto:** il clic sul pulsante della formazione funziona con finestre di qualunque grandezza.
- **Restano più semplici del JS:**
  - i traccianti non cadono e i bossoli del coassiale non escono;
  - il lanciafiamme non lascia pozze di napalm;
  - la probabilità sulla corazza è solo per il cannone.
- **Screenshot:** `carro-mirino-*.png`.

## 4. IA di fanteria e mezzi (6762982, 028800c, c83abe7, 0e7957e, 930998d, c742b73, e14df11)

- **I nostri soldati:**
  - in combattimento ciascuno prende il **posto adatto al suo ruolo**: la mitragliatrice di lato, l'anticarro sul fianco dello scafo, medico e radio indietro;
  - sotto tiro la squadra **avanza a sbalzi**: metà corre, metà copre;
  - chi è inchiodato allo scoperto **striscia al riparo**;
  - la copertura si misura verso il nemico, e i nostri mezzi e i relitti valgono come copertura;
  - il cecchino prende un posto alto suo, anche fuori dal combattimento.
- **I predoni:** camminano al passo del JS, il 25% più lenti di prima. Le bande in rotta si raggruppano e difendono un punto.
- **I mezzi dell'Orda:**
  - girano lo scafo verso il bersaglio e vedono a 38 m invece di 32;
  - avvisano la loro banda e restano entro una distanza da lei;
  - ragionano nel passo fisso del gioco, come il carro e i soldati.
- **Il nostro carro:** si ferma contro gli altri mezzi e **contro i muri sottili**: prima un muro di un voxel faceva da rampa.
- **Gli alberi:**
  - **fermano** mezzi, colpi e uomini e fanno da riparo pesante;
  - un colpo HE li abbatte, un AP al terzo colpo.
- **Imboscate:** dal settore 2 l'Orda si apposta sulle strettoie e apre il fuoco tutta insieme.
- **Difetto vecchio corretto:** su una mappa affollata le ultime bande aggiunte non pensavano mai.
- **Screenshot:** `gap-ia/`, `gap-alberi/`, `gap-muri/`, `gap-cecchino/`, `gap-imboscate/`.

## Cosa resta aperto

- **Schermata iniziale e scelta dello scafo:** è il pezzo più grosso. Mancano i modelli dell'APC e del carro da battaglia: c'è solo `light_cmd.glb`. Vanno prima modellati con la procedura dei modelli e approvati.
- **Soldati sdraiati:** è una decisione di disegno, non di IA, e va presa dal direttore.
- **Confronto visivo col JS sulla stessa scena:** non è stato fatto. L'anteprima del browser locale va approvata al computer. Per ora il confronto è solo con gli screenshot del JS che esistono già.
- **Alberi:** mancano gli scafi pesanti che spingono giù gli alberi sottili, il riparo del tronco a terra, le chiome che nascondono e gli alberi che bruciano.
- **Mappe:** la nuova generazione (lotti, acqua, fazioni) è il prossimo lavoro. La ricerca e le 11 decisioni del direttore sono in `reports/Mappe semi procedurali alla XCOM 2.md`, nella cartella locale, non nel repository.
