# Suggerimenti dell'interfaccia (tooltip)

Elenco di tutti i suggerimenti che compaiono tenendo il mouse fermo su un comando, come sono scritti nel gioco
(15 dicembre 2026). Compaiono dopo `hover_delay_s` secondi (1 s, `config/interfaccia.json`), in lettere da 14 px.
Tra parentesi il tasto. Le parole tra `<...>` le riempie il gioco.

## In alto (carro)

| Comando | Suggerimento |
|---|---|
| Barra della salute del carro | Integrità del carro: `<punti>` su `<massimo>` |
| Officina (ingranaggio e rottami) | Apri l'officina del carro (K) |
| Chiave inglese | Impostazioni (Esc) |
| Coni visivi | Mostra i coni visivi (T) · Nascondi i coni visivi (T) |
| Ruota a sinistra | Ruota la vista in senso antiorario (Q) |
| Ruota a destra | Ruota la vista in senso orario (E) |
| Barra di caricamento | Cannone carico · Cannone in ricarica |
| Casella di un colpo | `<nome del colpo>`: `<n>` colpi (clic o Tab) |
| Radio | Apri la radio: le ultime righe · Chiudi la radio |
| Minimappa (linguetta) | Apri la mappa del settore (M) |

## A sinistra

| Comando | Suggerimento |
|---|---|
| Formazione | Formazione delle squadre che seguono il carro: `<formazione>` (G) |
| Velocità del carro | Al passo della fanteria (Bloc Maiusc) · Velocità massima (Bloc Maiusc) |
| Sistema attivo 1-4 | `<nome del sistema>` (`<1-4>`) |

Le formazioni: Scaglione sx, Scaglione dx, Cuneo, Riga, Colonna, Libera (Protezione quando le squadre hanno posti
attorno al carro).

## In basso: per tutte le squadre

| Comando | Suggerimento |
|---|---|
| Pausa | Pausa tattica (Spazio) |
| Seleziona tutte | Seleziona tutte le squadre (H) |
| Seguitemi | Tutte le squadre: seguitemi, o fermatevi se già seguono (C) |
| Andatura | Tutte le squadre: l'andatura successiva (Z) |
| Regola d'ingaggio | Tutte le squadre: la regola d'ingaggio successiva (X) |

## In basso: il blocco di una squadra

| Comando | Suggerimento |
|---|---|
| Nome della squadra | `<nome>`: un clic la sceglie, Maiusc la aggiunge (F1-F4); doppio clic per rinominarla |
| Nome, mentre lo si scrive | Scrivi il nome: Invio lo tiene, Esc lo lascia |
| Andatura | Andatura: `<Corsa / Passo / Avanzata lenta / Furtiva>` (Z) |
| Regola d'ingaggio | Regola d'ingaggio: `<Fuoco libero / Rispondi al fuoco / Non sparare>` (X) |
| Seguitemi | Seguitemi (C) · Fermatevi (C) |
| Sali/scendi | Salite sul mezzo (V) · Scendete dal mezzo (V) |
| Scheda di un soldato | `<mestiere>` `<livello>` · XP `<xp>`/`<soglia>` → `<livello dopo>` (Base, Esperto, Veterano, Élite) |
| Spazio «+» di una squadra vuota, trascinando | Una squadra nuova: la `<1-4>` |

## Mappa grande (M)

| Comando | Suggerimento |
|---|---|
| La mappa | Il gioco è in pausa · rotella: zoom sul carro, `<metri>` m |
| Linguetta | Chiudi la mappa (G o Esc) · in campagna: Chiudi la mappa (G: la regione, Esc: il gioco) |

## Menu degli ordini (destro tenuto)

| Comando | Suggerimento |
|---|---|
| Ogni ordine | la sua descrizione in `config/orders.toml` (`desc`), una per ordine |
| Riga della regola | Regola di fuoco: un clic la cambia (X) |
| Riga dell'andatura | Andatura: un clic la cambia (Z) |

Le descrizioni degli ordini, come sono oggi:

