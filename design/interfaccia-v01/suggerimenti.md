# Suggerimenti dell'interfaccia (tooltip)

Elenco di tutti i suggerimenti che compaiono tenendo il mouse fermo su un comando, come sono scritti nel gioco
(15 dicembre 2026, riscritti). Compaiono dopo `hover_delay_s` secondi (1 s), in lettere da 14 px; oltre 380 px vanno a
capo (`tooltip.w`, `config/interfaccia.json`). Tra parentesi il tasto. Le parole tra `<...>` le riempie il gioco.

## In alto (carro)

| Comando | Suggerimento |
|---|---|
| Barra della salute del carro | Salute del carro: `<punti>` su `<massimo>` |
| Officina (ingranaggio e rottami) | Officina: rottami, riparazioni e modifiche del carro (K) |
| Chiave inglese | Menu del gioco: impostazioni, salva ed esci (Esc) |
| Coni visivi | Tutti i coni visivi (T) · Solo i coni di chi ci nota (T) |
| Ruota a sinistra | Ruota la vista in senso antiorario (Q) |
| Ruota a destra | Ruota la vista in senso orario (E) |
| Barra di caricamento | Cannone carico · Cannone in ricarica |
| Casella di un colpo | `<nome del colpo>`: `<n>` colpi. Clic per caricarlo, Tab per il successivo |
| Radio | Radio: le ultime comunicazioni (R) · Chiudi la radio (R) |
| Minimappa (linguetta) | Mappa del settore (M) |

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
| Pausa | Pausa tattica: ordini a gioco fermo (Spazio) |
| Seleziona tutte | Seleziona tutte le squadre (H) |
| Seguitemi | Tutte le squadre: seguitemi, o fermatevi se seguono già (C) |
| Andatura | Tutte le squadre: andatura successiva (Z) |
| Regola d'ingaggio | Tutte le squadre: regola d'ingaggio successiva (X) |

## In basso: il blocco di una squadra

| Comando | Suggerimento |
|---|---|
| Nome della squadra | `<nome>`: clic per sceglierla, Maiusc+clic per aggiungerla (F1-F4). Doppio clic per rinominarla |
| Nome, mentre lo si scrive | Scrivi il nome: Invio lo tiene, Esc lo lascia |
| Andatura | Andatura: `<Corsa / Passo / Avanzata lenta / Furtiva>` (Z) |
| Regola d'ingaggio | Regola d'ingaggio: `<Fuoco libero / Rispondi al fuoco / Non sparare>` (X) |
| Seguitemi | Seguitemi (C) · Fermatevi (C) |
| Sali/scendi | Salite sul mezzo (V) · Scendete dal mezzo (V) |
| Scheda di un soldato | `<mestiere>` `<livello>` · XP `<xp>`/`<soglia>` → `<livello dopo>` (Base, Esperto, Veterano, Élite) |
| Spazio «+» di un blocco vuoto, trascinando | Lascialo qui: nasce la squadra `<1-4>` |

## Mappa grande (M)

| Comando | Suggerimento |
|---|---|
| La mappa | Gioco in pausa. Rotella: zoom sul carro, `<metri>` m |
| Linguetta | Chiudi la mappa (M o Esc) · in campagna: Chiudi la mappa (M: la regione, Esc: il gioco) |

## Menu degli ordini (destro tenuto)

| Comando | Suggerimento |
|---|---|
| Riga della regola | Regola d'ingaggio: un clic la cambia (X) |
| Riga dell'andatura | Andatura: un clic la cambia (Z) |
| Avanti in ricognizione (solo esploratori al seguito) | Vanno `<m>` m davanti al carro, di riparo in riparo; al primo contatto si fermano e dicono cosa vedono. |

Ogni ordine ha la sua descrizione (`desc` in `config/orders.toml`):

| Ordine | Descrizione |
|---|---|
| Vai qui, al riparo | Vanno qui e si mettono dietro il riparo migliore, rivolti verso la freccia o verso il nemico. |
| Presidia il settore | Vanno qui e tengono il settore trascinato: sparano a chi ci entra, con mira migliore. |
| Assalto fin qui | Avanzano fin qui sparando, senza fermarsi né cercare riparo. Veloci ma esposti. |
| Imboscata qui | Si nascondono al riparo e aprono il fuoco tutti insieme quando il nemico arriva a tiro. |
| Sopprimi il settore | Fuoco continuo sulla punta del settore, anche senza vedere nessuno: chi è entro `<r>` m resta inchiodato. |
| Scorta: `<…>` | Restano alle spalle di quell'unità e la seguono dove va. |
| Tappa `<…>`: vai | Una tappa del percorso: ci vanno per la via più breve, sparando secondo la regola d'ingaggio. |
| Tappa `<…>`: vai al riparo | Una tappa del percorso: ci vanno e si mettono al riparo. |
| Tappa `<…>`: assalto | Una tappa del percorso: avanzano fin lì sparando, senza cercare riparo. |
| Attacca: `<…>` | Si avvicinano finché lo vedono a tiro e gli sparano, qualunque sia la regola d'ingaggio. |
| Soppressione su: `<…>` | Si mettono a tiro e lo tengono sotto fuoco continuo, anche senza vederlo: ogni colpo lo sopprime. |
| Entra nell'edificio (`<…>`) | Entrano e sparano dalle finestre. L'edificio li protegge finché sta in piedi. |
| Entra e guarda quel lato (`<…>`) | Entrano e tengono il lato dell'edificio verso la freccia. |
| Assalta l'edificio`<…>` | Alla porta lanciano un flashbang (nemici storditi `<s>` s) ed entrano a combattere. `<n>` flashbang per squadra. |
| Esci dall'edificio | Escono dalla porta e si fermano fuori. |
| Esci e scendi | Chi è in un edificio esce, chi è su un mezzo scende; poi si fermano lì accanto. |
| Seguimi | Seguono il carro restandogli dietro; se ingaggiati si fermano a combattere al riparo. |
| Sali sul carro (`<…>` posti) | Salgono nel carro: viaggiano al sicuro e scendono dove serve. |
| Scendi dal carro | Chi è nel carro scende e si ferma accanto. |
| Ripiega sul carro | Corrono al carro senza sparare e si riparano dietro lo scafo, dal lato lontano dal nemico. |
| Sali su `<…>` | Salgono sul mezzo finché ci sono posti; a bordo sparano dai finestrini, meno precisi in corsa. |
| Scendi dal mezzo | Chi è a bordo scende e si ferma accanto al mezzo. |
| Scorta: `<…>` | Prendono quel posto attorno al carro e lo tengono mentre il carro si muove. |
| Assalta con flashbang`<…>` | Speciale dei fucilieri. Alla porta lanciano un flashbang (nemici storditi `<s>` s) ed entrano. `<n>` flashbang per squadra. |
| Copri il settore | Speciale del cecchino. Si appostano al riparo e tirano solo su chi entra nel settore, stretto e profondo. |
| Ricognizione | Speciale dell'esploratore. Vanno in silenzio, senza sparare, guardano e tornano indietro. |
| Cura qui | Speciale del medico. Vanno lì, il medico cura i feriti, poi restano al riparo vicino. |
| Agguato ai mezzi | Speciale dell'anticarro. Si nascondono e tirano solo sui mezzi che entrano nel settore. |
| Carica da demolizione | Speciale del geniere. Piazzano una carica e tornano indietro: esplode dopo pochi secondi e apre muri, pilastri, paratoie. |
| Fermi qui | Si fermano e tengono la posizione; in un edificio restano dentro. |
