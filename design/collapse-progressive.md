# Il crollo progressivo degli edifici (bozza per l'approvazione)

Data: 2026-12-02. Stato: **bozza**, da approvare. Riguarda il porting Rust (P3 fatto, vedi
[porting-plan.md](../production/porting-plan.md), Stato P3) e la sua base, lo spike
[S4-SOLVER.md](../prototypes/rustline-voxel-spike-2026-11-27/S4-SOLVER.md). Questo documento non cambia codice.
L'implementazione la farà un'altra sessione, a passi (§10), con la prova di `--collapse` (§8).

## 1. Cosa si vuole e cosa succede oggi

**Cosa si vuole.** Un palazzo colpito alla base crolla come in una demolizione controllata:
- le colonne di un piano cedono;
- la parte sopra scende quasi dritta;
- ogni piano che arriva schiaccia quello sotto, e i solai si impaccano uno sull'altro;
- resta un cumulo dentro l'impronta o poco fuori, alto una frazione dell'edificio.

Un edificio tagliato da un lato solo si inclina un poco verso il taglio, poi scende anch'esso per lo più in verticale.

**Cosa succede oggi** (`--collapse`, screenshot `porting-p3-fall.png`). La parte sopra il taglio si stacca in blocchi
rigidi di 8 m. I blocchi fanno perno sulle colonne rimaste e si aprono "a banana". La torre finisce a terra verso sud,
distesa per tutta la sua lunghezza.

### Le quattro cause, verificate nel codice

1. **Un solo strato cede, e tutto quello sopra diventa un pezzo solo.**
   - In `statics::fail` (`src/world/statics.rs:398-468`) uno strato che ribalta fa cedere *tutte* le sue sezioni
     (`fails = tip || crush > 1.0 || mom > 1.0`).
   - Una piastra spezzata fa cedere tutte le sezioni della piastra, perché il momento è sommato su tutta la piastra
     (`p_mom[pl]`).
   - Poi `collapse::analyse` rifà il riempimento (`flood`). Tutto quello che sta sopra lo strato ceduto è *un*
     componente staccato (`fallen`).

   Nel taglio di `--collapse` (fila sud dei pilastri del piano terra):
   - lo sbalzo di 4 m del solaio del primo piano porta i pilastri sud degli 11 piani sopra;
   - la piastra si spezza, cede lo strato intero e si stacca tutta la torre sopra.
2. **I pezzi ignorano i piani.**
   - `collapse::recipes` (`src/world/collapse.rs:810-867`) taglia un componente di più di `big_voxels` (8.192) su una
     griglia di `big_side` = 32 voxel (8 m), con l'origine a caso su ogni asse.
   - I tagli orizzontali cadono a metà dei pilastri o dentro un solaio.
   - I pezzi nascono fermi (`spawn_piece(..., Vec3::ZERO, ...)`, `src/systems/destruction.rs:286`), impilati e non
     legati fra loro. Quelli sopra i monconi nord ci si appoggiano, quelli sopra il vuoto a sud cadono: è il perno.
3. **Rapier muove corpi rigidi, che si rompono solo negli urti.**
   - `physics::after_step` (`src/systems/physics.rs:751-763`) segnala un urto quando la velocità del punto di
     contatto più profondo salta di almeno `break_v` = 3 m/s.
   - Solo allora `destruction::impacts` rompe il pezzo vicino al punto e, sul mondo, scava un cratere.
   - Un pezzo alto 8 m che ruota lentamente su un moncone non supera mai la soglia: resta intero e fa leva.
4. **Manca il carico dinamico.**
   - Un pezzo che cade è un corpo Rapier, non voxel del mondo: la statica dell'edificio non lo sente.
   - Il solo effetto sul piano sotto è il cratere d'urto, che toglie voxel e fa ripartire l'analisi. L'analisi però
     vede di nuovo pesi statici, dopo uno scricchiolio di 0,35-1,05 s (`collapse_delay`).
   - Un solaio che cade non sovraccarica le colonne sotto, e il crollo non si propaga piano per piano.

Una quinta cosa: la statica del JS divide il carico di uno strato *in parti uguali* fra i suoi voxel portanti
(`statics.rs:468`, "shared evenly"). Così non vede che, tolta la fila sud, la fila di mezzo porta quasi tutto il peso
(§3.2).

## 2. Il modello in breve

L'edificio è una pila di **piani**. Un piano è il suo solaio più le colonne o i muri che ci stanno sopra, fino al
solaio successivo. Le colonne sono l'anello debole.

```
  integro            cede il piano 0        schiacciamento         fine
  ┌──────┐           ┌──────┐               ┌──────┐
  │  11  │           │  11  │  ↓ v          │  11  │  il blocco
  │ ...  │           │ ...  │               │ ...  │  scende dritto
  │   1  │           │   1  │               │   4  │
  │   0  │  colpo    ╞══════╡ ← cedono      ╞▒▒▒▒▒▒╡ ← piano 3 schiacciato   ┌──┐ piani intatti
  ┴──────┴           ┴      ┴ le colonne    ▒▒▒▒▒▒▒▒ solai impaccati      ▒▒▒▒▒▒▒▒▒▒ cumulo
```

1. **Il controllo del piano** (§3) decide sul thread di lavoro, dopo la statica del JS, se un piano cede tutto,
   cede da un lato (cerniera) o regge.
