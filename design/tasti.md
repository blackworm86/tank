# Tasti e mouse: inventario (7 dicembre 2026, tasti in partita rifatti il 15 dicembre 2026)

Questi sono tutti i tasti che il gioco legge, presi dal codice (`src/`) e dalla tabella degli ordini
(`config/orders.toml`). Le righe segnate ⚠ sono conflitti: lo stesso tasto fa due cose. Va riorganizzato con il
direttore.

## In partita (interfaccia v03, 15 dicembre 2026)

I tasti del disegno del direttore (`Interface_3.aseprite`, livello KEY BINDINGS; `design/interfaccia-v01.md` §6).
Valgono sia guidando sia comandando; Shift aggiunge sempre (squadre alla scelta, ordini in coda).

| Tasto | Cosa fa |
|---|---|
| W/S o ↑/↓ | avanti, indietro (in pausa sposta la telecamera) |
| A/D o ←/→ | gira il carro |
| Bloc Maiusc | velocità del carro: passo della fanteria o massima |
| Mouse | mira la torretta |
| Click sinistro | spara il cannone; su una scheda o sul nome sceglie la squadra |
| Click destro | guidando, tenuto: mitragliatrice coassiale; con squadre scelte, ordine sul bersaglio; tenuto, il menu degli ordini |
| Tab | cambia colpo (AP, HE, FR, IN); anche un clic sulla casella |
| 1-4 | sistemi attivi del carro (le caselle appaiono solo se il carro ne ha) |
| Rotella | zoom |
| Q / E | ruota la vista (Q antiorario, E orario); clic centrale trascinato, rotazione continua |
| K | officina |
| M | mappa del settore, poi della regione |
| R | apre o chiude la radio |
| T | coni visivi dei predoni sì/no |
| G | formazione delle squadre che seguono il carro |
| Spazio | pausa tattica sì/no |
| Esc | pausa, con le impostazioni (audio, figure con lo zoom) |
| F (tenuto) | radio: ordini senza pausa |
| Ctrl (tenuto, poi lasciato) | piano: gli ordini aspettano e partono insieme |
| F1-F4 | sceglie la squadra 1-4; con Shift la aggiunge |
| H | sceglie tutte le squadre |
| Z | andatura delle squadre scelte (corsa, passo, lenta, furtiva) |
| X | regole d'ingaggio (fuoco libero, rispondi, non sparare) |
| C | seguitemi / fermi |
| V | sali o scendi (edificio, carro, mezzo) |
| Alt (tenuto) | mostra il tasto di ogni pulsante sul suo angolo; con 1-9 sposta i soldati scelti nella squadra N |
| F9 | statistiche di sviluppo |
| F10 | sfere dell'IA (sviluppo) |

Al riparo, imboscata, fermi qui e gli speciali dei ruoli: solo dal menu degli ordini (click destro tenuto).

Con il mouse sulle schede: trascinare la scheda di un soldato lo sposta in un'altra squadra (sul suo spazio «+» o su
una sua scheda), lo scambia con un soldato di una squadra piena (sulla scheda di quel soldato) o fa una squadra nuova
(sullo spazio «+» di un blocco vuoto, che compare durante il trascinamento). Doppio clic sul nome della squadra: lo
si riscrive, Invio lo tiene, Esc lo lascia.

I pulsanti a schermo: un tasto li fa ciclare; un clic passa allo stato dopo; con il mouse sopra compaiono gli altri
stati, che si possono cliccare (andature, regole d'ingaggio, formazioni).

## Menu degli ordini (aperto)

| Tasto | Cosa fa |
|---|---|
| ↑/↓, Tab, Shift+Tab | scorre le voci ⚠ (Tab) |
| Invio o Spazio | sceglie ⚠ |
| 1-9 | sceglie la voce N ⚠ |
| Esc | chiude ⚠ |

## Schermate e menu

| Dove | Tasti |
|---|---|
| Titolo | frecce per il mezzo, C continua la run ⚠, Invio nuova run |
| Pausa | P o Esc riprende, Q salva ed esce al menu ⚠ |
| Officina | 1-3 schede, Invio o Esc parte, Backspace torna indietro |
| Viaggio | C o Esc |
| Mappa della campagna | 1-9 scelgono la tappa |
| Incontri | 1-9 scelgono la risposta, Invio continua |
| Fine partita | R o Invio ricomincia ⚠ |

## Conflitti

1. **E:** ruota la telecamera, e negli ordini dà lo speciale del ruolo.
2. **G:** apre la mappa, e negli ordini vuol dire «segui il carro».
3. **1-6 / 1-9:** in partita sono i sistemi attivi; in pausa scelgono le squadre; nel menu scelgono la voce.
4. **Shift:** mette in coda gli ordini, tiene ferma la mira multipla e arma i sistemi attivi.
5. **Invio:** esce dal settore, sceglie nel menu degli ordini e ricomincia a fine partita.
6. **Spazio:** dà la pausa tattica, e nel menu sceglie la voce.
7. **Esc:** apre la pausa, annulla lo speciale e chiude il menu.
8. **R:** imboscata, e a fine partita ricomincia.
9. **C:** al riparo, e sul titolo continua la run.
10. **Tab:** cambia colpo, e nel menu scorre le voci.
11. **Q:** ruota la telecamera, e nella pausa salva ed esce.
12. **Click destro:** guidando spara la coassiale; negli ordini dà l'ordine.
