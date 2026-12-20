# Banco di prova: la tappa

L'Orda gioca 36 tappe a moduli intere (600 s l'una, 30 passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro 45 m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).

**4 verdi, 6 rossi su 10.**

| | Id | Obiettivo | Misura | Livello | Valore | Atteso |
|---|---|---|---|---|---:|---|
| 🟢 | T1 | Le bande sono piccole: mai più di 6 uomini | uomini nella banda più grande | tutti | 6 (citta 77, livello 3) | al più 6 |
| 🔴 | T2 | Non carica più di una banda alla volta | uomini in carica insieme | tutti | 30 (montagna 3, livello 2) | al più 6 |
| 🔴 | T3 | Al livello 1 il generale tiene il tetto: 2 predoni per uomo noto | predoni vicini al carro | 1 | 25 (deserto 3, livello 1) | al più 24 |
| 🔴 | T4 | Al livello 3 il tetto sale a 2,5 | predoni vicini al carro | 3 | 34 (deserto 77, livello 3) | al più 30 |
| 🔴 | T5 | Nessun ammasso di bande ferme | tappe con un ammasso | tutti | 34 (su 36) | al più 0 |
| 🔴 | T6 | Anche al livello 1 il generale comanda: almeno 4 ordini in ogni tappa con contatto | ordini, la tappa che ne ha meno | 1 | 0 (montagna 3, livello 1; senza ordini 4 tappe su 12) | almeno 4 |
| 🔴 | T7 | Chi è mandato a cacciare o rinforzare non resta fermo | secondi fermi in caccia o rinforzo | tutti | 428 (verde 1955, livello 3) | al più 20 |
| 🟢 | T8 | Nessun «aggira» a bande sotto i 4 uomini | «aggira» a bande piccole | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T9 | Ogni banda di un campo o di un'ondata nasce con il suo specialista | bande di campo o d'ondata senza specialista | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T10 | Nessuna pattuglia resta bloccata sul suo giro | pattuglie bloccate sul giro | tutti | 0 (su 36 tappe) | al più 0 |

## Le tappe

| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro 35 m | In carica | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Senza specialista | Pattuglie bloccate | Mai mosse | Vivi alla fine |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| verde | 3 | 1 | 13 | 57 | 6 | 4 (caccia 2, rinforza 1, riserva 1) | 10 | 4 | 18 | 6 | 4, 17 | 542 | 2% | 24% | 133 | 0 | 0 | 0 | 5 | 85 |
| verde | 1955 | 1 | 14 | 59 | 6 | 5 (caccia 4, rinforza 1) | 7 | 5 | 20 | 18 | 4, 17 | 431 | 23% | 20% | 106 | 0 | 0 | 0 | 2 | 71 |
| verde | 77 | 1 | 10 | 47 | 6 | 7 (blocca 1, caccia 2, rinforza 3, riserva 1) | 7 | 5 | 14 | 9 | 3, 15 | 69 | 7% | 25% | 316 | 0 | 0 | 0 | 1 | 55 |
| verde | 3 | 2 | 18 | 82 | 6 | 8 (aggira 1, caccia 3, pattuglia 2, rinforza 2) | 12 | 9 | 31 | 29 | 3, 14 | 188 | 5% | 15% | 130 | 0 | 0 | 0 | 7 | 101 |
| verde | 1955 | 2 | 22 | 100 | 6 | 8 (aggira 1, appoggia 1, caccia 4, rinforza 2) | 11 | 4 | 17 | 17 | 4, 21 | 554 | 10% | 22% | 114 | 0 | 0 | 0 | 7 | 100 |
| verde | 77 | 2 | 18 | 88 | 6 | 17 (appoggia 2, blocca 1, caccia 1, rinforza 8, ripiega 5) | 17 | 7 | 26 | 21 | 3, 14 | 75 | 7% | 37% | 259 | 0 | 0 | 0 | 2 | 68 |
| verde | 3 | 3 | 28 | 140 | 6 | 11 (aggira 2, caccia 6, rinforza 3) | 6 | 4 | 16 | 10 | 3, 18 | 421 | 1% | 5% | 72 | 0 | 0 | 0 | 12 | 127 |
| verde | 1955 | 3 | 30 | 149 | 6 | 6 (caccia 5, rinforza 1) | 7 | 7 | 26 | 29 | 5, 23 | 560 | 3% | 40% | 428 | 0 | 0 | 0 | 14 | 146 |
| verde | 77 | 3 | 26 | 135 | 6 | 10 (aggira 1, blocca 2, caccia 2, proteggi 1, rinforza 4) | 7 | 5 | 13 | 12 | 4, 22 | 139 | 0% | 4% | 95 | 0 | 0 | 0 | 11 | 137 |
| deserto | 3 | 1 | 10 | 44 | 6 | 1 (caccia 1) | 7 | 7 | 25 | 28 | 3, 13 | 211 | 0% | 36% | 107 | 0 | 0 | 0 | 3 | 66 |
| deserto | 1955 | 1 | 11 | 47 | 6 | 2 (caccia 1, rinforza 1) | 7 | 5 | 16 | 17 | 3, 9 | 250 | 1% | 24% | 87 | 0 | 0 | 0 | 3 | 54 |
| deserto | 77 | 1 | 10 | 47 | 6 | 1 (caccia 1) | 12 | 5 | 14 | 14 | 3, 16 | 102 | 1% | 14% | 70 | 0 | 0 | 0 | 2 | 54 |
| deserto | 3 | 2 | 17 | 79 | 6 | 3 (aggira 1, caccia 1, rinforza 1) | 14 | 6 | 22 | 20 | 4, 16 | 530 | 0% | 40% | 116 | 0 | 0 | 0 | 6 | 90 |
| deserto | 1955 | 2 | 19 | 88 | 6 | 3 (rinforza 2, riserva 1) | 20 | 4 | 15 | 15 | 3, 16 | 552 | 10% | 42% | 99 | 0 | 0 | 0 | 10 | 103 |
| deserto | 77 | 2 | 16 | 77 | 6 | 1 (aggira 1) | 86 | 5 | 17 | 16 | 3, 16 | 62 | 9% | 21% | 84 | 0 | 0 | 0 | 8 | 107 |
| deserto | 3 | 3 | 24 | 123 | 6 | 9 (aggira 1, caccia 2, rinforza 6) | 8 | 7 | 21 | 13 | 5, 21 | 348 | 3% | 45% | 315 | 0 | 0 | 0 | 10 | 112 |
| deserto | 1955 | 3 | 27 | 137 | 6 | 4 (caccia 2, rinforza 2) | 7 | 6 | 20 | 16 | 3, 18 | 579 | 11% | 15% | 102 | 0 | 0 | 0 | 14 | 140 |
| deserto | 77 | 3 | 27 | 134 | 6 | 1 (appoggia 1) | 7 | 10 | 34 | 23 | 4, 18 | 531 | 3% | 24% | 101 | 0 | 0 | 0 | 10 | 151 |
| montagna | 3 | 1 | 10 | 44 | 6 | 0 | 6 | 7 | 20 | 18 | 4, 19 | 168 | 36% | 56% | 129 | 0 | 0 | 0 | 5 | 68 |
| montagna | 1955 | 1 | 11 | 47 | 6 | 3 (caccia 2, riserva 1) | 17 | 6 | 18 | 17 | 2, 10 | 51 | 11% | 12% | 79 | 0 | 0 | 0 | 3 | 68 |
| montagna | 77 | 1 | 10 | 47 | 6 | 3 (caccia 2, pattuglia 1) | 7 | 6 | 17 | 16 | 3, 16 | 163 | 3% | 6% | 66 | 0 | 0 | 0 | 0 | 71 |
| montagna | 3 | 2 | 17 | 79 | 6 | 0 | 75 | 8 | 27 | 30 | 4, 17 | 112 | 21% | 46% | 118 | 0 | 0 | 0 | 7 | 113 |
| montagna | 1955 | 2 | 17 | 77 | 6 | 4 (rinforza 3, riserva 1) | 20 | 3 | 10 | 12 | 3, 17 | 104 | 0% | 0% | 0 | 0 | 0 | 0 | 9 | 113 |
| montagna | 77 | 2 | 18 | 88 | 6 | 4 (caccia 1, rinforza 3) | 18 | 4 | 12 | 8 | 3, 18 | 553 | 6% | 8% | 48 | 0 | 0 | 0 | 8 | 110 |
| montagna | 3 | 3 | 24 | 123 | 6 | 10 (aggira 2, caccia 2, rinforza 6) | 24 | 8 | 25 | 18 | 4, 18 | 157 | 24% | 29% | 192 | 0 | 0 | 0 | 8 | 121 |
| montagna | 1955 | 3 | 28 | 138 | 6 | 1 (aggira 1) | 5 | 3 | 11 | 8 | 4, 23 | 582 | 0% | 0% | 0 | 0 | 0 | 0 | 15 | 172 |
| montagna | 77 | 3 | 26 | 133 | 6 | 7 (aggira 1, caccia 3, rinforza 3) | 7 | 7 | 17 | 11 | 5, 18 | 541 | 3% | 28% | 84 | 0 | 0 | 0 | 9 | 131 |
| citta | 3 | 1 | 13 | 56 | 6 | 0 | 67 | 4 | 10 | 11 | 3, 14 | 430 | 4% | 12% | 60 | 0 | 0 | 0 | 7 | 86 |
| citta | 1955 | 1 | 14 | 59 | 6 | 0 | 438 | 4 | 12 | 10 | 3, 14 | 115 | 5% | 2% | 15 | 0 | 0 | 0 | 7 | 88 |
| citta | 77 | 1 | 13 | 59 | 6 | 0 | 434 | 4 | 9 | 10 | 2, 10 | 569 | 10% | 2% | 14 | 0 | 0 | 0 | 6 | 92 |
| citta | 3 | 2 | 20 | 91 | 6 | 4 (caccia 3, pattuglia 1) | 19 | 4 | 11 | 15 | 3, 18 | 575 | 9% | 18% | 113 | 0 | 0 | 0 | 11 | 108 |
| citta | 1955 | 2 | 22 | 100 | 6 | 6 (caccia 2, rinforza 2, riserva 2) | 17 | 5 | 12 | 21 | 4, 19 | 273 | 3% | 0% | 0 | 0 | 0 | 0 | 13 | 140 |
| citta | 77 | 2 | 21 | 100 | 6 | 1 (caccia 1) | 19 | 5 | 13 | 18 | 3, 18 | 555 | 10% | 15% | 35 | 0 | 0 | 0 | 13 | 118 |
| citta | 3 | 3 | 27 | 135 | 6 | 7 (aggira 2, caccia 5) | 20 | 8 | 23 | 18 | 4, 22 | 246 | 0% | 0% | 1 | 0 | 0 | 0 | 15 | 158 |
| citta | 1955 | 3 | 30 | 149 | 6 | 6 (aggira 1, caccia 5) | 20 | 5 | 14 | 24 | 3, 18 | 565 | 0% | 1% | 3 | 0 | 0 | 0 | 17 | 168 |
| citta | 77 | 3 | 29 | 145 | 6 | 3 (caccia 2, rinforza 1) | 20 | 4 | 12 | 8 | 5, 24 | 343 | 5% | 11% | 63 | 0 | 0 | 0 | 16 | 169 |
