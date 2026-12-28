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
| Click destro | guidando, tenuto: mitragliatrice coassiale (sul mech, l'arma del braccio destro); con squadre scelte, ordine sul bersaglio; tenuto, il menu degli ordini |
| Tab | cambia colpo (AP, HE, FR, IN); anche un clic sulla casella. Sul mech: il colpo del braccio sinistro. Col cannone lanciagas: gas o fumo |
| Maiusc+Tab | sul mech: cambia il colpo del braccio destro (o gas e fumo), senza toccare il sinistro; anche un clic su una casella della riga di sotto. Sugli altri scafi vale Tab |
| 1-4 (fino a 6 sul carro modulare) | sistemi attivi del carro (le caselle appaiono solo se il carro ne ha); quelli che chiedono un punto si usano come scritto sotto |
| Rotella | zoom |
| Q / E | ruota la vista (Q antiorario, E orario) |
| Tasto centrale, premuto e lasciato subito | accende o spegne il periscopio: un cerchio attorno al cursore che mostra il mondo ingrandito 3 volte. Guidando e in pausa tattica |
| Tasto centrale, tenuto o trascinato | ruota la vista. Un tocco dura meno di 0,25 s e muove il cursore meno di 6 px; oltre, è rotazione e il periscopio resta com'è (`[lens]` in `config/game.toml`) |
| K | officina |
| M | mappa del settore, poi della regione |
| R | apre o chiude la radio |
| T | coni visivi: tutti i predoni visti / solo chi ci nota (di base) |
| G | formazione delle squadre che seguono il carro |
| Spazio | pausa tattica sì/no |
| Esc | pausa, con le impostazioni (audio, qualità grafica, filtro pixel) |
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
| F12 | filtro pixel su unità ed edifici sì/no (sviluppo, prototipo; parte spento, `[pixel_units] on`; edifici: `buildings`) |

Al riparo, imboscata, fermi qui e gli speciali dei ruoli: solo dal menu degli ordini (click destro tenuto).

Con il mouse sulle schede: trascinare la scheda di un soldato lo sposta in un'altra squadra (sul suo spazio «+» o su
una sua scheda), lo scambia con un soldato di una squadra piena (sulla scheda di quel soldato) o fa una squadra nuova
(sullo spazio «+» di un blocco vuoto, che compare durante il trascinamento). Doppio clic sul nome della squadra: lo
si riscrive, Invio lo tiene, Esc lo lascia.

I pulsanti a schermo: un tasto li fa ciclare; un clic passa allo stato dopo; con il mouse sopra compaiono gli altri
stati, che si possono cliccare (andature, regole d'ingaggio, formazioni).

## Abilità che chiedono un punto (28 dicembre 2026)

Un solo modo per tutte: fumogeni, salto del mech, torretta automatica, salva di razzi (modulo) e i poteri dei soldati
dalla carta espansa (ricognizione, carica esplosiva, cura, soppressione, mine, RPG, colpo antimateriale).

| Tasto | Cosa fa |
|---|---|
| Il tasto dell'abilità (o il potere sulla carta) | la seleziona: il cursore diventa la freccia e sotto si vede che cosa succederà lì, verde se si può, rosso con il motivo se no |
| Click sinistro | dà il punto; oltre la portata, il punto è portato al limite |
| Click destro | annulla; con la salva toglie l'ultimo punto, e senza punti annulla |
| Esc | annulla (non apre la pausa) |
| Di nuovo il suo tasto | annulla; la salva con dei punti dati parte subito. I poteri dei soldati non hanno un tasto: destro o Esc |

La salva chiede fino a quattro punti, uno per clic, e parte al quarto. Finché un'abilità aspetta il suo punto, e fino al
rilascio dei tasti del mouse dopo il clic, non sparano né il cannone né la coassiale né le braccia del mech.

Sotto la freccia si vede l'effetto: verde se si può, rosso col motivo se no. Il salto dice che cosa c'è davvero in quel
punto (roccia, macerie, albero, terreno ripido); su un marciapiede si atterra, su tetti, edifici e ponti no; un uomo la cui squadra sale a bordo o entra in un edificio per ordine tuo lo dice.

La salva montata come arma principale (lanciarazzi) si segna ancora con Maiusc tenuto. In pausa o con F restano come
prima gli speciali delle squadre, la rotta del drone e gli ordini.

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

Gli stessi tasti con due significati, secondo dove si è (riscritto il 15 dicembre 2026, dopo l'interfaccia v03).

1. **1-4 / 1-9:** in partita i sistemi attivi del carro; nel menu degli ordini scelgono la voce; con Alt spostano i
   soldati scelti nella squadra N.
2. **Shift:** aggiunge squadre alla scelta, mette in coda gli ordini, tiene ferma la mira multipla e segna i
   bersagli della salva montata come arma. Con Tab è il braccio destro del mech.
3. **Invio:** esce dal settore, sceglie nel menu degli ordini, tiene il nome scritto e ricomincia a fine partita.
4. **Spazio:** dà la pausa tattica, e nel menu sceglie la voce.
5. **Esc:** apre la pausa, annulla lo speciale e l'abilità che aspetta un punto, chiude il menu e la mappa grande, lascia il nome che si scriveva.
6. **R:** apre e chiude la radio, e a fine partita ricomincia.
7. **C:** seguitemi / fermi; sul titolo e nel viaggio continua la run.
8. **Tab** e **Maiusc+Tab:** cambiano colpo (sinistro e destro sul mech), e nel menu degli ordini scorrono le voci.
9. **Q:** ruota la vista, e nella pausa della campagna salva ed esce al menu.
10. **M:** apre la mappa del settore; in campagna, dalla mappa del settore, passa alla regione.
11. **Alt:** tenuto mostra i tasti dei pulsanti; con una cifra sposta i soldati.
12. **Click destro:** guidando, tenuto, spara la coassiale; con squadre scelte dà l'ordine; tenuto, apre il menu;
    con un'abilità che aspetta un punto la annulla.
