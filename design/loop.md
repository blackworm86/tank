# Il loop di gioco

Ripartenza dai fondamentali, decisa dal direttore il 2026-12-09. Questo documento raccoglie solo le decisioni prese con lui, una alla volta. Quello che il gioco fa oggi non vale come acquisito: è descritto in `come-funziona-oggi.html`.

## Decisioni

### 1. Il flavour (2026-12-09)

Il giocatore comanda una piccola unità di combattimento. È rimasto tagliato fuori dal suo esercito con il suo carro e pochissime risorse. L'Orda, che ha annientato la sua unità originale, gli sta alle calcagna. Deve ricongiungersi al suo esercito.

### 2. La corsa (2026-12-09)

- La corsa è un viaggio.
- Ogni tappa del viaggio è una mappa, da attraversare dall'ingresso all'uscita.
- L'ultima tappa è il ricongiungimento con l'esercito e la battaglia finale contro il Capo dell'Orda e il suo esercito.

### 3. La carta del viaggio (2026-12-09)

Due nomi, usati sempre così:

- **Carta del viaggio**: la mappa globale, vista dall'alto, con le tappe possibili e i collegamenti tra loro.
- **Tappa**: una mappa 3D, da attraversare dall'ingresso all'uscita.

Regole:

- Dopo ogni tappa ci sono sempre dei bivi tra cui scegliere.
- Si può tornare indietro solo in modo limitato. L'Orda avanza come in FTL.
- La scelta di fondo è quanto allungare la strada:
  - **la via più corta**: il minor numero di tappe, ma poco tempo per migliorare il carro e gli uomini;
  - **la via lunga**: più tappe, più rottami, uomini e mezzi raccolti, ma il rischio di essere travolti dall'Orda;
  - **una via di mezzo**.

### 4. L'Orda che insegue (2026-12-09)

- **Sulla carta del viaggio** l'Orda avanza di un passo a ogni passo del giocatore.
- Il giocatore può rallentarla con quello che fa in una tappa: missioni, sabotaggi, accordi con le altre fazioni, eccetera.
- **Dentro la tappa** c'è un timer, fisso o variabile (da decidere). Allo scadere l'Orda entra nella mappa e attacca a ondate sempre più forti, fino ad annientare il giocatore se aspetta troppo.

- **Se l'Orda raggiunge il giocatore sulla carta del viaggio**, la tappa in cui entra è già invasa: il timer parte da zero e le ondate arrivano subito. Si attraversa la mappa sotto attacco e la corsa non finisce.

### 5. La durata (2026-12-09)

- **Una corsa completa dura circa 3 ore.**
- Ne derivano questi valori, provvisori finché non si gioca: una tappa media di 12-15 minuti; la via più corta di circa 8 tappe, la più lunga di circa 14.
- Una corsa persa pesa molto. Quello che resta tra una corsa e l'altra deve tenerne conto.

### 6. Tra una corsa e l'altra (2026-12-09)

- **Restano solo gli sblocchi.** Nessuna forza passa da una corsa all'altra.
- Gli sblocchi allargano il ventaglio di quello che si può trovare: scafi, armi, pezzi, tipi di soldato, fazioni con cui trattare.
- Cosa si sblocca e come si decide più avanti.

### 7. La tappa (2026-12-09)

- **L'unico obiettivo obbligatorio è sempre lo stesso**: partire dall'ingresso, attraversare la mappa e guadagnare l'uscita.
- **Tutto il resto è facoltativo.** Sono punti d'interesse che costano tempo e rischio, per esempio depositi, relitti, villaggi, campi nemici, sabotaggi e accordi con le fazioni.
- **Tappa dopo tappa** i nemici sono più forti, più numerosi e più organizzati.

### 8. Risorse e ricariche (2026-12-09)

Ci sono due risorse:

- **Rottami**: la moneta per migliorare il carro, gli uomini e i mezzi.
- **Colpi**: i colpi dell'arma principale del carro, quelli che cambiano l'esito di uno scontro. Sono contati.

Tutto il resto non si consuma:

- La mitragliatrice coassiale, le armi dei soldati e quelle degli altri veicoli hanno munizioni infinite.
- Le abilità di soldati e veicoli hanno un tempo di ricarica; alcune si ricaricano solo a fine tappa.
- Alcuni potenziamenti unici del carro hanno un tempo di ricarica, oppure un effetto da usare una volta per tappa.

### 9. L'arma principale (2026-12-09)

