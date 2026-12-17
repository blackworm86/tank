# Misure delle corse automatiche, commit c0a8260, 17 dicembre 2026

Macchina: Ryzen 7 5800X, GTX 1080 Ti, finestra 1280x720, qualità alta (automatica). Eseguibile: cargo build --release --target-dir target/foto.

## Tempi di fotogramma

| Corsa | Mappa | Fotogrammi | Media | p99 | Peggiore | Sopra 16,6 ms |
|---|---|---|---|---|---|---|
| --hud | mappa di prova, 192 m | 1037 | 11.449 ms (87 fps) | 14.95 ms | 15.81 ms | 0 |
| --ai | mappa di prova, 192 m | 17543 | 8.336 ms (120 fps) | 14.85 ms | 28.18 ms | 54 |
| --squad | mappa di prova, 192 m | 2722 | 6.669 ms (150 fps) | 13.75 ms | 15.25 ms | 0 |
| --mission | mappa di prova, 192 m | 14126 | 6.631 ms (151 fps) | 13.95 ms | 20.30 ms | 3 |
| --fx | mappa di prova, 192 m | 2096 | 10.709 ms (93 fps) | 17.10 ms | 22.98 ms | 36 |
| --moduli --hud (campagna) | moduli: campagna, bocage, seme 4, 288 m | 549 | 18.931 ms (53 fps) | 37.85 ms | 43.49 ms | 501 |
| --moduli --hud (deserto) | moduli: deserto, uadi, seme 4, 416 m | 1159 | 10.201 ms (98 fps) | 16.25 ms | 17.89 ms | 8 |
| --moduli --hud (montagna) | moduli: montagna, diga, seme 4, 416 m | 606 | 17.340 ms (58 fps) | 36.50 ms | 41.50 ms | 276 |
| --moduli --hud (città) | moduli: citta, quartiere, seme 4, 288 m | 911 | 13.000 ms (77 fps) | 16.85 ms | 18.03 ms | 10 |

Le corse --aids e --sight non stampano tempi di fotogramma.

## Esito delle corse

| Corsa | Uscita | Nota |
|---|---|---|
| --hud | 0 | 7 foto |
| --aids | 1 | tre controlli falliti: "nome mancante", "scheda sul posto, non segue", "soppressione sul settore, 0 predoni soppressi" |
| --sight | 0 | 6 foto |
| --ai | 0 | contatore d'avvistamento: 0 fino a 24,2 s, 12 a 24,7 s, 35 a 25,2 s (sospetto), 100 a 26,1 s (ingaggio) |
| --squad | 0 | andature in 4 s: corsa 16,6 m, passo 10,2 m, lenta 5,6 m, furtiva 1,3 m |
| --mission | 1 | "scontro finito dopo 90.0 s; 0 predoni uccisi, 0 perdite, colpi 0 (a segno 0), carro 1400/1400"; poi vittoria all'uscita dopo 93 s |
| --fx | 0 | 8 foto |
| --campaign (primo lancio) | 0 | regione, caserma, primo settore |
| --campaign (secondo lancio, copia di lavoro) | 0 | settore 7 con l'Orda a 8 s: carro perso dopo 22 s, vedi campagna-settore/corsa.txt |
| --sandbox con RUSTLINE_SANDBOX_QA_SCENARIO=attivi | 0 | 15 foto, registro sotto |

## Sandbox, nemici attivi: registro del giocatore automatico

