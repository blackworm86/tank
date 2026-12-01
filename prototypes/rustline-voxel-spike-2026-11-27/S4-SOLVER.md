<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Spike voxel: il risolutore dei crolli (S4)

Data: 2026-12-01 · Fase: S4, solo il risolutore · Piano: [PLAN.md](PLAN.md) · Progetto: [DESIGN.md](DESIGN.md) §4, §5, §6, §9, §12

Questo documento progetta i crolli: come il motore si accorge che qualcosa non regge, come lo trasforma in pezzi
rigidi, come i pezzi cadono, si rompono e tornano nel mondo. I tempi in ms sono **stime da verificare**: le misure
le fanno i passi del §12. I nomi delle API di Rapier sono citati a memoria: il passo S4.3 comincia controllandoli
nelle sorgenti della 0.37.0.

Controllo delle regole: `git log fc9b0d0.. -- structs.js damage.js fire.js config.js` non restituisce nulla
(2026-12-01). Il riferimento vale ancora.

## 1. Sintesi delle scelte

| Sistema | Scelta | Riserva |
|---|---|---|
| Quando parte l'analisi | Subito dopo una rimozione (un frame), ogni 0,3 s dopo un solo danno | Solo ogni 0,3 s, come il JS |
| Pezzi staccati | Riempimento dagli ancoraggi sulla copia densa della zona, su un thread di lavoro | Unione di corse verticali (run-length) |
| Statica | L'idea di `staticsFail`, strato per strato, sulla stessa copia, fino a 3 giri per analisi | Analisi a strati su più compiti |
| Validità del risultato | Le rimozioni non lo invalidano, le aggiunte sì | Contatore unico di DESIGN.md §6 |
| Nascita di un pezzo | "Ricetta" calcolata sul thread di lavoro; il thread principale copia i voxel e crea il corpo | Tutto sul thread principale |
| Mondo fisico | Piastrelle cubiche da 8 m, forma `Voxels`, rifatte fuori dal thread principale | Piastrelle come composti di scatole; Avian |
| Ribaltamento | Nessun codice di cerniera: il pezzo appoggia sui monconi e Rapier lo rovescia | Cerniera a mano come il JS |
| Rottura | Griglia del JS, ma solo vicino al punto d'urto; il resto del pezzo continua a cadere | Tutto il pezzo in blocchi all'urto |
| Posa | Riscrittura nel mondo a fette, solo dentro le scatole del pezzo | Tutto l'ingombro in un frame |
| Budget | Un tetto unico in ms per tutte le modifiche al mondo, più un regolatore sulla fisica | Tetti fissi per voce |

## 2. Quattro cose trovate leggendo codice e regole

1. **La torre di 12 piani non regge da ferma.** Conto a mano con le tabelle di DESIGN.md §9: ogni solaio
   ridistribuisce il carico su tutta la sua pianta, e il pilastro centrale del piano terra (16 voxel × `FMC` 400 =
   6.400) riceve circa il 20 % di tutto il peso sopra, cioè circa 12.500. Le regole JS sono tarate su case di 2-4
   piani. Con pilastri da 2 m il conto dà circa 17.500 contro 25.600.
2. **Gli edifici a scatola con entrambi i lati sopra i 13 m perdono il centro dei solai.** Il cemento si sporge al
   massimo 24 voxel (6 m) da ciò che lo regge, e questi edifici non hanno appoggi interni. Sono circa 2 dei 20
   edifici della mappa.
3. **Il contatore di generazione di DESIGN.md §6 può non applicare mai un risultato.** Un incendio o una
   mitragliatrice cambiano la zona a ogni tick, quindi ogni analisi tornerebbe già scaduta. Il §4 lo sostituisce.
4. **`commit()` ricalcola le distanze di salto anche per le celle svuotate**, e oltre 64 celle sparse le rifà
   tutte. Un pezzo grande che nasce svuota 200 celle in un colpo. Il §10 propone la correzione.

I punti 1 e 2 sono il primo lavoro del passo S4.2; la scelta è presa (§14).

## 3. Zone e copia

**Zone.** Ogni colonna della mappa appartiene a una sola zona:
- le 23 zone degli edifici, già registrate da `worldgen.rs` (`Zone`);
- zone-macerie a piastrelle da 8 × 8 m, create quando un pezzo si posa fuori da un edificio.

L'altezza di una zona si rilegge dalla mappa delle altezze a ogni copia, così le macerie sul tetto restano dentro.

**Misure sulla mappa di prova.**

| Zona | Celle (voxel) | Voxel pieni |
|---|---|---|
| Torre di 12 piani | 40 × 150 × 40 = 240 mila | ~70 mila |
| Edificio a scatola più grande | 64 × 52 × 64 = 213 mila | ~45 mila |
| Casa di mattoni | 40 × 45 × 32 = 58 mila | ~15 mila |
| Torre dell'acqua | 22 × 70 × 22 = 34 mila | ~3 mila |

