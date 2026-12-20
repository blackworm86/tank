# Banco di prova: la tappa

L'Orda gioca 36 tappe a moduli intere (600 s l'una, 30 passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro 45 m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).

**0 verdi, 8 rossi su 8.**

| | Id | Obiettivo | Misura | Livello | Valore | Atteso |
|---|---|---|---|---|---:|---|
| 🔴 | T1 | Le bande sono piccole: mai più di 6 uomini | uomini nella banda più grande | tutti | 23 (citta 77, livello 3) | al più 6 |
| 🔴 | T2 | Non carica più di una banda alla volta | uomini in carica insieme | tutti | 37 (montagna 77, livello 3) | al più 6 |
| 🔴 | T3 | Al livello 1 il generale tiene il tetto: 2 predoni per uomo noto | predoni vicini al carro | 1 | 39 (verde 1955, livello 1) | al più 24 |
| 🔴 | T4 | Al livello 3 il tetto sale a 2,5 | predoni vicini al carro | 3 | 70 (verde 3, livello 3) | al più 30 |
| 🔴 | T5 | Nessun ammasso di bande ferme | tappe con un ammasso | tutti | 25 (su 36) | al più 0 |
| 🔴 | T6 | Anche al livello 1 il generale comanda: almeno 4 ordini in ogni tappa con contatto | ordini, la tappa che ne ha meno | 1 | 0 (verde 3, livello 1; senza ordini 10 tappe su 12) | almeno 4 |
| 🔴 | T7 | Chi è mandato a cacciare o rinforzare non resta fermo | secondi fermi in caccia o rinforzo | tutti | 491 (citta 3, livello 3) | al più 20 |
| 🔴 | T8 | Nessun «aggira» a bande sotto i 4 uomini | «aggira» a bande piccole | tutti | 6 (su 36 tappe) | al più 0 |

## Le tappe

| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro 35 m | In carica | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Mai mosse | Vivi alla fine |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| verde | 3 | 1 | 8 | 57 | 19 | 0 | 10 | 2 | 9 | 9 | 3, 15 | 525 | 0% | 0% | 0 | 0 | 2 | 93 |
| verde | 1955 | 1 | 8 | 59 | 18 | 2 (caccia 2) | 7 | 4 | 39 | 24 | 4, 40 | 186 | 0% | 45% | 436 | 0 | 1 | 71 |
| verde | 77 | 1 | 5 | 43 | 18 | 0 | 7 | 2 | 13 | 15 | 3, 23 | 44 | 0% | 28% | 81 | 0 | 1 | 51 |
| verde | 3 | 2 | 10 | 82 | 19 | 5 (caccia 2, rinforza 2, riserva 1) | 13 | 4 | 31 | 21 | 5, 54 | 564 | 0% | 22% | 361 | 0 | 2 | 74 |
| verde | 1955 | 2 | 12 | 92 | 19 | 4 (caccia 2, rinforza 1, riserva 1) | 12 | 3 | 16 | 20 | 6, 60 | 560 | 19% | 36% | 410 | 0 | 2 | 90 |
| verde | 77 | 2 | 9 | 80 | 18 | 1 (rinforza 1) | 17 | 3 | 26 | 15 | 2, 19 | 21 | 0% | 14% | 73 | 0 | 1 | 80 |
| verde | 3 | 3 | 17 | 142 | 23 | 8 (aggira 3, caccia 2, rinforza 3) | 6 | 9 | 70 | 14 | 5, 85 | 498 | 4% | 9% | 200 | 2 | 3 | 153 |
| verde | 1955 | 3 | 16 | 133 | 23 | 8 (aggira 5, caccia 1, rinforza 2) | 7 | 4 | 22 | 19 | 6, 77 | 224 | 8% | 47% | 427 | 1 | 2 | 119 |
| verde | 77 | 3 | 13 | 123 | 23 | 5 (caccia 2, rinforza 3) | 7 | 4 | 19 | 9 | 3, 29 | 94 | 1% | 7% | 56 | 0 | 3 | 130 |
| deserto | 3 | 1 | 5 | 44 | 19 | 1 (caccia 1) | 18 | 2 | 12 | 19 | 3, 22 | 501 | 0% | 0% | 0 | 0 | 1 | 66 |
| deserto | 1955 | 1 | 5 | 47 | 18 | 0 | 99 | 2 | 23 | 28 | 3, 19 | 52 | 34% | 32% | 93 | 0 | 1 | 64 |
| deserto | 77 | 1 | 5 | 43 | 18 | 0 | 529 | 2 | 12 | 10 | 1, 18 | 0 | 18% | 0% | 0 | 0 | 0 | 78 |
| deserto | 3 | 2 | 9 | 79 | 19 | 3 (caccia 2, rinforza 1) | 14 | 3 | 33 | 22 | 3, 50 | 538 | 0% | 0% | 0 | 0 | 1 | 102 |
| deserto | 1955 | 2 | 9 | 80 | 19 | 1 (rinforza 1) | 20 | 4 | 25 | 14 | 2, 37 | 32 | 11% | 9% | 88 | 0 | 1 | 90 |
| deserto | 77 | 2 | 7 | 69 | 18 | 0 | 529 | 3 | 13 | 21 | 2, 20 | 350 | 9% | 0% | 0 | 0 | 0 | 104 |
| deserto | 3 | 3 | 13 | 125 | 23 | 14 (aggira 2, caccia 2, pattuglia 3, rinforza 3, ripiega 4) | 8 | 4 | 35 | 11 | 6, 45 | 582 | 0% | 0% | 1 | 1 | 1 | 92 |
| deserto | 1955 | 3 | 13 | 121 | 23 | 6 (aggira 1, caccia 2, rinforza 3) | 22 | 7 | 32 | 21 | 4, 32 | 488 | 14% | 36% | 433 | 1 | 1 | 122 |
| deserto | 77 | 3 | 14 | 122 | 23 | 4 (aggira 1, caccia 2, rinforza 1) | 6 | 5 | 63 | 13 | 4, 61 | 492 | 16% | 0% | 0 | 0 | 1 | 138 |
| montagna | 3 | 1 | 5 | 44 | 19 | 0 | 82 | 2 | 25 | 32 | 3, 24 | 79 | 51% | 47% | 107 | 0 | 2 | 70 |
| montagna | 1955 | 1 | 5 | 47 | 18 | 0 | 18 | 3 | 17 | 24 | 1, 18 | 0 | 1% | 0% | 0 | 0 | 1 | 66 |
| montagna | 77 | 1 | 5 | 43 | 18 | 0 | 47 | 2 | 12 | 15 | 2, 14 | 18 | 12% | 0% | 0 | 0 | 1 | 86 |
| montagna | 3 | 2 | 9 | 79 | 19 | 0 | 82 | 2 | 14 | 30 | 2, 22 | 541 | 30% | 0% | 0 | 0 | 2 | 101 |
| montagna | 1955 | 2 | 7 | 69 | 19 | 1 (rinforza 1) | 19 | 4 | 28 | 23 | 2, 22 | 32 | 0% | 4% | 19 | 0 | 1 | 67 |
| montagna | 77 | 2 | 9 | 80 | 18 | 3 (caccia 1, rinforza 1, riserva 1) | 18 | 2 | 12 | 15 | 4, 29 | 576 | 9% | 6% | 41 | 0 | 0 | 85 |
| montagna | 3 | 3 | 13 | 125 | 23 | 3 (aggira 1, caccia 2) | 61 | 6 | 22 | 13 | 4, 49 | 227 | 34% | 14% | 71 | 1 | 2 | 100 |
| montagna | 1955 | 3 | 14 | 122 | 23 | 6 (aggira 1, caccia 2, rinforza 3) | 5 | 5 | 49 | 13 | 4, 56 | 53 | 0% | 1% | 24 | 0 | 1 | 92 |
| montagna | 77 | 3 | 13 | 121 | 23 | 5 (aggira 2, caccia 1, rinforza 2) | 19 | 10 | 49 | 37 | 3, 58 | 540 | 0% | 0% | 1 | 0 | 1 | 119 |
| citta | 3 | 1 | 8 | 56 | 19 | 0 | 9 | 2 | 10 | 24 | 3, 26 | 4 | 5% | 0% | 0 | 0 | 3 | 86 |
| citta | 1955 | 1 | 8 | 59 | 18 | 0 | 8 | 2 | 8 | 20 | 2, 25 | 577 | 8% | 0% | 0 | 0 | 3 | 101 |
| citta | 77 | 1 | 8 | 55 | 18 | 0 | 438 | 1 | 12 | 12 | 2, 23 | 31 | 27% | 24% | 86 | 0 | 2 | 83 |
| citta | 3 | 2 | 12 | 91 | 19 | 0 | 20 | 1 | 11 | 7 | 3, 28 | 586 | 1% | 0% | 0 | 0 | 6 | 125 |
| citta | 1955 | 2 | 12 | 92 | 19 | 0 | 16 | 2 | 7 | 17 | 3, 25 | 537 | 0% | 0% | 0 | 0 | 2 | 133 |
| citta | 77 | 2 | 12 | 92 | 18 | 0 | 19 | 1 | 12 | 12 | 3, 26 | 579 | 11% | 0% | 0 | 0 | 2 | 124 |
| citta | 3 | 3 | 16 | 137 | 23 | 6 (aggira 1, caccia 1, rinforza 2, riserva 2) | 9 | 2 | 16 | 13 | 2, 27 | 586 | 5% | 42% | 491 | 0 | 6 | 160 |
| citta | 1955 | 3 | 16 | 133 | 23 | 5 (aggira 1, rinforza 3, riserva 1) | 7 | 4 | 15 | 27 | 4, 38 | 584 | 12% | 25% | 409 | 0 | 4 | 160 |
| citta | 77 | 3 | 16 | 133 | 23 | 5 (rinforza 4, riserva 1) | 19 | 4 | 26 | 26 | 3, 28 | 120 | 7% | 0% | 2 | 0 | 3 | 165 |