- **Ogni sparo dell'arma principale consuma un Colpo.** Non esiste un colpo base gratuito.
- Alcune armi non usano Colpi, per esempio il laser e il railgun. Hanno un altro limite, da decidere arma per arma.
- Il fascino del roguelite è trovare armi belle e rare.
- **Anche le armi base degli scafi devono avere un effetto che soddisfa.** Il 25 mm dell'APC oggi delude molto; un'idea è dargli molti più Colpi.

- **I Colpi si trovano e si comprano**: si raccolgono nelle tappe (depositi, relitti, campi nemici) e si comprano con i rottami sulla carta del viaggio. Ogni spesa diventa una scelta: un pezzo per il carro o più Colpi.

- **Uomini e mezzi si trovano nelle tappe**: prigionieri o sopravvissuti da liberare, reclute in un villaggio pagando rottami, relitti da rimettere in moto, mezzi nemici da catturare. Comprarli sulla carta del viaggio costa di più.

### 10. Il controllo (2026-12-09)

- **Il giocatore guida il carro.** WASD lo muove, il mouse brandeggia il cannone, che si allinea con un ritardo, e spara.
- Squadre e altri mezzi ricevono ordini. Gli ordini devono essere semplicissimi.

- **Gli ordini si danno in pausa tattica**: un tasto ferma il tempo, gli ordini si danno col mouse, lo stesso tasto fa ripartire. È l'unico modo di dare ordini; il tempo rallentato non esiste.

- **La radio limita gli ordini.** Un raggio ampio equivale a non avere il vincolo, quindi il raggio base resta per ora 28 m.
- Per allargare la copertura ci sono molti modi; se ne parla insieme ai mestieri dei soldati e ai tipi di mezzi.

### 11. Il colpo: balistica visibile (2026-12-09)

Tre livelli, tutti visibili:

1. **La balistica decide se il colpo va a segno.**
   - Ogni arma spara dentro un cono di dispersione che si vede.
   - Il colpo va a segno se la traiettoria incontra il bersaglio. Un riparo lo ferma perché è fisicamente in mezzo; un uomo a terra è un bersaglio più piccolo.
   - Le armi leggere usano un raggio istantaneo dentro il cono. I colpi del cannone volano davvero.
2. **La soppressione nasce dai colpi che passano vicino a un uomo o colpiscono il suo riparo.** Allarga il cono e frena i movimenti.
3. **Il morale decide il comportamento**: tenere, avanzare, ripiegare, scappare. Anche il morale basso allarga il cono.

Lo stato del tiratore si traduce nell'ampiezza del cono: in corsa più largo, soppresso o scosso più largo, grado alto o fermo e appoggiato più stretto.

Morale e soppressione si mostrano sulla squadra, con un'icona e una barra.

La probabilità di colpire nasce dal sistema, non è un numero scritto. Si bilancia con un banco di prova che spara colpi in scenari fissi e misura le percentuali.

### 12. Armi combinate (2026-12-09)

Carro e fanteria si completano: ognuno è debole dove l'altro è forte.

- **Il carro** è potente, ma vede male, gira la torretta lentamente e soffre da vicino: RPG dagli edifici, kamikaze.
- **La fanteria** avvista, tiene gli edifici, protegge fianchi e retro del carro e scova i cacciacarri.
- **Il carro** distrugge quello che la fanteria trova: ripari, edifici, veicoli, nidi di mitragliatrice.

Un carro senza fanteria sopravvive, ma rischia molto. La fanteria senza carro non sfonda.

- **Una squadra fuori portata radio esegue e tiene.** Porta a termine l'ultimo ordine, poi tiene la posizione e risponde al fuoco. Se il morale crolla ripiega da sola verso il carro.

## Prossimi temi

- **Il carro**: scafi, armi, potenziamenti, cosa cambia il modo di giocare.
- **Soldati e mezzi**: mestieri, composizione, modi di allargare la copertura radio.
- **I nemici**: l'Orda, le fazioni, il Capo, come si organizzano.
- **Le mappe delle tappe**: rilievo, ripari, punti d'interesse, leggibilità.
- **I numeri**, per ultimi.
- Come si ottengono uomini e mezzi.
- Il timer della tappa: fisso o variabile, e quanto dura.
- Quanto vale un rallentamento dell'Orda, e quali azioni lo danno.
- Come si fa sentire l'Orda che insegue: sul viaggio, dentro la tappa o in entrambi.
- Cosa si guadagna in una tappa e cosa si rischia (carro, uomini, risorse).
- Cosa resta tra una corsa e l'altra.
- Lo scontro: cosa decide il giocatore, col carro e con le squadre.
