# Test di leggibilità e usabilità · interfaccia v03 · 15 dicembre 2026

Commit provato: `b5eb60f`. Foto del giro dell'interfaccia (`--hud`) a 1280×720 e 1920×1080 in
`production/qa/evidence/interfaccia-v03/leggibilita/`, più le foto della prova automatica in
`interfaccia-v03/suggerimenti/`. Misure: grandezze da `config/interfaccia.json`, contrasti WCAG calcolati sui colori
della tavolozza, daltonismo simulato (protanopia, deuteranopia, tritanopia) sui colori delle squadre e degli stati.

Non è un test con giocatori: nessuno ha giocato guardando lo schermo. Ritardo del passaggio del mouse e trascinamento
non provati a mano.

## Come leggere le gravità

- **Alta:** si perde un'informazione o si sbaglia un'azione durante il combattimento.
- **Media:** si legge con fatica o si impara con fatica, ma non porta a errori.
- **Bassa:** incoerenze di stile, rifiniture.

## Alta

1. **La radio si legge male.** Il testo è già nel carattere pixel da 14 px (la prima stesura di questo rapporto diceva
   7 px: sbagliato, il 7 è un valore vecchio non più usato). Il problema è il fondo: il riquadro è nero al 50%, sotto
   c'è la scena, e il nome della squadra in salmone su un muro di mattoni ha contrasto circa 1,6:1 (serve almeno
   4,5:1). È il canale da cui arrivano contatti, ordini eseguiti e avvisi.
   *Corretto:* sotto il disegno un secondo strato nero al 50%, quindi il fondo è al 75%.
2. **Il riquadro della radio, vuoto, copre la scena.** È largo più di metà schermo (712×56 su 1280) e resta disegnato
   anche senza messaggi, proprio sopra il terreno davanti al carro, dove si guarda per mirare.
   *Corretto:* chiusa, la radio resta 12 s dopo l'ultimo messaggio, poi in un secondo si riduce alla sola linguetta ▼
   (`radio_hide_s` in `config/interfaccia.json`). Aperta (R o la linguetta) si vede sempre.
3. **Le scritte vicino al cursore sono minuscole.** «Allo scoperto», «PIANIFICA · Ctrl» e simili: carattere liscio di
   circa 9 px, non quello pixel, sfocato. Sono le scritte che dicono cosa farà il clic.
   *Corretto:* «Allo scoperto», «Copertura leggera/pesante», «Entra nell'edificio» e «PIANIFICA · Ctrl» nel carattere
   pixel da 14 px, con fondo più scuro.
4. **Squadra 1 e squadra 4 hanno lo stesso colore per chi è daltonico.** Blu `#2e7bff` e viola `#a35cff`: differenza
   ΔE circa 7-8 con protanopia e deuteranopia (sotto 10 non si distinguono a colpo d'occhio). Sulle schede c'è il nome
   della squadra, ma sulla mappa il numero compare solo sopra il capo squadra.
   *Corretto:* la squadra 4 è ora lilla chiaro `#c9a0ff`: resta nella famiglia del viola e dista almeno ΔE 17 da ogni
   altra squadra con tutti i tipi di daltonismo. Il nome della squadra scelta, sul fondo pieno, è in nero sul ciano e
   sul lilla (in bianco il contrasto era circa 2:1), in bianco sul blu e sul magenta come nel disegno.

## Media

5. **I segni sopra i soldati si sovrappongono.** Con tre soldati vicini, icone del ruolo, barre e scudi del riparo si
   coprono e restano opachi. La regola che hai dato (diventano trasparenti se si sovrappongono) vale solo tra icone
   del ruolo, non tra icona e scudo.
   *Corretto:* le icone diventano trasparenti sopra quelle di qualunque squadra, gli scudi sopra un'icona o un altro
   scudo.
6. **La barra del caricamento sembra una seconda barra della salute.** È verde come la salute e sta subito sotto.
   *Corretto:* carica, la barra è piena del colore del colpo caricato (AP azzurro, HE arancio, FR verde chiaro, IN
   rosa); in ricarica resta grigia come prima.
7. **I pulsanti non mostrano il loro tasto.** Il tasto si scopre solo dal suggerimento, che ora arriva dopo un secondo.
   Il livello KEY BINDINGS del tuo disegno c'è, ma nel gioco non è disegnato.
   *Corretto:* tenendo premuto Alt ogni pulsante mostra il suo tasto sull'angolo in alto a sinistra (il tasto è
   letto dal suggerimento); il suggerimento del menu del gioco lo dice.