2. **Il blocco che cade** (§4): tutto quello che sta sopra il piano ceduto diventa *un solo* corpo cinematico. È
   fatto dei suoi piani (un pezzo ciascuno), che si muovono insieme. Non è un mucchio di pezzi slegati: non si
   piega, non fa perno. Lo muove un integratore nostro, una funzione pura, non Rapier.
3. **Lo schiacciamento** (§4.3): quando il blocco tocca il piano sotto, uno dei due piani a contatto si schiaccia,
   secondo l'energia (il primo dei due nell'ordine di §4.3):
   - il piano sotto (schiacciamento verso il basso);
   - oppure il piano più basso del blocco, quando sotto c'è il suolo o il cumulo (schiacciamento verso l'alto).
   Il piano schiacciato si appiattisce: il solaio resta solaio, le colonne diventano macerie (una parte resta sotto
   il solaio, una parte esce dal fronte e fa la gonna del cumulo). Il blocco perde la velocità che l'energia dice e
   prosegue.
4. **La fine** (§4.5): quando l'energia non basta più, il blocco si ferma.
   - Le macerie si versano a cumulo.
   - I solai impaccati e i piani rimasti intatti tornano a Rapier come pezzi interi, pochi e grandi, e si posano
     con le regole di P3.
5. **Il carico d'impatto** (§5): un pezzo Rapier che cade su un solaio del mondo (crolli parziali, colpi) passa
   alla statica il suo carico dinamico. Le colonne sotto lo sentono e possono cedere subito, senza scricchiolio.
