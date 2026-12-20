# Banco di prova: la tappa

L'Orda gioca 36 tappe a moduli intere (600 s l'una, 30 passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro 45 m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).

**6 verdi, 6 rossi su 12.**

| | Id | Obiettivo | Misura | Livello | Valore | Atteso |
|---|---|---|---|---|---:|---|
| 🟢 | T1 | Le bande sono piccole: mai più di 6 uomini | uomini nella banda più grande | tutti | 6 (citta 77, livello 3) | al più 6 |
| 🔴 | T2 | Non carica più di una banda alla volta | uomini in carica insieme | tutti | 30 (verde 3, livello 3) | al più 6 |
| 🔴 | T3 | Al livello 1 il generale tiene il tetto: 2 predoni per uomo noto | predoni vicini al carro | 1 | 26 (deserto 3, livello 1) | al più 24 |
| 🔴 | T4 | Al livello 3 il tetto sale a 2,5 | predoni vicini al carro | 3 | 39 (verde 3, livello 3) | al più 30 |
| 🔴 | T5 | Nessun ammasso di bande ferme | tappe con un ammasso | tutti | 34 (su 36) | al più 0 |
| 🔴 | T6 | Anche al livello 1 il generale comanda: almeno 4 ordini in ogni tappa con contatto | ordini, la tappa che ne ha meno | 1 | 0 (citta 77, livello 1; senza ordini 1 tappe su 12) | almeno 4 |
| 🔴 | T7 | Chi è mandato a cacciare o rinforzare non resta fermo | secondi fermi in caccia o rinforzo | tutti | 68 (montagna 1955, livello 1) | al più 20 |
| 🟢 | T8 | Nessun «aggira» a bande sotto i 4 uomini | «aggira» a bande piccole | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T9 | Ogni banda di un campo o di un'ondata nasce con il suo specialista | bande di campo o d'ondata senza specialista | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T10 | Nessuna pattuglia resta bloccata sul suo giro | pattuglie bloccate sul giro | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T11 | Chi ripiega finisce a una struttura dell'Orda in piedi | ritirate finite a una struttura in piedi, la parte | tutti | 1,0 (328 su 329 ritirate) | almeno 0,9 |
| 🟢 | T12 | Dopo un attacco respinto il generale lascia respirare quello scontro | secondi senza attacchi dopo un attacco respinto, la pausa più corta | tutti | 42,2 (verde 1955, livello 3) | almeno 30 |

## Le tappe

| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro 35 m | In carica | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Senza specialista | Pattuglie bloccate | Attacchi respinti | Ritirate: finite, a una struttura | Pausa più corta s | Mai mosse | Vivi alla fine |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|
| verde | 3 | 1 | 13 | 57 | 6 | 21 (caccia 7, rinforza 10, ripiega 4) | 10 | 8 | 26 | 26 | 4, 17 | 316 | 0% | 0% | 0 | 0 | 0 | 0 | 8 | 21, 21 | 48 | 2 | 67 |
| verde | 1955 | 1 | 14 | 59 | 6 | 12 (caccia 7, rinforza 2, ripiega 3) | 7 | 9 | 26 | 29 | 4, 17 | 145 | 14% | 0% | 0 | 0 | 0 | 0 | 4 | 8, 7 | 48 | 1 | 62 |
| verde | 77 | 1 | 10 | 47 | 6 | 3 (caccia 3) | 7 | 5 | 20 | 8 | 3, 13 | 34 | 1% | 0% | 0 | 0 | 0 | 0 | 3 | 11, 11 | 384 | 3 | 54 |
| verde | 3 | 2 | 18 | 82 | 6 | 13 (caccia 8, rinforza 2, ripiega 3) | 12 | 6 | 24 | 18 | 3, 13 | 216 | 9% | 0% | 0 | 0 | 0 | 0 | 4 | 14, 14 | 45 | 5 | 92 |
| verde | 1955 | 2 | 22 | 100 | 6 | 13 (aggira 1, caccia 5, rinforza 2, ripiega 5) | 11 | 7 | 20 | 17 | 4, 21 | 551 | 6% | 0% | 0 | 0 | 0 | 0 | 5 | 11, 11 | 333 | 7 | 100 |
| verde | 77 | 2 | 18 | 88 | 6 | 4 (caccia 2, rinforza 2) | 17 | 6 | 11 | 12 | 4, 18 | 57 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 5, 5 | 45 | 10 | 106 |
| verde | 3 | 3 | 28 | 140 | 6 | 22 (aggira 3, caccia 12, rinforza 2, ripiega 5) | 6 | 10 | 39 | 30 | 3, 17 | 564 | 6% | 0% | 0 | 0 | 0 | 0 | 5 | 17, 17 | 42 | 12 | 156 |
| verde | 1955 | 3 | 30 | 149 | 6 | 25 (aggira 1, caccia 15, ripiega 9) | 7 | 8 | 28 | 23 | 5, 28 | 156 | 5% | 0% | 0 | 0 | 0 | 0 | 6 | 22, 22 | 42 | 13 | 150 |
| verde | 77 | 3 | 26 | 135 | 6 | 26 (aggira 1, blocca 2, caccia 7, rinforza 9, ripiega 7) | 7 | 6 | 18 | 20 | 4, 24 | 390 | 1% | 0% | 0 | 0 | 0 | 0 | 8 | 18, 18 | 54 | 11 | 116 |
| deserto | 3 | 1 | 10 | 44 | 6 | 2 (caccia 2) | 7 | 7 | 26 | 28 | 3, 13 | 75 | 7% | 0% | 0 | 0 | 0 | 0 | 1 | 8, 8 | 324 | 3 | 58 |
| deserto | 1955 | 1 | 11 | 47 | 6 | 6 (caccia 5, ripiega 1) | 7 | 7 | 22 | 20 | 2, 12 | 17 | 11% | 0% | 0 | 0 | 0 | 0 | 5 | 12, 12 | 120 | 1 | 55 |
| deserto | 77 | 1 | 10 | 47 | 6 | 3 (caccia 1, rinforza 2) | 12 | 7 | 19 | 21 | 3, 16 | 23 | 0% | 0% | 0 | 0 | 0 | 0 | 3 | 8, 8 | — | 2 | 56 |
| deserto | 3 | 2 | 17 | 79 | 6 | 11 (aggira 1, caccia 7, ripiega 3) | 14 | 6 | 17 | 18 | 3, 16 | 536 | 0% | 0% | 0 | 0 | 0 | 0 | 5 | 16, 16 | 54 | 5 | 79 |
| deserto | 1955 | 2 | 19 | 88 | 6 | 5 (caccia 2, rinforza 2, ripiega 1) | 20 | 7 | 36 | 24 | 3, 16 | 38 | 6% | 0% | 0 | 0 | 0 | 0 | 2 | 6, 6 | 54 | 10 | 120 |
| deserto | 77 | 2 | 16 | 77 | 6 | 0 | 86 | 6 | 21 | 20 | 3, 16 | 8 | 12% | 0% | 0 | 0 | 0 | 0 | 0 | 6, 6 | — | 8 | 102 |
| deserto | 3 | 3 | 24 | 123 | 6 | 15 (caccia 10, ripiega 5) | 8 | 8 | 26 | 17 | 3, 18 | 394 | 8% | 0% | 0 | 0 | 0 | 0 | 5 | 17, 17 | 54 | 10 | 112 |
| deserto | 1955 | 3 | 27 | 137 | 6 | 16 (caccia 10, rinforza 1, ripiega 5) | 7 | 10 | 25 | 15 | 4, 24 | 316 | 10% | 0% | 0 | 0 | 0 | 0 | 6 | 19, 19 | 42 | 14 | 133 |
| deserto | 77 | 3 | 27 | 134 | 6 | 0 | 7 | 10 | 36 | 20 | 3, 17 | 92 | 9% | 0% | 0 | 0 | 0 | 0 | 0 | 6, 6 | — | 10 | 157 |
| montagna | 3 | 1 | 10 | 44 | 6 | 3 (caccia 3) | 6 | 7 | 23 | 21 | 3, 14 | 42 | 23% | 0% | 0 | 0 | 0 | 0 | 2 | 5, 5 | 168 | 3 | 44 |
| montagna | 1955 | 1 | 11 | 47 | 6 | 5 (caccia 4, riserva 1) | 17 | 8 | 21 | 18 | 2, 10 | 49 | 22% | 7% | 68 | 0 | 0 | 0 | 3 | 10, 10 | 48 | 4 | 63 |
| montagna | 77 | 1 | 10 | 47 | 6 | 7 (caccia 3, rinforza 1, ripiega 1, riserva 1, tieni 1) | 7 | 7 | 13 | 8 | 3, 16 | 134 | 5% | 8% | 55 | 0 | 0 | 0 | 3 | 8, 8 | 48 | 0 | 62 |
| montagna | 3 | 2 | 17 | 79 | 6 | 0 | 75 | 10 | 29 | 26 | 3, 14 | 46 | 24% | 0% | 0 | 0 | 0 | 0 | 0 | 7, 7 | — | 7 | 109 |
| montagna | 1955 | 2 | 17 | 77 | 6 | 5 (rinforza 3, ripiega 2) | 20 | 3 | 11 | 12 | 4, 15 | 99 | 0% | 0% | 0 | 0 | 0 | 0 | 1 | 5, 5 | — | 10 | 116 |
| montagna | 77 | 2 | 18 | 88 | 6 | 14 (caccia 4, rinforza 7, ripiega 3) | 18 | 3 | 11 | 11 | 3, 18 | 553 | 0% | 0% | 0 | 0 | 0 | 0 | 4 | 11, 11 | 54 | 8 | 108 |
| montagna | 3 | 3 | 24 | 123 | 6 | 17 (aggira 1, caccia 3, rinforza 10, ripiega 3) | 24 | 10 | 24 | 22 | 4, 18 | 156 | 20% | 0% | 2 | 0 | 0 | 0 | 8 | 18, 18 | 54 | 6 | 111 |
| montagna | 1955 | 3 | 28 | 138 | 6 | 4 (aggira 2, rinforza 1, ripiega 1) | 5 | 5 | 14 | 11 | 5, 26 | 554 | 0% | 0% | 0 | 0 | 0 | 0 | 1 | 7, 7 | 290 | 15 | 149 |
| montagna | 77 | 3 | 26 | 133 | 6 | 12 (appoggia 1, caccia 6, rinforza 2, ripiega 3) | 7 | 7 | 20 | 15 | 3, 17 | 539 | 4% | 0% | 0 | 0 | 0 | 0 | 4 | 13, 13 | 48 | 9 | 132 |
| citta | 3 | 1 | 13 | 56 | 6 | 1 (caccia 1) | 67 | 3 | 11 | 11 | 3, 14 | 416 | 0% | 1% | 10 | 0 | 0 | 0 | 0 | 2, 2 | — | 7 | 82 |
| citta | 1955 | 1 | 14 | 59 | 6 | 2 (caccia 2) | 438 | 4 | 11 | 8 | 3, 14 | 105 | 5% | 0% | 0 | 0 | 0 | 0 | 0 | 1, 1 | — | 7 | 83 |
| citta | 77 | 1 | 13 | 59 | 6 | 0 | 434 | 3 | 12 | 11 | 3, 11 | 569 | 11% | 2% | 15 | 0 | 0 | 0 | 0 | 1, 1 | — | 6 | 89 |
| citta | 3 | 2 | 20 | 91 | 6 | 6 (aggira 1, caccia 4, pattuglia 1) | 19 | 5 | 23 | 16 | 3, 18 | 509 | 0% | 0% | 0 | 0 | 0 | 0 | 0 | 3, 3 | — | 11 | 111 |
| citta | 1955 | 2 | 22 | 100 | 6 | 4 (caccia 3, riserva 1) | 17 | 7 | 13 | 18 | 4, 19 | 234 | 0% | 0% | 0 | 0 | 0 | 0 | 0 | 1, 1 | — | 13 | 143 |
| citta | 77 | 2 | 21 | 100 | 6 | 2 (aggira 1, caccia 1) | 19 | 5 | 12 | 19 | 4, 19 | 532 | 6% | 0% | 0 | 0 | 0 | 0 | 0 | 2, 2 | — | 13 | 122 |
| citta | 3 | 3 | 27 | 135 | 6 | 6 (aggira 2, caccia 2, ripiega 2) | 20 | 4 | 13 | 13 | 4, 22 | 552 | 0% | 2% | 3 | 0 | 0 | 0 | 2 | 1, 1 | — | 16 | 161 |
| citta | 1955 | 3 | 30 | 149 | 6 | 8 (aggira 2, caccia 4, ripiega 2) | 20 | 8 | 22 | 25 | 3, 18 | 176 | 4% | 0% | 1 | 0 | 0 | 0 | 1 | 4, 4 | 368 | 17 | 179 |
| citta | 77 | 3 | 29 | 145 | 6 | 8 (aggira 2, caccia 3, rinforza 1, ripiega 2) | 20 | 5 | 16 | 17 | 4, 22 | 192 | 7% | 0% | 0 | 0 | 0 | 0 | 2 | 5, 5 | 386 | 16 | 159 |
