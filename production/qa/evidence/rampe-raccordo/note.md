# Rampe: il raccordo del terreno (2026-12-22)

(ffeca183 nella storia riscritta del 2026-12-22 è 48c14c55; il bordo dritto è 94e7878e.)

Richiesta del direttore: «triangolini scuri dove il terreno dovrebbe curvare dolcemente… voglio che i voxel si
raccordino con più precisione». Codice: `src/presentation/ramps.rs`, `assets/shaders/voxel_env_world.wesl`.

## Cosa era rotto

Ogni angolo di colonna aveva un'altezza sola, ma solo se le 4 colonne intorno differivano al massimo di 1 voxel.
Altrimenti l'angolo restava senza altezza e ogni colonna teneva la sua cima. Dove un pendio corre in diagonale, o
dove una colonna dolce tocca un muro, due colonne vicine disegnavano lo stesso bordo ad altezze diverse. Fra loro
restava un pezzo di muro triangolare: i triangolini scuri.

La sonda (`tests/ramp_seams.rs`, `probe_the_seams_of_real_stages`, seme 3) contava i bordi staccati fra colonne dolci:

| aspetto | prima | dopo |
|---|---|---|
| verde | 28 000 (ripidi 18 000, accanto a un muro 8 800, non naturali 1 100) | 0 |
| montagna | 15 000 | 0 |
| deserto | 6 400 | 0 |
| allagato | circa 10 000 | 0 |
| città | nessuna rampa | nessuna rampa |

Ritagli dei due tipi: `prima/tipo-1-diagonale-*.png`, `prima/tipo-2-accanto-parete-*.png`.

## Cosa cambia

- **Angoli per gruppi.** Le colonne naturali unite da lati dolci (salto di 1 voxel al massimo) formano un gruppo
  intorno all'angolo. Ogni gruppo ha la sua altezza: se le cime del gruppo differiscono, la più bassa. I muri di 2 o
  più voxel separano i gruppi e restano muri.
- **Due triangoli per colonna.** La diagonale passa per la coppia di angoli più vicini in altezza. Un pendio che
  scende su due assi taglia fino a 3 voxel (prima 1). Il taglio oltre 1 voxel è raro: circa lo 0,1% dei centri di
  colonna.
- **Normali lisce condivise.** Ogni angolo porta la pendenza del suo gruppo; la luce si fonde fra le colonne.
- La texture delle rampe passa a 16 byte per colonna (Rgba32Uint). La simulazione tiene le cime delle colonne.
- **Bordo dritto** (il direttore, 2026-12-22, dopo ffeca183: «Bordo dritto»). Una colonna naturale con un lato che
  scende di 2 voxel o più, verso qualunque colonna, è sul ciglio: resta piana alla sua cima, come un cubo. Ogni gruppo
  di cui fa parte tiene le cime a quell'angolo. Le pareti non si assottigliano più e il ciglio non ondeggia; il pendio
  dolce riparte dalla colonna dietro. Dove il pendio cambia quota contro il ciglio resta uno scalino di un voxel al
  massimo: quasi sempre una faccia intera di cubo, a volte un triangolo lungo una colonna. Una prima prova, che teneva
  in cima solo gli angoli sulla parete, faceva una sega di dentini lungo i cigli in diagonale: scartata
  (`confronto/bordo-dritto-*.png`).

## Prove

Sonda dopo il bordo dritto (seme 3): nessun bordo staccato fra colonne dolci lontano dai cigli; pareti di 2+ voxel
tutte intere (prima di ffeca183 nel verde 3 519 si assottigliavano e 524 sparivano); scalini sul ciglio, al massimo 1
voxel:

| aspetto | gradini interi | a triangolo |
|---|---|---|
| verde | 24 498 | 7 089 |
| montagna | 6 743 | 1 789 |
| deserto | 687 | 320 |
| allagato | 6 095 | 1 487 |

