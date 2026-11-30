<!-- PROTOTYPE - NOT FOR PRODUCTION -->
# Regole di riferimento: dal gioco JS allo spike voxel

Il gioco JS (`prototypes/rustline-commander/`) è il **riferimento delle regole**. Lo spike non lo traduce e non lo tocca mai:
riscrive da zero solo quello che serve alla misura. Questo file dice *dove* guardare e *a quale versione* del JS ci si riferisce.

**Commit di riferimento: `fc9b0d0`** (iterazione 155, 2026-12-01).

## Cosa serve allo spike

| Regola | File JS (a `fc9b0d0`) | Cosa contiene | Fase che la usa |
|---|---|---|---|
| Materiali fini (24) | `js/structs.js:11` `FM`, `FMCOL` | elenco e colori dei materiali di una cella fine | S1, S2 |
| Statica per materiale | `js/structs.js:26-35` `FMW` `FMC` `FMM` `FMS` | peso, carico, momento e sbalzo per cella | S1, S4 |
| Danno per materiale | `js/structs.js:36-43` `FMHP` `FMARM` `FMSOFT` | integrità, mm di penetrazione assorbiti, quanto mordono proiettili e schegge | S1, S3 |
| Esplosione HE | `js/structs.js:417` `carveSphere`, `:451` `structHurt`, `:488` `structBlast` | sfera con decadimento sull'integrità | S3 |
| Foro AP, scheggiatura | `js/structs.js:780` `structRay`, `:809` `structChip`, `:832` `structShot` | tunnel per penetrazione, scheggiatura | S3 |
| Statica e crolli | `js/structs.js:226` `staticsFail`, `:368` `crumble`, `:382` `structCheck`, `:516` `spawnPieces`, `:617` `updatePieces`, `:710` `landPiece` | carichi, momenti, ribaltamento, pezzi che cadono e si posano | S4 |
| Macerie | `js/structs.js:692` `rubbleOf` | in cosa si trasforma un materiale crollato | S4 |
| Danno alle unità | `js/damage.js` (`dmgProfile`, `armourHit`) | solo per lo scenario di carico | S5 |
| Fuoco | `js/fire.js` (`igniteArea`, `burnCell`, `updateFires`) | fuori misura per ora, solo per sapere che esiste | S1 (nota) |

Le dimensioni cambiano: nel JS una cella fine sta dentro una griglia di 1 m (`struct_res` da 2 a 4 celle per metro), nello
spike il voxel è sempre 25 cm. I valori per cella vanno quindi **riscalati** e la scala va scritta in `DESIGN.md` (S1).

## Come si resta sincronizzati

1. All'inizio di ogni fase, dalla radice del repo:
   `git log --oneline fc9b0d0.. -- prototypes/rustline-commander/js/structs.js prototypes/rustline-commander/js/damage.js prototypes/rustline-commander/js/fire.js`
2. Se non esce nulla, il riferimento vale ancora. Se esce qualcosa, si leggono i diff. Se toccano una regola della tabella,
   si aggiornano qui i numeri di riga, il commit di riferimento e i valori in `spike.toml`, con la fonte accanto.
3. Il flusso va in una sola direzione: dal JS allo spike. Una scoperta dello spike che dovrebbe cambiare il design
   (per esempio "la statica così non regge a 25 cm") si scrive in `SPIKE-NOTE.md` e la decide il direttore. Non si
   corregge il JS da qui.
4. Ogni valore preso dal JS e messo in `spike.toml` porta un commento `# da structs.js FMHP @fc9b0d0`.
