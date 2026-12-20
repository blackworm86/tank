# Banco di prova: la tappa

L'Orda gioca 36 tappe a moduli intere (600 s l'una, 30 passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro 45 m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).

**9 verdi, 6 rossi su 15.**

| | Id | Obiettivo | Misura | Livello | Valore | Atteso |
|---|---|---|---|---|---:|---|
| 🟢 | T1 | Le bande sono piccole: mai più di 6 uomini | uomini nella banda più grande | tutti | 6 (citta 77, livello 3) | al più 6 |
| 🔴 | T2 | Non carica più di una banda alla volta | uomini in carica insieme | tutti | 20 (citta 77, livello 3) | al più 6 |
| 🔴 | T3 | Al livello 1 il generale tiene il tetto: 2 predoni per uomo noto | predoni vicini al carro | 1 | 27 (deserto 77, livello 1) | al più 24 |
| 🔴 | T4 | Al livello 3 il tetto sale a 2,5 | predoni vicini al carro | 3 | 38 (deserto 77, livello 3) | al più 30 |
| 🔴 | T5 | Nessun ammasso di bande ferme | tappe con un ammasso | tutti | 34 (su 36) | al più 0 |
| 🔴 | T6 | Anche al livello 1 il generale comanda: almeno 4 ordini in ogni tappa con contatto | ordini, la tappa che ne ha meno | 1 | 0 (citta 77, livello 1; senza ordini 1 tappe su 12) | almeno 4 |
| 🔴 | T7 | Chi è mandato a cacciare o rinforzare non resta fermo | secondi fermi in caccia o rinforzo | tutti | 40 (montagna 77, livello 1) | al più 20 |
| 🟢 | T8 | Nessun «aggira» a bande sotto i 4 uomini | «aggira» a bande piccole | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T9 | Ogni banda di un campo o di un'ondata nasce con il suo specialista | bande di campo o d'ondata senza specialista | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T10 | Nessuna pattuglia resta bloccata sul suo giro | pattuglie bloccate sul giro | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T11 | Chi ripiega finisce a una struttura dell'Orda in piedi | ritirate finite a una struttura in piedi, la parte | tutti | 1,0 (387 su 388 ritirate) | almeno 0,9 |
| 🟢 | T12 | Dopo un attacco respinto il generale lascia respirare quello scontro | secondi senza attacchi dopo un attacco respinto, la pausa più corta | tutti | 42,2 (verde 1955, livello 3) | almeno 30 |
| 🟢 | T13 | Il generale non manda a uno scontro più predoni del tetto del momento, con una banda di tolleranza | predoni mandati allo scontro oltre il tetto del momento e una banda | tutti | 0 (citta 77, livello 3) | al più 0 |
| 🟢 | T14 | Tra le bande della tappa carica una banda alla volta (le ondate dell'orologio a parte, fino al passo G4) | uomini delle bande della tappa in carica insieme | tutti | 6 (montagna 3, livello 3) | al più 6 |
| 🟢 | T15 | Le bande di ondata non si arrendono mai: respinte, tornano al bordo | bande di ondata che si arrendono | tutti | 0 (citta 77, livello 3) | al più 0 |

## Le tappe

| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro 35 m | In carica | In carica, bande della tappa | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Senza specialista | Pattuglie bloccate | Attacchi respinti | Ritirate: finite, a una struttura | Pausa più corta s | Oltre il tetto | Rese: tappa, ondata | Mai mosse | Vivi alla fine |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---|---:|---:|
| verde | 3 | 1 | 13 | 57 | 6 | 17 (aggira 1, appoggia 3, caccia 8, pattuglia 1, rinforza 1, ripiega 3) | 10 | 6 | 27 | 9 | 4 | 4, 17 | 335 | 5% | 0% | 0 | 0 | 0 | 0 | 4 | 15, 15 | 48 | 0 | 0, 0 | 2 | 75 |
| verde | 1955 | 1 | 14 | 59 | 6 | 17 (aggira 1, caccia 11, rinforza 1, ripiega 4) | 7 | 8 | 23 | 15 | 4 | 4, 17 | 182 | 22% | 0% | 0 | 0 | 0 | 0 | 6 | 13, 13 | 48 | 0 | 0, 0 | 3 | 70 |
| verde | 77 | 1 | 10 | 47 | 6 | 3 (caccia 2, rinforza 1) | 7 | 5 | 16 | 11 | 3 | 3, 13 | 15 | 3% | 0% | 0 | 0 | 0 | 0 | 2 | 10, 10 | — | 0 | 0, 0 | 3 | 57 |
| verde | 3 | 2 | 18 | 82 | 6 | 17 (aggira 2, caccia 7, rinforza 1, ripiega 7) | 12 | 5 | 22 | 12 | 3 | 3, 13 | 170 | 4% | 0% | 0 | 0 | 0 | 0 | 5 | 16, 16 | 45 | 0 | 0, 0 | 7 | 104 |
| verde | 1955 | 2 | 22 | 100 | 6 | 13 (aggira 1, caccia 7, rinforza 2, ripiega 3) | 11 | 9 | 24 | 16 | 6 | 4, 21 | 564 | 7% | 0% | 0 | 0 | 0 | 0 | 3 | 15, 15 | 54 | 0 | 0, 0 | 6 | 99 |
| verde | 77 | 2 | 18 | 88 | 6 | 18 (blocca 2, caccia 3, rinforza 8, ripiega 5) | 17 | 8 | 25 | 13 | 3 | 3, 13 | 107 | 14% | 0% | 0 | 0 | 0 | 0 | 5 | 23, 23 | 162 | 0 | 0, 0 | 6 | 90 |
| verde | 3 | 3 | 28 | 140 | 6 | 22 (aggira 2, caccia 10, rinforza 3, ripiega 7) | 6 | 5 | 23 | 7 | 5 | 3, 17 | 518 | 11% | 0% | 0 | 0 | 0 | 0 | 6 | 24, 24 | 42 | 0 | 0, 0 | 11 | 137 |
| verde | 1955 | 3 | 30 | 149 | 6 | 26 (aggira 1, caccia 17, rinforza 1, ripiega 7) | 7 | 7 | 27 | 17 | 5 | 5, 28 | 157 | 5% | 0% | 0 | 0 | 0 | 0 | 7 | 21, 21 | 42 | 0 | 0, 0 | 13 | 146 |
| verde | 77 | 3 | 26 | 135 | 6 | 21 (blocca 1, caccia 6, rinforza 9, ripiega 5) | 7 | 6 | 23 | 18 | 5 | 3, 17 | 372 | 19% | 0% | 0 | 0 | 0 | 0 | 5 | 15, 15 | 72 | 0 | 0, 0 | 12 | 127 |
| deserto | 3 | 1 | 10 | 44 | 6 | 3 (caccia 3) | 7 | 9 | 21 | 11 | 4 | 3, 13 | 75 | 5% | 0% | 0 | 0 | 0 | 0 | 2 | 13, 13 | 48 | 0 | 0, 0 | 3 | 52 |
| deserto | 1955 | 1 | 11 | 47 | 6 | 10 (caccia 7, rinforza 1, ripiega 2) | 7 | 6 | 15 | 5 | 4 | 2, 12 | 285 | 6% | 0% | 0 | 0 | 0 | 0 | 5 | 14, 14 | 48 | 0 | 0, 0 | 3 | 45 |
| deserto | 77 | 1 | 10 | 47 | 6 | 2 (caccia 2) | 12 | 7 | 27 | 8 | 3 | 3, 16 | 21 | 9% | 0% | 0 | 0 | 0 | 0 | 2 | 8, 8 | — | 0 | 0, 0 | 2 | 66 |
| deserto | 3 | 2 | 17 | 79 | 6 | 8 (aggira 1, caccia 6, ripiega 1) | 14 | 6 | 18 | 11 | 6 | 3, 16 | 233 | 5% | 0% | 0 | 0 | 0 | 0 | 5 | 16, 16 | 45 | 0 | 0, 0 | 6 | 82 |
| deserto | 1955 | 2 | 19 | 88 | 6 | 7 (caccia 4, rinforza 1, ripiega 2) | 20 | 5 | 16 | 11 | 4 | 3, 16 | 339 | 7% | 0% | 0 | 0 | 0 | 0 | 3 | 11, 11 | 90 | 0 | 0, 0 | 9 | 100 |
| deserto | 77 | 2 | 16 | 77 | 6 | 0 | 86 | 8 | 18 | 11 | 2 | 3, 16 | 20 | 12% | 0% | 0 | 0 | 0 | 0 | 0 | 7, 7 | — | 0 | 0, 0 | 8 | 100 |
| deserto | 3 | 3 | 24 | 123 | 6 | 12 (aggira 2, caccia 6, ripiega 4) | 8 | 6 | 19 | 10 | 6 | 3, 18 | 144 | 14% | 0% | 0 | 0 | 0 | 0 | 4 | 16, 16 | 91 | 0 | 0, 0 | 12 | 113 |
| deserto | 1955 | 3 | 27 | 137 | 6 | 12 (caccia 6, rinforza 1, ripiega 5) | 7 | 8 | 23 | 11 | 5 | 4, 24 | 396 | 13% | 0% | 0 | 0 | 0 | 0 | 5 | 16, 15 | 84 | 0 | 0, 0 | 14 | 144 |
| deserto | 77 | 3 | 27 | 134 | 6 | 3 (appoggia 1, caccia 1, ripiega 1) | 7 | 10 | 38 | 16 | 5 | 3, 17 | 92 | 9% | 0% | 0 | 0 | 0 | 0 | 1 | 9, 9 | — | 0 | 0, 0 | 10 | 153 |
| montagna | 3 | 1 | 10 | 44 | 6 | 5 (appoggia 1, caccia 3, ripiega 1) | 6 | 7 | 23 | 10 | 0 | 3, 14 | 43 | 33% | 0% | 0 | 0 | 0 | 0 | 2 | 10, 10 | 420 | 0 | 0, 0 | 3 | 49 |
| montagna | 1955 | 1 | 11 | 47 | 6 | 3 (caccia 3) | 17 | 7 | 21 | 19 | 3 | 2, 10 | 53 | 15% | 0% | 0 | 0 | 0 | 0 | 2 | 11, 11 | 48 | 0 | 0, 0 | 3 | 69 |
| montagna | 77 | 1 | 10 | 47 | 6 | 9 (caccia 5, rinforza 2, ripiega 1, tieni 1) | 7 | 7 | 17 | 7 | 3 | 3, 16 | 147 | 1% | 3% | 40 | 0 | 0 | 0 | 2 | 7, 7 | 48 | 0 | 0, 0 | 0 | 71 |
| montagna | 3 | 2 | 17 | 79 | 6 | 0 | 75 | 9 | 25 | 14 | 4 | 3, 14 | 51 | 28% | 0% | 0 | 0 | 0 | 0 | 0 | 7, 7 | — | 0 | 0, 0 | 7 | 110 |
| montagna | 1955 | 2 | 17 | 77 | 6 | 8 (caccia 2, rinforza 6) | 20 | 7 | 22 | 14 | 4 | 3, 16 | 102 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 12, 12 | 396 | 0 | 0, 0 | 11 | 99 |
| montagna | 77 | 2 | 18 | 88 | 6 | 4 (caccia 2, rinforza 1, riserva 1) | 18 | 5 | 12 | 10 | 5 | 3, 17 | 552 | 14% | 0% | 0 | 0 | 0 | 0 | 1 | 8, 8 | — | 0 | 0, 0 | 8 | 101 |
| montagna | 3 | 3 | 24 | 123 | 6 | 33 (aggira 1, caccia 8, rinforza 14, ripiega 10) | 24 | 7 | 19 | 10 | 6 | 4, 18 | 125 | 20% | 0% | 0 | 0 | 0 | 0 | 9 | 20, 20 | 60 | 0 | 0, 0 | 8 | 113 |
| montagna | 1955 | 3 | 28 | 138 | 6 | 11 (aggira 2, caccia 3, rinforza 4, ripiega 2) | 5 | 8 | 25 | 13 | 5 | 4, 21 | 485 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 12, 12 | 48 | 0 | 0, 0 | 13 | 150 |
| montagna | 77 | 3 | 26 | 133 | 6 | 15 (aggira 1, appoggia 1, caccia 8, rinforza 1, ripiega 4) | 7 | 8 | 24 | 12 | 5 | 4, 23 | 360 | 2% | 0% | 0 | 0 | 0 | 0 | 3 | 14, 14 | 48 | 0 | 0, 0 | 10 | 132 |
| citta | 3 | 1 | 13 | 56 | 6 | 1 (caccia 1) | 67 | 3 | 11 | 11 | 0 | 3, 14 | 416 | 0% | 1% | 10 | 0 | 0 | 0 | 0 | 2, 2 | — | 0 | 0, 0 | 7 | 82 |
| citta | 1955 | 1 | 14 | 59 | 6 | 2 (caccia 2) | 438 | 4 | 11 | 8 | 0 | 3, 14 | 105 | 5% | 0% | 0 | 0 | 0 | 0 | 0 | 1, 1 | — | 0 | 0, 0 | 7 | 83 |
| citta | 77 | 1 | 13 | 59 | 6 | 0 | 434 | 3 | 12 | 11 | 0 | 3, 11 | 569 | 11% | 2% | 15 | 0 | 0 | 0 | 0 | 1, 1 | — | 0 | 0, 0 | 6 | 89 |
| citta | 3 | 2 | 20 | 91 | 6 | 5 (aggira 1, caccia 3, pattuglia 1) | 19 | 5 | 23 | 14 | 4 | 3, 18 | 509 | 0% | 0% | 0 | 0 | 0 | 0 | 0 | 3, 3 | — | 0 | 0, 0 | 11 | 112 |
| citta | 1955 | 2 | 22 | 100 | 6 | 5 (caccia 1, rinforza 2, riserva 2) | 17 | 3 | 7 | 10 | 3 | 4, 19 | 272 | 0% | 0% | 0 | 0 | 0 | 0 | 0 | 1, 1 | — | 0 | 0, 0 | 13 | 142 |
| citta | 77 | 2 | 21 | 100 | 6 | 7 (aggira 1, caccia 3, ripiega 3) | 19 | 3 | 12 | 8 | 4 | 4, 19 | 506 | 6% | 0% | 0 | 0 | 0 | 0 | 1 | 3, 3 | — | 0 | 0, 0 | 12 | 120 |
| citta | 3 | 3 | 27 | 135 | 6 | 3 (aggira 2, ripiega 1) | 20 | 3 | 9 | 13 | 5 | 3, 18 | 565 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 0, 0 | 42 | 0 | 0, 0 | 16 | 167 |
| citta | 1955 | 3 | 30 | 149 | 6 | 14 (caccia 7, proteggi 1, rinforza 1, ripiega 4, riserva 1) | 20 | 4 | 14 | 10 | 4 | 3, 18 | 513 | 3% | 2% | 37 | 0 | 0 | 0 | 3 | 6, 6 | 90 | 0 | 0, 0 | 16 | 173 |
| citta | 77 | 3 | 29 | 145 | 6 | 16 (aggira 2, caccia 8, rinforza 1, ripiega 5) | 20 | 8 | 25 | 20 | 5 | 4, 22 | 159 | 7% | 0% | 2 | 0 | 0 | 0 | 4 | 8, 8 | 66 | 0 | 0, 0 | 14 | 152 |
