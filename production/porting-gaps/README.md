# Cosa manca del JS dopo il porting (verifica del 5 dicembre 2026)

Dopo la prova di gioco del direttore, cinque verifiche hanno confrontato il JS (`35266ce`) col Rust, area per area. Ogni
file ha la tabella completa, con il codice di partenza nel JS, lo stato in Rust e la dimensione del lavoro (S/M/L).

| Area | File | In sintesi |
|---|---|---|
| Comandi e interfaccia delle squadre | [ui-comandi.md](ui-comandi.md) | 43 funzioni: 17 mancano, 5 parziali, 21 presenti |
| Carro: comandi e puntamento | [carro-puntamento.md](carro-puntamento.md) | 45 voci: chiuso il 5 dicembre (mirino del JS, lanciafiamme, lettura della corazza); la radio F resta ai comandi |
| Mappe e avvio della partita | [mappe-avvio.md](mappe-avvio.md) | Partenza sbagliata, passi del generatore non portati, niente scelta dello scafo |
| Movimento e IA della fanteria | [ia-fanteria.md](ia-fanteria.md) | Manca lo strato che piazza i soldati in combattimento; coperture più povere |
| Movimento e IA dei mezzi | [ia-mezzi.md](ia-mezzi.md) | I mezzi nemici non girano lo scafo, niente distacco nei convogli, vista corta |

## Le cause principali, per quanto si vedono in gioco

1. **Il carro parte al centro della mappa** (`config/game.toml` `spawn_at = [0.5, 0.5]`) invece che dal sito di
   partenza. Il primo campo, che nel JS stava a 54-62 m dalla partenza, così è a 12-20 m. Anche l'uscita è fissa in un
   angolo invece di stare sul suo sito. Lavoro S.
2. **Il mirino del carro:**
   - manca la croce del cannone sul mouse;
   - l'anello d'impatto è sottile, senza alone, aggancio né arco di ricarica;
   - non si vedono il ritardo della torretta, gli archi di brandeggio e il coassiale col suo calore;
   - il punto d'impatto non sale sul muro che blocca il colpo;
   - Maiusc non blocca il fuoco.
3. **I comandi delle squadre:**
   - nessuna sagoma attraverso i muri (verde le nostre, rosse i nemici);
   - nessuna anteprima di soldati e coperture prima di muovere;
   - manca la modalità radio col tasto F (ordini a tempo rallentato del 40%);
   - manca la pianificazione col tasto V;
   - non si trascinano le carte sui posti della formazione;
   - i coni di tiro sono uno per squadra invece che uno per soldato.
4. **L'IA della fanteria:**
   - nessun posto di combattimento per i nostri soldati (`roleUpkeep`, `bestSpot`, avanzata a sbalzi): ci sono le
     chiavi nei dati, ma nessun codice le legge;
   - coperture scelte senza guardare la minaccia;
   - i soldati inchiodati non strisciano al riparo;
   - i predoni corrono il 25% più del JS (`infantry.rs:714`).
5. **Le mappe vuote:** mancano il vecchio muro e le pattuglie (`patrol_count` è nei dati ma nessuno lo legge), i posti
   di blocco con i sacchi, gli insediamenti, gli oggetti dei campi, l'anello e i fari dell'uscita.
6. **I mezzi nemici:**
   - non girano lo scafo verso il bersaglio;
   - partono tutti insieme invece che a distanza;
   - vedono a 32 m invece che a 38;
   - il carro non si ferma contro gli altri mezzi.
7. **Nessuna schermata iniziale e nessuna scelta dello scafo:** la campagna parte sempre col carro leggero. Lavoro L.

## Ordine proposto

- **Subito, una correzione piccola:** la partenza sul sito di partenza e l'uscita sul suo sito, i predoni alla velocità
  del JS, la vista dei mezzi.
- **Poi quattro filoni in parallelo**, come nel porting, ciascuno con la sua tabella:
  - comandi e interfaccia;
  - carro e puntamento;
  - mappe e avvio, compresa la scelta dello scafo;
  - IA di fanteria e mezzi.
- **Regola nuova per chiudere una voce:** confronto visivo fianco a fianco col JS sulla stessa scena, oltre ai test.
