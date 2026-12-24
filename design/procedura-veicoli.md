# Procedura dei veicoli: ricalcare la tavola

Approvata dal direttore il 22 dicembre 2026 sul rover dei Ratti: «salva il metodo di lavoro che hai usato per questo
modello, voglio che TUTTI i modelli di veicoli siano rifatti seguendo questa procedura; il modello del rover è MOLTO più
soddisfacente degli altri!».

Vale per tutti i veicoli, interi e distrutti, e sostituisce per loro il metodo a pezzi descritto in
[pipeline-modelli.md](pipeline-modelli.md), sezione 5.1. Restano validi, dello stesso documento, le parti mobili dei
mezzi (5), l'attacco delle armi (4.1), le regole di leggibilità (2) e i controlli (9.4).

**Il principio: la tavola si ricalca, non si riassume con scatole.** Il campione è
`tools/asset-pipeline/modelli/mano_src/ratti_rover.py`, con la tavola in `references/concepts/ratti_rover/`.

## 1. I passi

1. **Leggere la tavola.** Una tavola Gemini con le viste di lato, dall'alto, di fronte e di dietro, il tre quarti, la
   striscia del distrutto e la barra in metri. Se manca una vista o la barra, si chiede una tavola nuova: non si inventa.
   I riquadri delle viste e i loro centri si scrivono in `tools/asset-pipeline/modelli/ricalco/<id>.toml`: li leggono gli
   script della sezione 3.
2. **Misurare prima di modellare.** Dalla barra si ricavano i pixel per metro (nel rover 78,3). Si scrivono in testa
   allo script: lunghezza, altezza del tetto, assi, raggio e larghezza delle gomme o dei cingoli, larghezza dello scafo,
   dei parafanghi e fuori tutto, posizione della torretta. Se due viste non concordano, il profilo viene da quella di
   lato e le larghezze da quella di fronte; la differenza si annota.
3. **Elencare le forme che fanno riconoscere il mezzo.** Cofano, cabina, vetri, parafanghi, porte, coda, ruote: ognuna
   con una riga su come è nella tavola. È la lista con cui si controlla il modello alla fine.
4. **Ricalcare.** Le viste come sfondo ortogonale in scala. Il profilo si prende punto per punto dalla vista di lato, le
   larghezze da quella di fronte. Lo scafo è un corpo solo, chiuso fra le ruote, con smussi e piani inclinati.
5. **Aggiungere i pezzi**, nell'ordine in cui si vedono da lontano:
   - parafanghi larghi e sfaccettati, parte dello scafo;
   - ruote: 20 lati, fianco aperto su un cerchio incassato di circa 9 cm, di diametro metà di quello della gomma
     (rover: raggio 0,30 su 0,58) e un po' più chiaro della carrozzeria, con mozzo e bulloni; battistrada in due file sfalsate di tasselli sporgenti 4 cm. Una mesh per
     ruota: una ruota condivisa e girata, nel gioco rotolerebbe al contrario. Le
     parti pronte sono in `mano_src/ruote.py`;
   - per i cingoli, ruote e maglie vere;
   - vetri nella forma giusta, porte e pannelli in rilievo con il contorno scuro;
   - fari chiari in una cornice scura, griglie, ganci, gradini, se la tavola li ha.
6. **Fare il distrutto dalla striscia della tavola.** È la stessa carrozzeria piegata: muso a terra, tetto ceduto, vetri
   rotti, ruote squarciate. A 35 m deve distinguersi subito dall'intero. Si fa con `mano_src/brucia.py`:
   - **piega:** il relitto si costruisce intero e si piega dopo. Ogni pezzo si taglia alle linee di piega, poi si spostano
     i vertici: così portelli, pannelli e anello seguono la carrozzeria. Con i soli solidi convessi la V non viene;
   - **colore faccia per faccia:** fuliggine, ruggine bruna, vernice sporca. Le facce grandi si tagliano con tre famiglie
     di piani obliqui a passo irregolare (rover 0,45-0,9 m, meno sugli oggetti piccoli), poi ogni faccia prende il colore
     da due rumori morbidi. Una griglia diritta dà toppe quadrate.
7. **Controllare** (sezione 3) e correggere. Un secondo giro è normale: il rover ne ha avuti due.
8. **Mostrare il foglio.** La sessione lo manda al coordinatore, che lo guarda e poi lo porta al direttore.
   **Si pubblica solo dopo il sì del direttore.**

## 2. Numeri

