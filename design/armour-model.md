# Corazze, colpi e facce: il modello nuovo

Stato: **approvata** (2026-12-02), con le armi leggere secondo la (b): un graffio minimo (`arm_graze`, 5 %). Dal regista: "Approvo, (b), ma voglio provare il nuovo sistema di danni in JS, prima di girarlo su rust!": prima la prova nel JS (iterazione 193, con il poligono di tiro), poi il Rust. Dal regista: "ragioniamo su corazze, tipi di colpi e facing. al momento
come sono modellate queste cose? come sono calcolati i colpi, i calibri, quando rimbalzano, come funzionano le
corazze?", poi "Sì, proponi".

Dove si fa: prima nel JS, come prova chiesta dal regista (iterazione 193); poi nel Rust, che ne è la versione di produzione. I mezzi nemici non sono ancora
portati: il modello entra con loro, nelle fasi P6+. Il primo passo (C1) si può fare subito sul nostro carro.

## 1. Il modello di oggi e cosa non va

Il JS ha due regole diverse.

- **I mezzi nemici:** una classe (leggera 10 mm, media 40, pesante 100 di fronte; fianco 60 %, retro 40 %,
  tetto 25 %). La penetrazione è divisa per lo spessore della faccia:
  - da 1 in su perfora;
  - per AP e HEAT, tra 0,7 e 1 è un'ammaccatura (al massimo il 30 % del danno), sotto 0,7 un rimbalzo (4 %);
  - HE, schegge e proiettili graffiano.
- **Il nostro carro:** nessuna penetrazione, solo moltiplicatori per faccia (fronte 0,5, fianco 1, retro 1,7,
  tetto 1,4), più i moduli.
- **La faccia** si sceglie per settori fissi: fronte ±45°, retro ±45°, il resto fianco. Il tetto si sceglie se il
  colpo scende ripido.

Il Rust ha solo i moltiplicatori del nostro carro, e solo per le armi leggere. Ha però la penetrazione in mm nei
voxel: l'AP scava un tunnel, e ogni materiale ha i suoi mm.

Cosa non va:

1. Due regole: un RPG e un cannone anticarro contro il nostro fronte differiscono solo per il danno base.
2. Niente angolo: il rimbalzo dipende dal rapporto penetrazione/spessore, non dall'inclinazione. Non esistono piastre
   inclinate né colpi di striscio.
3. Un gradino: l'ammaccatura arriva al massimo al 30 % del danno, poi a rapporto 1 il danno salta al 100 %.
4. Perforare toglie solo punti vita: un mezzo non perde i cingoli, il motore, il cannone o l'equipaggio.
5. Scafo e torretta sono un pezzo solo, e la faccia non dipende da dove il colpo tocca.
6. Il giocatore non vede se il colpo caricato passerà: deve indovinarlo dai numeri che appaiono dopo.

## 2. Cosa prendo dai giochi simili

Note dalla mia conoscenza dei giochi, non da una ricerca nuova; se servono fonti, si fa una ricerca a parte.

- **Company of Heroes:** la perforazione è una probabilità (penetrazione contro corazza) e il retro è più debole. Il
  giocatore impara a girare intorno al mezzo senza leggere un millimetro. *Prendo:* l'esito probabile e leggibile.
- **Men of War e Gates of Hell:** millimetri veri, piastre inclinate, perdita con la distanza; un colpo che passa
  rompe cingoli, motore, cannone o uccide un uomo dell'equipaggio, che si può riparare o sostituire. *Prendo:* le
  piastre inclinate e i componenti.
- **Steel Division e WARNO:** un valore di corazza per faccia, l'HEAT che non perde con la distanza, l'AP sì. È vicino
  al nostro modello di oggi. *Prendo:* le due curve diverse di AP e HEAT.
- **War Thunder:** simulazione completa, troppo per un gioco a vista isometrica. *Prendo:* due idee. Il mirino che
  colora la piastra (perfora, forse, no). Il colpo che non rimbalza su una piastra molto più sottile del suo calibro
  (overmatch).

