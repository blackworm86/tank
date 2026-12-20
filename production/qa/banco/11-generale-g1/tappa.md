# Banco di prova: la tappa

L'Orda gioca 36 tappe a moduli intere (600 s l'una, 30 passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro 45 m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).

**3 verdi, 7 rossi su 10.**

| | Id | Obiettivo | Misura | Livello | Valore | Atteso |
|---|---|---|---|---|---:|---|
| 🟢 | T1 | Le bande sono piccole: mai più di 6 uomini | uomini nella banda più grande | tutti | 6 (citta 77, livello 3) | al più 6 |
| 🔴 | T2 | Non carica più di una banda alla volta | uomini in carica insieme | tutti | 29 (verde 3, livello 3) | al più 6 |
| 🔴 | T3 | Al livello 1 il generale tiene il tetto: 2 predoni per uomo noto | predoni vicini al carro | 1 | 34 (verde 1955, livello 1) | al più 24 |
| 🔴 | T4 | Al livello 3 il tetto sale a 2,5 | predoni vicini al carro | 3 | 47 (verde 3, livello 3) | al più 30 |
| 🔴 | T5 | Nessun ammasso di bande ferme | tappe con un ammasso | tutti | 33 (su 36) | al più 0 |
| 🔴 | T6 | Anche al livello 1 il generale comanda: almeno 4 ordini in ogni tappa con contatto | ordini, la tappa che ne ha meno | 1 | 0 (verde 1955, livello 1; senza ordini 11 tappe su 12) | almeno 4 |
| 🔴 | T7 | Chi è mandato a cacciare o rinforzare non resta fermo | secondi fermi in caccia o rinforzo | tutti | 511 (citta 3, livello 3) | al più 20 |
| 🔴 | T8 | Nessun «aggira» a bande sotto i 4 uomini | «aggira» a bande piccole | tutti | 9 (su 36 tappe) | al più 0 |
| 🟢 | T9 | Ogni banda di un campo o di un'ondata nasce con il suo specialista | bande di campo o d'ondata senza specialista | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T10 | Nessuna pattuglia resta bloccata sul suo giro | pattuglie bloccate sul giro | tutti | 0 (su 36 tappe) | al più 0 |

## Le tappe

| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro 35 m | In carica | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Senza specialista | Pattuglie bloccate | Mai mosse | Vivi alla fine |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| verde | 3 | 1 | 13 | 57 | 6 | 3 (caccia 2, pattuglia 1) | 10 | 6 | 22 | 16 | 4, 17 | 501 | 0% | 36% | 382 | 0 | 0 | 0 | 3 | 73 |
| verde | 1955 | 1 | 14 | 59 | 6 | 0 | 7 | 7 | 34 | 22 | 4, 18 | 154 | 0% | 19% | 80 | 0 | 0 | 0 | 1 | 55 |
| verde | 77 | 1 | 10 | 47 | 6 | 0 | 7 | 5 | 16 | 16 | 5, 21 | 81 | 9% | 27% | 93 | 0 | 0 | 0 | 3 | 66 |
| verde | 3 | 2 | 18 | 82 | 6 | 4 (caccia 2, rinforza 1, riserva 1) | 12 | 5 | 24 | 18 | 4, 17 | 283 | 0% | 16% | 81 | 0 | 0 | 0 | 7 | 85 |
| verde | 1955 | 2 | 22 | 100 | 6 | 3 (caccia 1, rinforza 2) | 11 | 6 | 15 | 18 | 6, 29 | 586 | 20% | 44% | 417 | 0 | 0 | 0 | 8 | 95 |
| verde | 77 | 2 | 18 | 88 | 6 | 2 (rinforza 1, riserva 1) | 17 | 6 | 20 | 17 | 3, 14 | 514 | 13% | 50% | 467 | 0 | 0 | 0 | 5 | 99 |
| verde | 3 | 3 | 28 | 140 | 6 | 10 (aggira 1, caccia 2, rinforza 5, riserva 2) | 6 | 10 | 47 | 29 | 4, 23 | 563 | 2% | 15% | 103 | 1 | 0 | 0 | 13 | 144 |
| verde | 1955 | 3 | 30 | 149 | 6 | 6 (aggira 2, caccia 1, rinforza 3) | 7 | 4 | 10 | 12 | 5, 24 | 571 | 0% | 7% | 107 | 2 | 0 | 0 | 17 | 138 |
| verde | 77 | 3 | 26 | 135 | 6 | 8 (aggira 3, pattuglia 1, rinforza 2, riserva 2) | 7 | 5 | 16 | 16 | 4, 22 | 491 | 12% | 54% | 399 | 3 | 0 | 0 | 13 | 134 |
| deserto | 3 | 1 | 10 | 44 | 6 | 0 | 26 | 6 | 15 | 23 | 4, 15 | 540 | 0% | 18% | 89 | 0 | 0 | 0 | 2 | 71 |
| deserto | 1955 | 1 | 11 | 47 | 6 | 0 | 23 | 4 | 11 | 14 | 4, 17 | 83 | 14% | 34% | 116 | 0 | 0 | 0 | 3 | 73 |
| deserto | 77 | 1 | 10 | 47 | 6 | 0 | 151 | 4 | 13 | 16 | 3, 14 | 15 | 0% | 9% | 45 | 0 | 0 | 0 | 2 | 74 |
| deserto | 3 | 2 | 17 | 79 | 6 | 0 | 14 | 6 | 20 | 16 | 4, 19 | 535 | 24% | 16% | 58 | 0 | 0 | 0 | 6 | 85 |
| deserto | 1955 | 2 | 19 | 88 | 6 | 1 (rinforza 1) | 20 | 4 | 16 | 17 | 4, 15 | 569 | 10% | 33% | 96 | 0 | 0 | 0 | 10 | 107 |
| deserto | 77 | 2 | 16 | 77 | 6 | 0 | 86 | 5 | 19 | 23 | 2, 10 | 42 | 0% | 21% | 82 | 0 | 0 | 0 | 7 | 99 |
| deserto | 3 | 3 | 24 | 123 | 6 | 4 (aggira 1, caccia 1, rinforza 1, riserva 1) | 8 | 8 | 17 | 13 | 5, 18 | 586 | 0% | 43% | 124 | 1 | 0 | 0 | 10 | 115 |
| deserto | 1955 | 3 | 27 | 137 | 6 | 4 (aggira 2, rinforza 2) | 22 | 5 | 11 | 14 | 6, 22 | 550 | 13% | 50% | 314 | 0 | 0 | 0 | 15 | 145 |
| deserto | 77 | 3 | 27 | 134 | 6 | 2 (aggira 1, caccia 1) | 7 | 9 | 29 | 14 | 4, 21 | 557 | 0% | 27% | 96 | 0 | 0 | 0 | 10 | 140 |
| montagna | 3 | 1 | 10 | 44 | 6 | 0 | 83 | 4 | 14 | 13 | 2, 4 | 403 | 39% | 10% | 67 | 0 | 0 | 0 | 4 | 74 |
| montagna | 1955 | 1 | 11 | 47 | 6 | 0 | 22 | 4 | 13 | 9 | 2, 11 | 512 | 0% | 0% | 0 | 0 | 0 | 0 | 6 | 75 |
| montagna | 77 | 1 | 10 | 47 | 6 | 0 | 35 | 5 | 16 | 23 | 3, 14 | 52 | 4% | 0% | 0 | 0 | 0 | 0 | 0 | 79 |
| montagna | 3 | 2 | 17 | 79 | 6 | 1 (rinforza 1) | 29 | 5 | 16 | 13 | 3, 13 | 55 | 32% | 30% | 91 | 0 | 0 | 0 | 6 | 108 |
| montagna | 1955 | 2 | 17 | 77 | 6 | 1 (rinforza 1) | 20 | 3 | 10 | 12 | 3, 17 | 72 | 0% | 0% | 1 | 0 | 0 | 0 | 11 | 118 |
| montagna | 77 | 2 | 18 | 88 | 6 | 1 (rinforza 1) | 18 | 4 | 12 | 13 | 5, 23 | 562 | 10% | 37% | 476 | 0 | 0 | 0 | 9 | 117 |
| montagna | 3 | 3 | 24 | 123 | 6 | 2 (caccia 1, rinforza 1) | 22 | 6 | 21 | 14 | 4, 13 | 153 | 22% | 50% | 430 | 0 | 0 | 0 | 10 | 138 |
| montagna | 1955 | 3 | 28 | 138 | 6 | 4 (aggira 1, rinforza 3) | 5 | 6 | 17 | 15 | 6, 31 | 583 | 0% | 0% | 0 | 0 | 0 | 0 | 15 | 166 |
| montagna | 77 | 3 | 26 | 133 | 6 | 6 (aggira 3, caccia 1, pattuglia 1, rinforza 1) | 19 | 6 | 18 | 11 | 5, 21 | 584 | 2% | 19% | 100 | 1 | 0 | 0 | 10 | 129 |
| citta | 3 | 1 | 13 | 56 | 6 | 0 | 9 | 3 | 10 | 10 | 3, 14 | 83 | 3% | 12% | 61 | 0 | 0 | 0 | 7 | 84 |
| citta | 1955 | 1 | 14 | 59 | 6 | 0 | 8 | 4 | 10 | 17 | 4, 19 | 180 | 4% | 0% | 0 | 0 | 0 | 0 | 7 | 104 |
| citta | 77 | 1 | 13 | 59 | 6 | 0 | 434 | 4 | 9 | 10 | 3, 12 | 110 | 13% | 8% | 34 | 0 | 0 | 0 | 7 | 91 |
| citta | 3 | 2 | 20 | 91 | 6 | 1 (caccia 1) | 19 | 3 | 16 | 11 | 4, 21 | 547 | 9% | 21% | 115 | 0 | 0 | 0 | 11 | 123 |
| citta | 1955 | 2 | 22 | 100 | 6 | 1 (caccia 1) | 17 | 6 | 22 | 23 | 3, 17 | 567 | 2% | 8% | 35 | 0 | 0 | 0 | 13 | 115 |
| citta | 77 | 2 | 21 | 100 | 6 | 2 (caccia 2) | 19 | 6 | 16 | 20 | 3, 16 | 560 | 10% | 14% | 29 | 0 | 0 | 0 | 12 | 120 |
| citta | 3 | 3 | 27 | 135 | 6 | 5 (aggira 1, caccia 2, rinforza 2) | 8 | 8 | 20 | 19 | 5, 19 | 562 | 2% | 23% | 511 | 0 | 0 | 0 | 15 | 147 |
| citta | 1955 | 3 | 30 | 149 | 6 | 10 (aggira 3, caccia 1, pattuglia 1, rinforza 3, riserva 2) | 8 | 5 | 15 | 17 | 4, 22 | 562 | 1% | 6% | 57 | 1 | 0 | 0 | 17 | 178 |
| citta | 77 | 3 | 29 | 145 | 6 | 3 (aggira 1, caccia 1, rinforza 1) | 20 | 6 | 18 | 17 | 4, 18 | 438 | 7% | 6% | 29 | 0 | 0 | 0 | 16 | 161 |