6. **I crolli parziali** (uno sbalzo, l'angolo della casa) restano a Rapier come oggi, ma i pezzi nascono per piano
   (§6).

Perché un corpo cinematico per il blocco, e non Rapier:
- il crollo di una demolizione è quasi tutto verticale e lo descrive bene un modello a una dimensione per piani,
  quello di Bažant (crush-down e crush-up), più una rotazione (§4.4);
- costa poco, è deterministico, si prova con `cargo test` senza Rapier, e ha una manopola per ogni cosa che si vede.

Rapier resta dove serve: schegge, solai finali, pezzi dei crolli parziali, ribaltamento oltre il tetto (§4.4).

## 3. Il controllo del piano

### 3.1 I piani di una zona

- Il generatore conosce già le quote dei solai (`structures.rs`: torre `g + f × storey`, case a scatola, casa con
  solai di legno). Le scrive nella `Zone`, come elenco di fasce di solaio in voxel.
- Il piano k va dal fondo del solaio k al fondo del solaio k+1. Il tetto e ciò che sta sopra l'ultimo solaio fanno
  parte dell'ultimo piano.
- Una zona senza solai (la torre dell'acqua, le zone-macerie) non ha piani: per lei resta tutto come in P3.
- All'analisi della zona intatta si registra, per ogni piano, la **capacità di partenza** C0_k: la somma dei `load`
  dei voxel portanti, nello strato più debole delle sue colonne. Serve al fattore dinamico (§3.3).

### 3.2 La regola della leva (solaio rigido)

`statics::fail` calcola già, strato per strato, le sezioni portanti con capacità, centro e area, il carico che
scende e il baricentro di ciò che sta sopra (`wx / wt`, `wz / wt`). Per gli strati delle colonne di ogni piano le
restituisce in una lista (un parametro d'uscita in più, nessun calcolo nuovo).

Sullo strato più debole del piano k il carico W del blocco sopra si ripartisce sulle sezioni come su un gruppo di pali
sotto un plinto rigido (la formula dei gruppi di pali e di bulloni):

```
P_i = W_d × ( A_i / ΣA  +  e_x × x_i × A_i / I_z  +  e_z × z_i × A_i / I_x )

  A_i       area della sezione i (voxel)
  x_i, z_i  centro della sezione, rispetto al baricentro delle sezioni
  I_x, I_z  Σ A_i × z_i², Σ A_i × x_i²
  e_x, e_z  scarto del baricentro del blocco da quello delle sezioni
  W_d       carico dinamico (§3.3)
```

- Un `P_i` negativo è trazione: quella sezione non porta niente e si toglie dal calcolo.
- Una sezione con `P_i > C_i` (capacità con il danno, come in `fail`) si schiaccia. Si ricalcola con le sezioni
  rimaste, al più `storey_iter` volte.

Il risultato, per ogni piano con almeno una sezione perduta o schiacciata:
- **Regge**: le sezioni rimaste portano il carico e il baricentro sta nel loro contorno.
- **Cede tutto**: nessuna sezione regge, oppure il baricentro esce dal contorno di quelle che reggono e anche
  queste, caricate sul bordo, si schiacciano.
- **Cerniera**: le sezioni da un lato reggono, ma il baricentro esce dal loro contorno di più di `statics_tip`. Il
  blocco gira sul bordo del contorno più vicino al baricentro (§4.4).

**La torre di `--collapse`, a mano.**
- Un piano pesa 9.248 unità (346,8 t). Sulla base dei pilastri del piano terra stanno 110.976 unità.
- Intatta: 9 pilastri da 64 voxel × 400 fanno 230.400. Utilizzo 0,48.
- Tagliata la fila sud: il baricentro (5 m) cade sulla fila di mezzo, e la leva le dà tutto il peso. Utilizzo 1,45:
  si schiaccia.
- Resta la fila nord, con il baricentro 4 m fuori dal suo contorno: ribalta e si schiaccia anch'essa.
- Esito: **cede tutto**, con una piccola rotazione verso sud (§4.4).

Oggi invece la statica divide il carico in parti uguali sulle due file rimaste: utilizzo 0,72, regge. Cede solo la
piastra a sbalzo, e per lo strato intero.

### 3.3 Il fattore dinamico della perdita improvvisa

Una colonna tolta di colpo scarica il suo peso sulle altre con un picco. Le linee guida americane sul crollo
progressivo usano per l'analisi statica un fattore dinamico di 2 sul carico (GSA 2003, combinazione
2 × (DL + 0,25 LL); UFC 4-023-03).

Qui il fattore si applica solo alla parte di carico che passa dalle sezioni perdute alle altre:

```
W_d = W × (1 + (dif_sudden − 1) × (1 − C_k / C0_k))
```

C_k è la capacità rimasta, C0_k quella di partenza (§3.1). Un edificio intatto ha W_d = W: tutto ciò che sta in piedi
oggi resta in piedi (test di §10, passo 1).

### 3.4 Cosa cambia nel risultato dell'analisi

- `Analysis` riceve `storeys: Vec<StoreyFail { k, kind: Full | Hinge { asse, verso } }>`.
- Il piano più basso che cede tutto o a cerniera fa nascere il blocco (§4) con tutto ciò che sta sopra di lui. Il
  componente che il riempimento trova sopra quel piano non diventa più ricette a griglia: lo prende il blocco.
- Le sezioni schiacciate del piano ceduto si versano come macerie, come oggi (`Part::Statics`, metà in polvere).
- Ciò che cede senza far cedere un piano (uno sbalzo, una parete) va ai crolli parziali (§6).
- Lo scricchiolio resta per il sovraccarico statico, come nel JS (`collapse_delay`). Un cedimento dovuto a un carico
  d'impatto (§5) non scricchiola.

## 4. Il blocco che cade

### 4.1 La nascita

- Il blocco è la lista dei suoi piani: per ognuno un volume di voxel (il piano della torre è 40 × 12 × 40, sta in un
  pezzo) con le sue scatole e la sua massa.
- I piani nascono dal basso, come le ricette di oggi, dentro il tetto delle modifiche: uno o due per passo. Il
  blocco si muove solo quando sono nati tutti (§9: per la torre 6-11 passi, 0,1-0,18 s, dopo lo scricchiolio). Fino
  ad allora l'edificio sta fermo, intero.
- In Rapier il blocco è **un solo corpo cinematico** (a posizione imposta), con un collider composto: per ogni piano,
  la scatola del solaio e le scatole delle colonne (al più `max_boxes`).
  - Spinge i pezzi dinamici e le macerie che incontra.
  - Non tocca le piastrelle del mondo: non servono piastrelle per lui.
- Ogni piano si disegna come oggi, con la mesh del suo volume (`pieces_view.rs`). Le mesh seguono la posa del blocco.

### 4.2 Lo stato e la caduta libera

Lo stato del blocco è:
- la discesa y e la sua velocità v;
- l'inclinazione θ e la velocità angolare ω, attorno a un asse orizzontale (§4.4);
- il fronte, cioè il piano a contatto, e quanto è già schiacciato.

Un passo fisso:
- senza contatto, `v += g × dt` e `y += v × dt` (`gravity` = 12, come i pezzi);
- il contatto c'è quando il punto più basso del fondo, inclinato, raggiunge la cima del piano intatto sotto, del
  cumulo o del suolo.

### 4.3 Lo schiacciamento di un piano

**Chi si schiaccia.**
- Fra il piano più basso del blocco e il piano intatto sotto, si schiaccia quello con la capacità minore. A parità,
  quello sotto: Bažant e Verdure (2007) mostrano che lo schiacciamento verso il basso precede quello verso l'alto.
- Sopra il suolo, la fondazione o un cumulo si schiaccia sempre il piano del blocco.
- Un piano intatto sotto nasce come pezzo del blocco al primo contatto (un piano, ≤ 0,5 ms con la scrittura), così
  ogni schiacciamento lavora su un pezzo, mai sul mondo.

**L'energia.** Lo schiacciamento ha una corsa `s_j = h_j − t_j`: l'altezza libera del piano meno lo spessore delle
macerie che restano sotto il solaio. Mentre il fronte percorre la corsa:

```
F_j  = C_j × kg_per_weight × g             la forza di picco delle colonne del piano (N)
E_j  = crush_energy_k × F_j × s_j           l'energia che lo schiacciamento assorbe (J)
m'   = m + m_j (verso il basso: il piano entra nel blocco)   oppure   m − m_j (verso l'alto: il piano si ferma)
v_0' = v × m / m'  (verso il basso, urto anelastico con la massa che si aggiunge)   oppure   v (verso l'alto)
½ m' v'² = ½ m' v_0'² + m' × g × s_j − E_j
```

- Se il secondo membro è ≤ 0, il blocco si ferma su quel piano: fine (§4.5).
- Altrimenti la corsa dura `2 × s_j / (v_0' + v')` e il fronte avanza di conseguenza.

`crush_energy_k` è il rapporto fra la resistenza media delle colonne lungo la corsa e quella di picco. Dopo
l'instabilità la resistenza media è molto sotto il picco (Bažant e Verdure 2007): è la manopola principale del
crollo (§7).

**Cosa si vede.**
- Il piano che si schiaccia si disegna con una **scala verticale della sua mesh** nel riferimento del blocco, da 1
  allo spessore finale `(solaio + t_j) / h_j`, al passo del fronte. Non si rifà nessuna mesh.
- Il collider del piano si accorcia allo stesso modo: si cambia la forma di una scatola.
- Lungo la corsa la parte `eject_frac` dei voxel delle colonne esce dal fronte come gonna del cumulo: si versa a
  terra sul bordo dell'impronta, a fette dentro il tetto delle modifiche.
- La parte `dust_frac` è polvere: si conta, come `Destruction::puffs`, e non resta.
- Il resto, `1 − eject_frac − dust_frac`, resta sotto il solaio e fa lo spessore `t_j = voxel × bulking / area`.
- Al più `spall_max` schegge per piano, prese dai voxel del bordo, nascono come pezzi Rapier con `spall_v` verso
  l'esterno. Sono la `spall_frac` della gonna, non voxel in più.

Il piano schiacciato resta nel blocco come **solaio impaccato**: la sua mesh schiacciata è la frittella che si vede
nella pila.

### 4.4 L'inclinazione: quanto si ribalta un edificio tagliato da un lato

**All'inizio.**
- Se il piano cede tutto con le sezioni sparite da un lato, il blocco riceve `ω_0 = tip_spin × a`. Qui
  `a = |e| / (metà del lato dell'impronta lungo e)` è l'asimmetria fra il baricentro e le sezioni che c'erano, tra 0
  e 1. La spinta verso il lato perduto è la cerniera del JS (S4-SOLVER.md §8).
- **Cerniera** (§3.2): il blocco ruota sul bordo come un corpo rigido,
  `θ'' = 3 × g × d(θ) / (w² + H²)`, con d la distanza orizzontale del baricentro dalla cerniera, w la profondità e H
  l'altezza del blocco.
  - La cerniera regge finché il bordo lontano non tocca il piano sotto: al più
    `θ_strike = atan(altezza libera / w)`.
  - A quel punto il piano sotto prende l'urto da quel lato, e la cerniera prende il suo carico per intero con il
    fattore dinamico: si schiaccia, e da lì il blocco scende.

**Durante lo schiacciamento.** Ogni piano schiacciato resiste in modo uniforme anche alla rotazione:
`ω' = ω × tilt_keep`. L'inclinazione finale è all'incirca:

```
θ_fine ≈ θ_cerniera + ω × (Δt_0 + tilt_keep × Δt_1 + tilt_keep² × Δt_2 + …)
```

**La torre tagliata a sud.**
- `a` = 2 m / 5 m = 0,4, quindi ω_0 = 0,06 rad/s; nessuna cerniera (la fila nord si schiaccia subito, §3.2).
- Δt_0 è circa 0,65 s, poi i piani passano in circa 0,18 s l'uno. θ_fine ≈ 0,06 × 0,83 ≈ 0,05 rad, cioè **circa
  3°**: la cima si sposta di 1,5-2 m verso sud.
- Una casa a scatola di 8 m con un muro intero tolto e gli altri tre in piedi fa cerniera: fino a
  θ_strike = atan(2,5 / 8) ≈ 17°.

**Il tetto.**
- Se θ supera `tilt_max_deg`, l'edificio **si ribalta**: il blocco diventa *un* corpo Rapier dinamico (lo stesso
  composto, con la sua velocità e ω), e si rompe con le regole di P3 dove urta.
- Resta un corpo solo fino all'urto: niente banana. Al primo urto si separa nei suoi piani, poi i blocchi vicini al
  punto si rompono come oggi.

**Il blocco inclinato e i vicini.** Ciò che il blocco attraversa di un'altra zona (un edificio vicino) diventa
macerie e segna quella zona, che rifà l'analisi. Il crollo può trascinare il vicino.

### 4.5 La fine: il cumulo

Il blocco si ferma (energia finita, §4.3) o arriva al suolo senza piani da schiacciare. Allora, in quest'ordine e a
fette dentro il tetto delle modifiche:

1. **Le macerie** sotto i solai impaccati si versano a cumulo sull'impronta. È la regola di `settle::pour` (gradini di
   un voxel, 45°), con un raggio `block_heap_r` più largo di `heap_r`: il volume di una torre non sta in 4 m.
