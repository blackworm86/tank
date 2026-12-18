# Banco di prova: la corsa simulata

100 corse di 8 settori, carro «light», prima squadra rifle + mg + scout; 440 s in ogni settore, 100% delle tende assaltate. Ogni tenda, imboscata e ondata è uno scontro del banco contro tutti i nostri uomini e il carro (`src/bench/run.rs`). Non giocati: mappa, percorso, mezzi dell'Orda, pattuglie, comandante, mestieri dei nostri, migliorie del carro.

| Settore | Entrate | Passato | Predoni incontrati | Nostri all'ingresso | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 100 | 100% | 45.4 | 3.0 | 3.0 | 0% |
| 2 | 100 | 100% | 51.5 | 4.0 | 4.0 | 1% |
| 3 | 100 | 100% | 53.0 | 7.7 | 7.3 | 1% |
| 4 | 100 | 95% | 93.7 | 7.9 | 5.1 | 13% |
| 5 | 95 | 88% | 95.8 | 7.8 | 7.8 | 15% |
| 6 | 84 | 76% | 92.3 | 9.2 | 7.6 | 25% |
| 7 | 64 | 50% | 128.8 | 8.5 | 5.7 | 45% |
| 8 | 32 | 62% | 45.0 | 6.4 | 8.7 | 29% |

Corse finite: 20%. Qui il cannoniere manda tutta la rastrelliera sui gruppi più fitti che vede, ogni colpo dove fa di più: il meglio che un giocatore possa fare.

Dove si perde (medie sulle corse entrate): nostri caduti e carro perso, per tende / pattuglie / imboscate / ondate.

| Settore | Tende assaltate | Caduti alle tende | alle pattuglie | alle imboscate | alle ondate | Carro alle tende | alle pattuglie | alle imboscate | alle ondate |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.0 di 2.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 2 | 1.4 di 2.3 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 1% |
| 3 | 2.0 di 2.4 | 0.5 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 1% |
| 4 | 1.2 di 3.2 | 2.9 | 0.0 | 0.0 | 0.0 | 0% | 0% | 2% | 16% |
| 5 | 0.8 di 3.2 | 0.6 | 0.0 | 0.0 | 0.2 | 0% | 0% | 1% | 20% |
| 6 | 1.0 di 3.1 | 2.9 | 0.0 | 0.0 | 0.0 | 0% | 1% | 4% | 31% |
| 7 | 0.5 di 3.9 | 1.9 | 0.0 | 0.0 | 2.5 | 0% | 2% | 21% | 37% |
| 8 | 0.0 di 0.0 | 0.0 | 0.0 | 0.0 | 0.3 | 0% | 0% | 0% | 31% |

Esperienza degli uomini della prima squadra ancora vivi all'uscita (soglie dei gradi: 25 / 55 / 110).

| Settore | Uomini | Esperienza: quarto basso | mediana | quarto alto |
|---:|---:|---:|---:|---:|
| 1 | 300 | 23 | 23 | 23 |
| 2 | 299 | 46 | 46 | 54 |
| 3 | 278 | 77 | 78 | 86 |
| 4 | 182 | 100 | 108 | 114 |
| 5 | 164 | 123 | 131 | 142 |
| 6 | 107 | 139 | 147 | 157 |
| 7 | 51 | 155 | 164 | 179 |
| 8 | 40 | 171 | 184 | 198 |

## Col cannone muto sui fanti (solo coassiale)

| Settore | Entrate | Passato | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|
| 1 | 100 | 92% | 3.0 | 20% |
| 2 | 92 | 95% | 3.7 | 28% |
| 3 | 87 | 83% | 3.8 | 28% |
| 4 | 72 | 53% | 4.2 | 50% |
| 5 | 38 | 53% | 5.3 | 44% |
| 6 | 20 | 40% | 6.5 | 58% |
| 7 | 8 | 62% | 6.8 | 36% |
| 8 | 5 | 100% | 7.2 | 38% |

Corse finite: 5%. La corsa di un giocatore sta tra queste due tabelle: dove, lo dirà la prova del direttore.

## Il giocatore medio

La media delle due corse, settore per settore: è la curva che il contratto vuole dal 75% al 55%.

| Settore | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Passa | 96% | 97% | 91% | 74% | 71% | 58% | 56% | 81% |

## I gradi della prima squadra

| Grado | Settore mediano | Uomini che ci arrivano |
|---|---:|---:|
| Esperto | 2 | 100% |
| Veterano | 3 | 93% |
| Élite | 5 | 56% |

## Perdite all'inizio del settore 5

| Come entra | Settore passato | Corse finite |
|---|---:|---:|
| con tutte le squadre | 88% | 20% |
| senza la squadra più grande | 84% | 24% |
| col solo carro | 78% | 1% |
