# Piano per la qualità visiva

> Stato: approvato dal direttore il 2026-12-04, opzione 1: "salva il piano e prepara l'art bible adesso".
> Il lavoro sul gioco comincia **dopo la fine del porting**. Prima si preparano solo documenti e immagini.

## Il problema

Il gioco funziona, ma manca una direzione visiva unica. Voxel, modelli, animazioni e interfaccia sono stati fatti
"abbastanza da funzionare", ognuno con le sue regole. Il piano fissa prima il traguardo, poi organizza la produzione
in quattro filoni con una verifica comune.

## 0. Il traguardo visivo (si prepara durante il porting)

- **Art bible** (`design/art-bible.md`, skill `/art-bible`):
  - palette per bioma;
  - leggibilità dall'alto a distanza RTS;
  - rapporto fra voxel e poligoni;
  - come si mostrano danno e usura;
  - riferimenti visivi.
- **Fotogramma obiettivo:** uno screenshot di oggi ridipinto, "il gioco dovrebbe somigliare a questo". È il metro di
  ogni revisione.
- **Scene di riferimento fisse:** 5 inquadrature (villaggio, scontro, fuoco, deserto, notte o neve) catturate in
  automatico a ogni modifica grafica, per confrontare il prima e il dopo sulle stesse immagini.

## 1. Mondo voxel: regole generative v2

- **Tre livelli:**
  - **Macro:** zone di controllo dell'Orda e delle fazioni, come regioni a grafo con confini leggibili (posti di
    blocco, filo spinato, insegne); posizione dei siti di gioco (partenza, campi, punti delle quest).
  - **Meso:** insediamenti, strade fra i siti, alture, guadi.
  - **Micro:** decorazione, patina, ostacoli, vegetazione.
- **Spazio libero e accessibilità:**
  - una zona riservata attorno a ogni sito;
  - corridoi minimi fra i siti, uno per il carro e uno per la fanteria;
  - una pendenza massima;
  - un validatore che percorre la `NavGrid`, ripara le mappe difettose o le scarta;
  - un test su 100 semi: nessuna quest può risultare irraggiungibile.
- **Registro unico dei terreni** (`data/terrain.toml`). Ogni tipo (fango, sabbia, ghiaia, asfalto rotto, erba alta,
  neve…) ha:
  - un **aspetto**: palette, grana, patina, tracce dei cingoli, polvere;
  - un **effetto**: velocità, rumore, copertura, infiammabilità, resistenza dei voxel.

  Grafica e regole leggono la stessa fonte.
- **Resa:**
  - variazione di colore per voxel;
  - occlusione ambientale e luce del cielo;
  - bordi smussati nel ray marcher;
  - erba e ciuffi istanziati;
  - colori diversi per bioma.
- **Strumento di anteprima del generatore:** cursori, seme, galleria di mappe. Si lega allo strumento GIS
  (`gis-map-tool` dopo il porting).

## 2. Modelli poligonali

Oggi i modelli nascono da script geometrici in Blender: puliti ma poveri.

| Strada | Pro | Contro |
|---|---|---|
| **A. Ibrida (consigliata)** | Qualità alta dove conta, controllo dello stile | Più passaggi |
| B. Solo procedurale, migliorata | Tutto sotto controllo | Tetto di qualità basso |
| C. Artista esterno per i pezzi principali | Qualità migliore | Costo e tempi |

La strada A per ogni famiglia di modelli:
- **Carro e mezzi:** kitbash da un kit modulare; dettagli cotti da una versione ad alta risoluzione (bulloni,
  saldature, piastre); trim sheet condivisi.
- **Soldati:** base umana parametrica (MPFB, CC0) più il kit di equipaggiamento esistente.
- **Props:** basi CC0 (Quaternius, KayKit) ristilizzate con la nostra palette.
- **Dal concept al 3D con l'IA:** solo come bozza. Attenzione alle licenze in UE: vedi
  `reports/Fanteria RTS e pipeline Blender.md`.

**Texture:**
- atlante e trim sheet condivisi;
- occlusione e curvatura cotte;
- usura dei bordi coerente con la patina dei voxel (V5).

**Controlli su ogni modello:**
- giro a 360°;
- confronto col concept;
- budget di triangoli e LOD;
- revisione nello Studio;
- screenshot in gioco.

## 3. Animazioni

- **Uno scheletro standard** per tutti gli umani, compatibile con Mixamo e Rigify, per riusare e trasferire le
  animazioni.
- **Fonti:**
  - Mixamo (ammesso nei giochi, ma non si ridistribuiscono i file grezzi);
  - mocap libero CMU;
  - mocap da video girato col telefono (Rokoko Vision, Move.ai) per i movimenti militari specifici.
- **Set minimo:**
  - camminata e corsa in 8 direzioni, con le transizioni;
  - posture in piedi, in ginocchio e a terra, con i passaggi fra le tre;
  - mira e ricarica;
  - granata;
  - soppressione (rannicchiarsi);
  - colpito, e 3-4 morti diverse;
  - trasporto delle armi pesanti;
  - salire e scendere dai mezzi.
- **Nel motore:**
  - fusione delle animazioni (`AnimationGraph` di Bevy);
  - parte alta e parte bassa del corpo separate;
  - IK dei piedi sui voxel;
  - morti come ragdoll in Rapier.
- **Mezzi:** sospensioni, rinculo, beccheggio in frenata.

## 4. Interfaccia

- **Design system:** caratteri, colori, icone, stile militare diegetico (stencil, carta, radio). Con le skill
  `/ux-design` e `/team-ui`.
- **Mockup** in un artefatto, rivisti col direttore prima del codice.
- **Icone** vettoriali coerenti.
- **Leggibilità immediata** di soppressione, morale, munizioni e raggio radio.
- **Accessibilità:** scala del testo, modalità per daltonici.

## Processo e ordine dopo il porting

Ogni filone ha una sua sessione ("Rustline Commander · Grafica: …") e chiude con un checkpoint sulle scene di
riferimento.

Ordine:
1. Art bible e fotogramma obiettivo.
2. Registro dei terreni e generatore v2. Cambia anche il gameplay, per questo viene presto.
3. Carro e mezzi.
4. Soldati e animazioni.
5. Interfaccia.
6. Luce e post-processing finali.

Mondo, modelli dei mezzi e interfaccia possono andare in parallelo.

## Direzione del look (2026-12-04)

- **La preferenza del direttore:** lo stile PlayStation 1, anche per "barare" sugli asset:
  - pochi poligoni;
  - texture piccole;
  - nessun servizio a pagamento;
  - risorse di sistema risparmiate.
- **La proposta: "PS1+"**, un filtro applicato a fine rendering e attivato da un'opzione (`--look ps1`):
  - risoluzione interna da ×2 a ×4;
  - colore a 15 bit con dithering e nebbia;
  - interfaccia, contorni, icone e anello radio a piena risoluzione;
  - sui soli modelli, tremolio dei vertici e texture affini lievi o spenti.
- **Quando:** primo passo dopo il porting, con gli screenshot delle 5 scene di riferimento.
- **Il filtro CRT** si valuta dopo.
- **Prove:**
  - prove statiche su screenshot veri in `references/look/ps1-prova-*.png`;
  - prompt nello Studio, gruppo "Look PS1".

## Decisioni aperte

- La strada dei modelli: A (proposta), B o C.
- I riferimenti visivi del direttore (giochi, film, foto) per l'art bible.
