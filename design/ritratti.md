# Ritratti dei soldati (16 dicembre 2026)

Ogni soldato ha un **ritratto suo, generato e animato** (risposta R5 in [interfaccia-v01.md](interfaccia-v01.md)), al
posto del ritratto unico di prova. Il direttore: «generare una grande quantità di soldati, con caratteristiche
combinabili (elmetti, capelli, occhiali, bandane, cicatrici, tatuaggi). Devono essere maschi e femmine, di tante età
e etnie diverse, magri, grassi ecc.»

## 1. Da dove vengono i pezzi

- I pezzi li genera il **direttore con Gemini** (Nano Banana 3), seguendo la **procedura** dello **Studio asset**
  (vista «Ritratti · procedura», §9): 46 immagini in un ordine fisso, un passo alla volta. Fonte unica dei prompt e
  dei passi: `tools/ritratti/scrivi_prompt.py`, che scrive anche la copia di lettura
  [ritratti/prompt-procedura.md](ritratti/prompt-procedura.md) e che `seed.py` dello Studio importa.
- Ogni passo allega un **foglio** già pronto (`tools/ritratti/fogli.py`): manichini grigi su magenta, o il viso da
  cambiare, in riquadri con cornice nera; per le teste e i pezzi anche il ritratto di prova del direttore, **solo per
  lo stile**. I manichini fissano inquadratura e sagoma del cranio (`tools/ritratti/manichini.py`).
- `fogli.py taglia` porta l'immagine di Gemini a pixel art del gioco: trova i riquadri, legge ogni blocco al centro,
  toglie il magenta, riduce i colori. Nelle teste camicia e resto hanno tavolozze separate, così nessun colore della
  camicia finisce sopra il collo (con una tavolozza sola le sopracciglia chiare uscivano verde oliva), e i bordi tinti
  dal magenta prendono il colore del contorno (`pulisci.quantize_head`). Pezzi ed espressioni si ricavano come **differenza** dal manichino o dalla testa.
- Finché i pezzi non ci sono, il gioco usa **pezzi provvisori**: le teste della prima prova e l'elmetto del ritratto di
  prova.

## 2. Misure

- **Ritratto grande** (scheda allargata): 40 × 71, come `PORTRAIT_DETAIL_TEST`.
- **Ritratto piccolo** (scheda della squadra): 40 × 44, è il grande **tagliato dalla riga 12 alla 55**, alla stessa
  scala, come nel prototipo (verificato: 0 pixel di differenza, a parte gli angoli della cornice).
- **Righe fisse per tutti**: calotta 9, occhi 32, punta del naso 41, bocca 45, mento 53, spalle dalla 56. Sono le
  righe del ritratto di prova; il gioco ci aggancia pezzi e animazioni.

## 3. Teste e crani

- **24 teste base**: 12 donne e 12 uomini; per sesso 4 giovani, 4 adulti, 4 anziani; 4 magri, 4 medi, 4 robusti; 17
  origini; ognuna con una fisionomia sua (tabella in [ritratti/prompt-procedura.md](ritratti/prompt-procedura.md)).
  **Tutte rasate e senza barba**: calotta di sola pelle, niente capelli, barba, baffi né ombra di barba (il direttore,
  16 dicembre: «le facce base non dovrebbero avere né barba né capelli»). Restano le sopracciglia.
- **Barbe separate** (il direttore, 16 dicembre, al posto delle barbe nella testa): 6 tipi (C1 barba piena, C2
  basette con barba corta, C3 barba lunga, C4 baffi, C5 barba incolta, C6 pizzetto), ciascuno disegnato sulle 8
  espressioni del viso medio, così la barba si apre con la bocca.
- **Due crani**, **medio** e **largo**, 2 pixel a lato di differenza dalle tempie in giù (il direttore, 16 dicembre:
  «facciamo che abbiamo solo teste medie e larghe, evitiamo strette»; prima erano tre, con lo **stretto** per i magri).
  Calotta, tempie e orecchie seguono il manichino del cranio, mascella, guance, mento e collo la fisionomia. Punti di
  aggancio in `design/ritratti/riferimento/crani.json` (la voce `stretto` resta solo per i fogli della fase A).
