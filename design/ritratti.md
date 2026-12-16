# Ritratti dei soldati (16 dicembre 2026)

Ogni soldato ha un **ritratto suo, generato e animato** (risposta R5 in [interfaccia-v01.md](interfaccia-v01.md)), al
posto del ritratto unico di prova. Il direttore: «generare una grande quantità di soldati, con caratteristiche
combinabili (elmetti, capelli, occhiali, bandane, cicatrici, tatuaggi). Devono essere maschi e femmine, di tante età
e etnie diverse, magri, grassi ecc.»

## 1. Da dove vengono i pezzi

- I pezzi li genera il **direttore con Gemini** (Nano Banana 3). Prompt, immagini da allegare e risultati stanno nello
  **Studio asset**, gruppo **«Ritratti»** (il direttore, 16 dicembre): una scheda per testa (con le sue espressioni) e
  per pezzo, con un riquadro per cranio dove serve. Il direttore carica lì le immagini di Gemini; Claude le pulisce e
  rimette l'anteprima nella scheda. Fonte unica dei prompt: `tools/ritratti/scrivi_prompt.py`, che scrive anche la
  copia in [ritratti/prompt-gemini.md](ritratti/prompt-gemini.md), [ritratti/prompt-pezzi.md](ritratti/prompt-pezzi.md)
  e [ritratti/prompt-espressioni.md](ritratti/prompt-espressioni.md) e che `seed.py` dello Studio importa.
- Ogni prompt allega due immagini: il ritratto di prova del direttore **solo per lo stile**, e un **manichino** grigio
  su magenta che fissa inquadratura e sagoma del cranio (`tools/ritratti/manichini.py`).
- `tools/ritratti/pulisci.py` porta le immagini di Gemini (756 × 1344, blocchi di 18,9 px) a pixel art del gioco: legge
  ogni blocco al centro, toglie il magenta, riduce i colori. I pezzi si ricavano come **differenza dal manichino**.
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
  origini; ognuna con una fisionomia sua (tabella in prompt-gemini.md). Capelli rasati, viso pulito.
- **Tre crani** (il direttore: «crani diversi»): **stretto** per i magri, **medio**, **largo** per i robusti, 2 pixel a
  lato di differenza dalle tempie in giù; calotta, tempie e orecchie seguono il manichino del cranio, mascella, guance,
  mento e collo la fisionomia. Punti di aggancio in `design/ritratti/riferimento/crani.json`.
- I pezzi che toccano la sagoma (copricapi, capelli, barbe) si generano **tre volte, una per cranio** (il direttore:
  «tre per pezzo»); occhiali e segni una volta sola, sul cranio medio. L'adattamento automatico (togliere o raddoppiare
  le colonne centrali) resta solo come riserva interna.

## 4. Gli strati, dal basso

1. **Testa base**: busto, collo, viso, pelle.
2. **Segni** (E) e **ferite** (G): cicatrici, ustioni, sporco schiariscono o scuriscono la pelle sotto di loro;
   tatuaggi, bende e sangue sono disegnati sopra.
3. **Espressione** (§7): occhi, sopracciglia e bocca della testa, quando non è neutra.
4. **Barba** (C), solo uomini.
5. **Capelli** (B).
6. **Occhiali e coperture** (D).
7. **Copricapo** (A). Sotto un copricapo i capelli si tagliano sopra la sua tesa; afro (B7) e cresta (B9) non vanno
   con gli elmetti (A1, A2).

Ogni strato si taglia sulla sagoma della testa dove serve (barbe e segni non escono dal viso).

## 5. Colori

- **Pelle**: quella della testa base, quindi dell'origine. Il gioco può spostarla di un tono più chiaro o più scuro,
  per avere più soldati diversi dalla stessa testa.
- **Capelli e barbe**: generati castano medio, ricolorati su sei scale: nero, castano scuro, castano, biondo, rosso,
  grigio-bianco. Gli anziani hanno più spesso il grigio.
- **Copricapi**: il loro colore; più avanti i colori della fazione.

## 6. Come si sceglie (il seme)