## 3. Le regole proposte

### 3.1 Una regola per tutti i mezzi

Il nostro carro, i mezzi alleati e quelli dell'Orda seguono la stessa regola. I moduli del nostro carro diventano
millimetri e piastre (3.10), non moltiplicatori.

### 3.2 Le piastre

Ogni mezzo ha due scatole: **scafo** e **torretta** (i mezzi senza torretta ne hanno una sola). Ogni scatola ha le sue
facce: fronte, fianco, retro, tetto, fondo. La torretta ha anche il mantello del cannone.

Ogni faccia ha **spessore in mm** e **inclinazione in gradi** (0° verticale). Le facce della torretta girano con la
torretta.

Valori di partenza, da regolare:

| Mezzo | Scafo fronte | Fianco | Retro | Tetto | Torretta fronte | Torretta fianco/retro |
|---|---|---|---|---|---|---|
| Moto, buggy | 4 | 4 | 4 | 2 | - | - |
| Tecnica, jeep | 8 @ 30° | 6 | 6 | 3 | scudo 10 | - |
| Camion blindato | 20 @ 40° | 15 | 10 | 6 | - | - |
| Semicingolato, carro leggero | 30 @ 50° | 18 | 12 | 8 | 30 @ 20° | 18 |
| Cacciacarri, semovente | 60 @ 45° | 25 | 15 | 10 | 50 | 20 |
| Carro rottame dell'Orda | 70 @ 55° (rottami saldati) | 35 | 20 | 12 | 80 @ 30° | 35 |
| Carro del Capo | 100 @ 55° | 50 | 30 | 15 | 120 @ 30° | 50 |
| Il nostro APC (scafo base) | 35 @ 60° | 25 | 15 | 10 | 40 @ 30° | 20 |

Lo spessore effettivo di una piastra da 35 mm a 60°, colpita in piano, è 70 mm: il fronte inclinato fa il lavoro.

### 3.3 Dove colpisce

Il proiettile ha già una traiettoria vera (gravità e passi brevi). Quando entra nel raggio del mezzo:

1. Si interseca il segmento dell'ultimo passo con le due scatole orientate; la prima toccata dà **scatola e faccia**.
2. Il punto d'impatto dà anche l'**altezza**: in basso sul fianco ci sono i cingoli (3.8).
3. Un colpo che arriva da dietro un muro ha già perso penetrazione nel tunnel dei voxel (`pen_left` di `ap_tunnel`):
   contro il mezzo usa quello che resta.

Le armi a dado (fucili, mitragliatrici) non hanno un proiettile: per loro la faccia si sceglie come oggi dalla
direzione del tiratore, e l'altezza a caso nella sagoma.

### 3.4 L'angolo

- θ è l'angolo tra la direzione del colpo e la normale della piastra, in 3D. Comprende sia l'inclinazione della
  piastra sia l'angolo orizzontale tra tiratore e faccia.
- Normalizzazione: l'AP "morde" la piastra e raddrizza un poco, quindi θn = max(0, θ − norm) (norm 5° per l'AP, 2°
  per l'APCR, 0 per l'HEAT).
- Spessore effettivo: **t_eff = t / cos(θn)**, con cos limitato a 0,1 (al massimo 10 volte lo spessore).

### 3.5 Il rimbalzo dipende dall'angolo

- Ogni tipo di colpo ha un **angolo di rimbalzo**: AP 70°, APCR 68°, HEAT 80° (la spoletta non scatta), proiettile
  60°. L'HE non rimbalza mai: scoppia sulla piastra.
- La probabilità sale lineare da 0 a 1 tra (angolo − 5°) e (angolo + 5°), tirata con `rng()`.
- **Overmatch:** se il calibro è almeno 3 volte lo spessore nominale, non rimbalza (un 75 mm su una buggy).
- Un rimbalzo non fa danno strutturale. Il proiettile riparte deviato con metà velocità e può colpire altro (si
  vede e si sente).

### 3.6 Perfora o no

