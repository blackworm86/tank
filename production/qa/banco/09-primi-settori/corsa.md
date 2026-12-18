# Banco di prova: la corsa simulata

100 corse di 8 settori, carro «light», prima squadra rifle + mg + scout; 440 s in ogni settore, 100% delle tende provate (assaltate solo se le nostre forze bastano). Ogni tenda, pattuglia, imboscata e ondata è uno scontro del banco contro tutti i nostri uomini e il carro (`src/bench/run.rs`). Non giocati: mappa, percorso, mezzi dell'Orda, comandante, mestieri dei nostri, migliorie del carro.

| Settore | Entrate | Passato | Predoni incontrati | Nostri all'ingresso | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 100 | 100% | 48.4 | 3.0 | 3.0 | 0% |
| 2 | 100 | 100% | 54.5 | 4.0 | 4.0 | 9% |
| 3 | 100 | 99% | 57.0 | 7.2 | 6.9 | 8% |
| 4 | 99 | 92% | 97.2 | 7.5 | 5.3 | 12% |
| 5 | 91 | 90% | 99.7 | 7.8 | 7.5 | 13% |
| 6 | 82 | 77% | 91.8 | 9.1 | 8.0 | 15% |
| 7 | 63 | 56% | 125.9 | 9.6 | 8.1 | 33% |
| 8 | 35 | 71% | 55.0 | 8.4 | 9.7 | 34% |

Corse finite: 25%. Qui il cannoniere manda tutta la rastrelliera sui gruppi più fitti che vede, ogni colpo dove fa di più: il meglio che un giocatore possa fare.

Dove si perde (medie sulle corse entrate): nostri caduti e carro perso, per tende / pattuglie / imboscate / ondate.

| Settore | Tende assaltate | Caduti alle tende | alle pattuglie | alle imboscate | alle ondate | Carro alle tende | alle pattuglie | alle imboscate | alle ondate |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.0 di 2.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 2 | 1.4 di 2.3 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 9% |
| 3 | 1.9 di 2.4 | 0.3 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 6% |
| 4 | 1.1 di 3.2 | 2.3 | 0.0 | 0.0 | 0.1 | 0% | 0% | 2% | 14% |
| 5 | 0.8 di 3.3 | 0.8 | 0.0 | 0.0 | 0.1 | 0% | 0% | 1% | 15% |
| 6 | 1.0 di 3.0 | 2.3 | 0.0 | 0.0 | 0.1 | 1% | 1% | 4% | 23% |
| 7 | 0.8 di 3.8 | 4.0 | 0.0 | 0.0 | 0.2 | 0% | 3% | 24% | 30% |
| 8 | 0.0 di 0.0 | 0.0 | 0.0 | 0.0 | 0.3 | 0% | 0% | 0% | 36% |

Esperienza degli uomini della prima squadra ancora vivi all'uscita (soglie dei gradi: 25 / 55 / 110).

| Settore | Uomini | Esperienza: quarto basso | mediana | quarto alto |
|---:|---:|---:|---:|---:|
| 1 | 300 | 23 | 23 | 23 |
| 2 | 299 | 46 | 47 | 54 |
| 3 | 281 | 77 | 78 | 86 |
| 4 | 193 | 100 | 108 | 112 |
| 5 | 172 | 118 | 129 | 139 |
| 6 | 125 | 132 | 148 | 162 |
| 7 | 67 | 143 | 157 | 173 |
| 8 | 46 | 169 | 180 | 194 |

## Col cannone muto sui fanti (solo coassiale)

| Settore | Entrate | Passato | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|
| 1 | 100 | 70% | 3.0 | 9% |
| 2 | 70 | 66% | 3.6 | 33% |
| 3 | 46 | 65% | 3.8 | 43% |
| 4 | 30 | 50% | 3.7 | 54% |
| 5 | 15 | 33% | 3.4 | 75% |
| 6 | 5 | 40% | 3.0 | 80% |
| 7 | 2 | 0% | 0.0 | 0% |
| 8 | 0 | 0% | 0.0 | 0% |

Corse finite: 0%. La corsa di un giocatore sta tra queste due tabelle: dove, lo dirà la prova del direttore.

## Il giocatore medio

La media delle due corse, settore per settore: è la curva che il contratto vuole dal 75% al 55%. Un trattino dove col cannone muto arriva meno di una corsa su dieci: lì la media non dice niente, e vale la prima tabella.

| Settore | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Passa | 85% | 83% | 82% | 71% | 62% | — | — | — |

## I gradi della prima squadra

| Grado | Settore mediano | Uomini che ci arrivano |
|---|---:|---:|
| Esperto | 2 | 100% |
| Veterano | 3 | 94% |
| Élite | 5 | 61% |

## Perdite all'inizio del settore 5

| Come entra | Settore passato | Corse finite |
|---|---:|---:|
| con tutte le squadre | 90% | 25% |
| senza la squadra più grande | 89% | 26% |
| col solo carro | 76% | 1% |
