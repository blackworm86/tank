# Banco di prova: la corsa simulata

100 corse di 8 settori, carro «light», prima squadra rifle + mg + scout; 440 s in ogni settore, 100% delle tende provate (assaltate solo se le nostre forze bastano). Ogni tenda, pattuglia, imboscata e ondata è uno scontro del banco contro tutti i nostri uomini e il carro (`src/bench/run.rs`). Non giocati: mappa, percorso, mezzi dell'Orda, comandante, mestieri dei nostri, migliorie del carro.

| Settore | Entrate | Passato | Predoni incontrati | Nostri all'ingresso | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 100 | 100% | 48.4 | 3.0 | 3.0 | 0% |
| 2 | 100 | 100% | 54.2 | 4.0 | 4.0 | 0% |
| 3 | 100 | 100% | 56.8 | 6.2 | 6.2 | 0% |
| 4 | 100 | 100% | 96.9 | 8.4 | 8.4 | 0% |
| 5 | 100 | 100% | 96.3 | 12.3 | 12.2 | 0% |
| 6 | 100 | 100% | 94.5 | 16.0 | 15.9 | 0% |
| 7 | 100 | 100% | 132.5 | 16.0 | 16.0 | 0% |
| 8 | 100 | 100% | 55.0 | 16.0 | 16.0 | 0% |

Corse finite: 100%. Qui il cannoniere manda tutta la rastrelliera sui gruppi più fitti che vede, ogni colpo dove fa di più: il meglio che un giocatore possa fare.

Dove si perde (medie sulle corse entrate): nostri caduti e carro perso, per tende / pattuglie / imboscate / ondate.

| Settore | Tende assaltate | Caduti alle tende | alle pattuglie | alle imboscate | alle ondate | Carro alle tende | alle pattuglie | alle imboscate | alle ondate |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.0 di 2.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 2 | 1.4 di 2.3 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 3 | 2.0 di 2.4 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 4 | 2.6 di 3.2 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 5 | 3.1 di 3.1 | 0.1 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 6 | 3.1 di 3.1 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 7 | 3.9 di 3.9 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 8 | 0.0 di 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |

Esperienza degli uomini della prima squadra ancora vivi all'uscita (soglie dei gradi: 25 / 55 / 110).

| Settore | Uomini | Esperienza: quarto basso | mediana | quarto alto |
|---:|---:|---:|---:|---:|
| 1 | 300 | 23 | 23 | 23 |
| 2 | 300 | 46 | 46 | 54 |
| 3 | 300 | 77 | 77 | 85 |
| 4 | 300 | 108 | 116 | 124 |
| 5 | 294 | 148 | 155 | 163 |
| 6 | 294 | 186 | 194 | 202 |
| 7 | 291 | 233 | 242 | 249 |
| 8 | 291 | 248 | 257 | 264 |

## Col cannone muto sui fanti (solo coassiale)

| Settore | Entrate | Passato | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|
| 1 | 100 | 70% | 3.0 | 9% |
| 2 | 70 | 64% | 3.7 | 34% |
| 3 | 45 | 62% | 3.8 | 35% |
| 4 | 28 | 43% | 3.8 | 34% |
| 5 | 12 | 67% | 3.8 | 49% |
| 6 | 8 | 50% | 3.5 | 68% |
| 7 | 4 | 50% | 3.0 | 96% |
| 8 | 2 | 50% | 3.0 | 88% |

Corse finite: 1%. La corsa di un giocatore sta tra queste due tabelle: dove, lo dirà la prova del direttore.

## Il giocatore medio

La media delle due corse, settore per settore: è la curva che il contratto vuole dal 75% al 55%. Un trattino dove col cannone muto arriva meno di una corsa su dieci: lì la media non dice niente, e vale la prima tabella.

| Settore | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Passa | 85% | 82% | 81% | 71% | 83% | — | — | — |

## I gradi della prima squadra

| Grado | Settore mediano | Uomini che ci arrivano |
|---|---:|---:|
| Esperto | 2 | 100% |
| Veterano | 3 | 100% |
| Élite | 4 | 99% |

## Perdite all'inizio del settore 5

| Come entra | Settore passato | Corse finite |
|---|---:|---:|
| con tutte le squadre | 100% | 100% |
| senza la squadra più grande | 100% | 100% |
| col solo carro | 100% | 100% |
