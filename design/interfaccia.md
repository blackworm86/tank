# Interfaccia in stile FTL (7 dicembre 2026)

Si parte dal prototipo del direttore: un pannello nero in alto a sinistra, la minimappa in alto a destra, il carattere
pixel Silkscreen (SIL OFL, `assets/fonts/`). La finestra standard è 1280 × 720, la stessa misura della tela
dell'interfaccia: il carattere si disegna 1:1 ed è nitido a 8 e 16 px. Il resto si aggiunge mano a mano, per esempio
i tasti dei moduli avanzati.

Codice: `src/presentation/hud.rs`, modulo `ftl` (pezzi di disegno), `draw_panels` (carro), `draw_cards_and_log`
(squadre, radio) e `draw_pointer` (cursore, tooltip).

## Dal disegno al gioco

Il direttore disegna l'interfaccia in Aseprite (`Interface.aseprite`, `Units.aseprite`, `Tanks.aseprite`, sul
Desktop). `python tools/ui-import/importa.py` ne porta nel gioco i pixel: le icone dei soldati e dei mezzi
(`assets/ui/units.png`, `vehicles.png`, con le varianti dei morti), i tre cursori, l'ingranaggio e la chiave inglese, e
converte il carattere di Aseprite in `assets/fonts/AsepriteFont.ttf` (David Capello, CC BY 4.0). Le misure del disegno
stanno in `config/interfaccia.json`, che il gioco rilegge da solo quando cambia; cornici e angoli a gradini (3-2-1
pixel) li disegna `Paint::frame2`. `python tools/ui-import/palette.py` rifà l'immagine e la palette di Aseprite dai
colori del file.

- **Cursore:** sopra l'interfaccia e in pausa tattica la freccia del direttore: normale, bianca sopra un comando, rossa
  sopra un nemico (l'ordine lì è attaccare). In combattimento, sul mondo, resta il mirino del cannone.
- **Tooltip:** sopra ogni comando, accanto, con il suo tasto.
- **Clic:** un clic o un tasto destro premuto sull'interfaccia non spara né dà ordini nel mondo finché non si rilascia.

## Palette

Ogni colore ha un solo significato e nessuno somiglia a un altro (distanza OKLab minima 0,115). Immagine:
`design/palette-interfaccia.png`; per Aseprite: `design/palette-interfaccia.gpl`. I valori sono in
`config/interfaccia.json`.

- **Interfaccia:** nero `#000000` dentro i pulsanti, nero al 50% sotto schede e radio, bianco `#FFFFFF`, grigio
  `#8A8A8A` spento, `#262626` barra vuota.
- **Squadre, al massimo 4:** `#2E7BFF` `#FF3FD0` `#16D9C5` `#A35CFF`.
- **Stato:**
  - salute e integrità `#4DFF3D`;
  - esperienza e soldato pronto a salire di livello `#FFF23D`;
  - livello e velocità `#FF7A14`;
  - danno `#FF2424`;
  - morale `#BCDCFC`;
  - rottami `#B8A048`.
- **Squadra:**
  - postura `#C46410`;
  - passo `#1494C8`;
  - soppresso `#D07CDC`;
  - inchiodato `#CC14D4`. Per soppresso e inchiodato arriverà anche un'icona.
- **Formazioni:** protezione `#8CC818`, colonna `#689C00`, riga `#ECB4FC`, cuneo `#D0A0A8`, scaglione dx `#8878C8`,
  scaglione sx `#08A48C`.
- **Colpi:**
  - AP `#80A8FC`, perforante, forte contro le corazze;
  - HE `#F8BC88`, HEAT, contro carri leggeri e veicoli;
  - FR `#A4FCB8`, frammentazione, contro la fanteria, demolisce gli edifici;
  - IN `#CC6080`, incendiario, passa le pareti leggere e incendia l'interno o il terreno.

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
