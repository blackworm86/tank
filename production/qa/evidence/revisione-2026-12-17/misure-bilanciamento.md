# Misure di bilanciamento dai file dei valori (data/base, config), commit c0a8260
Formula del colpo (src/systems/combat.rs:794): precisione x clamp(1.25 - 0.6 x distanza/gittata, 0.35, 1) x riparo (leggero 0.65, pesante 0.35).
Distanza di prova: 70% della gittata dell'arma. Tempi medi, un tiratore contro un bersaglio fermo.

## 1. Fanteria contro fanteria: secondi per abbattere un uomo
| Chi spara | Bersaglio | allo scoperto | riparo leggero | riparo pesante | danni/s medi |
|---|---|---|---|---|---|
| Recluta | predone fuciliere (90 pv) | 25.4 s | 39.1 s | 72.7 s | 3.5 |
| Fuciliere | predone fuciliere (90 pv) | 14.5 s | 22.2 s | 41.3 s | 6.9 |
| Mitragliere | predone fuciliere (90 pv) | 4.5 s | 6.9 s | 12.9 s | 20.7 |
| Cecchino | predone fuciliere (90 pv) | 4.8 s | 7.4 s | 13.8 s | 19.4 |
| Predone fuciliere | nostro soldato (100 pv) | 21.1 s | 32.4 s | 60.2 s | 4.7 |
| Predone mitragliere | nostro soldato (100 pv) | 6.1 s | 9.3 s | 17.3 s | 17.6 |
| Predone cecchino | nostro soldato (100 pv) | 14.2 s | 21.9 s | 40.6 s | 10.5 |
| Straccione (pistola) | nostro soldato (100 pv) | 54.2 s | 83.4 s | 154.9 s | 2.0 |

## 2. Squadra contro pattuglia, tutti allo scoperto
- 4 reclute: 14.1 danni/s. 4 fucilieri: 27.7 danni/s. Pattuglia di 3 predoni fucilieri: 14.2 danni/s.
- 4 reclute abbattono 3 predoni (270 pv) in circa 19 s; i 3 predoni abbattono le 4 reclute (400 pv) in circa 28 s (senza contare che chi cade smette di sparare).
- Dietro un riparo pesante il tempo si moltiplica per 2.9: uno scambio di fucileria tra due gruppi al riparo dura oltre un minuto.

## 3. Il carro contro la fanteria
- Coassiale: 16.7 danni ogni 0.09 s = 186 danni/s grezzi, colpi infiniti; un predone (90 pv) cade con 6 colpi a segno, cioè in circa 1 s (misurato nel collaudo del 10 dicembre: 0,9-1,1 s a 31-34 m).
- Limite: 3.2 s di fuoco continuo, poi 2.8 s per raffreddarsi. Media su un ciclo: 98 danni/s.
- Rapporto: la coassiale da sola vale 6.7 volte una squadra di 4 fucilieri (28 danni/s) e 13.1 volte una squadra di 4 reclute.
- ac25: 73.3 danni, scoppio 1.4 m, ricarica 0.45 s, 60 colpi, perforazione 30 mm.
- c75: 366.7 danni, scoppio 3.8 m, ricarica 2.2 s, 30 colpi, perforazione 110 mm.
- c105: 623.3 danni, scoppio 6.5 m, ricarica 3.6 s, 20 colpi, perforazione 140 mm.

## 4. Quanto regge il carro
| Scafo | Integrità | Corazza fronte/fianco/retro (mm) |
|---|---|---|
| APC | 700 | 30 / 15 / 10 |
| Leggero | 799 | 60 / 30 / 20 |
| Pesante (MBT) | 1400 | 160 / 90 / 40 |

Minacce (danno x moltiplicatore sui mezzi se perfora; se non perfora resta il 5-8%):
| Arma dell'Orda | Danno | Perforazione | Colpi per distruggere APC / Leggero / MBT di fronte | di fianco |
|---|---|---|---|---|
| Lanciarazzi (RPG) | 233 | 120 mm | 3 / 3 / 58 | 3 / 3 / 5 |
| Cannone del carro rottame | 170 | 75 mm | 3 / 4 / 118 | 3 / 4 / 118 |
| Cannone del Capo | 283 | 90 mm | 2 / 3 / 71 | 2 / 3 / 4 |

- Un proiettile di fucile sul carro fa il 5% del danno: 1 punto a colpo. La fanteria senza razzi non può fermare il carro.
- Stima: non conta angolo, distanza e livelli di corazza comprati; serve a vedere gli ordini di grandezza.

## 5. Economia: rottami
- Partenza: 40. Guadagni: 1 per predone, 8 per mezzo, 15 x livello per campo, 6 per relitto, 25 per la missione (+15 il deposito).
- Stima per settore: da 80 (20 predoni, 1 mezzo, 1 campo, 2 relitti, missione) a 188 (40 predoni, 3 mezzi, 2 campi di livello 2, 4 relitti, missione col deposito).
- Costi:
  - riparazione: 0.5 rottami per punto. Riparare metà APC (350 punti) = 175 rottami; metà MBT = 350.
  - sistemi standard: 50 / 100 / 150 per livello, uguale per tutti e 9: 300 per portarne uno al massimo, 2700 per tutti.
  - sistema speciale: 170 (attivo 230).
  - armi principali: gl 180, flamer 200, c75 280, rl 380, mlrs 420, c105 460, howitzer 500, laser 520, railgun 650
  - un colpo: 7 rottami (riempire i 30 del 75 mm: 210).
  - recluta 20; jeep 140, semicingolato 220, carro leggero 340, cacciacarri 360.
- Con 80-188 rottami a settore e 8 settori sulla via corta: 640-1504 rottami in tutta la corsa, contro 2700 dei soli sistemi standard.

## 6. Tempo
- L'Orda arriva dopo 420 s (7 minuti) in un settore; ondate ogni 45 s da 4 predoni, +1 a ondata.
- Il design (loop.md, decisione 5) chiede tappe di 12-15 minuti e una corsa di circa 3 ore.
- Carro al passo della fanteria: 3.8 m/s; una mappa di 200 m si attraversa in diagonale (282 m) in 1.2 minuti senza fermarsi, 0.6 alla massima velocità dell'APC.