- Test (`tests/ramp_seams.rs`): due semi (3 e 77) per verde, deserto, allagato e montagna, zero bordi staccati se non
  gli scalini sul ciglio, alti un voxel al massimo, e ogni ciglio alla cima della sua colonna lungo tutta la parete;
  `a_wall_keeps_a_straight_rim_where_a_gentle_slope_meets_it` fallisce su ffeca183 (51 cigli storti); un
  cratere vero su un pendio del verde, zero bordi staccati e la texture rifatta nel riquadro uguale a quella
  ricostruita intera. I test sui casi piccoli falliscono sul codice vecchio, tranne quello del cratere piccolo, che
  resta come guardia; sulle tappe vere il codice vecchio dava le migliaia di bordi della tabella. Il gruppo che gira intorno a un argine
  profondo 3 voxel l'ha trovato la sonda nel deserto: con un taglio massimo di 2 voxel restava 1 bordo staccato.
- Foto (sul disco, non in git: `.gitignore` tiene fuori le immagini delle prove): `prima/<aspetto>/`, `dopo/<aspetto>/`
  (bordo dritto), `ffeca183/<aspetto>/` (prima del bordo dritto) e `scartato-dentini/<aspetto>/` (la prova scartata),
  stessi luoghi (`prima/<aspetto>/luoghi.txt`), vicino e alla distanza di gioco, filtro spento e acceso, 1920x1080;
  `*/cratere-*` dopo una carica da 4 kg sul pendio. Affiancate in `confronto/`: `<aspetto>-<luogo>-<vicino|gioco>.png`
  (prima | dopo), `bordo-dritto-<aspetto>.png` (prima | ffeca183 | dopo), `crateri-dopo.png`. Si rifanno con
  `RUSTLINE_RAMP_RUN=<cartella> RUSTLINE_FOG=0 RUSTLINE_RAMP_SPOTS=prima/<aspetto>/luoghi.txt rustline --moduli --test
  --biome <aspetto> --seed 3`.
- Diagonale: `confronto/diagonale-scelta-ad-bc-argine.png` mette a confronto l'argine del verde con la diagonale
  scelta colonna per colonna, sempre a-d e sempre b-c. Le tre foto sono uguali: il motivo a V su quell'argine è la
  forma delle sue tacche, non la diagonale.

## Costo

Prova A/B: la build vecchia (061b7b6a) e la nuova, alternate, stessa tappa (seme 3), 1920x1080, GTX 1080 Ti, giro
di misura del filtro pixel (`RUSTLINE_PIXEL_RUN`). Altre sessioni compilavano sulla stessa macchina: le singole
misure vanno da 7 a 17 ms nella stessa scena, quindi contano le mediane.

| tappa, qualità | prima, filtro acceso | dopo, filtro acceso | prove per lato |
|---|---|---|---|
| montagna, alta | 15,4 ms | circa 17 ms | 7 / 6 |
| montagna, «bassa» | 12,3 ms | 9,3 ms | 5 / 5 |
| verde, «bassa» | circa 10 ms | circa 9 ms | 4 / 4 |