8. **I comandi «per tutti» non si distinguono da quelli di una squadra.** In basso a sinistra ci sono quattro pulsanti
   con le stesse icone di quelli della squadra, senza scritta. Chi gioca per la prima volta non sa che valgono per
   tutte le squadre.
   *Corretto:* «TUTTI» scritto in verticale, una lettera per riga, nella striscia libera alla loro sinistra, bianco
   con bordo nero.
9. **Nella scheda del carro (K) le scritte si accavallano.** Le descrizioni dei colpi («foro: terra 0.6 m, mattoni 0.3,
   cemento 0.3») passano sotto le caselle di Torretta, Arma principale e Coassiale. In più il pannello è trasparente:
   dietro si vedono gli edifici.
   *Corretto:* la riga si tronca con «…» dentro la sua casella (intera nei Dettagli); il fondo sotto il pannello è più
   scuro (85% invece di 62%).
10. **I nomi dei colpi cambiano da schermo a schermo.** In partita AP, HE, FR, IN; nella scheda del carro e in officina
    AP, HEAT, FRAG, INC. HE e HEAT sono due cose diverse per chi conosce i carri.
    *Corretto:* la scheda del carro e l'officina usano le stesse due lettere della partita (AP, HE, FR, IN) seguite dal
    nome intero. Resta che «HE» indica un colpo a carica cava: le lettere sono quelle del tuo disegno.
11. **La minimappa e la mappa grande usano poco spazio.** La zona esplorata occupa circa un terzo del riquadro, il resto
    è nero. Il carro e le squadre restano piccoli.
    *Corretto:* la minimappa inquadra la zona esplorata e il carro, con un margine (non meno di
    `sector_zoom_min_m`); la mappa grande si apre così e la rotella allarga o stringe da lì.

## Bassa

12. **A 1920×1080 i pixel non sono tutti uguali.** La scala è 1,5, quindi un pixel del disegno diventa a volte 1 e a
    volte 2 pixel dello schermo: si vede nelle lettere (la «N» di IN, la «E» di HE). È il prezzo della scelta «riempi
    lo schermo»; a 1280×720 e a 2560×1440 non succede.
    *Non cambiato:* a 1080 l'unica scala intera che entra è 1, con l'interfaccia piccola in un angolo; resta la tua
    scelta del 14 dicembre.
13. **Pausa, officina e scheda del carro hanno ancora il vecchio stile.** Carattere liscio, pannelli marroni
    trasparenti, pulsanti diversi da quelli pixel. Nella pausa «P o Esc per riprendere» cade sopra il carro e il fondo
    è poco scurito.
    *Corretto in parte:* la pausa scurisce la scena all'85% invece del 55% (luminosità media da 66 a 29). Il passaggio allo stile pixel di pausa,
    officina e scheda del carro aspetta i tuoi disegni di quelle schermate.
14. **Le linguette ▼ della radio e della minimappa sono piccolissime** (24×16 px a 720): difficili da colpire.
    *Corretto:* radio, minimappa e mappa grande prendono il clic 6 px oltre il disegno su ogni lato.
15. **`design/tasti.md`, sezione «Conflitti», è vecchia.** Parla di G per la mappa, E per lo speciale, R per
    l'imboscata e C per il riparo, che non valgono più.
    *Corretto:* riscritta sui tasti di oggi (dodici casi, con Alt e M).

## Cosa funziona

- I numeri dei colpi, il nome della squadra e le schede si leggono bene a tutte e due le risoluzioni (carattere da
  14 px, contrasto alto).
- I pulsanti hanno forme diverse tra loro: si distinguono anche senza colore.
- La squadra scelta si riconosce: nome pieno contro nome vuoto.
- La salute dei soldati ha anche la lunghezza della barra, non solo il colore.
- Le schermate a pannello (officina, carro) hanno testi grandi e leggibili, pur nello stile vecchio.

## Contrasti misurati (testo su nero · su scheda al 50% sopra sabbia, erba, neve)

| Colore | Nero | Sabbia | Erba | Neve |
|---|---|---|---|---|
| testo bianco | 21 | 6,2 | 10,3 | 4,5 |
| grigio spento `dim` | 6,1 | 1,8 | 3,0 | 1,3 |
| rosso `bad` | 5,5 | 1,6 | 2,7 | 1,2 |
| squadra 1 blu | 5,4 | 1,6 | 2,6 | 1,2 |
| squadra 4 viola | 5,5 | 1,6 | 2,7 | 1,2 |

Sul nero pieno tutti i colori passano 4,5:1. Sopra un fondo semitrasparente quasi nessuno passa: dove c'è testo
colorato serve un fondo pieno.