- **Il cranio di ogni testa** è nella tabella di [ritratti/prompt-procedura.md](ritratti/prompt-procedura.md) (fonte
  `scrivi_prompt.HEAD_SKULL`, letta da `kit.py`), misurato sulle teste rasate alle righe 9-28: quanto la testa esce dal
  manichino (pesato tre volte) contro quanto vuoto lascia sotto il copricapo. **Medio**: F02, F04, F05, F09, M03, M05,
  M08, M10. **Largo**: le altre 16, cioè 7 delle 8 che erano strette (F01, F07, F12, M01, M04, M07, M12:
  escono dal medio di 1 pixel a lato, il largo le copre con margine), le 8 robuste e F10, al limite. F05, ex stretta,
  calza nel medio.
- I pezzi che toccano la sagoma (copricapi e capelli) si generano **due volte, una per cranio**; barbe, occhiali, segni
  e ferite una volta sola, sul viso medio, e lo strumento li adatta ai due crani. L'adattamento automatico (togliere o raddoppiare
  le colonne centrali) resta solo come riserva interna.

## 4. Gli strati, dal basso

1. **Testa base**: busto, collo, viso e pelle, rasata e senza barba.
2. **Segni** (E) e **ferite** (G): cicatrici, ustioni, sporco schiariscono o scuriscono la pelle sotto di loro;
   tatuaggi, bende e sangue sono disegnati sopra.
3. **Espressione** (§7): occhi, sopracciglia e bocca della testa, quando non è neutra.
4. **Barba** (C), solo per gli uomini: la cella della stessa espressione.
5. **Capelli** (B).
6. **Occhiali e coperture** (D).
7. **Copricapo** (A). Sotto un copricapo i capelli si tagliano sopra la sua tesa; afro (B7) e cresta (B9) non vanno
   con gli elmetti (A1, A2).

Ogni strato si taglia sulla sagoma della testa dove serve (barbe e segni non escono dal viso).

## 5. Colori

- **Pelle**: quella della testa base, quindi dell'origine. Il gioco può spostarla di un tono più chiaro o più scuro,
  per avere più soldati diversi dalla stessa testa.
- **Barbe**: generate castano medio e ricolorate come i capelli, di solito nello stesso colore dei capelli.
- **Capelli**: generati castano medio, ricolorati su sei scale: nero, castano scuro, castano, biondo, rosso,
  grigio-bianco. Gli anziani hanno più spesso il grigio.
- **Copricapi**: il loro colore; più avanti i colori della fazione.

## 6. Come si sceglie (il seme)

- Ogni soldato ha un **seme**, fissato quando entra nella compagnia e salvato con lui: lo stesso soldato ha sempre la
  stessa faccia.
- Dal seme, con pesi e regole in `config/ritratti.toml`: la testa (sesso, età, corporatura), il tono di pelle, i
  capelli e il loro colore, la barba per gli uomini (anche nessuna), occhiali, segni e copricapo. Le regole dicono cosa non si combina e quanto spesso
  esce ogni pezzo; il copricapo può dipendere dal ruolo.

## 7. Espressioni e animazione, alla «Doom guy»

Il direttore: il volto deve vivere e reagire allo stato del soldato, come la faccia nella barra di Doom (1993). Se ne
prende il principio, non il disegno.