| Ordine | Descrizione |
|---|---|
| Vai qui, al riparo | Ci vanno e si mettono dietro la copertura migliore lì vicino, rivolti verso la freccia trascinata o verso il nemico. |
| Presidia il settore | Ci vanno e tengono il settore della freccia: sparano a chi ci entra, mirando meglio; a chi arriva vicino rispondono comunque. |
| Assalto fin qui | Avanzano fin qui sparando a ciò che incontrano, senza fermarsi né cercare riparo. Rapido ma esposto. |
| Imboscata qui | Si appostano al coperto e restano nascosti (il nemico li vede solo da vicino). Aprono il fuoco tutti insieme quando il nemico arriva a tiro, con mira migliore per qualche secondo. |
| Sopprimi il settore | Speciale del mitragliere (dal menu del destro tenuto, o trascinando un settore: senza trascinare guarda dalla squadra verso il punto). Ci vanno e tengono un fuoco continuo sulla punta della freccia, anche senza vedere nessuno, finché non cambia ordine: chi è entro `<r>` m resta inchiodato a terra. |
| Scorta: `<unità>` | Restano alle spalle di quell'unità e la seguono dove va. |
| Tappa `<n>`: vai | Ci vanno per la via più rapida, senza cercare riparo; in marcia sparano secondo le regole d'ingaggio. |
| Tappa `<n>`: vai al riparo | Ci vanno e si mettono dietro la copertura migliore lì vicino, rivolti verso la freccia trascinata o verso il nemico. |
| Tappa `<n>`: assalto | Avanzano fin qui sparando a ciò che incontrano, senza fermarsi né cercare riparo. Rapido ma esposto. |
| Attacca: `<bersaglio>` | Si avvicinano finché il bersaglio è a tiro e in vista, poi gli sparano anche se le regole d'ingaggio dicono di non sparare. Abbattuto, si fermano. |
| Soppressione su: `<bersaglio>` | Se serve si portano appena a tiro, poi restano lì e tengono il bersaglio sotto fuoco continuo, anche senza vederlo: ogni colpo, a segno o no, lo sopprime. Abbattuto, smettono. |
| Entra nell'edificio | Entrano e sparano dalle finestre: l'edificio li protegge finché non crolla. |
| Entra e guarda quel lato | Entrano e tengono il lato dell'edificio verso la freccia trascinata, sparando dalle sue finestre. |
| Assalta l'edificio | Vanno alla porta, lanciano dentro un flashbang (i nemici restano storditi `<s>` s) ed entrano: dentro si combatte da vicino. `<n>` flashbang per squadra a settore. |
| Esci dall'edificio | Escono dalla porta e si fermano fuori. |
| Esci e scendi | Chi è a bordo scende accanto al mezzo e si ferma lì. |
| Seguimi (C) | Seguono il carro comando restandogli dietro; se ingaggiati si fermano a combattere al riparo. |
| Sali sul carro (V) | La fanteria sale nel carro comando: viaggia al sicuro e scende dove serve. |
| Scendi dal carro | Chi è a bordo scende accanto al carro comando. |
| Ripiega sul carro | Corrono al carro senza fermarsi a sparare e si mettono dietro lo scafo, dal lato lontano dal nemico. |
| Sali su `<mezzo>` | La fanteria raggiunge il mezzo (jeep, half track) e sale finché ci sono posti. A bordo va dove va il mezzo e spara con le sue armi dai finestrini, meno precisa in corsa. Sul mezzo della sua squadra, gli ordini alla squadra li porta il mezzo. |
| Scendi dal mezzo | Chi è a bordo scende accanto al mezzo e si ferma lì. |
| Scorta: `<mezzo>` | Seguono il carro comando restandogli dietro; se ingaggiati si fermano a combattere al riparo. |
| Assalta con flashbang | Speciale dei fucilieri (dal menu del destro tenuto su un edificio del nemico). Vanno alla porta, lanciano dentro un flashbang (i nemici restano storditi `<s>` s) ed entrano: dentro si combatte da vicino. `<n>` flashbang per squadra a settore. |
| Copri il settore | Speciale del cecchino (dal menu del destro tenuto, o trascinando un settore: senza trascinare guarda dalla squadra verso il punto). Si appostano dove si preme, al riparo, e tirano solo su chi entra nel settore trascinato, stretto e profondo: chi è fuori non lo guardano nemmeno da vicino. |
| Ricognizione | Speciale dell'esploratore (dal menu del destro tenuto su un punto). Ci vanno in silenzio, senza sparare, guardano e tornano da dove sono partiti. |
| Cura qui | Speciale del medico (dal menu del destro tenuto su un ferito o su un punto). Ci vanno, il medico cura chi è lì, poi restano al riparo vicino. |
| Agguato ai mezzi | Speciale dell'anticarro (dal menu del destro tenuto, o trascinando un settore: senza trascinare guarda dalla squadra verso il punto). Si appostano nascosti dove si preme e tirano solo sui mezzi che entrano nel settore trascinato; la fanteria la lasciano passare. |
| Carica da demolizione | Speciale del geniere (dal menu del destro tenuto su un punto). Vanno dove si preme, piazzano una carica e tornano da dove sono partiti: esplode dopo pochi secondi. Apre un muro, un pilastro, la paratoia di una diga. |
| Fermi qui | Si fermano dove sono e tengono la posizione; in un edificio restano dentro. |

## Da sistemare (visti scrivendo l'elenco)

- La riga dell'andatura nel menu degli ordini diceva «(N)», un tasto che non c'è più: ora dice «(Z)».
- La linguetta della mappa grande dice «G o Esc», ma con l'interfaccia v03 G è la formazione e M apre la mappa.
- «Esci e scendi» ha la descrizione di «Scendi dal mezzo», e la seconda «Scorta» (quella su un mezzo) ha quella di
  «Seguimi»: vanno riscritte.
- Le descrizioni degli speciali spiegano ancora come si danno («dal menu del destro tenuto...»): testo lungo per un
  suggerimento.