**Ancoraggi.** Un voxel costruito (id ≥ 16) è ancorato se sotto o di fianco ha terreno naturale (id 1-6). La copia
include un bordo di un voxel: lì conta come ancoraggio anche il voxel di una zona più vecchia (indice minore).
Così le macerie si appoggiano all'edificio e mai il contrario, come `leanMask` nel JS. L'acqua vale come aria.

**Copia.** Materiale e danno, 2 byte per voxel, una cella da 8³ alla volta (64 righe da 16 byte).
- Stima: 0,5 µs per cella, quindi 0,25 ms per la torre e 0,06 ms per la casa.
- Tetto: 2 copie per frame, cioè ≤ 0,5 ms sul thread principale (il budget di DESIGN.md §7).
- Una zona al massimo di DESIGN.md (2 milioni di celle) costerebbe ~2 ms. Sulla mappa di prova non esiste.

**Alternative scartate.**
- *Specchio denso permanente per zona, aggiornato cella per cella:* la copia scende a ~0,03 ms, ma servono memoria
  e stato in più. È la leva se una copia supera 0,5 ms.
- *Il thread di lavoro legge il mondo vivo:* il mondo ha un solo scrittore senza lucchetti (DESIGN.md §7).
- *Zone dinamiche attorno al danno:* costo imprevedibile, come la ricerca locale già scartata in DESIGN.md §6.

## 4. Pezzi staccati

**Quando parte.** Ogni modifica dentro una zona la segna in uno di due modi:
- *rimozione* (HE, AP, scheggia che toglie, voxel bruciato, pezzo che nasce): analisi al frame dopo, con almeno
  0,1 s tra due analisi della stessa zona;
- *solo danno* o *aggiunta* (voxel incrinato, fuoco che consuma, pezzo che si posa): analisi al prossimo tick di
  `struct_settle` (0,3 s).

Il JS aspetta sempre 0,3 s. Qui un pezzo tagliato da un'esplosione resta sospeso 2-3 frame invece di 18.