```
rustline qa: --- nemici attivi; scafo leggero, 75 mm; il carro fermo
rustline qa: [  7.1 s] predoni vivi 57 (mossi 0, al coperto 17, a 149 m in media); traccianti nemici 0 ; carro 1400/1400 pv (+0); colpi del carro 0
rustline qa: [ 12.1 s] predoni vivi 57 (mossi 56, al coperto 17, a 142 m in media); traccianti nemici 0 ; carro 1400/1400 pv (+0); colpi del carro 0
rustline qa: [ 17.1 s] predoni vivi 57 (mossi 43, al coperto 16, a 138 m in media); traccianti nemici 0 ; carro 1358/1400 pv (-42); colpi del carro 0
rustline qa: [ 22.1 s] predoni vivi 63 (mossi 33, al coperto 19, a 124 m in media); traccianti nemici 61 ; carro 1199/1400 pv (-159); colpi del carro 0
rustline qa: [ 27.1 s] predoni vivi 61 (mossi 25, al coperto 14, a 125 m in media); traccianti nemici 62 ; carro 756/1400 pv (-443); colpi del carro 0
rustline qa: [ 32.2 s] predoni vivi 61 (mossi 18, al coperto 16, a 123 m in media); traccianti nemici 43 ; carro 637/1400 pv (-119); colpi del carro 0
rustline qa: [ 37.2 s] predoni vivi 61 (mossi 12, al coperto 20, a 122 m in media); traccianti nemici 32 ; carro 510/1400 pv (-126); colpi del carro 0
rustline qa: [ 42.2 s] predoni vivi 61 (mossi 5, al coperto 21, a 122 m in media); traccianti nemici 36 ; carro 389/1400 pv (-121); colpi del carro 0
rustline qa: --- il carro combatte da fermo
rustline qa: [ 47.1 s] predoni vivi 61 (mossi 5, al coperto 20, a 121 m in media); traccianti nemici 38 ; carro 267/1400 pv (-122); colpi del carro 0
rustline qa: [ 52.1 s] predoni vivi 59 (mossi 10, al coperto 19, a 123 m in media); traccianti nemici 40 ; carro 254/1400 pv (-14); colpi del carro 2
rustline qa: [ 57.1 s] predoni vivi 55 (mossi 6, al coperto 18, a 129 m in media); traccianti nemici 35 ; carro 245/1400 pv (-9); colpi del carro 5
rustline qa: [ 62.1 s] predoni vivi 54 (mossi 1, al coperto 18, a 130 m in media); traccianti nemici 40 ; carro 238/1400 pv (-7); colpi del carro 7
rustline qa: [65.5 s] IL CARRO È DISTRUTTO; lo rimetto alla partenza (F7)
rustline qa: [ 67.2 s] predoni vivi 53 (mossi 2, al coperto 18, a 130 m in media); traccianti nemici 71 ; carro 1398/1400 pv (+1160); colpi del carro 8
rustline qa: [ 72.2 s] predoni vivi 53 (mossi 2, al coperto 18, a 130 m in media); traccianti nemici 33 ; carro 1156/1400 pv (-242); colpi del carro 8
rustline qa: [ 77.2 s] predoni vivi 53 (mossi 3, al coperto 19, a 129 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 8
rustline qa: [ 82.2 s] predoni vivi 52 (mossi 1, al coperto 19, a 131 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 10
rustline qa: [ 87.2 s] predoni vivi 52 (mossi 3, al coperto 18, a 131 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 12
rustline qa: [ 92.2 s] predoni vivi 52 (mossi 1, al coperto 18, a 131 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 14
rustline qa: [ 97.2 s] predoni vivi 52 (mossi 0, al coperto 18, a 131 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 16
rustline qa: [102.2 s] predoni vivi 52 (mossi 1, al coperto 19, a 131 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 19
rustline qa: --- il carro avanza combattendo
rustline qa: [107.2 s] predoni vivi 52 (mossi 0, al coperto 19, a 131 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 21
rustline qa: [112.2 s] predoni vivi 52 (mossi 13, al coperto 22, a 104 m in media); traccianti nemici 0 ; carro 1156/1400 pv (+0); colpi del carro 23
rustline qa: [117.2 s] predoni vivi 52 (mossi 26, al coperto 27, a 81 m in media); traccianti nemici 11 ; carro 1155/1400 pv (-1); colpi del carro 25
rustline qa: [119.2 s] predoni vivi 52 (mossi 12, al coperto 29, a 81 m in media); traccianti nemici 15 ; carro 1152/1400 pv (-3); colpi del carro 26
rustline qa: [124.2 s] predoni vivi 50 (mossi 14, al coperto 30, a 83 m in media); traccianti nemici 41 ; carro 1144/1400 pv (-8); colpi del carro 29
rustline qa: [129.2 s] predoni vivi 50 (mossi 11, al coperto 25, a 84 m in media); traccianti nemici 40 ; carro 1135/1400 pv (-9); colpi del carro 31
rustline qa: [134.2 s] predoni vivi 50 (mossi 9, al coperto 24, a 84 m in media); traccianti nemici 38 ; carro 1122/1400 pv (-14); colpi del carro 33
rustline qa: --- il carro si ferma e guarda
rustline qa: [139.2 s] predoni vivi 49 (mossi 8, al coperto 25, a 85 m in media); traccianti nemici 41 ; carro 1112/1400 pv (-9); colpi del carro 35
rustline qa: [144.2 s] predoni vivi 49 (mossi 7, al coperto 25, a 85 m in media); traccianti nemici 45 ; carro 1103/1400 pv (-10); colpi del carro 35
rustline qa: [149.3 s] predoni vivi 49 (mossi 1, al coperto 25, a 85 m in media); traccianti nemici 52 ; carro 1088/1400 pv (-15); colpi del carro 35
rustline qa: [154.3 s] predoni vivi 49 (mossi 21, al coperto 22, a 86 m in media); traccianti nemici 62 ; carro 1073/1400 pv (-15); colpi del carro 35
rustline qa: rassegna: 14 predoni morti, 0 non sul suolo (); relitti 4 (bike +0.00 m, buggy +0.00 m, truck +0.00 m, r_tank +0.00 m)
```

## Corsa dell'IA: righe principali

```
rustline ia: coni in marcia [March 353°/120°, Rest 166°/120°, March 12°/120°]
rustline ia: coni a riposo, primo istante [Rest 71°/120°, Rest 193°/120°, Rest 331°/120°]
rustline ia: coni a riposo, 5 s dopo [Rest 162°/120°, Rest 283°/120°, Rest 61°/120°]
rustline ia: contatore 0, la squadra parte al passo verso la banda
rustline ia: contatore 2 a 19.1 s, la banda è Calm
rustline ia: contatore 11 a 19.6 s, la banda è Calm
rustline ia: contatore 10 a 20.1 s, la banda è Calm
rustline ia: contatore 5 a 20.6 s, la banda è Calm
rustline ia: contatore 12 a 24.7 s, la banda è Calm
rustline ia: contatore 34 a 25.2 s, la banda è Calm
rustline ia: contatore 35 dopo 25.2 s: la banda è Suspicious
rustline ia: contatore 66 a 25.7 s, la banda è Suspicious
rustline ia: contatore 100 dopo 26.1 s: la banda è Engaged
rustline ia: veli, siepe di 9 celle a 45 m dal carro, 3 predoni dentro, la squadra a 20 m
rustline ia: veli, la squadra a 20 m: 3 nascosti, 0 visti
rustline ia: veli, la squadra a 10 m: 3 nascosti, 3 visti
rustline ia: sospetto dopo 0.0 s, ingaggio 32.5 s, ricerca 7.9 s, di nuovo tranquilla 20.0 s; lavagna 1 contatti; tutti gli stati
rustline ia: dopo 3 colpi la soppressione nella banda è [48, 48, 24]
rustline ia: ripiegata, riorganizzata dopo 13.5 s al punto di raccolta Some(Vec2(131.5, 144.5))
```