- Ogni soldato ha un **seme**, fissato quando entra nella compagnia e salvato con lui: lo stesso soldato ha sempre la
  stessa faccia.
- Dal seme, con pesi e regole in `config/ritratti.toml`: la testa (sesso, età, corporatura), il tono di pelle, i
  capelli e il loro colore, la barba, occhiali, segni e copricapo. Le regole dicono cosa non si combina e quanto spesso
  esce ogni pezzo; il copricapo può dipendere dal ruolo.

## 7. Espressioni e animazione, alla «Doom guy»

Il direttore: il volto deve vivere e reagire allo stato del soldato, come la faccia nella barra di Doom (1993). Se ne
prende il principio, non il disegno.

**Come si fanno.** Le espressioni cambiano occhi, sopracciglia e bocca: non si possono fare spostando pixel. Si
generano con Gemini **testa per testa**, modificando la testa base già scelta («cambia solo l'espressione»): così
restano la stessa persona, nella stessa posizione. Lo strumento tiene di ogni espressione solo la zona che cambia
(occhi, sopracciglia, bocca) e il gioco la mette sopra la testa sotto barba, capelli, occhiali e copricapo; dove la
bocca aperta incontra la barba, vince la bocca. **La testa resta sempre di fronte**: girarla vorrebbe dire rifare ogni
capigliatura ed elmetto girati; il gioco la sposta di 1 pixel verso il lato del colpo.

**Le sette espressioni di ogni testa** (il direttore, 16 dicembre: «7 espressioni»; scheda della testa nello Studio, prompt in [ritratti/prompt-espressioni.md](ritratti/prompt-espressioni.md)):
sguardo a sinistra, sguardo a destra, occhi chiusi, dolore, urlo, ghigno, paura.

**Le ferite** sono quattro pezzi del gruppo G, uno per grado, disegnati sul cranio medio e tagliati sul viso di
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

**Le immagini da generare:**

| Cosa | Quante |
|---|---|
| Teste base | 24 |
| Pezzi A-E (copricapi, capelli, barbe a tre crani; occhiali e segni a uno) | 75 |
| Ferite G1-G4 | 4 |
| Espressioni: 7 per testa | 168 |
| **Totale** | **271** |


## 8. Nel gioco

- **Il seme** (`Soldier::face`): fuori campagna viene da squadra, posto e ruolo, quindi è lo stesso a ogni partita; in
  campagna dal nome, quindi il soldato tiene la faccia di settore in settore. Segue il soldato da squadra a squadra.
- **Dieci facce per soldato**: neutra, sguardo a sinistra, a destra, occhi chiusi, dolore, urlo, ghigno, paura, parla,
  caduto (grigio). Si compongono una volta sola in un'immagine, e di nuovo solo quando le ferite peggiorano di grado.
  Le due schede usano la stessa immagine: la piccola ne mostra le righe 12-55.
- **Finché mancano i disegni delle espressioni** dolore, ghigno e paura restano neutre; palpebre, pupille e bocca
  aperta le fa il gioco. Il lato del colpo il gioco non lo sa ancora: la testa si sposta da un lato scelto dal seme.
- **Codice e strumenti**: `src/presentation/portrait.rs`, `config/ritratti.toml`, il kit in `assets/ui/ritratti/`
  scritto da `tools/ritratti/kit.py`; `pulisci.py --pezzo <cranio>` ricava un pezzo per differenza dal manichino,
  `--espressione` un'espressione per differenza dalla sua testa.
- **Vista di sviluppo**: `rustline --ritratti <file.png>` scrive un foglio di 48 soldati e uno con tutte le facce;
  `RUSTLINE_DETAIL=1` apre la scheda allargata della prima scheda, per le foto. Foto in
  `production/qa/evidence/ritratti/`.

## 9. Fogli (in prova)

Il direttore: «ci metterò troppo tempo con Gemini. non è meglio generare fogli di sprite completi per i volti?». Un
foglio è un'immagine 16:9 di Gemini (1344 × 756) con più riquadri, ciascuno in una cornice nera su grigio chiaro, che
si allega già riempito: Gemini modifica i riquadri invece di disegnare da zero, e il taglio sa dove cercarli.
Strumento: `tools/ritratti/fogli.py` (`modelli` scrive i fogli da allegare in `riferimento/foglio-*.png`, `taglia`
trova le cornici anche se Gemini sposta o scala un po' il foglio e scrive pezzi ed espressioni come `pulisci.py`).

| Foglio | Riquadri | Pixel del ritratto | px per pixel | Immagini |
|---|---|---|---|---|
| Teste: tre persone, una per cranio | 3 × 1 | 40 × 71 | 10 | 8 |
| ~~Espressioni di una testa: neutra + 7, solo il viso~~ (scartato, vedi sotto) | 4 × 2 | 32 × 42 | 8 | ~~24~~ |
| Pezzo a tre crani (A, B, C) | 3 × 1 | 40 × 71 | 10 | 21 |
| Occhiali, segni e ferite (D, E, G) sul cranio medio | 4 × 2 | 32 × 42 | 8 | 2 |
| **Totale** | | | | **79** più le 3 prove (invece di 271) |

| **Espressioni a ritratto intero**: 4 per foglio, 9:16 (foglio a: sx, dx, chiusi, dolore; b: urlo, ghigno, paura, neutra) | 2 × 2 | 40 × 71 | 8 | 48 (2 per testa) |

Le 8 facce intere in un foglio verrebbero a 5,7 px per pixel, troppo pochi per leggerle: per questo le espressioni e i
segni usano solo il viso, che è l'unica parte che cambia. Il resto del ritratto viene dalla testa neutra. Una testa per
foglio a 18,9 px resta possibile per le teste difficili.

**Prova del passo 1** (16 dicembre): il foglio di F01 è venuto bene, stessa persona negli 8 riquadri ed espressioni
chiare (`gemini/foglio-F01-prova1.png`), ma il direttore: «il ritratto risulta tagliato, ha dimensione sufficiente per
il ritratto della card del soldato, ma non per la card espansa». Ricomposti sulla testa intera, i visi danno 8 ritratti
40 × 71 completi (`production/qa/evidence/ritratti/prova-foglio-F01-ricomposto.png`). Il direttore ha scelto comunque il ritratto
intero («farei il ritratto intero, poi tu lo tagli a misura per la card principale»): ogni riquadro è il ritratto
40 × 71, e la scheda della squadra 40 × 44 ne è il taglio delle righe 12-55. Fogli `ritratti` di `fogli.py`, passi di
prova `ritpassi/p01a`, `p01b`; il vecchio passo 1 resta nel database come storico (`old`).

**La procedura** (il direttore: «rendila una procedura più semplice e lineare»): nello Studio il pulsante «Ritratti ·
procedura» mostra un passo alla volta, «Passo 7 di 81»: titolo in parole semplici, prompt da copiare, immagini da
allegare, un riquadro per il risultato, «Fatto, avanti». Ordine fisso: le due prove (F01 con le 7 espressioni, A1 sui
tre crani), le 8 teste, le espressioni (due fogli per testa), copricapi, capelli, barbe, i due fogli di occhiali, segni e ferite. Un passo
le cui immagini non esistono ancora (le espressioni vogliono le teste pulite; le teste aspettano l'esito delle prove)
dice di scrivere «caricate» a Claude, che pulisce, rende pronto il passo e, se un risultato è sbagliato, aggiunge un
passo per rifarlo (un `ord` fra due passi). Dati: documenti `ritpassi/pNN` (`title`, `tpl`, `subject`, `attach`,
`ready`, `done`, `result`), scritti da `scrivi_prompt.procedure_steps()`. Le schede «PROVA foglio» e le schede per testa
e per pezzo restano nel catalogo come dettaglio.

## 10. Da decidere

- Quanto spesso esce ogni pezzo e se il copricapo dipende dal ruolo o dalla fazione.
- Il simbolo del caduto e la scheda che sparisce dopo qualche secondo (R3), non ancora nel gioco.
