# Banco di prova: la corsa simulata

100 corse di 8 settori, carro «light», prima squadra rifle + mg + scout; 440 s in ogni settore, 100% delle tende assaltate. Ogni tenda, imboscata e ondata è uno scontro del banco contro tutti i nostri uomini e il carro (`src/bench/run.rs`). Non giocati: mappa, percorso, mezzi dell'Orda, pattuglie, comandante, mestieri dei nostri, migliorie del carro.

| Settore | Entrate | Passato | Predoni incontrati | Nostri all'ingresso | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 100 | 100% | 36.0 | 3.0 | 3.0 | 0% |
| 2 | 100 | 100% | 38.9 | 4.0 | 4.0 | 0% |
| 3 | 100 | 100% | 42.3 | 7.1 | 7.0 | 2% |
| 4 | 100 | 100% | 75.6 | 7.9 | 6.2 | 6% |
| 5 | 100 | 100% | 75.7 | 9.6 | 5.3 | 8% |
| 6 | 100 | 100% | 75.2 | 7.9 | 7.2 | 6% |
| 7 | 100 | 87% | 107.2 | 8.9 | 6.0 | 23% |
| 8 | 87 | 22% | 78.0 | 6.7 | 9.9 | 37% |

Corse finite: 19%. Qui il cannoniere manda tutta la rastrelliera sui gruppi più fitti che vede, ogni colpo dove fa di più: il meglio che un giocatore possa fare.

Dove si perde (medie sulle corse entrate): nostri caduti e carro perso, per tende / imboscate / ondate.

| Settore | Tende assaltate | Caduti alle tende | alle imboscate | alle ondate | Carro alle tende | alle imboscate | alle ondate |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.0 di 2.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% |
| 2 | 1.3 di 2.3 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% |
| 3 | 2.0 di 2.3 | 0.1 | 0.0 | 0.0 | 0% | 0% | 2% |
| 4 | 2.0 di 3.2 | 1.7 | 0.0 | 0.0 | 0% | 0% | 5% |
| 5 | 1.2 di 3.1 | 4.2 | 0.0 | 0.0 | 0% | 1% | 6% |
| 6 | 0.9 di 3.2 | 0.7 | 0.0 | 0.0 | 0% | 1% | 3% |
| 7 | 0.8 di 3.8 | 3.4 | 0.0 | 0.2 | 1% | 18% | 11% |
| 8 | 0.0 di 0.0 | 0.0 | 0.0 | 3.9 | 0% | 0% | 77% |

Esperienza degli uomini della prima squadra ancora vivi all'uscita (soglie dei gradi: 25 / 55 / 110).

| Settore | Uomini | Esperienza: quarto basso | mediana | quarto alto |
|---:|---:|---:|---:|---:|
| 1 | 300 | 23 | 23 | 23 |
| 2 | 300 | 46 | 46 | 54 |
| 3 | 294 | 77 | 77 | 85 |
| 4 | 235 | 108 | 110 | 117 |
| 5 | 131 | 131 | 139 | 146 |
| 6 | 120 | 154 | 164 | 174 |
| 7 | 66 | 165 | 173 | 185 |
| 8 | 32 | 188 | 195 | 208 |

## Col cannone muto sui fanti (solo coassiale)

| Settore | Entrate | Passato | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|
| 1 | 100 | 100% | 3.0 | 10% |
| 2 | 100 | 100% | 3.8 | 17% |
| 3 | 100 | 98% | 3.8 | 39% |
| 4 | 98 | 77% | 3.9 | 45% |
| 5 | 75 | 85% | 3.5 | 53% |
| 6 | 64 | 67% | 3.2 | 58% |
| 7 | 43 | 51% | 2.2 | 74% |
| 8 | 22 | 5% | 7.0 | 69% |

Corse finite: 1%. La corsa di un giocatore sta tra queste due tabelle: dove, lo dirà la prova del direttore.

## I gradi della prima squadra

| Grado | Settore mediano | Uomini che ci arrivano |
|---|---:|---:|
| Esperto | 2 | 100% |
| Veterano | 3 | 98% |
| Élite | 4 | 61% |

## Perdite all'inizio del settore 5

| Come entra | Settore passato | Corse finite |
|---|---:|---:|
| con tutte le squadre | 100% | 19% |
| senza la squadra più grande | 100% | 20% |
| col solo carro | 95% | 3% |