- Penetrazione alla distanza d:
  - AP: `pen(d) = pen0 · max(ap_min, 1 − d / ap_falloff)`;
  - APCR: lo stesso con una perdita più ripida;
  - HEAT: costante.
- Variazione di colpo in colpo: `pen_eff = pen(d) · (1 + (rng() − 0.5) · 2 · pen_var)` (pen_var 0,08).
- **Perfora se pen_eff ≥ t_eff.** Vicino al limite l'esito è una probabilità, non un gradino: con ±8 %, da 0,92 a
  1,08 volte lo spessore passa da "mai" a "sempre".

### 3.7 Se non perfora

| Colpo | Danno alla struttura | Altro |
|---|---|---|
| AP, APCR | 5 % ("assorbito") | 15 % di danneggiare un componente esterno (cingoli se basso, ottiche se in torretta) |
| HEAT | 8 % | consuma la corazza reattiva della faccia, se c'è |
| HE | `he_k · min(1, pen_he / t_eff)` (he_k 0,3) | 30 % su un componente esterno; sul tetto sottile spesso perfora davvero |
| Schegge, proiettili | `min(1, pen / t_eff)²` | ottiche e cingoli, raramente; inchiodano l'equipaggio a portelli aperti |

### 3.8 Se perfora

- Danno alla struttura: `dmg · dk_tipo_veh · k_pen`, con **k_pen = 0,6 + 0,4 · min(1, (pen_eff − t_eff) / t_eff)**.
  Un colpo che passa appena fa il 60 %; uno che ha il doppio della penetrazione necessaria fa il 100 %. Il fronte
  conta anche quando l'RPG passa ovunque.
- Poi si tira un **componente**, con probabilità `crit_ch · k_pen` (crit_ch 0,4), scelto tra quelli dietro la piastra:

| Piastra colpita | Componenti dietro (peso) |
|---|---|
| Scafo fronte | pilota 3, trasmissione e cingoli 2, munizioni 1 |
| Scafo fianco, in basso | cingoli 4 |
| Scafo fianco, in alto | munizioni 2, equipaggio 2, motore 1 |
| Scafo retro | motore 4, carburante 1 |
| Torretta | cannone 2, cannoniere 2, capocarro 1, munizioni 1 |
| Tetto | motore 2, equipaggio 2, munizioni 1 |

### 3.9 I componenti

Ogni componente ha due stati, danneggiato e distrutto (il secondo colpo):

- **Cingoli o ruote:** immobile finché l'equipaggio non ripara (`repair_tracks_s`, 20 s) o arriva un geniere.
- **Motore:** velocità × 0,4 e il 25 % di prendere fuoco (il fuoco del Rust). Distrutto, si ferma.
- **Cannone:** non spara per `gun_jam_s` (10 s). Distrutto, niente cannone; la coassiale resta.
- **Munizioni:** il 20 % di esplodere, e il mezzo è perso con una colonna di fuoco. Altrimenti brucia una parte dei
  colpi.
- **Equipaggio** (un uomo ferito o perso):
  - pilota: più lento a sterzare;
  - cannoniere: la torretta gira più piano e la mira peggiora;
  - capocarro: sul nostro carro **il raggio radio si accorcia**, così la meccanica radio entra nel combattimento.
- Il nostro carro ripara i componenti danneggiati da sé, piano, da fermo. Quelli distrutti si riparano solo in
  officina.

### 3.10 Il nostro carro e i moduli

- **Livelli di corazza:** aggiungono mm a ogni faccia (per esempio +10 % del fronte per livello; al retro metà).
- **Lama:** +25 mm sulla parte bassa del fronte.
- **Minigonne:** una piastra distanziata sui fianchi. Contro l'HEAT vale 60 mm (la carica scoppia prima); contro
  l'AP 8.
- **Gabbia antirazzo:** il 45 % di fermare un razzo HEAT prima della piastra (esplode fuori, danno da HE).
- **Corazza reattiva:** blocchetti per faccia (fronte 3, fianchi 2 per lato). Contro l'HEAT +200 mm, contro l'AP
  +20; ogni blocchetto si consuma.
