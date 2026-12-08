# Interfaccia in stile FTL (7 dicembre 2026)

Si parte dal prototipo del direttore: un pannello nero in alto a sinistra, la minimappa in alto a destra, il carattere
pixel Silkscreen (SIL OFL, `assets/fonts/`). La finestra standard è 1280 × 720, la stessa misura della tela
dell'interfaccia: il carattere si disegna 1:1 ed è nitido a 8 e 16 px. Il resto si aggiunge mano a mano, per esempio
i tasti dei moduli avanzati.

Codice: `src/presentation/hud.rs`, modulo `ftl` (pezzi di disegno), `draw_panels` (carro) e `draw_cards_and_log`
(squadre).

## Editor visuale

Misure, angoli, bordi, caratteri e colori del pannello stanno in `config/interfaccia.json`
(`src/presentation/ui_layout.rs`). Si cambiano con l'editor `tools/ui-editor/index.html`, da aprire in Chrome o Edge:

1. **Apri interfaccia.json** e scegli il file in `config/` del gioco.
2. Clicca un elemento sulla tela o nella lista; trascinalo; il quadratino in basso a destra lo ridimensiona. Le frecce
   lo spostano di 1 px, con Maiusc di 8 px. La calamita lo aggancia ai bordi e ai centri degli altri (Alt la spegne).
3. A destra, i numeri dell'elemento: raggio degli angoli, bordo, carattere, spazi, margini; sotto, i colori.
4. **Riferimento**: carica un'immagine (il prototipo) sotto o sopra il pannello, con opacità, scala e spostamento.
5. **Salva**, o spunta «salva a ogni modifica»: il gioco aperto rilegge il file entro mezzo secondo. Un file rotto
   non viene preso e resta l'interfaccia di prima.

Le posizioni contano dall'angolo del gruppo: il fondo del carro, il fondo della scheda della squadra, la scheda del
soldato. I testi allineati a destra (andatura, ordine, postura) hanno x sul bordo destro. Il carattere pixel è nitido
a 8, 16 e 24.

## Palette

Quattro famiglie; ogni colore ha un solo significato e nessuno somiglia a un altro (distanza OKLab minima fra due
colori qualsiasi 0,13). Immagine: `design/palette-interfaccia.png`; palette per Aseprite: `design/palette-interfaccia.gpl`
(Palette → Load Palette).

| Famiglia | Nome | Colore | Uso |
|---|---|---|---|
| Interfaccia | BG | `#000000` (92%) | fondo dei pannelli |
| | TEXT | `#FFFFFF` | cornici, testo |
| | DIM | `#8A8A8A` | spento, in attesa |
| | EMPTY | `#262626` | parte vuota delle barre |
| Squadre (al massimo 4) | 1 | `#2E7BFF` blu | solo cornici, numeri e nomi delle squadre |
| | 2 | `#FF3FD0` magenta | |
| | 3 | `#16D9C5` turchese | |
| | 4 | `#A35CFF` viola | |
| Stato | OK | `#4DFF3D` | salute, integrità del carro |
| | XP | `#FFF23D` | esperienza, colpo caricato, sistema armato |
| | LEVEL | `#FF7A14` | livello del soldato, pulsante della velocità |
| | BAD | `#FF2424` | danno: salute o integrità bassa, morale scosso, morto |
| | MORALE | `#BCDCFC` | morale saldo |
| | GOLD | `#B8A048` | rottami |
| | FORM | `#58A420` | pulsante della formazione |
| Colpi | HE | `#F8BC88` | esplosivo |
| | AP | `#80A8FC` | perforante |
| | IN | `#CC6080` | incendiario |
| | FR | `#A4FCB8` | frammentazione |

Ogni mezzo ha al massimo quattro tipi di colpo.

## Blocco del carro

- Il nome del mezzo, i rottami e il pulsante **K**, che apre la schermata del carro.
- L'integrità, una barra di 20 segmenti, rossa sotto il 35%.
- La ricarica, una cella verde che si riempie; sotto di essa una riga sottile per il calore della coassiale.
- I colpi: sigla colorata e numero; il colpo caricato ha la cornice gialla (Tab per cambiare).
- Due pulsanti: **velocità** (PASSO o MASSIMA, come Bloc Maiusc) e **formazione** (come «Col carro»).
- I sistemi avanzati, se ce ne sono, in una riga di caselle.

## Scheda della squadra

- La cornice nel colore della squadra; quando la squadra è scelta, una striscia piena a sinistra.
- Il numero e il nome; in alto a destra la postura (si cambia con un click) e sotto l'andatura.
- I soldati: un quadrato con il simbolo del ruolo nel colore della squadra; il morto è un quadrato rosso con la X.
  - quadratini arancioni sopra: il livello;
  - barra a sinistra: il morale (bianca, rossa se scosso);
  - barra a destra: la salute (verde, rossa sotto il 30%);
  - barra gialla sotto: l'esperienza; un triangolo giallo nell'angolo quando c'è un mestiere da scegliere.
- In basso a destra lo stato dell'ordine.
- A destra della scheda due pulsanti: ▲ sali (▼ scendi se qualcuno è a bordo), ▶ seguimi. Funzionano in pausa
  tattica o tenendo F, verso una squadra nel raggio della radio.
- Sotto il mouse, la scheda del soldato: ruolo, livello, salute, morale, esperienza.

## Simboli dei ruoli

Esploratore `\`, fuciliere X, medico +, geniere (pettine), cecchino (mirino), mitragliere (⊥), anticarro Λ. Carro di
supporto (ovale) e cacciacarri (ovale con Λ) per quando i mezzi avranno la loro scheda.

## Ancora da fare

- I simboli dei mezzi di supporto e la loro scheda con il solo ▶.
- I tasti dei moduli avanzati nello stile nuovo.
- La minimappa, il registro radio, il pannello dei tasti e le altre schermate nello stesso stile.
