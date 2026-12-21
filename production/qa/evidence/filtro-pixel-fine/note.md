# Filtro pixel «fine» (21 dicembre 2026)

Richiesta del direttore: «vorrei mettessi un'opzione per un filtro pixel più definito di quello attuale, quello che
stiamo usando è veramente difficile da leggere, prova a raddoppiare la risoluzione dei pixel».

## Cosa fa

- Nuova riga nelle impostazioni (Esc), sotto «Grafica»: **Filtro pixel: normale / fine**. Un clic la cambia, la radio
  lo dice, e la scelta resta salvata in `rustline/filtro-pixel.toml` nella cartella dati dell'utente, accanto a
  quella della qualità. F12 continua ad accendere e spegnere il filtro.
- «Fine» dimezza il lato dei blocchi, arrotondato e mai sotto 1 pixel: 3 px diventano 2, 7 diventano 4, 2 diventano 1.
  A blocco 1 ogni pixel è un blocco: resta solo il contorno scuro.
- **«Fine» è il valore di partenza** finché il giocatore non sceglie (`fine = true` in `[pixel_units]`): il direttore
  gioca col filtro acceso e trova il normale difficile da leggere. Valori in config: `fine`, `fine_scale = 0.5`,
  `fine_min_px = 1`.

## Lato dei blocchi a 1920 × 1080

| Zoom | Qualità alta (mondo a 1920×1080) | Qualità bassa (mondo a 960×540) |
|---|---|---|
| normale, 84 m | 3 px → 2 px (13 → 9 cm) | 2 px → 1 px (18 → 9 cm) |
| vicino, 35 m | 7 px → 4 px | 3 px → 2 px |
| lontano, 160 m | 2 px → 1 px | 2 px → 1 px |

A qualità bassa il mondo è disegnato a metà lato e poi allargato: un pixel del mondo è già 2 × 2 pixel dello schermo,
quindi anche a blocco 1 l'immagine resta a quadretti.

## Cosa regge a metà blocco

- Unità, edifici, scenografie, alberi, cespugli, erba e i loro contorni: stesso passaggio, solo con blocchi più piccoli.
  A blocco 1 il contorno è largo un pixel.
- Fumo, fuoco, pennacchi e scintille fanno blocchi propri solo da 1,5 px in su: a blocco 1 si disegnano come a filtro
  spento.
- Traccianti: con il filtro perdevano l'alone e il nucleo era largo un blocco, quindi a blocco 1 sarebbero stati un
  filo di un pixel. Corretto: a blocco 1 tengono alone e larghezza come a filtro spento.
- Icone, segni sulle unità e acqua non passano dal filtro: invariati.
- La griglia agganciata al suolo funziona uguale; a blocco 1 non c'è griglia da spostare.

Fuoco e traccianti non sono stati fotografati in azione: il controllo è sul codice.

## Costo (release, GTX 1080 Ti; due misure per modo, 4 s ciascuna)

| Scena | Normale | Fine |
|---|---|---|
| Sandbox, città, qualità alta | 12,4 ms | 11,4 ms |
| Sandbox, città, qualità bassa | 6,0 ms | 6,0 ms |
| Tappa a moduli (seme 1), qualità bassa | 4,0 ms | 3,95 ms |

«Fine» non costa nulla: il passaggio legge gli stessi pixel per qualunque lato di blocco. Sull'Intel UHD 770 non è
stato misurato qui, ma il lavoro è identico al «normale», quindi non dovrebbe cambiare.

## Foto (sandbox, 1920 × 1080, stessa inquadratura, gioco fermo)

- `sandbox-alta/` e `sandbox-bassa/`: `filtro-pixel-<zoom>-normale.png` e `-fine.png`, zoom normale, vicino, lontano.
  Nell'inquadratura normale ci sono il carro, la squadra e una banda di predoni.
- `confronto-<qualità>-<zoom>.png`: il centro della vista, normale a sinistra e fine a destra.
- `confronto-<qualità>-predoni.png`: la banda di predoni ingrandita.
- `impostazioni.png`: la schermata di pausa con la nuova riga.

Rifare: `RUSTLINE_PIXEL_PAIR=fine RUSTLINE_PIXEL_RUN=<cartella> rustline --sandbox --quality alta|bassa`, con una
copia di `config/game.toml` a 1920 × 1080 messa in `config/` e passata con `--config` e un percorso assoluto.