**Algoritmo**, sul thread di lavoro, sulla copia:
1. Riempimento a 6 vicini a partire da tutti gli ancoraggi (l'idea di `dropLoose`).
2. Secondo riempimento sui voxel pieni non raggiunti: ogni gruppo è un componente staccato, con conteggio e
   ingombro.
3. Sotto 4 voxel (`collapse_min`) il componente è polvere.

**Costo stimato:** ~20 ns per voxel pieno. Torre 1,5 ms, casa 0,3 ms, zona massima (400 mila pieni) ~8 ms. Il
budget del piano è ≤ 4 ms, spalmabile: qui non pesa sul frame perché gira su un altro thread, e il risultato arriva
1-2 frame dopo.

**Come si limita.**
- Un'analisi per zona alla volta, 2 zone in analisi insieme (DESIGN.md §6), le altre in coda per anzianità.
- Con 20 esplosioni al secondo su 20 edifici diversi sono 20 analisi al secondo da 1-2 ms: due thread ne reggono
  centinaia.

**Validità del risultato** (al posto del contatore unico). Togliere materia non riattacca mai nulla: un componente
staccato resta staccato. Quindi:
- due contatori per zona, rimozioni e aggiunte;
- il risultato si applica se le *aggiunte* non sono cambiate, e alla nascita si prendono solo i voxel che esistono
  ancora;
- se un pezzo si è posato nella zona nel frattempo, il risultato si butta e l'analisi riparte.

**Alternative scartate.**
- *Unione di corse verticali:* 3-5 volte più veloce sugli edifici (la torre ha ~20 mila corse contro 70 mila
  voxel), ma è codice in più. È la leva se il riempimento supera 4 ms.
- *Connettività incrementale* e *riempimento su tutto il mondo:* già scartate in DESIGN.md §6.
- *Ricerca locale dai vicini del danno:* nel caso peggiore visita tutto l'edificio, sul thread principale.

## 5. Statica

Stessa copia, stesso compito, dopo il riempimento. È l'idea di `staticsFail`, con le tabelle di DESIGN.md §9.

**Dal basso in alto: cosa è retto.** Uno strato alla volta. Un voxel è retto se sta su un ancoraggio o su un voxel
retto, oppure se arriva di lato, dentro il suo strato, a un voxel retto entro lo sbalzo del suo materiale (colonna
"voxel" di §9). Le distanze si calcolano con due passate avanti e indietro a 8 direzioni.

**Dall'alto in basso: i carichi.**
- Ogni voxel retto pesa P. Chi sta su un voxel retto porta il carico e lo passa sotto. Chi si sporge lo passa al
  portante più vicino, con momento = carico × distanza in voxel ÷ 4.
- *Sezione* = portanti di uno strato uniti di lato (un pilastro, un muro). Cede se il carico supera la somma dei C.
- *Piastra* = voxel di uno strato uniti di lato (un solaio con i suoi appoggi). Cede se i momenti superano la somma
  degli M delle sue sezioni.
- Un voxel incrinato regge `1 − 0,8 × danno ÷ 255`. Per questo il fuoco indebolisce prima di togliere.
- *Ribaltamento:* uno strato cede se il baricentro di ciò che sta sopra esce di più di 1,2 voxel dal contorno
  convesso dei suoi portanti.

**Cosa succede a ciò che cede** (tre casi, due sono scarti dal JS, §14).

| Caso | JS | Spike |
|---|---|---|
| Sezione schiacciata o piastra spezzata | sparisce in polvere | uguale: metà polvere, metà macerie versate sotto |
| Voxel non retto, senza niente sopra (solaio oltre lo sbalzo) | sparisce, uno strato a giro | si stacca insieme ai vicini non retti e cade come pezzo |
| Strato che ribalta | tutte le sezioni cedono, poi cerniera a mano | le sezioni dello strato cedono; la parte sopra cade di un voxel sui monconi e Rapier la rovescia (§8) |

Un voxel non retto con un voxel sopra nella sua colonna (retto o no: così fa `staticsFail`) resta appeso, come nel JS (la gamba tagliata sotto
il suo impalcato).

**Giri e scricchiolio.** Fino a `statics_iter` 3 giri dentro la stessa analisi: cede, si toglie dalla copia, si
rifà il riempimento, si ricontrolla. Il risultato è l'unione. La prima volta che una zona ha qualcosa che cede
aspetta `collapse_delay` 0,7 s (per 0,5-1,5 a caso) con uno sbuffo di polvere (`Smoke::puff`, già in S3.6), poi
applica. Il crollo procede così piano per piano.

**Costo stimato:** ~20 operazioni per voxel di pianta per strato. Torre: 1.600 × 150 strati, ~5 ms a giro, 15 ms
per tre giri. Casa ~1 ms a giro. Con le ricette del §6 un'analisi completa della torre sta in ~20 ms di thread di
lavoro, cioè 2 frame di ritardo a 60 fps, su una regola che ha già 0,3 s di cadenza. Il budget di DESIGN.md
(statica ≤ 8 ms) vale per un giro.

**Alternative scartate.**
- *Un giro per analisi:* un crollo a cascata costerebbe una copia e 0,3 s per ogni giro.
- *Statica solo sugli strati sotto il danno:* i carichi arrivano dall'alto, quindi serve comunque tutto ciò che
  sta sopra.
- *Sforzi veri (elementi finiti, molle):* fuori scala per uno spike, e non confrontabile col JS.

## 6. Dai voxel al corpo rigido

**La ricetta**, calcolata sul thread di lavoro alla fine dell'analisi, per ogni componente:
1. *Taglio alla nascita.* Oltre 64 voxel su un lato si taglia su una griglia da 64 con origine a caso (DESIGN.md
   §4). La parte alta della torre (40 × 140 × 40) diventa tre pezzi impilati.
2. *Taglia dell'atlante:* 16³, 32³ o 64³ (1.024, 256 e 16 posti, DESIGN.md §4).
3. *Scatole:* scomposizione greedy del volume, al più 12. Oltre, a risoluzione dimezzata e poi a un quarto: le
   scatole coprono un po' più del pezzo.
4. *Massa:* somma dei P × 37,5 kg (un voxel di cemento da 25 cm). Baricentro e inerzia li ricava Rapier dalle
   scatole.

**La nascita**, sul thread principale, dentro il tetto delle modifiche (§10):
1. Aspetta che esistano le piastrelle fisiche sotto il suo ingombro (§7): nessun pezzo nasce senza pavimento.
2. Copia nel volume del pezzo i voxel della ricetta che esistono ancora e li toglie dal mondo.
3. Crea il corpo Rapier con le scatole già pronte e mette in coda volume e istanza per la GPU.
4. Pezzi di uno stesso componente nascono dal basso, anche su frame diversi: quelli sopra restano nel mondo per
   1-3 frame.

Il mondo e il pezzo arrivano alla GPU dalla stessa coda. Se i brick ritardano di un frame, per quel frame si
disegnano voxel identici nello stesso punto: non si vede.

**Costo stimato.**
- Blocco da 10³: 0,05 ms tra copia, rimozione e corpo.
- Pezzo da 64³ della torre (~28 mila voxel, 200 celle): 0,6 ms + il commit. Col commit di oggi sarebbero 2-4 ms,
  con la correzione del §10 circa 1 ms.
- Caricamento sul thread di rendering: 8 KiB per un 16³, 512 KiB per un 64³, tetto 1 MiB per frame (~0,3 ms).

**Alternative scartate.**
- *Scatole e taglio sul thread principale:* 1-2 ms per un pezzo da 64³.
- *Collider voxel per ogni pezzo:* costo senza tetto (DESIGN.md §5). Resta solo come confronto.
- *Tetto a 32 voxel per lato:* nascite più leggere, ma la torre non cadrebbe mai intera. È la leva se la nascita
  da 64³ sfora.

## 7. Il mondo fisico: piastrelle

- Cubi da 8 m (32³ voxel), forma `Voxels` con i soli voxel di superficie, solo dove passa l'ingombro di un pezzo
  sveglio allargato di 0,25 s di velocità più 1 m.
- Costruzione: copia di 34³ voxel sul thread principale (~0,02 ms), poi la forma sul thread di lavoro (stima
  0,3-0,5 ms). Al più 4 per frame, 128 vive, buttate dopo 2 s senza pezzi vicini.
- Una modifica al mondo dentro una piastrella viva la rimette in coda. Fino al cambio resta la vecchia.

**Due regole di passaggio**, perché la piastrella vecchia è in ritardo di 1-3 frame:
- *Pezzo appena nato:* ignora i contatti con una piastrella più vecchia della sua nascita (filtro dei contatti).
  Altrimenti nascerebbe dentro un solido e verrebbe sparato fuori. In 3 frame da fermo cade 1,5 cm.
- *Pezzo appena posato:* il corpo resta fisso finché la piastrella nuova non lo contiene, poi si toglie. Così ciò
  che gli sta sopra non sprofonda.

**Rete di sicurezza:** un pezzo fuori mappa o più di 1 m sotto la mappa delle altezze diventa macerie in
superficie.

**Esito di S4.3 (2026-12-01).** Con 256 blocchi la forma `Voxels` costa 2,95 ms per passo (p99 7,2), le scatole greedy
0,51 ms: le piastrelle sono composti di scatole, con un filtro dei contatti fantasma sulle giunture (README.md, S4.3 in
dettaglio). Tetto delle piastrelle vive 256.

**Alternative scartate.**
- *`set_voxel` sul posto:* preciso e immediato, ma ogni voxel tolto obbliga ad aggiungere i vicini interni, ~0,7 ms
  per un cratere HE vicino a un crollo. È la leva se le ricostruzioni restano indietro.
- *Piastrelle con tutti i voxel pieni:* niente vicini da aggiungere, ma fino a 32 mila voxel per piastrella.
- *Mappa delle altezze come collider:* non ha interni, tetti né sbalzi.

## 8. Caduta, urto, rottura

**Caduta.** Passo fisso a 60 Hz, gravità 12 m/s², al più 2 passi per frame: se il frame rallenta, i pezzi vanno al
rallentatore invece di accumulare passi. CCD morbido su tutti i pezzi: a 30 m/s un blocco fa 0,5 m a passo e un
solaio è spesso 0,5 m.

**Ribaltamento.** Lo strato che ribalta cede, la parte sopra nasce come pezzo e cade di 25 cm sui monconi rimasti
col baricentro fuori dall'appoggio: gira da sola. Alla nascita riceve una piccola spinta angolare nel verso del
ribaltamento (0,15 rad/s, come la cerniera del JS).

**Urto.** Rapier segnala i contatti sopra una soglia di forza. La velocità d'urto v è il salto di velocità del
corpo in quel passo. Sotto 3 m/s non succede nulla.

**Rottura.**
- Lato dei blocchi come nel JS: `collapse_chunk` 10 voxel × √(7 ÷ v), tra 2 e 16 voxel, doppio se più di metà del
  pezzo si piega (`FMBEND`). Griglia con origine a caso.
- **Si staccano solo i blocchi entro 0,5 s × v dal punto d'urto** (3,5 m a 7 m/s, minimo 2 m), al più 32 per urto.
  Il resto rimane un pezzo solo e continua a cadere. Un pezzo più piccolo del raggio si rompe tutto, come nel JS.
- Lungo le crepe il 15 % dei voxel (`collapse_frac`) diventa macerie. Un blocco sotto 5 voxel (`collapse_block`)
  pure.
- Ogni blocco eredita la velocità del suo punto. Un blocco nato da una rottura non si rompe più, salvo che sia
  più del doppio del lato calcolato.
- Un pezzo fino a 16³ si rompe sul posto (≤ 0,05 ms). Uno più grande manda una copia del volume al thread di
  lavoro e viene sostituito 1-2 frame dopo.

**Cratere d'urto.** Un pezzo di almeno 32 voxel a più di 4 m/s scava il mondo nel punto di contatto: sfera di
S3.1, raggio `collapse_impact` 0,5 × ∛(volume in m³) × v ÷ 7, al più 2,5 m, uno per urto. È ciò che fa cedere il
piano sotto e manda avanti il crollo.

**Perché rompere solo vicino all'urto.** Un pezzo di 36 m che al primo contatto diventa 224 blocchi nello stesso
frame è il picco peggiore possibile, e non somiglia a un crollo. Così la torre si consuma dal basso, un piano per
volta, e il lavoro si spalma da solo su 5-8 secondi.

**Alternative scartate.**
- *Tutto il pezzo in blocchi all'atterraggio (JS):* picco di nascite e di fisica in un frame.
- *Cerniera a mano (JS):* codice speciale per un moto che il motore fisico fa già.
- *Rottura per sforzo interno al pezzo:* è un secondo risolutore.

## 9. Posa e macerie

**Quando.** Rapier addormenta il pezzo (soglie 0,4 m/s e 0,5 rad/s per 0,5 s), oppure il pezzo è sveglio da 8 s
(posa forzata, per le pile che tremano).

**Come.** Per ogni voxel del mondo dentro le scatole del pezzo si campiona il volume con la trasformazione
inversa (DESIGN.md §4). Si scrive solo dove c'è aria o acqua; un posto già occupato schiaccia quel voxel.
- I blocchi tengono il loro materiale e il loro danno: un pezzo di muro, un tratto di trave, nuova copertura.
- Le macerie sfuse (crepe, blocchi minuscoli, sezioni schiacciate) usano la colonna "Macerie" di §9. Si versano
  in colonna dal punto d'urto fino al primo appoggio e scivolano finché nessuna colonna supera la vicina di più
  di un voxel, come il cumulo di `landPiece`.
- Un pezzo grande si posa a fette, ~100 mila campioni per frame (~1 ms), restando fisso e disegnato finché non
  ha finito.

**Dopo.** La zona conta un'aggiunta (statica al prossimo tick: un cumulo su un solaio pesa), la piastrella fisica
si rifà, l'acqua viene avvisata (`Water::touch`). Parte un evento "pezzo atterrato" con volume, velocità e
ingombro: S5 lo userà per il danno alle unità (`collapse_dmg`), che qui non si misura.

**Costo stimato:** blocco da 10³ ~0,07 ms più il commit (§10). Budget: ≤ 0,5 ms per frame, come DESIGN.md §4.

**Alternative scartate.**
- *Campionare tutto l'ingombro:* un pezzo da 64³ ruotato sono fino a 1,3 milioni di campioni, 13 ms.
- *I pezzi restano oggetti:* già scartato in DESIGN.md §4.
- *Raddrizzare il pezzo prima di scriverlo:* macerie più pulite. È una leva estetica, non di misura.

**Esito di S4.6 (2026-12-01).** Urto, rottura vicino al punto, cratere, posa a fette, macerie a cumulo, regolatore e
tetti sono fatti. Torre dell'acqua e casa di mattoni passano i controlli automatici del §11. Tre cose diverse da qui:
il campione della posa è il centro della faccia bassa del voxel; ogni posa ha una zona-macerie sola grande quanto la
sua impronta; le zone-macerie fanno il solo riempimento, senza statica (§14, punto 6). Un pezzo sotto 32 voxel si
versa come macerie. La casa non perde l'angolo per un HE: §14, punto 7. README.md, S4.6 in dettaglio.

**Esito di S4.7 (2026-12-01), sì/no aspetta il direttore.** Torre di 12 piani, crollo da fuoco e prova di carico
fatti, con i controlli del §11 tutti sì (conservazione 92-97 %, 0 sospesi, 0 pezzi vivi). Il fuoco abbatte la torre
dell'acqua in 6,9-7,1 s con un incendiario per gamba dei due piedi di un lato (uno solo: regge su tre gambe). Fuori dai
criteri: pezzi svegli al picco 120 nella torre (≥ 200), fisica 5,28 ms al peggio nella torre (≤ 3,0; 2,76 nel carico),
modifiche del frame 6,4 ms (torre) e 12,8 ms (carico) al peggio contro il tetto di 4,0 (il commit e la coda dopo la
posa di un pezzo grande). I frame sopra 16,6 ms stanno fuori dall'Update: la macchina era condivisa. Tre difetti
corretti: la posa scrive il pezzo fino a 2 voxel più in basso quando sotto c'è aria (le scatole a 2 voxel lo lasciano
sospeso e rinasceva all'infinito); la rete di sicurezza usa i voxel naturali (la mappa delle altezze dava il tetto della
torre e cancellava un pezzo di 48.896 voxel); le velocità fuori controllo. Le zone-macerie si appoggiano a qualunque voxel
costruito accanto (§14, punto 6). Le scelte: §14, punto 8. README.md, S4.7 in dettaglio.

