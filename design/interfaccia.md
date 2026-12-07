# Interfaccia in stile FTL (7 dicembre 2026)

Si parte dal prototipo del direttore: un pannello nero in alto a sinistra, la minimappa in alto a destra, il carattere
pixel Silkscreen (SIL OFL, `assets/fonts/`). La finestra standard è 1280 × 720, la stessa misura della tela
dell'interfaccia: il carattere si disegna 1:1 ed è nitido a 8 e 16 px. Il resto si aggiunge mano a mano, per esempio
i tasti dei moduli avanzati.

Codice: `src/presentation/hud.rs`, modulo `ftl` (palette, misure, pezzi di disegno), `draw_panels` (carro) e
`draw_cards_and_log` (squadre).

## Palette

Tre famiglie di colori che non si incrociano mai.

| Famiglia | Colore | Uso |
|---|---|---|
| Interfaccia | nero `#000000` (92%) | fondo dei pannelli |
| | bianco `#FFFFFF` | cornici, testo, morale |
| | grigio `#8A8A8A` | spento, vuoto, in attesa |
| Squadre | `#3FA9F5` `#E05AE0` `#3FE0C8` `#9A7CFF` `#FF7AB8` `#C0C8FF` | solo cornici, numeri e nomi delle squadre |
| Stato | verde `#7CFF5A` | salute, integrità del carro |
| | giallo `#E8E04A` | esperienza, colpo caricato, sistema armato |
| | arancio `#FF9A2A` | livello del soldato, velocità del carro |
| | rosso `#FF2A2A` | danno: salute o integrità bassa, morale scosso, morto |
| | oro `#FFD36A` | rottami |
| | viola `#9A7CFF` | pulsante della formazione |

Le sigle dei colpi hanno il colore del prototipo: HE arancio, AP blu, IN rosso, FR verde. Ogni mezzo ha al massimo
quattro tipi di colpo.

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
