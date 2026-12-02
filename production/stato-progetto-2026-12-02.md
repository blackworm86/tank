# Stato del progetto e stima del porting completo (2026-12-02)

Report chiesto dal direttore alla fine del passo 8 del crollo progressivo. Le cifre vengono dallo Stato di
`production/porting-plan.md`, dai test e dalle corse automatiche di oggi.

## 1. In breve

- **La fetta verticale in Rust + Bevy è finita e giocabile:** P0-P5, più i detriti dei colpi (P6) e il crollo
  progressivo degli edifici (`design/collapse-progressive.md`, passi 1-8).
- **Le due richieste principali della prova del direttore sono fatte:** i crolli piano su piano e i detriti. Restano
  l'acqua nei crateri, il fuoco e il fumo, e i modelli veri.
- **Il motore regge con margine.** Con la torre di 12 piani che crolla, il frame medio sta fra 1,9 e 2,7 ms
  (369-534 fps), con un tetto di 16,6 ms. La fisica non supera 2,1 ms a passo, e il regolatore non è mai intervenuto.
- **Il porting completo si può cominciare subito.** La stima è di **14-18 sedute**: circa **2-3 settimane** al ritmo
  di questi due giorni, purché il direttore provi ogni fase entro il giorno dopo (§5).

## 2. Cosa c'è oggi in Rust

Circa 18.600 righe in `src/`, 57 commit dal 2026-12-01, suite verde (245 test).

| Fase | Contenuto | Prova |
|---|---|---|
| P0 | Impianto Cargo, Bevy =0.20.1, Rapier =0.37.0, `config/game.toml`, CI | finestra, test |
| P1 | Mondo voxel a brickmap, ray marching, ombre, acqua, camera RTS, mappa di prova | ≥ 60 fps, screenshot |
| P2 | Carro: guida sul rilievo, torretta, cannone, linea di tiro, colpi HE e AP | test delle regole, screenshot |
| P3 | Statica, pezzi, Rapier a piastrelle, urti, posa, macerie | `--collapse`, controlli automatici |
| P4 | Squadra di fanteria, ordini, pausa tattica, percorsi | `--squad`, screenshot |
| P5 | Predoni con IA, missione con uscita, vittoria e sconfitta | `--mission`, partita completa |
| P6 | Detriti dei colpi (al più 600 cubetti) | test, screenshot |
| Crolli | Piani, controllo del piano, blocco che cade, cumulo, crolli parziali, carico d'impatto, tre casi | `--collapse`, 9 casi su 3 mappe |

### Il crollo progressivo, passi 7 e 8 (di oggi)

- **Passo 7, carico d'impatto** (`6b9adf1`):
  - un pezzo che urta un edificio con piani gli lascia per 0,5 s il carico `m (g + Δv / t_c)`;
  - l'analisi parte subito, senza scricchiolio;
  - prova: un solaio appoggiato non fa cedere il piano, lo stesso solaio lasciato cadere a 7 m/s sì.
- **Passo 8, i tre casi di `--collapse`:**
  - «lato»: la fila sud dei pilastri;
  - «pieno»: tutto il piano terra;
  - «mezzo»: tutto il 7° piano.
- **Gli otto controlli nuovi:** dispersione, baricentro, quota del cumulo, inclinazione, spostamento della cima,
  ordine dei piani, tempo, nessun pezzo alto.
- **Esito:** i 9 casi su 3 mappe passano, e nel gioco passano tutti e tre.
  - La torre scende in 2,3-2,9 s, cioè 1,19-1,48 volte la caduta libera (le demolizioni vere stanno fra 1,2 e 1,6).
  - Nel caso «lato» si inclina di 3° verso il taglio.
  - Il caso «mezzo» schiaccia i piani 6-0 verso il basso, poi 7-10 verso l'alto.
  - Conservazione del materiale fra il 94,5 e il 95,9 %.
- **Correzione:** il cumulo si versava da un punto solo e veniva un cono di 12,5 m. Ora si versa su tutta
  l'impronta, come prevede il progetto.
- **Taratura:**
  - `crush_energy_k` è passato da 0,2 a 0,15: resta intatta solo la cima, e il tempo coincide con quello delle
    demolizioni vere;
  - il limite della quota del cumulo è salito a 0,5 H, perché la cima intatta ci resta sopra.
- **Screenshot:** `production/qa/evidence/porting-p3-pancake-*.png`, nove in tutto (prima, durante e dopo per ogni caso).

## 3. Cosa resta del JS