A «bassa» non c'è un costo distinguibile dal rumore, quindi le normali lisce restano accese anche lì. In montagna ad
alta la mediana sale di circa 1,5 ms, dentro il rumore. Per contenerlo, lo shader prova il taglio solo fin dove scende
la colonna (`ramp_deep`): quasi tutte le colonne solo nel voxel di cima, come prima. Le foto restano identiche (le
sole differenze sono l'erba che ondeggia). Sull'Intel UHD 770 non ho potuto provare: serve la prova del direttore.

### Tempo della GPU (dopo il bordo dritto)

Il tempo per fotogramma mescola CPU e GPU, e la CPU qui è carica delle compilazioni delle altre sessioni. Con
`RUSTLINE_GPU_TIME=1` il gioco misura il tempo della GPU per passaggio (query di tempo, `src/lib.rs`) e il giro delle
rampe lo stampa (`RUSTLINE_RAMP_TIME_ONLY=1`: solo i tempi). Montagna, alta, 1920x1080, 4 giri alternati, medie
(`costo-ab.txt`, serie 4):

| build | fotogramma | passaggio opaco 3D (GPU) | GPU in tutto |
|---|---|---|---|
| 7219d560 | 16,05 ms | 6,44 ms | 8,60 ms |
| texture divise | 15,93 ms | 6,30 ms | 8,40 ms |
| rampe spente | 15,36 ms | 5,39 ms | 7,48 ms |

Le rampe costano circa 1 ms di GPU sui circa 8,5 della GPU, ma il fotogramma è limitato dalla CPU (vsync spento): a
rampe spente resta a 15,4 ms nelle stesse condizioni. Le texture divise portano la lettura del percorso caldo da 16 a
8 byte per colonna (cima e cali in una, pendenze in un'altra letta solo dove il raggio colpisce): sulla 1080 Ti non si
vede, sull'Intel UHD 770 la memoria è condivisa con la CPU. Le foto restano identiche. Per portare la montagna sotto
16,6 ms con margine il lavoro è sulla CPU (simulazione e preparazione del disegno), non sul terreno.

## Punti aperti

- **Scalini a triangolo sul ciglio.** Dove il pendio dolce cambia quota contro un ciglio, lo scalino si chiude in
  una colonna (verde: 7 089). Toglierli del tutto vorrebbe dire continuare lo scalino lungo tutta la curva di livello
  fino a un'altra parete, e i pendii tornerebbero a gradini quasi ovunque.
- **Segni sulle cime.** Il segnalino d'ordine (`ground_y`, squad_view.rs) e gli effetti d'impatto stanno sulla cima
  della colonna, non sulla superficie disegnata: fino a 1 voxel quasi ovunque, fino a 3 nei rari tagli profondi.

## Segni sul suolo disegnato

Il segnalino d'ordine, gli effetti vicini al suolo (sbuffi, bagliori) e i capi delle traccianti stavano sulla cima
della colonna, che la simulazione usa: fino a un voxel sopra il suolo disegnato, di più sui tagli profondi.
`RampField::sit_m` li abbassa del calo sotto la cima quando stanno sulla cima, e il calo svanisce entro
`SIT_FADE_M` (1 m) più in alto, così fumo e fiamme alti restano dove sono. Prova: `segni/<aspetto>/segni-*.png`,
segnalino e bagliore su una colonna che cala di 0,25 m, a 5 m e più dal cratere; in montagna l'anello poggia sul
pendio.

## Neve e campi

La neve della montagna restava a gradini accanto alla terra liscia. Non è ripida: su 568 927 colonne di neve (seme 3,
cima media 99,7 voxel) il salto massimo verso i vicini è 0/1/2/3/4+ voxel nell'87,3 / 8,8 / 0,5 / 1,7 / 1,6 % dei
casi, come il resto del suolo (84,8 / 10,1 / 0,8 / 1,7 / 2,7 % su 737 382 colonne). Era esclusa per errore: il mondo
prendeva i tipi dei materiali (`world.set_kinds`, src/world/modular.rs) prima che fossero tinti la neve
(`GRASS~e9edf1`), il letto di terra dei corsi, la terra arata, i solchi, il grano e il muro a secco; per il mondo
erano vuoti e le rampe li trattavano come costruito. La correzione rilegge i tipi dopo l'ultima tinta. Prove:
`the_mountains_snow_is_ground_to_the_world` e `the_greens_fields_are_ground_to_the_world` (tests/ramp_seams.rs),
rosse prima e verdi dopo; tutte le prove delle giunture restano verdi. Foto: `neve/<aspetto>/`, confronti
`confronto/neve-{montagna-ripido,montagna-accanto-parete,verde-bordo-costruito,verde-pendio}-{vicino,gioco}.png`
(a sinistra 94e7878e, a destra con la correzione).

Effetti collaterali: anche campi e letti dei corsi ora fanno rampa; `natural_top` (src/systems/destruction.rs) sotto
la neve trova il suolo un voxel più in alto, cioè la neve stessa, che ora conta come suolo.
