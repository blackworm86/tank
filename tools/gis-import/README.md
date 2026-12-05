# Mappe reali (tools/gis-import)

Disegna un luogo su OpenStreetMap, genera una mappa di gioco con il suo terreno, le strade, l'acqua, i boschi e gli
edifici, e giocala con `--gis`.

## Avvio

    python tools/gis-import/server.py

poi apri http://127.0.0.1:8791 (il server è solo locale). Disegna un riquadro (lato massimo 992 m), dagli un nome,
premi **Genera mappa** e, a fine lavoro, scegli la mappa e premi **Gioca**.

Solo da riga di comando (la stessa conversione, senza interfaccia):

    python tools/gis-import/convert.py --bbox 41.960103,12.793662,41.967297,12.803338 --name tivoli

Il gioco su una mappa già pronta:

    cargo run --profile fast -- --gis maps/gis/tivoli
    cargo run --profile fast -- --gis maps/gis/tivoli --map <cartella delle foto>   (le foto della mappa)

## Dipendenze

Python 3.11 o più recente, con **numpy**, **Pillow** e **requests** (requests serve solo alla rete; la prova offline non lo
usa). Nient'altro: niente GDAL. Il server non ha dipendenze.

    pip install numpy pillow requests

## Il pacco

`maps/gis/<nome>/` (ignorato da git): `pack.json` (il lato, gli assi, le fonti), `heights.f32` (il terreno, 1 m per
cella, float32), `water.u8` `wood.u8` `road.u8` `building.u8` (maschere, un byte per cella) e `vectors.json` (le sagome
degli edifici, le linee delle strade e dei corsi d'acqua).

## Fonti e crediti

- Terreno: AWS Terrain Tiles, PNG "terrarium" (senza chiave), zoom 15. Le fonti sono quelle elencate nel registro dei
  dati pubblici di AWS.
- Edifici, strade, acqua, boschi: © OpenStreetMap contributors, licenza ODbL 1.0. Le richieste portano un User-Agent
  generico (`rustline-gis-import/0.1`) e nessun dato dell'utente.
- La ricerca di un luogo passa dal server verso Nominatim, con lo stesso User-Agent.

## Limiti noti

- Un terreno più alto di `[gis] max_relief_m` (36 m) è compresso in verticale, con lo stesso fattore per tutto il luogo.
- Ogni edificio è un box: la sagoma a L o a corte diventa il suo rettangolo circoscritto, e un box con più di
  `road_share_max` della sua area sulla strada non è costruito.
- I multipoligoni (le relazioni OSM) sono presi solo per l'acqua e i boschi, e solo dove i loro anelli sono chiusi.
- Non c'è un DTM locale (GeoTIFF): il terreno viene solo da AWS.
- Il test di prova, `tools/gis-import/tests/test_convert.py`, è offline: `python -m unittest discover -s tools/gis-import/tests`.
