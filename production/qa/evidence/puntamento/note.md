# Puntamento della coassiale (2026-12-20)

> **Superata il 2026-12-23** (il direttore: «spara solo quando è allineata con il cursore ... si "aggancia" ai piedi
> del soldato»): la coassiale non aspetta più la torretta e non aggancia più. La regola di oggi è in
> `design/carro.md` §4, le misure nuove in `production/qa/evidence/puntamento-2/` (solo sul PC).

Il direttore: «dopo un sacco di fix, la mitragliatrice coassiale é ancora impreciso da usare, e usando lo zoom dei
soldati, non colpisce nulla».

## Che cosa non andava

1. **Il cursore sul soldato disegnato cadeva sul terreno dietro di lui.** Il punto sotto il mouse si cercava solo nei
   voxel. Il raggio della telecamera passava attraverso la figura e toccava terra 2-4 m oltre l'uomo, e di lato
   quando il carro spara di traverso rispetto alla telecamera (pendenza 33-56°). La coassiale «aggancia» un predone
   solo entro 1,5 m da quel punto (`coax_snap_m`), quindi quasi mai. Con «unità grandi» la figura è alta 1,4 volte
   tanto, il punto cade ancora più lontano e quasi niente veniva colpito.
2. **La torretta puntava il terreno, non il predone agganciato.** Quando l'aggancio scattava, la coassiale era messa
   sul petto del predone, ma la torretta ruotava verso il punto a terra, e la coassiale spara lungo la linea della
   torretta. Un uomo a 1 m di lato veniva mancato.
3. **La mira al petto passava sopra l'uomo accucciato.** Il petto era a 1,5 m, mentre un uomo accucciato è alto
   1,17 m. In più il combattimento fissava la mira prima che i predoni pensassero, e un uomo trovato in piedi poteva
   accucciarsi in quel passo, prima del colpo: la sabbiera l'ha mostrato, ogni colpo passava 17 cm sopra la testa.
4. **La coassiale sparava mentre la torretta ancora girava.** I colpi andavano lungo la linea che si spostava, mentre
   il cursore e l'anello stavano già sull'uomo. Con 50°/s, un nuovo bersaglio dietro le spalle richiede fino a 3,6 s
   di rotazione.
5. **Il giocatore automatico della sabbiera non passava mai da qui.** Scriveva il punto di mira direttamente sul
   petto del predone (`At::LineToRaider(1.0)`), saltando il passaggio dallo schermo al mondo: le prove precedenti
   risultavano «buone» senza mai usare la strada del cursore.

## Che cosa fa ora

- `gunnery::cursor_aim` e `man_under_ray`: il raggio del cursore incontra prima la figura del predone, così come è
  disegnata (corpo × `world.fig_scale`, × `aids.fig_big_scale` con «unità grandi»), e la mira va ai suoi piedi.
  Vale per tutte le armi del carro, che leggono lo stesso punto: cannone, lanciafiamme, armi pesanti, missile
  filoguidato. Un uomo dietro un muro non si aggancia attraverso il muro. Si agganciano solo i predoni che la nebbia
  mostra.
- Con la coassiale premuta, anche un cursore entro `coax_snap_m` dai piedi di un predone porta la mira a lui: la
  torretta va sull'uomo, non a terra accanto.
- `gunnery::coax_lay`: la coassiale mira al petto dell'uomo accucciato (`body_h_m × crouch_k × aim_body_k`, 0,88 m),
  che sta dentro il corpo sia in piedi sia accucciato.
- `gunnery::coax_fires`: la coassiale spara solo quando la linea della torretta passa entro mezzo corpo
  (`body_r_m / 2`) dal punto di mira. Aspetta al massimo il tempo della rotazione.
- La simulazione non cambia: stesso corpo, stessa rosa, stesso danno, in entrambi gli stati della fanteria.

## Numeri

Prova `tests/coax_aim.rs`: cursore sulla figura disegnata, 12 direzioni attorno al carro, 3 altezze sulla figura,
2 pendenze della telecamera, 720 colpi per riga. «Prima» = la strada di prima (punto a terra, `combat::coax_mark`,
torretta sul punto a terra); «dopo» = la strada di ora.

| Bersaglio | Distanza | Prima, nessuno zoom | Prima, unità grandi | Dopo, entrambi |
|---|---|---|---|---|
| in piedi, fermo | 10 / 20 / 35 m | 16 / 17 / 16 % | 10 / 9 / 7 % | 100 / 100 / 95 % |
| accucciato | 10 / 20 / 35 m | 1,4 / 1,2 / 0,8 % | 4 / 3,5 / 3,5 % | 100 / 100 / 95 % |
| in corsa | 10 / 20 / 35 m | 16 / 15 / 15 % | 9 / 9 / 8 % | 100 / 100 / 95 % |

A 35 m il 5 % che manca è la rosa della coassiale a freddo (15 mrad: 0,53 m di semilarghezza contro 0,4 m di corpo),
oltre la sua gittata utile di 30 m.

## Nel gioco vero (sabbiera, filtro pixel F12 acceso)

Copione `RUSTLINE_SANDBOX_QA_SCENARIO=puntamento`. Il cursore è messo sullo schermo sopra la figura disegnata (al 60 %
della sua altezza) e letto dai comandi come il mouse; la telecamera è a 70° dalla linea di tiro; un predone fermo su
terreno libero a 10, 20 e 35 m. Colpi sul predone sotto il cursore / colpi sparati, raffica di 1,5 s:

| Qualità | Fanteria | 10 m | 20 m | 35 m |
|---|---|---|---|---|
| bassa | nessuno zoom | 7/7 | 7/7 | 7/7 |
| bassa | unità grandi | 7/7 | 7/7 | 3/7 |
| alta | nessuno zoom | 7/7 | 7/7 | 7/7 |
| alta | unità grandi | 7/7 | 5/6 | 7/7 |

I colpi persi sono la rosa: a 35 m e con la coassiale che in una raffica arriva a metà calore (la rosa si allarga col
calore). L'anello del mirino disegna proprio quella rosa. In tutti i casi la mira cadeva a 0,0 m dai piedi del
predone.

Foto: `sequenza/` (20 m, bassa, otto fotogrammi ogni 0,12 s, nessuno zoom e unità grandi); `foglio-*.png` (10, 20 e
35 m, quattro fotogrammi ciascuno, bassa e alta).

## Da decidere (non toccato)

- La coassiale arriva a metà calore in 1,5 s di fuoco e la rosa si allarga: è bilanciamento (f394840f), non mira.