**Come si fanno.** Le espressioni cambiano occhi, sopracciglia e bocca: non si possono fare spostando pixel. Si
generano con Gemini **testa per testa**, su un foglio con il viso di quella testa ripetuto 8 volte («cambia solo
l'espressione»): così restano la stessa persona, nella stessa posizione. Lo strumento tiene di ogni espressione solo
la zona che cambia e il gioco la incolla sulla testa intera, sotto barba, capelli, occhiali e copricapo; della barba
il gioco sceglie la cella della stessa espressione. **La testa resta sempre di fronte**: girarla vorrebbe dire rifare ogni capigliatura ed elmetto
girati; il gioco la sposta di 1 pixel verso il lato del colpo.

**Le sette espressioni di ogni testa** (il direttore, 16 dicembre: «7 espressioni»; fase B della procedura):
sguardo a sinistra, sguardo a destra, occhi chiusi, dolore, urlo, ghigno, paura.

**Le ferite** sono quattro pezzi del gruppo G, uno per grado, disegnati sul viso medio e adattati al viso di
ogni testa: G1 graffi e sporco, G2 lividi e un taglio, G3 sangue, G4 gravemente ferito. Restano sotto le espressioni,
che quindi si vedono sempre.

| Salute | Ferite |
|---|---|
| sopra 75% | nessuna |
| 50-75% | G1 |
| 25-50% | G2 |
| 10-25% | G3 |
| sotto 10% | G4 |

**Gli stati e le facce**, dal più forte: quando due stati si sovrappongono vince quello più in alto.

| # | Stato | Faccia | Quanto dura |
|---|---|---|---|
| 1 | Caduto (R3) | occhi chiusi, ritratto spento in grigio | sempre; la scheda sparisce dopo qualche secondo |
| 2 | Colpito | dolore, testa spostata di 1 pixel verso il colpo, lampo rosso | 0,6 s |
| 3 | Soppresso o morale a terra | paura | finché dura lo stato |
| 4 | Uccisione o promozione | ghigno | 1,5 s |
| 5 | Spara | urlo | durante la raffica e 0,3 s dopo |
| 6 | Parla alla radio | bocca che si apre e chiude (urlo e neutra alternati, leggeri) | la riga della radio |
| 7 | A riposo | neutra; sguardo a sinistra, al centro o a destra ogni 1,5-4 s; occhi chiusi 120 ms ogni 3-6 s | sempre |

Il **respiro** (testa e spalle su e giù di 1 pixel, lento, sfasato da soldato a soldato) vale in ogni stato tranne il
primo. Durate e soglie stanno in `config/ritratti.toml`. Il simbolo del caduto lo disegna il direttore.

**Le immagini da generare** sono le 46 della procedura (§9).

## 8. Nel gioco

- **Il seme** (`Soldier::face`): fuori campagna viene da squadra, posto e ruolo, quindi è lo stesso a ogni partita; in
  campagna il soldato la porta con sé (`CarryMan::face`, nel salvataggio), quindi tiene la faccia di settore in settore;
  un uomo nuovo ne prende una dal settore e dal suo posto. Segue il soldato da squadra a squadra. Un volto si legge una
  volta per fotogramma, e ricomincia calmo quando torna in campo. (Prima del 20 dicembre veniva dal nome, ma i nomi
  erano vuoti: dalla seconda tappa tutti avevano la stessa faccia, ferma sul dolore.) In campagna il ritratto si tira
  dal seme del soldato mescolato col seme della campagna (`salted`, il seme sta nel salvataggio): ogni campagna nuova ha
  facce nuove, la stessa campagna riletta le stesse. (Prima del 21 dicembre la squadra del carro scendeva negli stessi
  posti in ogni campagna e aveva sempre le stesse tre teste.)
- **Dieci facce per soldato**: neutra, sguardo a sinistra, a destra, occhi chiusi, dolore, urlo, ghigno, paura, parla,
  caduto (grigio). Si compongono una volta sola in un'immagine, e di nuovo solo quando le ferite peggiorano di grado.
  Le due schede usano la stessa immagine: la piccola ne mostra le righe 12-55.
- **Tutto disegnato dal direttore** (procedura finita il 16 dicembre, 46 immagini): 24 teste con le loro 7
  espressioni, 6 copricapi e 10 tagli su ciascuno dei due crani, 6 barbe con un disegno per espressione, 5 coperture,
  7 segni e 4 ferite. Copricapi e capelli si scelgono fra quelli del cranio della testa; barbe, coperture e segni sono
  disegnati una volta sul viso e valgono per tutte le teste. La barba segue la faccia: il gioco mostra il disegno della
  barba fatto per l'espressione che mostra. Ustione (E3) e sporco (E7), disegnati nei grigi del manichino, diventano
  ombre che scuriscono o schiariscono la pelle di ciascuno. Palpebre, pupille e bocca aperta del
  gioco restano solo per un kit senza espressioni. Il lato del colpo il gioco non lo sa ancora: la testa si sposta da un
  lato scelto dal seme. Foto: `production/qa/evidence/ritratti/espressioni-24-teste.png` (ogni testa con le 8 facce),
  `gioco-pezzi-veri.png` e `gioco-pezzi-veri-facce.png` (soldati composti dal gioco).
- **Codice e strumenti**: `src/presentation/portrait.rs`, `config/ritratti.toml`, il kit in `assets/ui/ritratti/`
  scritto da `tools/ritratti/kit.py`; `fogli.py taglia` ricava teste, pezzi ed espressioni dalle immagini di Gemini.
- **Vista di sviluppo**: `rustline --ritratti <file.png>` scrive un foglio di 48 soldati e uno con tutte le facce;
  `RUSTLINE_DETAIL=1` apre la scheda allargata della prima scheda, per le foto. In una partita vera:
  `RUSTLINE_SANDBOX_QA=<cartella> RUSTLINE_SANDBOX_QA_SCENARIO=ritratti` riempie la sandbox di quattro squadre di
  quattro, fa combattere e fotografa ogni 1,5 s (provato il 19 dicembre a 1280 × 720 e 1920 × 1080: facce, ferite,
  barbe e caduti cambiano come devono; a 1920 × 1080 l'interfaccia è ingrandita 1,5 volte e i pixel non sono tutti
  uguali, come nel resto dell'interfaccia). Foto in
  `production/qa/evidence/ritratti/`.
- **Banco dei ritratti** (artefatto, dal 21 dicembre): `tools/ritratti/banco/`. La pagina sceglie a mano o dal seme
  ogni strato, mostra il ritratto alla grandezza del gioco e ingrandito, ogni valore di ogni strato e ogni testa con
  ogni faccia; ogni combinazione ha un codice `testa/copricapo/capelli/barba/viso/segno/colore/pelle/ferite` (es.
  `M08/A2/B10/-/-/E4/castano/0/G0`) da mandare per indicare un difetto. `ritratto.js` è `choose` e `compose` portati in
  JavaScript con i conti in f32; `costruisci.py` prepara i dati, `verifica.mjs` li confronta col riferimento che il gioco
  scrive (`the_test_benchs_reference`): 300 ricette e 3000 ritratti uguali byte per byte. Dopo un cambio del kit o di
  `config/ritratti.toml` si rifanno i dati e si ripubblica.
- **Montaggio dei pezzi** (dal 21 dicembre, dopo le sette segnalazioni del direttore: ciocche staccate, buco
  nell'elmetto e occhi attraverso gli occhiali, benda bucata, berretto sugli occhi, barba sotto il mento come un
  sottogola). Le cause erano due, generali:
  1. *Il taglio.* `fogli.py` ricava un pezzo come differenza dal manichino grigio; i colori vicini al grigio (mimetica
     olivastra sulla pelle del manichino, lenti scure sulle sue righe degli occhi, capelli o berretto scuri sul suo
     contorno) cadevano e lasciavano buchi, fessure e ciuffi staccati. Ora tiene i pixel colorati su grigio
     (`cut_piece`), cuce le fessure di un pixel sul contorno (`cuci`), riempie i buchi piccoli chiusi col colore
     disegnato se somiglia al pezzo intorno (`ripara`: le lenti chiare restano vuote), toglie i granelli, e agli elmetti
     (A1, A2) toglie i sottogola penzolanti, che a 40 pixel sembravano riccioli staccati (`sfila`; deciso dal
     direttore il 21 dicembre: «Sì, toglili»).
  2. *L'adattamento.* Gemini ha disegnato le teste più larghe dei manichini e col mento più in basso (righe 52-54
     contro 51): i pezzi messi dove stavano sul manichino uscivano dalla testa. Ora `kit.py` misura su ogni testa e sui
     due manichini la cima del cranio, le sopracciglia, il mento e i bordi riga per riga (`frame`, `mannequins`), e il
     gioco porta capelli, copricapi e barbe dal manichino alla testa (`fit`: righe per tratti fra cima, occhi, bocca e
     mento; colonne fra il centro e i bordi). Un copricapo che arriva sulle sopracciglia si alza sopra di esse; i
     capelli spariscono sopra il bordo del copricapo colonna per colonna (dove il copricapo non c'è, sopra la sua tesa,
     la riga più bassa sopra le colonne `brim_x`).
  Il **controllo** `tools/ritratti/banco/controlla.mjs` compone tutte le 2304 combinazioni di teste, copricapi,
  capelli, barbe e coperture e conta pixel staccati dalla testa, copricapo su sopracciglia e occhi, buchi nei pezzi e
  pixel chiari del copricapo color pelle; con la cartella dei dati di prima scrive il foglio prima/dopo. Il 21
  dicembre: staccati da 8909 a 274 pixel (al massimo 2 per ritratto), sopracciglia coperte da 1584 combinazioni a 0,
  buchi da 29952 a 717 pixel (resta la barba rada voluta), pelle sul copricapo da 9649 a 59. I test
  `no_piece_floats_off_the_head`, `a_headgear_stays_above_the_brows`, `a_headgear_has_no_holes` e
  `a_beard_reaches_the_heads_chin` tengono queste soglie. Foto: `production/qa/evidence/ritratti/assemblaggio-*`.

## 9. La procedura (approvata il 16 dicembre, barbe separate e due crani lo stesso giorno)

Il direttore ha approvato una procedura in fila, al posto delle schede per testa e per pezzo («rendila una procedura
più semplice e lineare»). Due tipi di foglio, cioè di immagine di Gemini con più riquadri, ciascuno in una cornice nera
su grigio chiaro, che si allega già riempito (Gemini modifica i riquadri invece di disegnare da zero):

- **Ritratto intero**: 4 ritratti 40 × 71 per immagine, 2 × 2, verticale 9:16 (756 × 1344), 8 px per pixel; per le
  teste e per tutto ciò che sta sulla testa. La scheda della squadra 40 × 44 si taglia dal ritratto intero, righe
  12-55.
- **Solo viso**: 8 visi per immagine (colonne 4-35, righe 16-57: dalla fronte al mento, tutta la larghezza del viso),
  4 × 2, 16:9 (1344 × 756), 8 px per pixel; per ciò che cambia solo sul viso. Il gioco li incolla sulla testa intera
  (verificato sul foglio di F01, `production/qa/evidence/ritratti/prova-foglio-F01-ricomposto.png`).

| Fase | Cosa | Foglio | Immagini |
|---|---|---|---|
| A · Teste | 24 teste neutre rasate e senza barba; 4 teste della stessa corporatura per immagine, 2 immagini per corporatura (magri, medi, robusti). Si rifanno **rasando la prima versione** del direttore (con capelli e 6 barbe), così le persone restano le stesse | ritratto intero | 6 |
| B · Espressioni | per ogni testa neutra + sguardo sx, sguardo dx, occhi chiusi, dolore, urlo, ghigno, paura; F01 è fatta (`gemini/foglio-F01-prova1.png`, combacia con la testa rasata) | solo viso | 24 |
| C · Copricapi | 6 copricapi (elmetto d'acciaio, elmetto moderno, berretto di lana, berretto con visiera, cappello a tesa morbida, bandana) × 2 crani = 12 ritratti | ritratto intero | 3 |
| D · Capelli | 10 tagli × 2 crani = 20 ritratti, castano medio | ritratto intero | 5 |
| E · Barbe | 6 barbe (piena, basette con barba corta, lunga, baffi, incolta, pizzetto), ciascuna sugli 8 visi del manichino medio con la bocca di ogni espressione segnata; castano medio | solo viso | 6 |
| F · Viso | occhiali e coperture (5), cicatrici, tatuaggi, benda, fuliggine (7), ferite G1-G4 (4) = 16 visi, sul viso medio | solo viso | 2 |
| **Totale** | | | **46** |

C, D, E ed F non dipendono da B, ma nello Studio stanno in quest'ordine fisso. Nei fogli di copricapi e capelli i
riquadri alternano cranio medio e largo.

**Nello Studio** la vista «Ritratti · procedura» mostra un passo alla volta, «Passo 1 di 46»: la fase, un titolo in
parole semplici, il prompt da copiare, le immagini da allegare con «Scarica», un riquadro per il risultato, «Fatto,
avanti». A fine fase dice di scrivere «caricate» a Claude; un passo che aspetta Claude (le espressioni vogliono le
teste pulite) lo dice da solo. Claude taglia i risultati con `fogli.py taglia <foglio> <immagine>`, prepara i fogli
delle espressioni con `fogli.py modelli espr-<testa>` e, se un risultato è sbagliato, aggiunge un passo per rifarlo
(un `ord` fra due passi). Dati: documenti `ritpassi/rNN` (`phase`, `title`, `tpl`, `subject`, `attach`, `ready`,
`done`, `result`, `phaseEnd`), scritti da `scrivi_prompt.procedure_steps()`; i fogli da allegare caricati nello Studio
sono in `riferimento/fogli-studio.json`. Le prove vecchie restano nel database come storico (`old`), fuori dalla barra:
anche la prima versione delle teste (`ritpassi/r01v1`-`r06v1`, immagini in `gemini/foglio-teste-*-v1.png`).

**Le barbe**: il foglio è il viso del manichino medio con la bocca di ogni espressione segnata in scuro
(`fogli.MOUTHS`): chiusa nei riquadri 1-4, smorfia, urlo aperto, ghigno, paura. Gemini disegna la barba attorno alla
bocca senza coprirla; `fogli.py taglia barba-C<n>` ne tiene la differenza, `pezzi/C<n>-<espressione>.png` (`neutra` per
il riquadro 1). Il nero della bocca e il grigio del manichino non entrano nel pezzo (si tengono solo i bruni); nei
segni sulla pelle (E, G) si taglia con una soglia più bassa e senza i grigi, perché ustione e graffi sono chiari sul
grigio. Le barbe valgono per tutte le teste, come i pezzi del viso.

## 10. Da decidere

- **Il cranio stretto: tolto** (il direttore, 16 dicembre: «senti, facciamo che abbiamo solo teste medie e larghe,
  evitiamo strette, ok?»). Prima aveva deciso «Rifalle strette»: le 8 teste strette, rasate, erano larghe 30 pixel alla
  riga 20 contro i 24 del manichino, e due tentativi di rifarle strette con Gemini (passi r06a, r06b, template
  `rstretti4`) non hanno funzionato (foto `production/qa/evidence/ritratti/teste-strette-tentativo1.png`). Ora le 8
  teste restano come sono, rasate, con copricapi e capelli del cranio largo (F05 del medio); le loro espressioni sono
  sbloccate, quelle di F01 restano valide. Nello Studio i tentativi restano come storico (`r06av1`, `r06bv1`).

- Quanto spesso esce ogni pezzo e se il copricapo dipende dal ruolo o dalla fazione.
- Il simbolo del caduto e la scheda che sparisce dopo qualche secondo (R3), non ancora nel gioco.