- **Scafo coperto:** non è più un moltiplicatore (`hd_taken`). Se la cresta copre lo scafo, il proiettile tocca solo
  la torretta, per geometria.

### 3.11 Le armi leggere contro il nostro carro

Oggi il 12 % del loro danno passa sempre. Con la regola nuova non perforano mai, quindi i predoni con i fucili non
possono più logorare il carro. Due strade, **da decidere**:

- **(a) Realistica:** non fanno danno alla struttura; colpiscono ottiche, cingoli (raramente) e il capocarro se il
  portello è aperto. Il carro è un rifugio; la minaccia vera sono RPG, cannoni, mine e bombe.
- **(b) Di gioco:** un graffio minimo resta (il 3-5 %), per non rendere inutile la fanteria nemica leggera.

### 3.12 I tipi di colpo

| Colpo | Penetrazione (vicino) | Perdita | Norm. | Rimbalzo | Sulla fanteria |
|---|---|---|---|---|---|
| Proiettile | 4 | forte | 0 | 60° | pieno |
| Mitragliatrice pesante | 18 | forte | 0 | 62° | pieno |
| HE (cannone) | 15 (scoppio sulla piastra) | nessuna | - | mai | pieno, area |
| Schegge (FRAG) | 4 | - | - | mai | area larga, oltre i ripari leggeri |
| AP (25/75/105) | 45/110/140 | `ap_falloff` 400 m, minimo 40 % | 5° | 70° | poco |
| APCR, nuovo (officina) | 1,4 × AP | ripida, 250 m, minimo 30 % | 2° | 68° | poco |
| HEAT (RPG, lanciarazzi) | 120/180 | nessuna | 0° | 80° | poco, area piccola |
| Incendiario | - | - | - | - | fuoco; sui mezzi solo motore e equipaggio con i portelli aperti |

L'APCR è facoltativo: un colpo da officina per chi vuole bucare il carro del Capo da vicino.

## 4. Leggibilità (il punto più importante)

1. **Il lettore di corazza nel mirino.** Quando il mirino è su un mezzo, la sagoma prende il colore della piastra
   che il colpo caricato toccherebbe da qui:
   - **verde:** perfora quasi sempre (≥ 80 %);
   - **giallo:** forse (20-80 %);
   - **rosso:** no, o rimbalzo probabile.

   Accanto compare la percentuale. Insegna da solo ad aggirare, a cambiare colpo e ad avvicinarsi.
2. **Le scritte sull'esito:** RIMBALZO (grigio), NON PERFORA (grigio), PERFORATO (bianco), poi il componente in giallo
   (CINGOLO!, MOTORE!, CANNONE!, PILOTA FERITO). L'esplosione delle munizioni ha la sua scena.
3. **I segni sul mezzo colpito:** cingolo srotolato, fumo dal motore, cannone storto, portello aperto. Si vede da
   lontano che è immobile.
4. **Il pannello del carro:** il nostro mezzo visto dall'alto con le piastre colorate per spessore e i componenti
   danneggiati (come la scheda di un mezzo in Men of War).
5. **I colori dei proiettili** (iterazione 192) restano quelli: il giocatore vede che tipo ha sparato e che tipo gli
   arriva.

## 5. Formule riassunte

```
θ      = acos(|dir · n|)                             angolo d'impatto, 3D (n: normale della piastra inclinata)
θn     = max(0, θ − norm_tipo)
t_eff  = t / max(0.1, cos θn)
p_ric  = clamp((θ − (ang_ric − 5°)) / 10°, 0, 1)    0 se calibro ≥ 3 · t (overmatch); HE mai
pen_d  = pen0 · max(min_tipo, 1 − d / falloff_tipo)  (HEAT: pen0)
pen_e  = pen_d · (1 + (rng − 0.5) · 2 · pen_var)
perfora: pen_e ≥ t_eff
k_pen  = 0.6 + 0.4 · min(1, (pen_e − t_eff) / t_eff)
danno  = dmg · dk_tipo_veh · k_pen                   (se perfora)
p_comp = crit_ch · k_pen
```