**Esito di S4.8 (2026-12-01).** Le leve del §13: un componente di più di 8.192 voxel nasce sulla griglia di 32 (la
torre dell'acqua e l'angolo della casa restano interi), la posa a 40 mila campioni a frame, il ricalcolo delle distanze
di salto rimandato (al più una scatola a commit, nessuna dopo 1 ms), il regolatore sulla media degli ultimi 10 passi (su
30 frame non scattava mai). Più due difetti: la posa scrive sulla prima superficie sotto il pezzo (uno addormentato su un
altro pezzo restava appeso e rinasceva), e una scrittura in una zona-macerie ne abbassa il pavimento. Rientrano: 257-258
pezzi svegli al picco, 0 frame sopra 16,6 ms nelle righe dei colpi, modifiche al peggio 3,56 ms nel carico, crollo da
fuoco in 6,6 s, controlli tutti sì. Resta fuori di poco la fisica peggiore di un passo: 3,55 ms nel carico (p99 2,34),
6,30 ms nella torre a macchina carica (p99 3,01), tempo di Rapier fuori da collisione e risolutore. §14, punto 8.

## 10. Budget: come si resta nel frame

**Il punto di partenza misurato.** Con fuoco, fumo e acqua accesi il budget di S3 è al limite: 1,98 e 2,33 ms su
2. Le nascite, i crateri e le pose sono altre modifiche al mondo, che passano dallo stesso `commit()` e dalla
stessa coda di caricamento.

