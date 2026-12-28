# Il carro

Ripartenza dai fondamentali (vedi `loop.md`). Qui ci sono solo le decisioni prese con il direttore, una alla volta.

## Decisioni

### 1. Lo scafo è fisso per tutta la corsa (2026-12-09)

- Lo scafo si sceglie all'inizio della corsa e resta lo stesso fino al ricongiungimento, come la nave in FTL.
- Armi e moduli si trovano e si cambiano, dentro i limiti dello scafo.

### 2. Ogni scafo è un ruolo di gioco (2026-12-09)

- Ogni scafo cambia il *modo* di giocare la corsa, non solo i numeri.
- Ogni scafo ha un'abilità propria, che gli altri non hanno.

### 3. Gli scafi (2026-12-09)

L'obiettivo è arrivare a **8 scafi**, ciascuno con un twist legato alle meccaniche del gioco; alcuni magari legati alle fazioni. Per partire bastano questi tre:

| Scafo | Ruolo | Forza | Debolezza |
|---|---|---|---|
| **APC** | comandante di fanteria | molti posti, nuota, spara spesso | arma leggera, corazza media |
| **Leggero** | cacciatore | veloce, gira in fretta | fragile, pochi posti |
| **Pesante** | sfondatore | corazza e cannone pesanti | lento, quasi senza posti, guada a fatica |

I successivi, sbloccabili e legati ai Ratti del Deserto (il direttore, 2026-12-23): mech bipede, hovertank d'assalto, carro
modulare. Le schede sono in `ratti-nuove-unita.md`; niente è ancora costruito.

### 4. Come si monta (2026-12-09)

Resta la struttura attuale:

- **Uno slot per l'arma principale.**
- **Slot per i potenziamenti speciali**, in numero diverso per scafo: APC 4, leggero 3, pesante 2.
- **Caratteristiche del carro migliorabili a livelli, da 0 a 3**: torretta, cingoli, corazza, radio, eccetera.
- **La mitragliatrice coassiale non spara mai in automatico**, a nessun livello e con nessun potenziamento.
  - **Come mira (2026-12-28).** Una regola sola per tutte le armi: cannone, coassiale, armi pesanti, i due bracci del
    mech. Il punto mirato sta sempre sotto la croce del cursore: è il primo punto che la vista incontra lì, sulla
    figura di un uomo, su un mezzo, su un muro o sul terreno. Nessun aggancio e nessuna calamita: su un uomo è il punto
    della figura sotto la croce, mai i piedi. A torretta in linea il centro di ogni cerchio coincide con la croce;
    mentre la torretta gira il cerchio resta sulla sua linea. Se qualcosa sta in mezzo, il cerchio è lì, rosso.
    Vale anche per un albero: ferma la coassiale e i proiettili del cannone. Le armi pesanti passano gli alberi (raggi,
    getto, colpi in arco, missili), e il loro cerchio non li segna.
  - **Chi si vede è ciò che si colpisce.** Dal 2026-12-28 la fanteria non è più ingrandita: ogni uomo è disegnato nei
    metri veri del suo modello, circa 1,8 m, e quello è anche il corpo che i colpi incontrano. L'armatura potenziata
    dei Ratti è alta 2,7 m: i colpi del giocatore la incontrano fino alla testa.
  - **La coassiale** (2026-12-23): tasto destro tenuto, spara subito e di continuo (cadenza, calore e inceppamento
    restano), lungo la linea vera della torretta, anche mentre gira. Sul terreno i colpi cadono dove sta la croce: per
    «annaffiare» un gruppo si passa la croce sui corpi o ai loro piedi. La linea alzata a 0,88 m sul terreno (2026-12-23) è tolta: i
    colpi cadevano metri oltre la croce.

- **Migliorare una caratteristica costa solo rottami, senza contropartite.**
  - Il costo però cambia da una caratteristica all'altra: oggi è 50/100/150 per tutte, che sia la radio o la corazza.
  - La scelta difficile è dove spendere, come in FTL tra scudi, motori e il resto.
  - I costi si fissano con i numeri.

### 5. I Colpi (2026-12-09)

Quattro tipi. Nessuno va bene per tutto: per ogni bersaglio c'è il colpo giusto.

