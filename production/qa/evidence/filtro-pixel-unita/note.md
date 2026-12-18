# Filtro pixel sulle unità: prototipo (16 dicembre 2026)

Scelta del direttore: «Sì, solo unità». Codice: `src/presentation/pixel_units.rs`,
`assets/shaders/post_fx_pixel_units.wesl`; valori in `[pixel_units]` di `config/game.toml`; tasto **F12**
(parte spento).

## Come funziona

Una sola telecamera, quella del gioco, non toccata: mouse, mira, ordini, selezione, interfaccia e aiuti restano come
prima. Le unità erano già disegnate in un passaggio a parte, dopo la mappa e le sagome ai raggi X. Con il filtro
acceso:

1. appena prima di quel passaggio si mettono da parte colore e profondità della mappa, poi si azzera la profondità,
   così le unità vengono disegnate intere, da sole;
2. appena dopo, un passaggio a schermo intero legge le unità al centro di blocchi N × N pixel (come una resa a 1/N
   della risoluzione, senza sfumare). Per ogni pixel dello schermo confronta la profondità del blocco con quella della
   mappa: vince il più vicino, quindi un muro taglia ancora un soldato al pixel. Aggiunge un contorno scuro largo un
   blocco attorno alle sagome, e tra un'unità e un'altra che le sta almeno 0,75 m dietro.

N = pixel che coprono 12,5 cm (mezzo voxel) alla distanza a cui guarda la telecamera, arrotondato, da 2 a 12. A
1920 × 1080 viene 3 a zoom normale (84 m), 7 vicino (35 m), 2 lontano (160 m).

Entrano nel filtro anche le scenografie (relitti, barili, fieno, cavalli di frisia), gli alberi e i cespugli
(`props`, `trees`, `bushes`).

## Foto (1920 × 1080, stessa vista, spento e acceso)

- `sandbox/`: città in rovina del sandbox, zoom normale, vicino, lontano.
- `moduli/`: tappa a moduli (prova mappe, `--moduli --seed 1`).
- `partita/`: scena di gioco (`--test`).

Rifare le foto: `RUSTLINE_PIXEL_RUN=<cartella>` con una copia di `config/game.toml` a 1920 × 1080, passata con
`--config` e un percorso assoluto.

## FPS a 1920 × 1080 (release, qualità alta, GTX 1080 Ti)

| Scena | Spento | Acceso |
|---|---|---|
| Sandbox, città con alberi | 12,9 ms (78 fps) | 16,1 ms (62 fps) |
| Sandbox, solo unità (scenografie, alberi, cespugli fuori dal filtro) | 12,9 ms (77 fps) | 12,8 ms (78 fps) |
| Scena di gioco `--test` | 7,3 ms (137 fps) | 7,3 ms (137 fps) |
| Tappa a moduli | 72,3 ms (14 fps) | 72,3 ms (14 fps) |

Le unità da sole non costano nulla di misurabile. I 3,2 ms in più nella città vengono dagli alberi, dai cespugli e
dalle scenografie: nel passaggio delle unità Bevy li disegna uno per uno, senza raggrupparli. La tappa a moduli va a
14 fps anche a filtro spento: non dipende dal filtro, ma va guardata a parte.

## Che cosa non convince

1. **Tremolio scorrendo.** Risolto il 18 dicembre per quanto si può, vedi «Griglia agganciata al suolo» qui sotto.
2. **Pezzi sottili persi.** Antenna, canna, fucili: sottili meno di un blocco, spariscono o saltano a tratti,
   soprattutto a zoom vicino (blocchi da 7 px).
3. **Piedi e contatto col suolo.** Il blocco prende la profondità al suo centro: dove il piede affonda nel suolo, il
   taglio segue il suolo a piena risoluzione, mentre il resto della sagoma è a blocchi. Nelle foto non si vede uno
   stacco netto, ma da vicino la linea dei piedi è più fine del corpo.
4. **Stile misto.** Le ombre delle unità a terra restano lisce a piena risoluzione, accanto a corpi a blocchi. Gli
   alberi con il contorno scuro sembrano disegnati a mano e stanno bene, ma cambiano molto il carattere della mappa
   rispetto ai voxel nitidi.
5. **Raggi X dietro scenografie e alberi.** Con il filtro acceso, un'unità nascosta dietro un albero o un relitto non
   mostra più la sagoma verde (che vede solo la profondità della mappa). Dietro edifici e terreno funziona come prima.
6. **Sagome verdi nel fumo.** Incontrano la profondità a blocchi e si sfrangiano ai bordi.

## Griglia agganciata al suolo (18 dicembre 2026)

Prima, la griglia dei blocchi era ferma sullo schermo mentre la telecamera scorreva: ogni fotogramma un oggetto cadeva in
un punto diverso dei blocchi, e i dettagli (portelli, bordi) comparivano e sparivano. Ora, con il filtro acceso:

1. la posizione **disegnata** della telecamera avanza a pixel interi alla distanza del fuoco (al più mezzo pixel, pochi
   centimetri: a zoom normale un pixel è 4,5 cm a terra). Il rig, il mouse, la mira e gli ordini non cambiano;
2. la griglia dei blocchi si sposta con la telecamera dello stesso numero di pixel, così un oggetto resta nello stesso
   punto del suo blocco. Unità, edifici, fumo, fuoco e scintille usano la stessa griglia.

Valore: `anchor` in `[pixel_units]` (acceso). Codice: `snap_eye` e `grid_offset` in `pixel_units.rs`.

**Misura** (`scorrimento/`): la telecamera scorre di 0,37 blocchi a fotogramma, 16 fotogrammi, gioco fermo, a zoom
normale nella città del sandbox. Tra due fotogrammi consecutivi, dopo averli allineati, resta una differenza media sul
riquadro del carro (0-255) di **3,9 con la griglia ferma** e **1,2 con la griglia agganciata**. `confronto-scorrimento.gif`
li mostra affiancati, `confronto-carro.png` ingrandisce il carro.

**Cosa resta:**
- l'aggancio è esatto solo alla distanza del fuoco: le cose più alte o più basse (la cima del carro, un tetto) scivolano
  lentamente rispetto ai blocchi, e su molti fotogrammi un dettaglio sottile può ancora cambiare, ma senza scatti a ogni
  fotogramma;
- durante la rotazione (Q/E, tasto centrale) e lo zoom i blocchi si muovono ancora;
- le unità che camminano avanzano un blocco alla volta, come uno sprite.

Rifare la prova: `RUSTLINE_PIXEL_PAN=<cartella>` (salva `pan-fisso-NN.png` e `pan-agganciato-NN.png`), con la copia di
`config/game.toml` a 1920 × 1080 passata con `--config`. Nel repository restano il primo e l'ultimo fotogramma di ogni
prova.