**Tre meccanismi.**

1. **Un tetto unico per le modifiche al mondo: 4,0 ms per frame sul thread principale**, misurato con l'orologio.
   - Ordine: colpi, nascite, crateri d'urto, pose, sbriciolamenti, poi fuoco e acqua.
   - Dopo ogni operazione si guarda l'orologio. Finito il tetto, il resto aspetta il frame dopo. Chi aspetta da
     più di 0,25 s passa davanti.
   - Un solo `commit()` e un solo `queue_changed` per frame (oggi sono due: colpi ed elementi).
   - Un'operazione da sola non supera ~1 ms: nascite e pose grandi sono già divise.
2. **Tutto il calcolo pesante su thread di lavoro:** riempimento, statica, ricette, rotture dei pezzi grandi,
   piastrelle. Il thread principale copia, applica e crea corpi.
3. **Un regolatore sulla fisica.** Se la media del passo supera 2,5 ms:
   - raddoppia la soglia sotto cui un blocco diventa subito macerie (5, 10, 20... voxel);
   - posa a forza i pezzi svegli più vecchi, 4 per frame.

   Con i tetti fissi: 256 pezzi svegli, 1.296 in tutto (i posti dell'atlante). Oltre, i blocchi nuovi diventano
   macerie, come i blocchi oltre il 48° nel JS.

**La correzione a `commit()`** (trovata al §2, punto 4):
- cella svuotata: distanza di salto 1 subito (è sempre sicura), ricalcolo vero in coda, 2 scatole per frame;
- cella riempita: alle celle vuote entro 7 si abbassa la distanza al minimo sicuro, senza ricalcolare la scatola.

Tocca anche il percorso di S3: dopo, la prova S3.3 e la S3.6 si rifanno per controllare che non peggiorino.

**Esito di S4.5 (2026-12-01).** Il tetto unico, il commit unico e la correzione sono fatti. La nascita della torre
dell'acqua (2.488 voxel) costa 0,08-0,11 ms, il commit di quel frame 1,85 ms. In più: una cella riempita manda alla
GPU le distanze abbassate delle vicine (prima non partivano), e più di 8 celle riempite vicine rifanno una scatola sola.
Le scatole di un pezzo si fermano a un quarto di risoluzione anche se sono più di 12 (§6). README.md, S4.5 in dettaglio.

**Thread principale, caso peggiore, a 60 fps.**

| Voce | ms | Fonte |
|---|---|---|
| Scenario e 50 unità | ≤ 0,5 | DESIGN.md §7, si misura in S5 |
| Modifiche al mondo, tutte (colpi, elementi, crolli) | ≤ 4,0 | tetto nuovo; oggi colpi 1,73 + elementi 1,12 misurati |
| Copie delle zone | ≤ 0,5 | stima 0,25 l'una, 2 per frame |
| Fisica | ≤ 3,0 | DESIGN.md §5, tenuto dal regolatore |
| Pezzi: trasformazioni e code | ≤ 0,3 | stima |
| Resto di Bevy | ≤ 1,0 | DESIGN.md §7 |
| **Totale** | **≤ 9,3** | su 16,6; DESIGN.md §7 diceva 9, prima di fuoco e fumo |

**Altrove.**

| Dove | Voce | Stima |
|---|---|---|
| Thread di lavoro | analisi della torre (riempimento + 3 giri + ricette) | ~20 ms, 2 frame di ritardo |
| Thread di lavoro | una piastrella fisica | 0,3-0,5 ms |
| Thread di rendering | brick (≤ 256 per frame) + volumi dei pezzi (≤ 1 MiB) | ≤ 1,0 ms |
| GPU | pezzi dinamici | ≤ 1,0 ms (DESIGN.md §3) |
| RAM | volumi dei pezzi 32 MiB, copie in volo ≤ 8 MiB, piastrelle ~6 MiB | ~46 MiB |

**Alternative scartate.**
- *Tetti fissi per voce (2 nascite, 2 pose per frame):* o sprecano il frame vuoto o sforano quello pieno.
- *Fisica su un altro thread:* da guardare solo se il regolatore non basta; il corpo e il mondo vanno comunque
  sincronizzati a ogni nascita e posa.
- *`parallel` di Rapier acceso subito:* DESIGN.md §5 lo tiene spento all'inizio; resta la prima leva.

## 11. Prove

Tutte a seme fisso, con riga in `evidence/perf.tsv`, log per frame e screenshot. Ogni riga porta: fps, frame
peggiore e p99, frame sopra 16,6 ms, picco di pezzi svegli, ms di fisica, di modifiche, di copia e di analisi.

| Prova | Cosa si fa | Cosa deve succedere |
|---|---|---|
| **Pioggia di blocchi** | 256 blocchi lasciati cadere su città e terreno, senza crolli | Fisica ≤ 3 ms con ≥ 200 svegli, nessun salto sulle giunture |
| **Torre di 12 piani** | Cannonate HE sui pilastri del piano terra di un lato | Scricchiola, ribalta o si schiaccia, crolla piano per piano; ≥ 200 pezzi svegli al picco; frame ≤ 16,6 ms |
| **Casa di mattoni** | Un HE su un angolo, un AP attraverso | Cade l'angolo con parte di tetto e solaio, il resto sta in piedi (≥ 40 % dei voxel al loro posto); l'AP da solo non fa cadere niente |
| **Torre dell'acqua** | Un HE su una gamba, poi su una seconda | Con tre gambe regge o si inclina, con due si rovescia di lato come corpo unico; la cisterna si rompe in blocchi grandi (legno) |
| **Crollo da fuoco** | Incendiario alla base della torre dell'acqua, nessun colpo | Le gambe bruciano, la statica cede, la torre cade; si annota il tempo dall'accensione |
| **Carico** | La torre crolla durante la prova S3.3 con fuoco, fumo e acqua accesi | Frame ≤ 16,6 ms, modifiche ≤ 4,0 ms, fisica ≤ 3,0 ms: **sì/no di S4** |

**Controlli automatici a fine prova:**
- nessun voxel sospeso: un riempimento completo della zona non trova componenti staccati;
- conservazione: voxel rimasti + macerie ≥ 70 % dei voxel di partenza (il resto è polvere e schiacciati);
- nessun pezzo ancora vivo dopo 20 s dall'ultimo urto.

**Test (`cargo test`):** pilastro tagliato = componente staccato; arco intero = niente; trave su due appoggi
regge; solaio oltre lo sbalzo cede; pilastro sovraccarico si schiaccia; voxel incrinato regge meno; baricentro
fuori dall'appoggio = ribaltamento; le scatole coprono tutti i voxel del pezzo; nascita e posa di un pezzo dritto
conservano i voxel; **ogni struttura generata sta in piedi da ferma**.

## 12. S4 in passi (una seduta Opus ciascuno)

| Passo | Lavoro | Prova |
|---|---|---|
| **S4.1** Zone e pezzi staccati | Zone degli edifici e zone-macerie, segni di rimozione, danno e aggiunta, copia densa, compito sul pool, riempimento e componenti, i due contatori. Per ora il componente staccato sparisce in polvere | Test del §11 sul collegamento. Un muro tagliato sulla casa: ms di copia e di analisi su torre e casa; screenshot |
| **S4.2** Statica | Retto, carichi, sezioni, piastre, ribaltamento, giri, scricchiolio. Tabella dell'utilizzo a riposo di ogni struttura; correzione della geometria del generatore (§14). Ciò che cede sparisce ancora in polvere | Test del §11 sulla statica. Tutte le strutture reggono da ferme. Torre colpita alla base: la parte alta cede; ms per giro |
| **S4.3** Rapier e piastrelle | `bevy_rapier3d =0.37.0`, controllo delle API citate qui, piastrelle `Voxels` da 8 m con il loro ciclo di vita, le due regole di passaggio. Blocchi disegnati come cubi Bevy | Pioggia di blocchi: **sì/no di Rapier**. Se no: piastrelle a scatole, poi Avian |
| **S4.4** Disegno dei pezzi | Atlante dei pezzi, scatole con ray marching dentro, profondità e ombra del mondo (DESIGN.md §4), caricamento a tetto | Pioggia di blocchi con pezzi voxel veri: GPU dei pezzi ≤ 1,0 ms; screenshot |
| **S4.5** Nascita | Ricetta sul thread di lavoro, nascita, tetto unico delle modifiche, un solo commit per frame, correzione di `commit()`. I pezzi cadono e restano oggetti | Torre dell'acqua con una gamba tagliata: si rovescia intera. ms di nascita. S3.3 e S3.6 rifatte: non peggiorano |
| **S4.6** Urto, rottura e posa | Eventi d'urto, rottura vicino al punto, cratere, sonno, posa a fette, macerie e cumulo, regolatore e tetti | Casa di mattoni e torre dell'acqua del §11, con i controlli automatici |
| **S4.7** Misura | Torre di 12 piani, crollo da fuoco, prova di carico; README e `perf.tsv` | **sì/no di S4**: ≥ 60 fps durante il crollo e ≥ 200 pezzi |
| **S4.8** (solo se serve) | Le leve del §13 su ciò che sfora | Ripetizione di S4.7 |

Sono 7 sedute più una di riserva. Il piano ne stimava una o due: l'ordine mette prima ciò che può dire NO presto
(S4.2 la statica a 25 cm, S4.3 Rapier).

## 13. Rischi

| Rischio | Segnale | Risposta |
|---|---|---|
| Urti fantasma sulle giunture delle piastrelle (DESIGN.md §12) | blocchi che saltano nella pioggia di S4.3 | `combine_voxel_states` di parry; poi piastrelle a scatole greedy; poi Avian |
| 200 pezzi svegli sopra i 3 ms (DESIGN.md §12) | S4.3 | meno scatole per pezzo (i blocchi di griglia ne usano 1-3), `parallel`, sonno più svelto; il regolatore tiene comunque il frame |
| Statica troppo lenta su un edificio grande (DESIGN.md §12) | un giro sopra 8 ms | sweep solo nel riquadro pieno dello strato, corse verticali, zone più piccole |
| Le strutture non reggono da ferme | tabella dell'utilizzo di S4.2 | geometria del generatore (§14) |
| Masse troppo diverse (un pezzo da 1.000 t su un blocco da 190 kg) | pile che tremano e non si addormentano | tetto alla massa dei pezzi grandi, soglia minima dei blocchi più alta, posa forzata a 8 s |
| Un pezzo grande rimbalza tra mondo e corpo | la stessa parte nasce e si posa più volte | ogni urto ne stacca i blocchi vicini; posa solo dopo 0,5 s di sonno |
| La nascita da 64³ sfora il tetto | modifiche sopra 4 ms in S4.5 | correzione di `commit()`; poi tetto a 32 voxel per lato |
| Le piastrelle arrivano tardi e un pezzo attraversa il terreno | pezzi sotto la mappa | più anticipo sull'ingombro; la rete di sicurezza del §7 |
| Scie di voxel sospesi dopo la posa | il controllo automatico del §11 fallisce | la posa segna la zona; un'analisi in più a crollo finito |

## 14. Scarti dal JS e decisioni per il direttore

Le regole del JS non si toccano da qui (RULES-REF.md). Questi punti vanno anche in `SPIKE-NOTE.md` a S6.

1. **Strutture che non reggono da ferme (§2).** **Deciso dal direttore il 2026-12-01: geometria del generatore,
   le regole restano quelle del JS.** Pilastri della torre da 2 m (`pillar_m`) e una fila di pilastri interni
   negli edifici a scatola con un lato sopra i 12 m. Cambia l'impronta del mondo e di poco i brick di S2 e S3.
   Scartato: `statics_load` 2.
2. **Ciò che non è retto cade come pezzo** invece di sparire in polvere (§5). Si vede il solaio che viene giù.
3. **Rottura solo vicino all'urto** invece di tutto il pezzo all'atterraggio (§8). Serve al budget e al crollo
   piano per piano.
4. **Ribaltamento senza cerniera** (§8): stesso effetto, lo fa il motore fisico.
5. **Analisi subito dopo una rimozione** invece che ogni 0,3 s (§4).
6. **Zone-macerie senza statica** (S4.6): un pezzo posato è già fermo per la fisica, e il JS non ha mai controllato un
   pezzo atterrato (diventava un cumulo). Con la statica il telaio di legno coricato della torre dell'acqua perdeva un
   terzo dei voxel e tornava a cadere. I detriti su un solaio restano nella zona dell'edificio, con la sua statica.
7. **Da decidere: l'angolo della casa non cade per un HE** (S4.6). Con la regola del JS un voxel non retto con un
   voxel qualsiasi sopra resta appeso: l'angolo pende dal solaio di copertura e dal tetto, e il solaio di travi arriva
   retto a 4 m. Né un HE né sette, né i muri del piano terra tolti su 8 × 6,5 m lo fanno cadere. Le strade: tenere il JS,
   oppure appendere solo a un voxel retto (l'angolo cederebbe uno strato a giro). La prova S4.6 stacca l'angolo con un
   taglio. README.md, S4.6 in dettaglio.
8. **Deciso: S4 SÌ** (il direttore, 2026-12-01), con la nota sulla fisica peggiore di un passo (S4.7; dopo S4.8 resta solo la fisica peggiore di un passo, 3,55 ms sotto carico
   con p99 2,34: si rimisura a macchina scarica, poi sì, o sì con la nota, o una leva nuova sulle piastrelle). In S4.7: Tre criteri fuori: 120 pezzi svegli al picco (non 200), fisica 5,28 ms al
   peggio (un passo, p99 2,40), modifiche del frame fino a 12,8 ms sotto carico. Le strade: S4.8 con le leve del §13
   (pezzi grandi spezzati in più parti alla nascita, meno scatole, regolatore più basso, posa e commit dei pezzi grandi
   su più frame) e S4.7 rimisurata a macchina scarica; oppure un sì con le note, rimandando le leve al gioco. README.md,
   S4.7 in dettaglio.

## 15. Parametri nuovi in `spike.toml`

`[collapse]`, ognuno con la fonte accanto.
- Dal JS @fc9b0d0: `collapse_g` 12, `collapse_delay` 0,7, `collapse_min` 4 voxel, `collapse_block` 5,
  `collapse_chunk` 10, `collapse_frac` 0,15, `collapse_impact` 0,5, `statics_span`, `statics_load`,
  `statics_moment` 1, `statics_tip` 1,2 voxel, `statics_iter` 3, `struct_settle` 0,3, `struct_weak` 0,8.
- Dello spike: tetto delle modifiche 4,0 ms; soglia del regolatore 2,5 ms; pezzi svegli 256; lato massimo 64;
  piastrella 8 m, 128 vive, 4 per frame; analisi insieme 2; sonno 0,5 s; vita massima 8 s; velocità di rottura
  3 m/s; raggio di rottura 0,5 s × v; blocchi per urto 32; massa 37,5 kg per unità di peso.
- Di S4.8: lato 32 (`big_side`) per i componenti di più di 8.192 voxel (`big_voxels`); posa a 40 mila campioni a frame
  (`set_down_samples`, era 100 mila); soglia del regolatore sulla media degli ultimi 10 passi (era 30 frame).