| Colpo | Contro | Effetto |
|---|---|---|
| **AP** (perforante) | corazzati | perfora le piastre, poco effetto sulla fanteria |
| **HEAT** (carica cava) | veicoli leggeri e medi | perfora bene a ogni distanza, esplosione contenuta |
| **FRAG** (frammentazione) | fanteria | schegge ad ampio raggio, demolisce gli edifici |
| **INC** (incendiario) | ripari e aree | attraversa i muri leggeri, incendia l'interno o il terreno |

### 6. Le abilità degli scafi (2026-12-09)

**Le abilità degli scafi sono passive**: non hanno un tasto (direttore, 2026-12-10).

| Scafo | Abilità | Effetto |
|---|---|---|
| **APC** | Sbarco | le squadre salgono e scendono all'istante; chi è a bordo spara dai portelli |
| **Leggero** | Mordi e fuggi | spara in movimento senza perdere precisione |
| **Pesante** | Fortezza | da fermo prende meno danni e la torretta gira più veloce |

La versione attiva di "Mordi e fuggi" (qualche secondo di tiro preciso in corsa, poi uno scatto) è stata resa passiva.

### 7. Un unico modello di danno, semplice (2026-12-09)

Vale per tutti i veicoli, nostri e nemici.

- **Corazza**: ogni veicolo ha quattro valori, fronte, fianco, retro e sopra. L'inclinazione è già compresa nel valore.
- **Penetrazione**: ogni Colpo ne ha un valore. Il lato colpito si decide dall'angolo d'impatto.
- **Esito del colpo**:

| Confronto | Esito |
|---|---|
| penetrazione ≥ corazza del lato | **perfora**: danno pieno, con la possibilità di colpire un modulo (cingoli, torretta, radio, equipaggio, incendio) |
| penetrazione < corazza del lato | **non perfora**: danno minimo, con suono e scintilla ben visibili |
| angolo molto radente | **rimbalzo** |

- **Reticolo**: colora il bersaglio per il colpo caricato, verde se perfora, giallo se è al limite, rosso se non perfora. La minaccia in arrivo sul nostro carro usa gli stessi colori.

### 8. Danni ai moduli e riparazioni (2026-12-09)

- **I moduli non si riparano a mano.** Gli effetti su cingoli, torretta, capocarro e gli altri moduli sono momentanei: dopo un tempo di ricarica si riparano da soli.
- Devono mettere in difficoltà durante lo scontro, non bloccare il giocatore. Un cingolo rotto rallenta o fa girare male per qualche secondo; non lascia il carro fermo in mezzo alla mappa.
- **Si ripara solo la vita del carro**, e costa cara.

- **La vita del carro si ripara tra una tappa e l'altra, pagando rottami.**
- Durante la tappa la possono riparare l'abilità del geniere, che ha un tempo di ricarica, oppure eventi e fazioni.

### 9. Le armi principali trovate (2026-12-09)

- **Si collezionano, ma con un limite.** Ogni scafo ha un numero limitato di magazzini per le armi principali.
- Si possono cambiare in qualunque momento, purché non si sia in combattimento.

- **I Colpi sono comuni a tutti i cannoni**, dal 25 al 105. Il calibro cambia danno e penetrazione.
- Le armi speciali hanno un limite proprio: il laser si scalda, il railgun si carica, il lanciarazzi usa i suoi razzi.

### 10. Le armi principali (2026-12-10)

- La fonte è `armi-principali.xlsx`: 20 armi, rivedute dal direttore. Ha quattro fogli:
  - **ARMI**: twist, livelli e fazioni;
  - **PARAMETRI**: danno, penetrazione, ricarica, gittata, DPS;
  - **COLPI**: i moltiplicatori di AP, HEAT, FRAG e INC;
  - **SCALA**: vita e corazze dei bersagli.
- Le fazioni e i parametri sono proposte mie, approvate dal direttore per provarle in gioco ("proviamo a implementare così"). Sono numeri provvisori, da regolare giocando.
- Le famiglie:
  - cannoni: 25, 75 e 105 di base; Super Gatling 40, 120 liscia, doppia canna, tamburo, alta velocità;
  - tiro curvo e indiretto: lanciagranate, obice, mortaio, lancia-mine;
  - razzi e missili: lanciarazzi multiplo, filoguidato, a ricerca;
  - energia: railgun, laser, arco elettrico;
  - fiamma e chimica: lanciafiamme (al livello 3 lascia pozze di napalm), cannone a gas.

## Da decidere (più avanti)

- I livelli 2 e 3 delle armi che non li hanno ancora.
- L'elenco dei potenziamenti speciali.
- Il numero di magazzini per scafo.