2. **I solai impaccati** tornano a Rapier, uno per piano, come pezzi piatti di una o due scatole, con la velocità del
   blocco. Cadono sul cumulo di poco, si rompono e si posano con le regole di P3.
3. **I piani intatti in cima** tornano a Rapier come pezzi per piano (§6), con v e ω del blocco. Se il blocco era
   inclinato, scivolano giù dal cumulo da quel lato.

Il cumulo finisce nella zona dell'edificio, con la sua statica (come oggi, S4-SOLVER.md §14, punto 6).

**Cosa ci si aspetta per la torre**, dalla simulazione del modello con i valori di §7:
- tempo di caduta circa 2,3 s, cioè 1,2 volte la caduta libera della cima per la sua discesa reale;
- 9 piani schiacciati su 11, i 2 in cima intatti;
- cumulo di circa 7,4 m (0,2 H) che esce di circa 7 m dall'impronta. È il tronco di piramide a 45° del volume dei
  voxel per 1,4 di rigonfiamento: 1.880 m³ pieni.

La torre di prova è molto piena (pilastri di 2 m ogni 4 m), quindi il suo cumulo è alto. Un edificio vero, più vuoto,
dà cumuli più bassi.

## 5. Il carico d'impatto

Vale per tutto ciò che cade *non* come blocco: i pezzi dei crolli parziali, i solai finali, i pezzi di un edificio
ribaltato.

