# Banco di prova: la corsa simulata

100 corse di 8 settori, carro «light», prima squadra rifle + mg + scout; 440 s in ogni settore, 100% delle tende provate (assaltate solo se le nostre forze bastano). Ogni tenda, pattuglia, imboscata e ondata è uno scontro del banco contro tutti i nostri uomini e il carro (`src/bench/run.rs`). Non giocati: mappa, percorso, mezzi dell'Orda, comandante, mestieri dei nostri, migliorie del carro.

| Settore | Entrate | Passato | Predoni incontrati | Nostri all'ingresso | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 100 | 100% | 48.4 | 3.0 | 3.0 | 0% |
| 2 | 100 | 93% | 54.5 | 4.0 | 4.0 | 11% |
| 3 | 93 | 86% | 56.9 | 7.3 | 4.8 | 19% |
| 4 | 80 | 74% | 95.7 | 5.5 | 3.3 | 23% |
| 5 | 59 | 81% | 98.1 | 3.9 | 4.2 | 20% |
| 6 | 48 | 79% | 93.6 | 4.9 | 4.8 | 15% |
| 7 | 38 | 55% | 130.5 | 5.8 | 6.9 | 36% |
| 8 | 21 | 52% | 55.0 | 7.1 | 8.3 | 39% |

Corse finite: 11%. Qui il cannoniere manda tutta la rastrelliera sui gruppi più fitti che vede, ogni colpo dove fa di più: il meglio che un giocatore possa fare.

Dove si perde (medie sulle corse entrate): nostri caduti e carro perso, per tende / pattuglie / imboscate / ondate.

| Settore | Tende assaltate | Caduti alle tende | alle pattuglie | alle imboscate | alle ondate | Carro alle tende | alle pattuglie | alle imboscate | alle ondate |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.0 di 2.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 0% |
| 2 | 1.4 di 2.3 | 0.0 | 0.0 | 0.0 | 0.0 | 0% | 0% | 0% | 17% |
| 3 | 1.8 di 2.4 | 2.9 | 0.0 | 0.0 | 0.1 | 0% | 0% | 0% | 25% |
| 4 | 0.6 di 3.2 | 2.6 | 0.0 | 0.0 | 0.2 | 0% | 0% | 9% | 22% |
| 5 | 0.3 di 3.2 | 0.3 | 0.0 | 0.0 | 0.0 | 0% | 0% | 6% | 16% |
| 6 | 0.4 di 3.1 | 0.8 | 0.0 | 0.0 | 0.0 | 0% | 0% | 5% | 15% |
| 7 | 0.2 di 3.9 | 1.2 | 0.0 | 0.0 | 0.3 | 0% | 1% | 29% | 25% |
| 8 | 0.0 di 0.0 | 0.0 | 0.0 | 0.0 | 0.2 | 0% | 0% | 0% | 46% |

Esperienza degli uomini della prima squadra ancora vivi all'uscita (soglie dei gradi: 25 / 55 / 110).

| Settore | Uomini | Esperienza: quarto basso | mediana | quarto alto |
|---:|---:|---:|---:|---:|
| 1 | 300 | 23 | 23 | 23 |
| 2 | 279 | 46 | 47 | 55 |
| 3 | 151 | 77 | 79 | 86 |
| 4 | 67 | 94 | 100 | 109 |
| 5 | 61 | 110 | 116 | 124 |
| 6 | 52 | 125 | 134 | 141 |
| 7 | 42 | 140 | 146 | 155 |
| 8 | 20 | 154 | 161 | 173 |

## Col cannone muto sui fanti (solo coassiale)

| Settore | Entrate | Passato | Nostri all'uscita | Carro perso all'uscita |
|---:|---:|---:|---:|---:|
| 1 | 100 | 70% | 3.0 | 9% |
| 2 | 70 | 64% | 3.7 | 33% |
| 3 | 45 | 64% | 3.8 | 35% |
| 4 | 29 | 48% | 3.7 | 41% |
| 5 | 14 | 57% | 3.8 | 44% |
| 6 | 8 | 50% | 3.5 | 60% |
| 7 | 4 | 50% | 3.0 | 87% |
| 8 | 2 | 50% | 3.0 | 77% |

Corse finite: 1%. La corsa di un giocatore sta tra queste due tabelle: dove, lo dirà la prova del direttore.

## Il giocatore medio

La media delle due corse, settore per settore: è la curva che il contratto vuole dal 75% al 55%. Un trattino dove col cannone muto arriva meno di una corsa su dieci: lì la media non dice niente, e vale la prima tabella.

| Settore | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Passa | 85% | 79% | 75% | 61% | 69% | — | — | — |

## I gradi della prima squadra

| Grado | Settore mediano | Uomini che ci arrivano |
|---|---:|---:|
| Esperto | 2 | 93% |
| Veterano | 3 | 59% |
| Élite | 5 | 21% |

## Perdite all'inizio del settore 5

| Come entra | Settore passato | Corse finite |
|---|---:|---:|
| con tutte le squadre | 81% | 11% |
| senza la squadra più grande | 76% | 11% |
| col solo carro | 76% | 0% |