Il prototipo (`prototypes/rustline-commander/js/`) ha circa 21.100 righe. Ne è portato circa un terzo: il mondo, il
carro, il danno, i crolli, la squadra, i predoni, la missione. Resta, raggruppato in fasi da una seduta o due:

| # | Fase proposta | File JS (righe) | Sedute |
|---|---|---|---|
| 1 | Acqua che riempie i crateri | `water.js` (277) | 1 |
| 2 | Fuoco e fumo, effetti | `fire.js`, `fxfire.js`, `particles.js`, `fxplus.js`, `post.js` (circa 900) | 2 |
| 3 | Modelli veri di mezzi, soldati, edifici (pipeline Blender già pronta) | `models.js`, `assets.js`, `soldiers.js` (circa 970) | 2 |
| 4 | HUD completo, minimappa, nebbia di guerra | `hud.js` (1.119), parte di `view.js` | 2 |
| 5 | Officina, moduli, equipaggiamento, schermo del carro | `loadout.js` (resto), `modules.js`, `tankscreen.js` | 2 |
| 6 | Squadre complete: reclutamento, formazioni, armi pesanti, menu degli ordini | `squads.js` (resto), `formation.js`, `heavyweapons.js`, `ordermenu.js` | 2 |
| 7 | Fazioni, morale, dottrina | `factions.js`, `morale.js`, `doctrine.js` (circa 660) | 1 |
| 8 | Campagna ad albero, settori, territorio, guarnigioni, storylet, missioni, incontri | `campaign.js`, `sectors.js`, `territory.js`, `garrison.js`, `storylets.js`, `missions.js`, `encounters.js` (circa 2.000) | 2-3 |
| 9 | Mappe procedurali grandi: biomi, strutture, ponti, alberi | `biomes.js` (1.096), `structs.js` (1.645), `bridges.js`, `trees.js` | 2-3 |
| 10 | Qualità grafica e impostazioni | `quality.js` | 1 |

Totale: **17-19 sedute** di lavoro, alcune già in parte fatte, per cui ne conto **14-18**.

## 4. Rischi e cose aperte

- **Hardware:** nessuna misura sulla GTX 1080 Ti di §8.3. I numeri sono di questa macchina, e servono quelli.
- **Il blocco che cade non ha collider:** si disegna e basta, quindi non spinge i carri e i soldati che ha sotto. Va
  bene finché nessuna unità sta accanto a un palazzo che crolla; con la fanteria in città diventa visibile. Costa
  mezza seduta.
- **Le mappe grandi** (fase 9) sono il punto più incerto. `structs.js` e `biomes.js` sono i file più lunghi del JS, e
  gli edifici generati dovranno avere i solai che il crollo per piani si aspetta.
- **Le decisioni ancora aperte** (`porting-plan.md`, «Da decidere più avanti»):
  - l'ordine delle fasi P6+;
  - la regola dell'angolo della casa;
  - il fumo sulle unità.
- **I modelli** dipendono dalla procedura di Blender e dall'approvazione del direttore modulo per modulo
  (`design/soldier-procedure.md`, `design/vehicle-procedure.md`). È il collo di bottiglia più probabile, perché
  aspetta il giudizio del direttore e non il codice.

## 5. Quando si può fare il porting completo

- **Si può cominciare adesso.** La fetta verticale ha provato l'architettura su tutti gli strati: mondo, fisica,
  crolli, unità, IA, missione, HUD. Nessuna delle fasi che restano chiede di rifare qualcosa di fatto.
- **Il ritmo osservato:** in due giorni sono uscite cinque fasi, i detriti e gli otto passi del crollo. Sono circa
  8-10 sedute al giorno, con il direttore che prova a fine giornata.
- **La stima:**
  - **le regole** del JS tutte portate (fasi 1-2 e 4-10): **14-18 sedute**, quindi **circa 2 settimane** se ogni fase
    viene provata entro il giorno dopo;
  - **con i modelli veri** (fase 3) e la prova su GTX 1080 Ti: **circa 3 settimane**, cioè intorno al 20-23 dicembre
    2026;
  - **i rischi:** le mappe grandi (fase 9) e le approvazioni dei modelli possono aggiungere una settimana.
- **La proposta di ordine:**
  1. per primo quello che il direttore ha notato nella prova (acqua, fuoco e fumo, modelli);
  2. poi l'interfaccia (HUD, minimappa, nebbia);
  3. poi i sistemi di gioco (officina, squadre, fazioni);
  4. per ultime la campagna e le mappe grandi, che usano tutto il resto.