- Un pezzo Rapier che urta una piastrella del mondo (`Impact { on_tile: true }`) sopra una zona con piani lascia nella
  zona un **carico d'impatto**: `F = m × (g + Δv / impact_tc_s)`, in unità di peso (`/ (kg_per_weight × g)`), sulle
  colonne del voxel di contatto.
- La zona rifà l'analisi subito. `statics::fail` riceve i carichi d'impatto come pesi in più nello strato del
  contatto, validi per `impact_load_s`.
- Se il piano sotto cede (§3), cede **senza scricchiolio**: è un cedimento dinamico, non un sovraccarico lento.
- Il cratere d'urto resta com'è (`crater_v`, `collapse_impact`).

Esempio: un solaio di 3.200 voxel (120 t) che cade di 2 m (Δv ≈ 7 m/s), con t_c = 0,05 s, pesa per un istante circa
12,7 volte il suo peso: 40.600 unità. Un pilastro della torre regge 25.600: se il solaio cade su un angolo, la leva
manda quel carico ai uno o due pilastri vicini, che si schiacciano.

È la propagazione piano per piano anche fuori dal blocco: uno sbalzo che cade sul solaio sotto può farne cedere la
campata.

## 6. I crolli parziali: pezzi per piano

Per i componenti di una zona con piani che non nascono come blocco:

- **Il taglio orizzontale segue i solai**, non la griglia. Un pezzo è un piano: il solaio più le colonne sopra. Le
  colonne si tagliano sotto il solaio superiore, cioè all'anello debole.
- Il taglio sui lati resta la griglia di `max_side` (64 voxel). Un piano della torre (40) e delle case (fino a 64)
  resta un pezzo intero.