| Che cosa | Valore |
|---|---|
| Scarto della sagoma dalla tavola | al massimo 5 cm |
| Triangoli di un mezzo, per versione (intero, distrutto) | fino a 5000 (rover: 4718 e 4966) |
| Colori | solo voci della palette, confrontate con la tavola; una voce nuova entra in `palette.toml` con la sua L |
| Mesh e colori del rover, per confronto | 7 mesh, sei sono ruote; 8 colori intero, 10 distrutto |
| Filtro pixel | leggibile a 84 m e a 35 m |

Il limite di 5000 sostituisce, per i veicoli, i budget per classe della sezione 10 della pipeline. La stessa sezione
dice che il collo di bottiglia sono le chiamate di disegno, non i triangoli: quindi mesh e materiali per mezzo non devono
crescere senza motivo. Il costo con molti mezzi in campo non è ancora misurato: si misura una scena piena a qualità bassa
con i primi mezzi dell'Orda nuovi, prima di pubblicarli.

## 3. Controlli prima di mostrare il foglio

Gli script sono in `tools/asset-pipeline/modelli/`: `ricalco_viste.py`, `ricalco_sovrapponi.py`, `viste_luce.py` (un solo
sole girato con la camera, così la luce è la stessa in tutte le viste) e `ricalco_foglio.py`.

- **Sovrapposizione:** le quattro viste ortogonali del modello sulla tavola, con i contorni.
- **Foglio affiancato:** tavola a sinistra e modello a destra, stessa scala e stessa luce in tutte le viste, intero e
  distrutto, più il tre quarti.
- **Da vicino, a tre quarti:** si guarda ogni forma dell'elenco del passo 3. Le sagome da sole non bastano: nel primo
  rifacimento del rover i cerchi erano nascosti dietro il fianco chiuso delle gomme.
- **Filtro pixel** a 84 e 35 m, con e senza arma, e con il distrutto accanto.
- **Contratto e movimenti:** nodi, perni, agganci e proprietà di oggi (HULL, TYRE, TURRET, FX). Se cambia una misura che
  il codice usa (assi, gancio, timone, altezza dell'arma) si avvisa chi la usa prima di pubblicare.

Le foto restano sul PC, in `production/qa/evidence/modelli-redesign/<mezzo>/`.

## 4. Gli errori del rover, da non ripetere

| Errore | Come si evita |
|---|---|
| Mezzo riassunto con scatole | profilo per punti dalla vista di lato |
| Cerchi nascosti dentro gomme chiuse | fianco aperto, ruote guardate da vicino |
| Distrutto troppo pulito | colore per faccia, carrozzeria piegata |
| Triangoli risparmiati a scapito della forma | la forma viene prima, fino al limite |
| Larghezze prese dalla vista dall'alto, più stretta del vero | larghezze dalla vista di fronte |

## 5. I veicoli da rifare

Finché il nuovo non è approvato, nel gioco resta quello di oggi. Le tavole ci sono già per tutti.

| Ordine | Veicoli | Sessione | Stato |
|---|---|---|---|
| 0 | Rover dei Ratti | Blender | approvato il 22 dicembre 2026 |
| 1 | Mercanti: blindo, motrice, rimorchio, rimorchio negozio | Blender | approvati il 22 dicembre 2026 |
| 1 | Popoli Liberi: furgone | Redesign | approvato il 22 dicembre 2026 |
| 2 | Orda leggera: buggy, tecnica, camion, moto | Redesign | approvati il 22 dicembre 2026 |
| 3 | Orda pesante: carro, semovente, carro del boss | Redesign | approvati il 23 dicembre 2026 |
| 4 | Nostri: jeep, camion, semicingolato, carro di supporto, cacciacarri | Blender | approvati il 23 dicembre 2026 |
| 5 | Scafi del giocatore: leggero, APC, carro principale | Blender | approvati il 23 dicembre 2026 |
| 6 | Ratti, scafi nuovi: mech bipede (alto 4,4 m, largo 5,46 m con le braccia, 4,1 m ai piedi, lungo 6,4 m) | Redesign | approvato il 23 dicembre 2026 |
| 7 | Ratti: mech bipede ridisegnato (alto 4,4 m, largo 4,49 m ai piedi, lungo 4,88 m) | Mech | modello approvato il 24 dicembre 2026, movimento da approvare |
| 6 | Ratti, scafi nuovi: hovertank, carro modulare | Redesign | in revisione |

Gli scafi del giocatore vengono per ultimi perché sono i più delicati: moduli, armi intercambiabili, cingoli e torretta
devono continuare a funzionare.
