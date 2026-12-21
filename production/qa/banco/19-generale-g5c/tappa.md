# Banco di prova: la tappa

L'Orda gioca 36 tappe a moduli intere (600 s l'una, 30 passi al secondo) contro un giocatore che non può morire: il carro risale la strada, si ferma se una banda combatte entro 45 m, le squadre lo seguono. Misura come si muove l'Orda e che cosa ordina il generale, non chi vince (`design/ia-generale.md` §7).

**11 verdi, 4 rossi su 15.**

| | Id | Obiettivo | Misura | Livello | Valore | Atteso |
|---|---|---|---|---|---:|---|
| 🟢 | T1 | Le bande sono piccole: mai più di 6 uomini | uomini nella banda più grande | tutti | 6 (citta 77, livello 3) | al più 6 |
| 🟢 | T2 | Non carica più di una banda alla volta | uomini in carica insieme | tutti | 6 (citta 1955, livello 3) | al più 6 |
| 🔴 | T3 | Al livello 1 il generale tiene il tetto: 2 predoni per uomo noto | predoni vicini al carro | 1 | 33 (verde 3, livello 1) | al più 24 |
| 🟢 | T4 | Al livello 3 il tetto sale a 2,5 | predoni vicini al carro | 3 | 30 (deserto 77, livello 3) | al più 30 |
| 🔴 | T5 | Nessun ammasso di bande ferme | tappe con un ammasso | tutti | 35 (su 36) | al più 0 |
| 🔴 | T6 | Anche al livello 1 il generale comanda: almeno 4 ordini in ogni tappa con contatto | ordini, la tappa che ne ha meno | 1 | 0 (citta 3, livello 1; senza ordini 1 tappe su 12) | almeno 4 |
| 🔴 | T7 | Chi è mandato a cacciare o rinforzare non resta fermo | secondi fermi in caccia o rinforzo | tutti | 33 (citta 77, livello 3) | al più 20 |
| 🟢 | T8 | Nessun «aggira» a bande sotto i 4 uomini | «aggira» a bande piccole | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T9 | Ogni banda di un campo o di un'ondata nasce con il suo specialista | bande di campo o d'ondata senza specialista | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T10 | Nessuna pattuglia resta bloccata sul suo giro | pattuglie bloccate sul giro | tutti | 0 (su 36 tappe) | al più 0 |
| 🟢 | T11 | Chi ripiega finisce a una struttura dell'Orda in piedi | ritirate finite a una struttura in piedi, la parte | tutti | 1 (272 su 272 ritirate) | almeno 0,9 |
| 🟢 | T12 | Dopo un attacco respinto il generale lascia respirare quello scontro | secondi senza attacchi dopo un attacco respinto, la pausa più corta | tutti | 40,0 (deserto 3, livello 1) | almeno 30 |
| 🟢 | T13 | Il generale non manda a uno scontro più predoni del tetto del momento, con una banda di tolleranza | predoni mandati allo scontro oltre il tetto del momento e una banda | tutti | 0 (citta 77, livello 3) | al più 0 |
| 🟢 | T14 | Tra le bande della tappa carica una banda alla volta (le ondate dell'orologio a parte, fino al passo G4) | uomini delle bande della tappa in carica insieme | tutti | 6 (citta 1955, livello 3) | al più 6 |
| 🟢 | T15 | Le bande di ondata non si arrendono mai: respinte, tornano al bordo | bande di ondata che si arrendono | tutti | 0 (citta 77, livello 3) | al più 0 |

## Le tappe

| Aspetto | Seme | Liv. | Bande | Predoni | Banda più grande | Ordini | Primo scontro s | Bande in scontro | Entro 35 m | In carica | In carica, bande della tappa | Ammasso: bande, uomini | Ammasso s | Spettatrici | Mandate e ferme | Ferme al più s | Aggira a pochi | Senza specialista | Pattuglie bloccate | Attacchi respinti | Ritirate: finite, a una struttura | Pausa più corta s | Oltre il tetto | Rese: tappa, ondata | Ondate uscite dal bordo | Mai mosse | Vivi alla fine |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---|---:|---:|---:|
| verde | 3 | 1 | 13 | 57 | 6 | 16 (aggira 1, caccia 7, rinforza 2, ripiega 6) | 10 | 7 | 33 | 5 | 4 | 4, 17 | 231 | 0% | 0% | 0 | 0 | 0 | 0 | 6 | 12, 12 | 130 | 0 | 0, 0 | 0 | 3 | 76 |
| verde | 1955 | 1 | 14 | 59 | 6 | 13 (caccia 4, rinforza 4, ripiega 5) | 7 | 6 | 21 | 6 | 4 | 4, 17 | 92 | 13% | 0% | 0 | 0 | 0 | 0 | 6 | 9, 9 | 50 | 0 | 0, 0 | 0 | 1 | 66 |
| verde | 77 | 1 | 10 | 47 | 6 | 7 (caccia 6, rinforza 1) | 7 | 7 | 15 | 3 | 3 | 3, 17 | 31 | 0% | 0% | 0 | 0 | 0 | 0 | 3 | 7, 7 | 70 | 0 | 0, 0 | 0 | 3 | 62 |
| verde | 3 | 2 | 18 | 82 | 6 | 15 (aggira 1, caccia 7, rinforza 1, ripiega 6) | 12 | 7 | 20 | 5 | 4 | 3, 15 | 148 | 4% | 0% | 0 | 0 | 0 | 0 | 7 | 16, 16 | 40 | 0 | 0, 0 | 0 | 7 | 99 |
| verde | 1955 | 2 | 22 | 100 | 6 | 10 (caccia 4, rinforza 2, ripiega 4) | 11 | 9 | 26 | 5 | 5 | 4, 21 | 571 | 14% | 0% | 0 | 0 | 0 | 0 | 5 | 12, 12 | — | 0 | 1, 0 | 0 | 7 | 99 |
| verde | 77 | 2 | 18 | 88 | 6 | 16 (aggira 1, caccia 5, rinforza 7, ripiega 3) | 17 | 7 | 28 | 3 | 3 | 3, 17 | 93 | 0% | 0% | 1 | 0 | 0 | 0 | 3 | 8, 8 | 40 | 0 | 0, 0 | 0 | 10 | 119 |
| verde | 3 | 3 | 28 | 140 | 6 | 24 (aggira 2, caccia 10, rinforza 3, ripiega 9) | 6 | 5 | 20 | 5 | 5 | 3, 17 | 518 | 12% | 0% | 0 | 0 | 0 | 0 | 7 | 22, 22 | 42 | 0 | 0, 0 | 0 | 11 | 147 |
| verde | 1955 | 3 | 30 | 149 | 6 | 18 (aggira 1, caccia 10, rinforza 1, ripiega 6) | 7 | 9 | 30 | 6 | 5 | 5, 28 | 211 | 9% | 0% | 0 | 0 | 0 | 0 | 6 | 15, 15 | 54 | 0 | 0, 0 | 0 | 12 | 163 |
| verde | 77 | 3 | 26 | 135 | 6 | 13 (blocca 1, caccia 3, rinforza 5, ripiega 4) | 7 | 5 | 18 | 6 | 3 | 3, 17 | 472 | 20% | 0% | 0 | 0 | 0 | 0 | 6 | 13, 13 | — | 0 | 0, 0 | 0 | 12 | 129 |
| deserto | 3 | 1 | 10 | 44 | 6 | 7 (caccia 5, ripiega 2) | 7 | 8 | 15 | 6 | 3 | 3, 13 | 98 | 3% | 0% | 0 | 0 | 0 | 0 | 6 | 7, 7 | 40 | 0 | 0, 0 | 0 | 3 | 53 |
| deserto | 1955 | 1 | 11 | 47 | 6 | 4 (caccia 2, rinforza 1, ripiega 1) | 7 | 8 | 16 | 5 | 4 | 2, 11 | 32 | 22% | 6% | 11 | 0 | 0 | 0 | 2 | 5, 5 | 50 | 0 | 0, 0 | 0 | 2 | 65 |
| deserto | 77 | 1 | 10 | 47 | 6 | 9 (caccia 4, rinforza 1, ripiega 4) | 12 | 6 | 18 | 6 | 3 | 3, 16 | 48 | 0% | 0% | 0 | 0 | 0 | 0 | 4 | 5, 5 | 60 | 0 | 0, 0 | 0 | 2 | 61 |
| deserto | 3 | 2 | 17 | 79 | 6 | 15 (aggira 1, caccia 9, ripiega 5) | 14 | 8 | 23 | 6 | 6 | 3, 16 | 126 | 1% | 0% | 0 | 0 | 0 | 0 | 6 | 11, 11 | 40 | 0 | 0, 0 | 0 | 5 | 86 |
| deserto | 1955 | 2 | 19 | 88 | 6 | 4 (caccia 1, rinforza 2, ripiega 1) | 20 | 6 | 24 | 5 | 4 | 3, 16 | 86 | 8% | 0% | 0 | 0 | 0 | 0 | 4 | 8, 8 | 40 | 0 | 0, 0 | 0 | 11 | 110 |
| deserto | 77 | 2 | 16 | 77 | 6 | 3 (caccia 2, ripiega 1) | 86 | 5 | 13 | 5 | 2 | 3, 16 | 50 | 12% | 0% | 0 | 0 | 0 | 0 | 2 | 5, 5 | 48 | 0 | 0, 0 | 0 | 8 | 92 |
| deserto | 3 | 3 | 24 | 123 | 6 | 15 (aggira 2, caccia 7, ripiega 6) | 8 | 8 | 18 | 6 | 6 | 3, 18 | 164 | 14% | 0% | 0 | 0 | 0 | 0 | 6 | 14, 14 | 91 | 0 | 0, 0 | 0 | 11 | 121 |
| deserto | 1955 | 3 | 27 | 137 | 6 | 15 (caccia 7, rinforza 1, ripiega 7) | 7 | 8 | 22 | 5 | 5 | 4, 24 | 406 | 13% | 0% | 0 | 0 | 0 | 0 | 6 | 12, 12 | 72 | 0 | 0, 0 | 0 | 15 | 141 |
| deserto | 77 | 3 | 27 | 134 | 6 | 2 (caccia 1, ripiega 1) | 7 | 11 | 30 | 5 | 5 | 3, 17 | 145 | 9% | 0% | 0 | 0 | 0 | 0 | 1 | 5, 5 | — | 0 | 0, 0 | 0 | 10 | 157 |
| montagna | 3 | 1 | 10 | 44 | 6 | 4 (appoggia 1, caccia 1, riserva 1, tieni 1) | 6 | 4 | 10 | 1 | 1 | 3, 14 | 102 | 28% | 0% | 0 | 0 | 0 | 0 | 1 | 3, 3 | — | 0 | 0, 0 | 0 | 3 | 81 |
| montagna | 1955 | 1 | 11 | 47 | 6 | 1 (caccia 1) | 17 | 7 | 17 | 6 | 3 | 3, 15 | 51 | 17% | 10% | 22 | 0 | 0 | 0 | 1 | 4, 4 | — | 0 | 0, 0 | 0 | 3 | 80 |
| montagna | 77 | 1 | 10 | 47 | 6 | 9 (caccia 3, rinforza 1, ripiega 4, tieni 1) | 7 | 5 | 13 | 5 | 3 | 3, 16 | 184 | 12% | 5% | 24 | 0 | 0 | 0 | 4 | 8, 8 | 50 | 0 | 0, 0 | 0 | 0 | 66 |
| montagna | 3 | 2 | 17 | 79 | 6 | 0 | 75 | 6 | 15 | 4 | 4 | 4, 22 | 103 | 27% | 0% | 0 | 0 | 0 | 0 | 0 | 1, 1 | — | 0 | 0, 0 | 0 | 6 | 126 |
| montagna | 1955 | 2 | 17 | 77 | 6 | 18 (rinforza 13, ripiega 5) | 20 | 7 | 21 | 4 | 4 | 4, 22 | 208 | 0% | 0% | 1 | 0 | 0 | 0 | 5 | 6, 6 | — | 0 | 0, 0 | 0 | 11 | 115 |
| montagna | 77 | 2 | 18 | 88 | 6 | 11 (caccia 2, rinforza 6, ripiega 3) | 18 | 7 | 23 | 3 | 3 | 3, 17 | 553 | 1% | 0% | 1 | 0 | 0 | 0 | 6 | 9, 9 | 80 | 0 | 0, 0 | 0 | 8 | 119 |
| montagna | 3 | 3 | 24 | 123 | 6 | 27 (aggira 1, caccia 7, rinforza 9, ripiega 10) | 24 | 6 | 17 | 6 | 6 | 4, 18 | 112 | 22% | 0% | 0 | 0 | 0 | 0 | 11 | 17, 17 | 60 | 0 | 0, 0 | 0 | 7 | 127 |
| montagna | 1955 | 3 | 28 | 138 | 6 | 14 (aggira 2, caccia 3, rinforza 6, ripiega 3) | 5 | 7 | 20 | 5 | 5 | 4, 21 | 409 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 9, 9 | 48 | 0 | 0, 0 | 0 | 13 | 169 |
| montagna | 77 | 3 | 26 | 133 | 6 | 15 (aggira 1, caccia 7, rinforza 1, ripiega 6) | 7 | 5 | 21 | 4 | 4 | 4, 23 | 475 | 3% | 0% | 0 | 0 | 0 | 0 | 5 | 7, 7 | 48 | 0 | 0, 0 | 0 | 10 | 149 |
| citta | 3 | 1 | 13 | 56 | 6 | 0 | 67 | 3 | 9 | 5 | 0 | 3, 14 | 424 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 2, 2 | — | 0 | 0, 0 | 0 | 7 | 85 |
| citta | 1955 | 1 | 14 | 59 | 6 | 4 (caccia 2, ripiega 2) | 430 | 3 | 9 | 4 | 0 | 3, 14 | 108 | 5% | 0% | 0 | 0 | 0 | 0 | 2 | 2, 2 | 130 | 0 | 0, 0 | 0 | 7 | 89 |
| citta | 77 | 1 | 13 | 59 | 6 | 1 (caccia 1) | 433 | 1 | 5 | 0 | 0 | 3, 18 | 569 | 11% | 0% | 0 | 0 | 0 | 0 | 1 | 0, 0 | 60 | 0 | 0, 0 | 0 | 6 | 104 |
| citta | 3 | 2 | 20 | 91 | 6 | 8 (aggira 2, caccia 4, pattuglia 1, ripiega 1) | 19 | 5 | 14 | 5 | 5 | 3, 18 | 543 | 0% | 0% | 0 | 0 | 0 | 0 | 3 | 1, 1 | 40 | 0 | 0, 0 | 0 | 11 | 116 |
| citta | 1955 | 2 | 22 | 100 | 6 | 3 (rinforza 2, riserva 1) | 17 | 1 | 2 | 5 | 0 | 4, 17 | 239 | 3% | 2% | 9 | 0 | 0 | 0 | 0 | 1, 1 | — | 0 | 0, 0 | 0 | 13 | 144 |
| citta | 77 | 2 | 21 | 100 | 6 | 2 (aggira 1, ripiega 1) | 19 | 1 | 7 | 5 | 0 | 3, 18 | 555 | 6% | 0% | 0 | 0 | 0 | 0 | 2 | 4, 4 | 56 | 0 | 0, 0 | 0 | 13 | 133 |
| citta | 3 | 3 | 27 | 135 | 6 | 6 (aggira 2, caccia 1, ripiega 3) | 20 | 3 | 6 | 3 | 3 | 3, 17 | 565 | 0% | 0% | 0 | 0 | 0 | 0 | 2 | 0, 0 | 338 | 0 | 0, 0 | 0 | 16 | 174 |
| citta | 1955 | 3 | 30 | 149 | 6 | 25 (aggira 1, caccia 15, rinforza 1, ripiega 8) | 20 | 4 | 18 | 6 | 6 | 4, 23 | 310 | 2% | 3% | 20 | 0 | 0 | 0 | 5 | 6, 6 | 42 | 0 | 0, 0 | 0 | 15 | 171 |
| citta | 77 | 3 | 29 | 145 | 6 | 24 (aggira 1, caccia 12, rinforza 1, ripiega 10) | 20 | 5 | 23 | 5 | 0 | 4, 22 | 215 | 7% | 4% | 33 | 0 | 0 | 0 | 8 | 6, 6 | 42 | 0 | 0, 0 | 0 | 14 | 161 |