- `big_side` e `big_voxels` non valgono più per le zone con piani. Restano per quelle senza (torre dell'acqua).
- **La piastra spezzata cede alla radice.** Una piastra il cui momento supera la capacità non fa più cedere tutte le
  sue sezioni: cedono i voxel a sbalzo a distanza 1 dalla sezione con il rapporto più alto. Lo sbalzo si stacca
  dove si attacca, e il resto dello strato resta.
- **Il ribaltamento di uno strato**, nelle zone con piani, lo decide il controllo del piano (§3). Nelle zone senza
  piani resta la regola del JS: la torre dell'acqua cade come corpo unico, come vuole la prova dello spike.

## 7. I nuovi valori per `config/game.toml`

Una sezione nuova, `[storeys]`, dopo `[physics]`, e due righe in `[collapse]`. Dove il valore è una proposta, la fonte
lo dice, e indica il controllo di §8 che lo tara.

```toml
# ---- Il crollo per piani (src/world/storeys.rs; design/collapse-progressive.md) --------------------------------------
[storeys]
storey_iter = 4              # §3.2: giri della regola della leva (ogni giro toglie le sezioni schiacciate); 4 bastano per 3 file di pilastri
dif_sudden = 2.0             # GSA 2003 (2 × (DL + 0,25 LL)) e UFC 4-023-03: fattore dinamico della perdita improvvisa di una colonna, solo sulla parte di carico che passa (§3.3)
crush_energy_k = 0.2         # proposta (§4.3; Bažant e Verdure 2007: resistenza media dopo l'instabilità ben sotto il picco); simulazione: 9 piani su 11 schiacciati, 1,2 volte la caduta libera; si tara con «tempo» e «quota» di §8
bulking = 1.4                # proposta: rigonfiamento delle macerie di calcestruzzo (tabelle di movimento terra, circa 1,3-1,7; il basso perché i solai le schiacciano); si tara con «quota del cumulo» di §8
eject_frac = 0.5             # proposta: parte delle colonne schiacciate che esce dal fronte come gonna del cumulo; simulazione: pila di 9,3 m invece di 10,5 con 0,4; si tara con «dispersione» e «quota» di §8
dust_frac = 0.1              # proposta: parte delle colonne schiacciate che resta polvere; con 0,1 la torre conserva circa il 90 %, sopra il 70 % di S4-SOLVER.md §11
spall_frac = 0.1             # proposta: parte della gonna che vola via come schegge Rapier invece di versarsi
spall_max = 8                # proposta: schegge al più per piano schiacciato (torre: ≤ 88 in 2 s, sotto awake_cap 256 e il regolatore)
spall_v = 3.0                # proposta: m/s delle schegge verso l'esterno; si tara con «dispersione» di §8
tip_spin = 0.15              # S4-SOLVER.md §8: spinta angolare alla nascita nel verso del ribaltamento (la cerniera del JS), qui per l'asimmetria a (§4.4)
tilt_keep = 0.5              # proposta: parte di ω che resta dopo ogni piano schiacciato; torre tagliata a sud circa 3° (§4.4); si tara con «inclinazione» di §8
tilt_max_deg = 20.0          # proposta: oltre, l'edificio si ribalta come un corpo Rapier solo (§4.4); sopra il θ_strike di 17° di una casa di 8 m, sotto i 35° dello scivolamento con attrito 0,7
block_births = 2             # proposta: piani del blocco nati al più per passo, dentro edit_cap_ms (§9.1: un piano ≤ 0,5 ms più il commit)
block_heap_r = 40            # proposta: colonne di cui si allarga il cumulo del blocco (10 m; torre: 7,4 m dal tronco di piramide di §4.5)
pour_per_step = 4000         # proposta: voxel di macerie versati al più per passo dal blocco (gonna e cumulo), poi si aspetta il passo dopo
impact_tc_s = 0.05           # proposta: durata del contatto di un urto per il carico d'impatto F = m (g + Δv / t_c) (§5); gli urti fra calcestruzzi durano centesimi di secondo
impact_load_s = 0.5          # proposta: per quanto un carico d'impatto resta nella statica della zona (§5)
```

In `[collapse]`:

```toml
storey_cut = true            # §6: le zone con piani tagliano i pezzi sui solai; big_side e big_voxels solo per le zone senza piani
impact_creak = false         # §5: un cedimento per carico d'impatto non scricchiola (collapse_delay solo per il sovraccarico statico)
```

In `[collapse_run]`, i casi e le soglie dei controlli (§8):

```toml
cases = ["lato", "pieno", "mezzo"]  # §8: un caricamento della mappa per caso
spread_k = 0.35              # proposta: margine della dispersione, in altezze dell'edificio oltre l'impronta (torre: 12,8 m; cumulo atteso 7,4 m)
spread_share = 0.9           # proposta: parte dei voxel costruiti rimasti che deve stare dentro quel margine
offset_k = 0.1               # proposta: scarto massimo del baricentro delle macerie dal centro dell'impronta, in altezze, per «pieno» e «mezzo»
offset_side_k = 0.25         # proposta: lo stesso per «lato», e lo scarto deve essere verso il taglio
heap_min_k = 0.1             # proposta: quota del cumulo sull'impronta, in altezze, al minimo (non sparisce in polvere) ...
heap_max_k = 0.35            # ... e al massimo (non resta un moncone); torre attesa 0,2
fall_t_min = 1.0             # fisica: il crollo non può essere più veloce della caduta libera della cima per la sua discesa reale ...
fall_t_max = 2.5             # ... e una demolizione vera ci mette 1,2-1,6 volte; 2,5 lascia margine (simulazione: 1,2)
```

## 8. I controlli di `--collapse`

### 8.1 I casi

Ogni caso ricarica la mappa e taglia la torre di 12 piani. La casa resta tagliata come oggi nel caso «lato».

| Caso | Taglio | Cosa deve succedere |
|---|---|---|
| **lato** | i tagli di oggi: fila sud del piano terra della torre, angolo della casa | la torre cede tutta, si inclina poco verso sud, si schiaccia dal basso; l'angolo della casa cade, il resto della casa sta (≥ 40 % al posto, S4-SOLVER.md §11) |
| **pieno** | tutti i pilastri del piano terra (fascia 0,5-3,0 m sull'impronta intera) | demolizione dritta: schiacciamento verso l'alto, cumulo centrato |
| **mezzo** | tutti i pilastri del 6° piano | schiacciamento verso il basso fino al suolo, poi verso l'alto; i piani 0-5 schiacciati in ordine dall'alto |

### 8.2 I controlli automatici, a fine caso

Restano i controlli di P3 (`destruction::checks`, S4-SOLVER.md §11):
- nessun voxel sospeso;
- conservazione ≥ 70 %;
- nessun pezzo vivo;
- ultima posa ≤ 20 s dopo l'ultimo urto.

Si aggiungono questi. H è l'altezza dell'edificio prima del taglio; l'impronta è quella della sua zona.

| Controllo | Misura | Passa se |
|---|---|---|
| **dispersione** | parte dei voxel costruiti della zona, ancora nel mondo, dentro l'impronta allargata di `spread_k × H` | ≥ `spread_share` |
| **baricentro delle macerie** | distanza orizzontale del baricentro dei voxel della zona dal centro dell'impronta | ≤ `offset_k × H` (pieno, mezzo); ≤ `offset_side_k × H` e verso il taglio (lato) |
| **quota del cumulo** | colonna più alta di voxel costruiti sull'impronta, sopra la base della zona | fra `heap_min_k × H` e `heap_max_k × H` |
| **inclinazione** | la θ più grande del blocco durante la caduta | ≤ `tilt_max_deg`, e nessun ribaltamento nei tre casi |
| **verticalità** | spostamento orizzontale massimo della cima del blocco | ≤ `offset_side_k × H` (lato), ≤ `offset_k × H` (pieno, mezzo) |
| **ordine** | i piani schiacciati, in ordine di tempo | verso il basso dall'alto al basso, poi verso l'alto dal basso all'alto; nessun piano saltato |
| **tempo** | dal via del blocco al suo arresto, diviso per `√(2 × discesa della cima / g)` | fra `fall_t_min` e `fall_t_max` |
| **niente perno** | pezzi Rapier nati dalla zona più alti di un piano, prima dell'arresto del blocco | 0 (con l'eccezione del ribaltamento, che qui non deve capitare) |

La riga in italiano di `Checks::line` si allunga con questi controlli, e la corsa esce con errore se uno fallisce.

### 8.3 I budget e le misure, per caso

Si stampano e si scrivono nello Stato di porting-plan.md:
- **modifiche del passo**: massimo ≤ `edit_cap_ms` 4,0 ms;
- **fisica**: media degli ultimi 10 passi ≤ `regulator_ms` 2,5 ms (il regolatore); p99 del passo ≤ 2,5 ms; il passo
  peggiore annotato. In P3 è 3,6-4,2 ms, e qui deve scendere: i pezzi Rapier sono molti meno;
- **frame**: p99 ≤ 16,6 ms; il frame più lento annotato. Resta l'eccezione nota del frame del taglio, dove la corsa
  conta i voxel per la conservazione;
- picco di pezzi svegli, schegge nate, piani schiacciati con i loro tempi, θ massima, quota del cumulo;
- tre screenshot per caso: prima, durante (il blocco a metà corsa), dopo.

Si prova sulla GTX 1080 Ti: ≥ 60 fps durante tutto il crollo, nei tre casi.

## 9. I costi

Le cifre di partenza sono le misure di P3 e di S4.5: nascita di 2.488 voxel 0,08-0,11 ms, cioè circa 40 ns a voxel;
modifiche del passo con le nascite di P3 al massimo 1,6-1,8 ms con il commit.

### 9.1 Thread principale, per passo

| Voce | Quando | Stima | Come resta nel tetto |
|---|---|---|---|
| Nascita di un piano del blocco | 6-11 passi, una volta | ≤ 0,5 ms (9.248 voxel × 40 ns) più il commit | `block_births` per passo, dentro `edit_cap_ms − commit_reserve_ms` |
| Fronte di schiacciamento | ogni passo della caduta | ≤ 0,05 ms: una scala di mesh, una forma di scatola, la posa del blocco | nessuna scrittura nel mondo |
| Gonna e cumulo versati | durante e dopo | ≤ 1 ms a fetta | `pour_per_step`, poi il passo dopo |
| Schegge | per piano schiacciato | ≤ 8 corpi da poche scatole, ≤ 0,05 ms | `spall_max`, `awake_cap`, regolatore |
| Integratore del blocco | ogni passo | ≤ 0,01 ms | funzione pura |
| Solai e piani finali a Rapier | una volta | come le nascite di P3 (≤ 1,8 ms) | stessa coda delle nascite |
| **Picco del passo** | | **circa 3 ms** (commit 1-1,5 + nascita o versata 1 + resto) | tetto 4,0 ms |

### 9.2 Fisica

- Il blocco è un corpo cinematico: niente piastrelle sotto di lui, contatti solo con i pezzi dinamici vicini.
- I pezzi dinamici sono le schegge (≤ 88 in 2 s per la torre, poche decine sveglie insieme), poi ≤ 12 solai e ≤ 4
  piani finali.
- In P3 nascevano 44-66 pezzi, che si rompevano in blocchi a ogni urto.
- Attesa: media sotto 1,5 ms, picchi sotto 2,5 ms. Il regolatore resta come rete.

### 9.3 Fuori dal thread principale

- **Thread di lavoro**: la regola della leva costa poche centinaia di sezioni per piano, sotto 1 ms in più sui circa
  20 ms dell'analisi della torre.
- **Rendering**: le mesh dei piani del blocco sono le stesse dei pezzi di P3 (11-12 invece di 44-66); la scala
  verticale non ricostruisce niente.
- **Memoria**: i volumi del blocco sono i voxel della torre, circa 100 mila per 2 byte, 0,2 MiB.

### 9.4 Il rischio di costo

- Il commit del mondo dopo una nascita grande (S4.5: 1,85 ms per 2.488 voxel; P3: ≤ 1,8 ms) è la voce più pesante.
- Se la nascita di un piano più il commit supera 3 ms, la leva è `block_births = 1`: il blocco aspetta 11 passi
  (0,18 s) invece di 6.
- Se non basta, l'altra leva è la nascita dei piani durante lo scricchiolio: si copiano i volumi mentre l'edificio
  scricchiola e si tolgono dal mondo al via. L'analisi si butta se la zona cambia nel frattempo, come già oggi.

## 10. Il piano di implementazione

Ogni passo è una seduta, finisce con `cargo test --release` verde e, dove si vede, con `--collapse` e uno screenshot
in `production/qa/evidence/`. Si fa un commit solo dopo il via del direttore.

| # | Cosa | File | Prova |
|---|---|---|---|
| **1** | I piani nelle zone: quote dei solai dal generatore, capacità di partenza C0. Test: ogni struttura generata sta in piedi da ferma anche con la regola della leva (non regressione). | `structures.rs`, `collapse.rs` (`Zone`), `storeys.rs` nuovo | test unitari sui piani della torre, della casa e delle case a scatola; i 3 test di `tests/collapse.rs` invariati |
| **2** | Il controllo del piano: le sezioni per strato da `statics::fail`, la regola della leva, il fattore dinamico, cede tutto / cerniera / regge; `StoreyFail` nell'analisi. | `statics.rs` (parametro d'uscita), `storeys.rs`, `collapse.rs` (`analyse`) | test: torre intatta regge; fila sud tagliata cede tutto con asimmetria 0,4; tutti i pilastri tagliati cede tutto con asimmetria 0; un blocco sintetico con un muro tolto fa cerniera |
| **3** | L'integratore del blocco, puro: caduta, contatto, chi si schiaccia, energia, accrescimento, corsa, ω e θ, arresto. | `storeys.rs` | test con i numeri di §4.5 (9 piani su 11, 2,3 s ± 10 %, θ della torre 2-4°); conservazione della massa; nessun piano saltato |
| **4** | Il blocco nel gioco: nascita dei piani, corpo cinematico composto, mesh che seguono la posa, scala del piano schiacciato, gonna versata a fette, schegge, i vicini attraversati. | `destruction.rs`, `physics.rs` (corpo cinematico), `pieces_view.rs` | caso «pieno» di `--collapse` a vista, screenshot durante; budget di §8.3 |
| **5** | La fine: cumulo con `block_heap_r`, solai e piani finali a Rapier, il ribaltamento oltre `tilt_max_deg` come corpo solo. | `destruction.rs`, `settle.rs` | caso «pieno» completo con i controlli di §8.2; un test del ribaltamento su un blocco sintetico stretto |
| **6** | I crolli parziali per piano: taglio sui solai, piastra spezzata alla radice, ribaltamento dello strato al controllo del piano. | `collapse.rs` (`recipes`), `statics.rs` | caso «lato»: l'angolo della casa e il ≥ 40 % in piedi; test di S4 rivisti (la piastra) |
| **7** | Il carico d'impatto: carichi in più nella statica, analisi subito, nessuno scricchiolio. | `physics.rs` (Impact), `collapse.rs`, `statics.rs`, `destruction.rs` | test: un solaio lasciato cadere su un piano lo fa cedere, uno appoggiato no |
| **8** | `--collapse` con i tre casi e i controlli nuovi; taratura delle proposte di §7 sui tre casi e su tre semi; misure; Stato di porting-plan.md. | `presentation/mod.rs`, `destruction.rs` (`Checks`), `config/game.toml` | i tre casi passano su tre mappe; screenshot `porting-p3-pancake-*.png`; riga di misura |

