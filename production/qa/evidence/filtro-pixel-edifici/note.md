# Filtro pixel sugli edifici (17 dicembre 2026)

Richiesta del direttore: «implementare la visualizzazione in pixel art anche per gli edifici in gioco». Stesso tasto
**F12** del filtro sulle unità (parte spento). Valori in `[pixel_units]` di `config/game.toml`: `buildings = true`,
`built_gap_m = 1.5`. Codice: `src/presentation/pixel_units.rs`, `assets/shaders/post_fx_pixel_units.wesl`,
`assets/shaders/voxel_env_world.wesl`.

## Come funziona

Gli edifici sono voxel disegnati dal ray marcher insieme al terreno, in un solo passaggio: non si possono disegnare a
parte come le unità. La via scelta, la più economica:

1. con il filtro acceso il ray marcher segna nel canale alfa del colore i pixel di ciò che è **costruito** (i
   materiali con `built = true`: muri, tetti, macerie, sacchi di sabbia, pavimenti e marciapiedi in cemento);
   terreno, acqua e oggetti poligonali restano a 1;
2. il passaggio a schermo intero che già faceva i blocchi delle unità legge quella maschera: un blocco N × N il cui
   pixel centrale è costruito mostra quel pixel su tutti i suoi pixel costruiti o che gli stanno dietro. Il terreno
   davanti resta com'è, a piena risoluzione;
3. il contorno scuro corre dove il costruito sta almeno 1,5 m davanti a ciò che gli sta accanto sullo schermo (tetti e
   spigoli contro il terreno dietro, una casa davanti a un'altra), mai al piede dei muri.

Stesso blocco delle unità: mezzo voxel, 3 px allo zoom normale, 7 da vicino, 2 da lontano a 1920 × 1080. Nessun
passaggio nuovo, nessuna copia in più: solo dieci letture di texture a pixel. Vale in partita, nella sandbox e nella
prova mappe, perché sta nella telecamera del gioco.

## Foto (1920 × 1080)

- `citta/filtro-pixel-{normale,vicino,lontano}-{spento,acceso}.png`: città a moduli (prova mappe,
  `--moduli --biome citta --layout quartiere --seed 1`), la stessa vista con il filtro spento e acceso.
- `prova-sandbox/filtro-pixel-normale-{spento,acceso}.png`: la città in rovina della sandbox.
- `ritaglio-palazzo-spento-acceso.png`, `ritaglio-case-spento-acceso.png`, `ritaglio-lontano-spento-acceso.png`:
  ritagli ingranditi della città a moduli, a sinistra spento, a destra acceso.
- `soglie-contorno-0.75-1.5-2.5.png`: la soglia del contorno provata a 0,75 m (quella delle unità), 1,5 m e 2,5 m. A
  0,75 ogni finestra, parapetto e maceria prende una riga e le rovine diventano nere; a 2,5 le case basse perdono il
  contorno. Scelta: 1,5.
- `raggi-x-filtro-acceso.png` (1280 × 720): soldati dietro la torre dell'acqua, sagome verdi a blocchi come la torre.

Rifare le foto: `RUSTLINE_PIXEL_RUN=<cartella>` con una copia di `config/` (finestra a 1920 × 1080), di `data/` e un
collegamento ad `assets/` nella stessa cartella, passando la copia di `game.toml` con `--config`.

## FPS a 1920 × 1080 (release, qualità alta, GTX 1080 Ti)

| Scena | Filtro spento | Acceso, solo unità | Acceso, unità ed edifici |
|---|---|---|---|
| Città a moduli | 18,3 ms (55 fps) | 18,5 ms (54 fps) | 17,7 ms (56 fps) |
| Sandbox, città in rovina con alberi | 15,1–17,4 ms (57–66 fps) | 23,5 ms (42 fps) | 18,7 ms (53 fps) |

Gli edifici a blocchi non costano nulla di misurabile: le differenze stanno dentro il rumore. Il rumore è alto (nella
sandbox due misure uguali sono uscite a 13 e a 29 ms) perché durante le misure era aperta un'altra copia del gioco
sulla stessa scheda video; per questo i numeri della sandbox non si confrontano con i 78 e 62 fps della nota del 16
dicembre, presi con la scheda libera. «Solo unità» è la stessa build con `buildings = false`: è il «prima». La città a
moduli a 1080p va sui 55 fps anche a filtro spento: è il costo del ray marcher, non del filtro.

## Che cosa non convince

1. **Tremolio scorrendo.** I blocchi sono fissi sullo schermo e gli edifici coprono molto più schermo delle unità:
   quando la telecamera si muove, bordi e trame dei muri strisciano di blocco in blocco. Non misurato su video. Il
   rimedio è lo stesso delle unità: agganciare la telecamera alla griglia dei blocchi.
2. **Pezzi sottili.** Travi, pali e finestre più stretti di un blocco compaiono e scompaiono; un pixel di muro in un
   blocco il cui centro è terreno prende il colore di quel terreno.
3. **Marciapiedi e pavimenti.** Sono «costruiti» anche loro, quindi vanno a blocchi; il terreno naturale no. Il bordo
   tra i due è a scalini.
4. **Da lontano si vede poco.** Con blocchi da 2 px l'effetto sugli edifici è quasi solo il contorno.
5. **Nebbia di guerra.** La riga chiara sul bordo della nebbia, vista dietro tralicci e travi, può allargarsi a
   macchie: visto in una foto sola, non indagato.