## 6. Casi limite

- **Un colpo sullo spigolo tra due facce:** vale la faccia della prima intersezione; a parità, la più sottile.
- **Un colpo da sotto (mina, cratere):** c'è la faccia fondo, sottile (10-15 mm per tutti). Le mine diventano
  pericolose davvero.
- **Un mezzo in acqua fino allo scafo:** il colpo che entra in acqua perde la penetrazione in 2 m (AP) o scoppia
  (HE, HEAT). Resta la sola torretta.
- **Un rimbalzo che torna verso chi spara:** può colpirlo. Raro, e divertente.
- **Il fuoco amico** segue la stessa regola (iterazione 125).
- **Un relitto:** si colpisce con la stessa regola, ma non ha componenti. Resta una copertura.

## 7. Valori da regolare (in `config/armour.toml`)

- Le piastre di ogni mezzo (mm e gradi) e le scatole (dimensioni, altezza dei cingoli).
- Per ogni tipo di colpo: `pen0`, `falloff`, `min`, `norm`, `ang_ric`, `dk_*_veh`, `dk_*_inf`.
- `pen_var`, `crit_ch`, `he_k`, i pesi dei componenti per piastra.
- `repair_tracks_s`, `gun_jam_s`, la probabilità di esplosione delle munizioni e d'incendio del motore.
- I valori dei moduli (mm per livello, minigonne, gabbia, corazza reattiva).

## 8. Criteri di accettazione (test nel Rust)

1. Un AP da 110 contro 100 mm a 0° perfora in più della metà dei tiri. A 45° (t_eff 141) non perfora mai.
2. Un AP a θ = 75° rimbalza in più della metà dei tiri; a 60° mai. L'HE non rimbalza mai.
3. L'HEAT perfora alla stessa probabilità a 10 e a 300 m; l'AP no.
4. Un 75 mm su una piastra da 8 mm a 80° non rimbalza (overmatch).
5. Il nostro carro e il carro rottame, con le stesse piastre, danno lo stesso esito sullo stesso colpo.
6. Un colpo nel fianco basso, se perfora e tira il componente, rompe i cingoli: il mezzo non si muove.
7. Con il seme fisso gli esiti sono identici di esecuzione in esecuzione.
8. Il lettore nel mirino dà, su 1000 tiri simulati, la stessa percentuale degli esiti veri entro ±5 punti.

## 9. In quali passi

| Passo | Cosa | Prova |
|---|---|---|
| **C1** | La regola (piastre, angolo, rimbalzo, perforazione) sul nostro carro, al posto dei moltiplicatori; i moduli come mm. | Test 1-5 sul nostro carro; i colpi dell'Orda lo trattano per faccia. |
| **C2** | I mezzi nemici con le loro scatole e piastre, quando sono portati (P6+). | Test 5; screenshot dei colpi con le scritte. |
| **C3** | I componenti, le riparazioni e i segni sul mezzo. | Test 6; screenshot di un cingolo rotto. |
| **C4** | Il lettore di corazza nel mirino e il pannello del carro. | Test 8; screenshot del mirino verde, giallo e rosso. |

L'IA dell'Orda (design/enemy-ai.md, "aggira e finisci") usa lo stesso lettore per scegliere da dove tirare con
l'RPG: dal fianco o da dietro, mai dal fronte del carro.

## 10. Da decidere

1. Le armi leggere contro il nostro carro: (a) realistica o (b) un graffio minimo (3.11).
2. Le esplosioni delle munizioni: perdere il nostro carro in un colpo solo è fine della partita. Il nostro ha
   munizioni protette (5 % invece di 20 %), o vale per tutti?
3. L'APCR: lo aggiungiamo all'officina ora o dopo?
4. La scheda del mezzo (4.4): solo per il nostro carro, o anche per i nemici selezionati?