I passi 1-3 non toccano il gioco e si provano solo con i test. Il 4 è il primo che si vede. Il 6 e il 7 non
dipendono dal 4-5, ma toccano anch'essi `collapse.rs` e `statics.rs`: meglio farli in fila.

## 11. Scarti dal JS e decisioni per il direttore

Le regole del JS sono il riferimento del porting. Questi punti se ne staccano, e vanno decisi:

1. **La regola della leva sopra la statica del JS** (§3.2). Il JS divide il carico in parti uguali. La leva serve
   perché un taglio da un lato carichi davvero la fila vicina. Proposta: **sì**, solo per le zone con piani.
2. **Il fattore dinamico 2 sulla parte di carico che passa** (§3.3). Fonte: le linee guida GSA e UFC. Proposta:
   **sì**.
3. **Il blocco cinematico invece dei pezzi Rapier** per i piani che cedono (§4). Il crollo diventa un modello per
   piani, e Rapier fa le schegge e la fine. Proposta: **sì**.
4. **La piastra spezzata cede alla radice** e non per lo strato intero (§6). Proposta: **sì**.
5. **Un cedimento per urto non scricchiola** (§5). Proposta: **sì**.
6. **Unità sotto il blocco.** Il blocco schiaccia ciò che incontra. Il danno alle unità (fanteria, carro) sotto un
   edificio che crolla non è in questo documento: va con il danno delle macerie, P6+.

## 12. Alternative scartate

- **Piani come corpi Rapier legati da giunti che si rompono.**
  - Rapier non rompe i giunti da sé: vanno letti gli impulsi a ogni passo.
  - La pila di giunti si piega e oscilla: è la banana con le cerniere.
  - Costa decine di giunti per edificio, e non è deterministico al passo.
- **Solo i pezzi per piano (§6) per tutto il crollo.** Corregge i tagli, non il perno né il carico: i piani slegati
  scendono come una pila di libri che scivola.
- **Il modello a una dimensione senza pezzi** (il crollo solo come numeri e macerie che compaiono). Economico, ma
  non si vede la parte sopra che scende intera, che è la cosa che fa la demolizione.
- **Statica a elementi finiti sui voxel.** Un secondo risolutore, con un costo senza tetto: lo stesso scarto di
  S4-SOLVER.md §8 («rottura per sforzo interno»).

## Fonti

- U.S. General Services Administration, *Progressive Collapse Analysis and Design Guidelines for New Federal Office
  Buildings and Major Modernization Projects*, 2003: combinazione di carico 2 × (DL + 0,25 LL) per l'analisi statica
  della perdita di una colonna.
- U.S. Department of Defense, UFC 4-023-03, *Design of Buildings to Resist Progressive Collapse*: fattore dinamico
  per l'analisi statica lineare.
- Z. P. Bažant, M. Verdure, «Mechanics of Progressive Collapse: Learning from World Trade Center and Building
  Demolitions», *Journal of Engineering Mechanics* 133(3), 2007: schiacciamento verso il basso e verso l'alto,
  massa che si accresce, resistenza media di schiacciamento.
- S4-SOLVER.md §8 (spinta di ribaltamento, rottura vicino all'urto), §10 (budget), §11 (controlli), §14 (scarti dal
  JS).
- Misure di P3 in porting-plan.md, Stato.
- I numeri di §4.5 vengono da uno script di simulazione fuori dal repo; il passo 3 li rifà come test.
