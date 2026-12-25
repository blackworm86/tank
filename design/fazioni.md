# Le fazioni

**Stato:** approvato dal direttore il 2026-12-20, con le sette decisioni del §9. Due proposte di dettaglio restano
da guardare nella prova: che cosa vuol dire «disprezzati» (§2.1) e i poteri dal menu contestuale (§3.4.1). Il build
parte con F0 quando il coordinamento lo dice (§6).

**Da dove nasce.** Il direttore, il 2026-12-20: «Diversi obiettivi sbloccabili per tappa, anche legati a fazioni - serve
cominciare a mostrare le altre fazioni e svilupparne unità, veicoli ed edifici». Poi: «Apri le fazioni».

**Che cosa tiene insieme.**
- Le idee del direttore del 10 dicembre (`design/nemici.md` §1, §5, §6, §7).
- La palette e le sagome approvate il 4 dicembre (`design/art/art-bible.md` §5).
- Le decisioni sulle mappe del 5 dicembre: insediamenti fatti a mano, e la fazione che decide lotti, fortificazione,
  materiali, presidio, pattuglie e oggetti di scena.
- I ganci con il generale dell'Orda (`design/ia-generale.md` §3, §4, §5). Quel documento è di un'altra sessione: qui
  lo si legge e non lo si cambia. Ciò che lo tocca passa dal coordinamento.

---

## 1. Che cosa c'è oggi

Verificato il 2026-12-20 sul codice e con una partita automatica (`rustline --campaign`, carta e prima tappa).

### 1.1 Nei dati e nelle regole

| Fazione (chiave) | Nome nel gioco | Colore nei dati | Dove mette radici | Uomini armati (dottrina) | Che cosa offre la finestra | Ambizione |
|---|---|---|---|---|---|---|
| `mercanti` | Carovana dei Mercanti | `#ffd36a` | strada principale | milizia, qualità 2-3 | 10 colpi, riparazione +50%, un sistema, una cassa da portare (+45), rapina (+60) | la strada, 5 spicchi |
| `coloni` | Coloni dei Pozzi | `#b9f59a` | settori con pozzi | milizia, qualità 2-3 | scorte (rep +15, un medico), difendi il borgo, 2 volontari se amici, fabbri +30% | l'acqua di tutti, 4 |
| `disertori` | Disertori della 4ª Divisione | `#9fd8ff` | passi | qualità 3-5, addestrati | pedaggio 40, veterani (3 uomini, 140), 8 AP, cannone da 75 a metà prezzo | il passo, 4 |
| `culto` | Culto della Ruggine | `#e8905a` | deserto e cenere | qualità 2-5, fanatici; kamikaze e lanciafiamme | offerta al Ferro, un sistema antico, riparazione completa (80) | la reliquia, 4 |
| `ratti` | Ratti di Ferro | `#d0c0b0` | città | qualità 1-3; marmaglia e cani | spartire il bottino (+20), esploratori che rivelano 60 m | il deposito, 4 |

Le altre regole:
- **Reputazione:** da −100 a +100 per tutta la corsa; amici da +30, ostili da −30; sconto massimo 35%.
- **Regola del terzo:** un cambio passa un terzo agli alleati e un terzo, rovesciato, ai nemici.
- **Politica sulla carta:** zone, forza da 1 a 5, insediamenti fiorenti, tranquilli, in crisi, occupati o distrutti;
  espansione e ritirata; guerre (regolamento §11.3).
- **Schede:** 21 schede di testo, di cui 8 legate agli insediamenti (`data/base/encounters.toml`).
- **Mappe:** i tipi di mappa pesano la fazione che tiene il settore (`data/base/lands.toml`, `faction_k`).

### 1.2 Che cosa si vede in gioco

| Dove | Che cosa si vede |
|---|---|
| Carta della regione | l'anello colorato di chi tiene il settore; il pannello «Ambizioni» con le cinque fazioni; le barre di reputazione e forza; le notizie |
| Entrando in un settore | una riga alla radio con chi lo tiene |
| Sulla tappa | **niente**. Le tappe a moduli, cioè tutte tranne il campo finale, non costruiscono l'insediamento: `src/world/modular.rs` non lo conosce. La gente della fazione non ha figura (`src/campaign/encounters.rs:15-17`): c'è un punto invisibile al 45% della strada, una riga «Coloni in vista. Avvicinati col carro per parlarci» e la finestra di testo |
| Uomini armati di una fazione ostile | nascono come predoni (`Side::Raider`, `encounters.rs:102`), con i modelli e il rosso dell'Orda. Il gioco ha due soli lati, noi e i predoni (`src/systems/infantry.rs:444`) |

In breve: **le fazioni esistono come regole, testo e colori sulla carta, non come cose sul campo.**

### 1.3 Che cosa c'è già e si può riusare

- **Insediamenti a voxel nel vecchio generatore** (`src/world/settlements.rs`): mercato con tettoie e camion,
  borgo con due case, pozzo, fieno e recinto, santuario di totem attorno ai relitti, campo dei Ratti con tende e moto,
  posto di blocco sulla strada, rovine. La campagna non li usa più.
- **Lotti delle tappe a moduli** (`modular.rs`): borgo con piazza, posto di blocco con sbarra, nidi di sacchi,
  container, cavalli di frisia, garitta e torretta; deposito; relitto di convoglio; distributore.
- **Strutture:** la torre dell'acqua (`src/world/structures.rs:387`), il sito dell'avamposto (`plot.rs:440`).
- **Oggetti di scena:** pozzo, cartello, relitto d'auto, moto, sbarra, fuoco, fusti, casse, pneumatici, cassonetto.
- **Modelli:** i nostri otto mestieri rifatti a mano; nove predoni; jeep, semicingolato, cacciacarri, carro leggero;
  sette mezzi dell'Orda; le armi a energia (railgun, laser, arco) già montate sul carro.

### 1.4 Tre cose da correggere

1. **I colori nei dati sono ancora quelli del prototipo**, che la bibbia artistica ha scartato perché si confondono con
   l'Orda, con noi, con il ciano e con il fuoco. La palette nuova è approvata (art bible §5) e non è mai entrata nei dati.
2. **Le alleanze nel codice contraddicono il direttore.** `AFFINITY` (`src/campaign/territory.rs:336`) fa alleati
   Mercanti e Coloni; il direttore dice che si disprezzano. Inoltre la tabella sta nel codice e non nei dati.
3. **I due elenchi non coincidevano** (`ia-generale.md` §5.1): i dati hanno i Ratti di Ferro, recuperatori con
   marmaglia e cani; il direttore ha descritto i Ratti del Deserto. **Deciso il 2026-12-20 (D1):** sono i Ratti del
   Deserto, scienziati e militari insieme (§3.5).

---

## 2. Le fazioni in breve

Sette presenze: l'Orda, che insegue, e sei fazioni locali. Le chiavi dei dati restano, cambiano i nomi.

| Fazione | Chiave | Ruolo nella corsa | Icona | Colore principale |
|---|---|---|---|---|
| **Popoli Liberi** | `coloni` | i borghi dei pozzi: riposo, cure, uomini | pentagono a casa | blu oltremare `#2E63B8` |
| **Mercanti del Wasteland** | `mercanti` | la strada maestra: negozi in viaggio | cerchio (moneta) | viola porpora `#5E3F94` |
| **Disertori** | `disertori` | i passi: pedaggi e veterani | X | nero carbone `#222327`, X bianca |
| **Culto della Ruggine** | `culto` | deserto e cenere: santuari | ingranaggio | bianco osso `#E2D8C0`, strisce pece |
| **Ratti del Deserto** | `ratti` | un ordine di scienziati in armi: poche enclavi nelle città morte | mezzaluna | rosa `#D47FA3` su tuta grigio lamiera |
| **Esercito** | `esercito` (nuova) | pattuglie in viaggio, il campo finale | chevron | il nostro verde |
| *Orda* | — | insegue; vedi `ia-generale.md` | rombo | rosso e giallo |

**Ratti del Deserto, la palette.** La bibbia ha approvato rosa, nero catrame e grigio lamiera per i Ratti di Ferro.
Propongo di tenerla e di cambiarne i pesi: tuta grigio lamiera, rosa su casco e zaino (le superfici viste dall'alto),
niente stracci. Il rosa resta la firma dei Ratti; cambia la sagoma, da chini e sporchi a dritti, ordinati, in
formazione.

### 2.1 Chi odia chi

Deciso dal direttore il 2026-12-20 (D5): «Le mie idee, ma esercito e mercanti non sono alleati e i disertori sono
disprezzati da tutti (ma non nemici) e nemici dell'orda e dell'esercito».

| | Popoli Liberi | Mercanti | Disertori | Culto | Ratti | Esercito | Orda |
|---|---|---|---|---|---|---|---|
| **Popoli Liberi** | — | **nemici** | disprezzo | tolleranza | diffidenza | paura | la subiscono |
| **Mercanti** | **nemici** | — | disprezzo | affari | affari | affari | pagano il pedaggio |
| **Disertori** | disprezzati | disprezzati | — | disprezzati | disprezzati | **nemici** | **nemici** |
| **Culto** | tolleranza | affari | disprezzo | — | **nemici** | — | la tollera, odia le sue macchine |
| **Ratti** | diffidenza | affari | disprezzo | **nemici** | — | sospetto | la tengono fuori |
| **Esercito** | li governa | affari | **nemici** | — | sospetto | — | la combatte |

**La regola del terzo** passa solo fra **nemici**: un cambio di reputazione con l'uno passa un terzo, rovesciato,
all'altro. Le altre relazioni non passano niente. Le coppie:
- Popoli Liberi e Mercanti;
- Culto e Ratti;
- Disertori ed Esercito.

Disertori e Orda sono nemici in campo (si sparano, D4), ma l'Orda non ha reputazione: la regola del terzo non la tocca.

**Esercito e Mercanti: affari**, una relazione neutra come quella dei Mercanti con tutti. Non serve altro: l'Esercito
compra dai Mercanti come chiunque, e il passaggio di reputazione non c'è.

**Che cosa vuol dire «disprezzati».** I Disertori non sono nemici di nessuno tranne Orda ed Esercito, ma nessuno li
vuole vicino. Nelle regole, proposta:

| Regola | Che cosa fa |
|---|---|
| **Nessun aiuto in battaglia** | le bande delle altre fazioni non combattono accanto ai Disertori e non li soccorrono. Non si sparano neppure: si ignorano |
| **La compagnia si paga** | finché il giocatore è amico dei Disertori (da +30), le altre fazioni gli alzano i prezzi del 5% (`deserter_shame_k`) |
| **Nessuno li accoglie** | un uomo arruolato dai Disertori non può essere curato o promosso dalle altre fazioni: Popoli Liberi ed Esercito lo rifiutano |
| **Le loro notizie non valgono** | ciò che i Disertori dicono dell'Orda vale per il giocatore, ma un'altra fazione non lo crede: un'operazione scoperta da loro non abbassa il prezzo delle notizie dei Mercanti |
| **Reputazione** | sale e scende come per gli altri: il disprezzo è degli altri verso di loro, non loro verso il giocatore |

La tabella va nei dati (`data/base/rules/factions.toml`), non nel codice.

**Il filo conduttore** del direttore, Esercito e Orda che si somigliano, non ha regole. Si racconta:
- l'Esercito che «governa» i borghi dei Popoli Liberi;
- l'Esercito e l'Orda che danno la caccia agli stessi uomini, i Disertori, che vengono da tutte e due.

---

## 3. Le fazioni, una per una

**Come leggerle.** «Lettura» dice che cosa riconosce il giocatore sotto il filtro pixel, alla distanza normale. Un
blocco del filtro misura 18 cm su mezzi e scenografie e 12,5 cm sul modello del soldato (`design/pipeline-modelli.md`
§2). Ogni unità ha tre segni, in quest'ordine: colore di fazione, tratto di sagoma, colore di ruolo visto dall'alto.

**Regola comune a tutti.** Gli uomini delle fazioni usano le stesse regole dei nostri e dell'Orda: balistica,
soppressione, morale (`design/nemici.md` §3). Le differenze vengono da qualità, mestieri e unità proprie.

**I personaggi non hanno un sesso definito** (il direttore, 2026-12-22: «non voglio definire sessualmente i personaggi in
gioco, quello lo fanno i ritratti delle unità»). Vale per i modelli, i nomi, le finestre e la radio. I mestieri si dicono
al maschile generico (guaritore, mercante, tecnico); niente «un uomo», «un vecchio», «il ragazzo», «mio figlio»,
«fratello». Solo i ritratti delle unità lo dicono.

### 3.1 Popoli Liberi

**Chi sono.** Una rete semi-anarchica di sopravvissuti di seconda e terza generazione. Stanziali, poca tecnologia; la
loro forza sono le persone. Il blu è l'acqua del pozzo.

**Ruolo nella corsa.** Il riposo. Sono la fazione della partenza: la prima tappa è sempre in un loro settore.

**Con l'Orda.** La subiscono:
- razzie;
- convogli di prigionieri, che portano via la loro gente;
- borghi occupati, che diventano basi dell'Orda.

**Con il giocatore.**

| La reputazione sale | La reputazione scende |
|---|---|
| difendere un borgo dalla razzia | requisire le provviste |
| liberare i loro prigionieri | lasciar cadere un borgo in crisi davanti al carro |
| lasciare scorte | trattare con i Mercanti a loro danno |
| | il fuoco del carro sulle loro case |

**Come combattono.** Milizia, qualità 2-3. Difendono il borgo da dentro le case e dalla torre dell'acqua, e non lo
lasciano. Fuori dal borgo non attaccano mai per primi.

**Unità**

| Unità | Ruolo | Lettura |
|---|---|---|
| **Miliziano** | fucile da caccia, il grosso della milizia | poncho blu a trapezio largo, coppola; sagoma più larga dei nostri, niente elmetto |
| **Vedetta** | fucile lungo, sta in alto (torre, tetti) | poncho blu, fucile lungo oltre la testa, fazzoletto bruno noce sul capo |
| **Guaritore** | cura i feriti, anche i nostri se siamo amici | poncho blu con croce bianca grande sulla schiena (25 × 25 cm), borsa a tracolla, disarmata |

**Veicoli.** Nessuno in combattimento. Il furgone agricolo con il cassone è uno sfondo e porta le reclute. Il trattore
è un oggetto di scena.

**Edifici e oggetti**
- **Pozzo con tettoia** (oggetto, c'è).
- **Torre dell'acqua dipinta di blu** (struttura, c'è): il segno che si vede da lontano.
- **Palizzata di pali e lamiere con cancello** (riparo a voxel).
- Orti e serre a teli (lotto), infermeria sotto tenda con croce (lotto), bandiera col pentagono (oggetto).

**L'insediamento sulla tappa.** Il **borgo del pozzo**: il borgo con piazza che le tappe hanno già, con il pozzo al
centro, la torre dell'acqua blu, la palizzata e due orti. Sta su un lato della strada principale. Nei settori dei
Popoli Liberi i lotti liberi pendono verso campi, siepi e fattorie. La fortificazione va da 0 (borgo aperto) a 2
(palizzata e torre armata) secondo la forza della fazione.

| Stato | Come si vede |
|---|---|
| Fiorente | bandiere, orti pieni, gente in piazza |
| In crisi | fumo (pennacchi), palizzata rotta, feriti in piazza |
| Occupato | bandiere dell'Orda, presidio dell'Orda: il borgo è una struttura dell'Orda (`ia-generale.md` §4.1) |
| Distrutto | rovine (`settlements.rs` le ha) |

**Le bandiere, per tutte le fazioni** (nel gioco dal 2026-12-22, `src/campaign/banners.rs`). Accanto alla gente
dell'insediamento c'è un'asta con il telo di chi lo tiene. Se lo tiene l'Orda, il telo è il suo, e i drappi rossi
pendono dalle facciate delle case attorno: uno per edificio, quattro al massimo, dove il muro li regge. Un posto senza
case (il posto di blocco, un santuario in campagna) ha solo la bandiera. Se l'insediamento cade mentre si gioca la tappa,
il telo cambia e salgono i drappi; un insediamento distrutto non ha bandiera. Asta e drappi non fermano nessuno e si
distruggono interi: l'asta cade (anche sotto i cingoli) e il drappo brucia. Contano solo per l'aspetto.

**Che cosa offrono:**
- reclute e un guaritore;
- cure ai feriti tra le tappe;
- riparazioni povere (+30%);
- notizie: quali operazioni ha in corso l'Orda nei settori vicini (§4.3);
- un nascondiglio: +120 s all'orologio dell'Orda nella loro tappa (accordo, §4.3).

### 3.2 Mercanti del Wasteland

**Chi sono.** Anarco-capitalisti sempre in viaggio sui convogli corazzati, guidati dal Board of Stakeholders. Hanno un
prezzo per tutto e difendono quello che possiedono. Disprezzano i Popoli Liberi.

**Ruolo nella corsa.** Il negozio. Stanno sulla strada principale, che è anche la via più corta.

**Con l'Orda.** Le pagano il pedaggio finché conviene. I loro carichi sono la preda dell'Orda: i rifornimenti dei
convogli sono roba rubata a loro.

**Con il giocatore.**

| La reputazione sale | La reputazione scende |
|---|---|
| comprare | rapinare una carovana |
| scortare una carovana | tenere per sé un carico rubato che era loro |
| riportare un carico | aiutare i Popoli Liberi contro di loro |

**Come combattono.** Guardie pagate, qualità 2-4, ben armate: mitragliatrici sui mezzi. Difendono il carico e non
inseguono: se l'autotreno è al sicuro, smettono di sparare.

**Unità**

| Unità | Ruolo | Lettura |
|---|---|---|
| **Guardia di carovana** | fucile, scorta a piedi | spolverino a strisce viola e bianche, cappello a tesa larga (disco di almeno 40 cm) |
| **Mitragliere di scorta** | mitragliatrice, sui mezzi o a terra | spolverino a strisce, corpo largo, mitragliatrice spessa, bisaccia grigio acciaio |
| **Mercante** | non combatte: è lui che apre il negozio | cappello alto porpora scuro, bisaccia grande bianca vista dall'alto, nessuna arma |

**Veicoli**
- **Autotreno-negozio corazzato.** Il mezzo più grande del gioco: motrice e rimorchio con telone a strisce viola e
  bianche sul tetto. È il negozio e insieme l'obiettivo della scorta (§4.1). Si muove sulla strada.
- **Blindo di scorta.** Quattro ruote, torretta con mitragliatrice, tetto viola con il cerchio bianco.

**Edifici e oggetti**
- **Tettoie a strisce** (oggetto, il mercato le ha in codice).
- **Container impilati**, viola e grigi (riparo a voxel).
- **Sbarra del pedaggio** (oggetto, c'è).
- Insegna col cerchio (oggetto), bancarelle e casse (oggetti, ci sono in parte).

**L'insediamento sulla tappa.** Il **mercato della strada**: uno slargo sulla strada principale, tettoie, container
come muro, l'autotreno parcheggiato. Nei settori dei Mercanti la strada principale ha più distributori e depositi, e
container al posto dei muretti. Non c'è uno stato «occupato»: un mercato in crisi chiude le serrande e se ne va.

**Che cosa offrono:**
- tutto, a caro prezzo: colpi, armi del carro, sistemi, riparazioni piene;
- informazioni a pagamento: un'operazione dell'Orda sulla carta, gli obiettivi della tappa dopo;
- con gli amici, il riscatto dei carichi: pagano per i rifornimenti riportati.

### 3.3 Disertori

**Chi sono.** Soldati dell'Esercito o dell'Orda che hanno lasciato la lotta. Disprezzati da tutti ma nemici solo
dell'Orda e dell'Esercito, che li cacciano (§2.1: che cosa vuol dire «disprezzati» nelle regole). Il nome «della 4ª Divisione» cade: vengono da tutte e due le parti.

**Ruolo nella corsa.** Il pedaggio e i veterani. Tengono i passi, cioè le strettoie della carta.

**Con l'Orda.** Cacciati, quindi nemici. Conoscono però l'Orda dal di dentro: i suoi capi, le sue vie.

**Con il giocatore.** Imprevedibili:
- con reputazione bassa, agguato o pedaggio;
- da neutrali, pedaggio o accordo;
- da amici, passaggio libero e veterani.

| La reputazione sale | La reputazione scende |
|---|---|
| pagare il pedaggio | sfondare la sbarra |
| combattere l'Orda accanto a loro | consegnarne uno all'Esercito (§4.1) |
| accogliere i disertori sulla strada | |

**Come combattono.** Soldati veri, qualità 3-5, addestrati. Sono gli unici, oltre a noi, che usano i ripari con
metodo. Al posto di blocco: due nidi di mitragliatrice e un anticarro.

**Unità.** I nostri mestieri, con l'uniforme tinta di nero e la X bianca:

| Unità | Lettura |
|---|---|
| **Fuciliere disertore** | il nostro fuciliere in nero: due larghe fasce bianche incrociate a X su petto e schiena, la X anche sull'elmetto. Niente cappotto lungo (il direttore, 2026-12-23) |
| **Mitragliere disertore** | come il nostro mitragliere, in nero con la X |
| **Anticarro disertore** | come il nostro anticarro, in nero con la X |
| **Predone disertore** | un predone senza spuntoni, camicia tinta di nero, X bianca sul petto (chi viene dall'Orda) |

**Veicoli.** Il semicingolato e la jeep dell'Esercito, verniciati di nero, con le insegne raschiate e una X bianca sul
cofano. Sono i nostri modelli ricolorati.

**Edifici e oggetti.** Il posto di blocco (lotto, c'è nelle tappe a moduli), tende militari nere, bunker di sacchi,
bandiera con la X.

**L'insediamento sulla tappa.** Il **posto di blocco** sulla strada, dove la strada è più stretta: sbarra, due nidi,
garitta, torretta, tende dietro. Nei settori dei Disertori ci sono più trincee, sacchi e campi minati segnati.
Fortificazione da 1 a 2: un posto di blocco senza armi non esiste.

**Che cosa offrono:**
- veterani con il mestiere già formato e un grado;
- colpi perforanti e cannoni dell'Esercito;
- il passaggio libero;
- l'accordo contro l'Orda: sabotano un'operazione (§4.3).

### 3.4 Culto della Ruggine

**Chi sono.** Il culto più diffuso del Wasteland. Il mondo si salva con la scomparsa della tecnologia e il ritorno allo
stato di natura: l'uomo deve adattarsi al pianeta. Forse ha sviluppato poteri psionici. Venerano la corrosione. Odiano
i Ratti.

**Ruolo nella corsa.** La prova di fede. Stanno nel deserto e nella cenere.

**Con l'Orda.** La tollerano: sono uomini. Odiano le sue macchine.

**Con il giocatore.** Il carro è tutto ciò che odiano: ostili di partenza (reputazione iniziale −20).

| La reputazione sale | La reputazione scende |
|---|---|
| offerte di rottami | aiutare i Ratti |
| consegnare un sistema del carro alla pira (§4.1) | profanare un santuario |
| distruggere macchine dell'Orda vicino a un santuario | usare armi a energia |

**Come combattono.** Fanatici, qualità 2-5: il morale non si rompe finché vive il profeta. A ondate corte, all'arma
bianca e con il fuoco. Niente mezzi.

**Unità**

| Unità | Ruolo | Lettura |
|---|---|---|
| **Zelota** | lama e bottiglie incendiarie, corre addosso | tunica bianco osso con strisce nere, cappuccio ruggine basso e floscio, panno ruggine sulla bocca; mai il cappuccio bianco a punta né la maschera bianca (il direttore, 2026-12-23) |
| **Profeta** | dà coraggio ai suoi e paura ai nostri vicino a lui; usa «Senza paura» sui suoi (§3.4.1) | tunica osso, grande ruota dentata sulla schiena (almeno 50 cm), bastone; si muove lento |
| **Portatore di ruggine** | il kamikaze dell'Orda nella tunica del Culto | tunica osso, cappuccio ruggine basso e floscio, panno ruggine sulla bocca, cariche color ruggine sul petto; niente maschera bianca |
| **Fiamma del Culto** | il lanciafiamme dell'Orda nella tunica; il fuoco è pennacchi (`plumes.rs`) | tunica osso, cappuccio ruggine basso e floscio, maschera antigas nera, bombole ruggine sulla schiena |

**Veicoli.** Nessuno: rifiutano le macchine.

**Edifici e oggetti**
- **Totem di lamiera** con la cima ruggine (oggetto; oggi è una scatola in codice).
- **Cumulo di relitti sacri**: relitti d'auto e di mezzi, oggetti che ci sono.
- **Pira**: legna e rottami, il fuoco è un pennacchio.
- Recinto di pali, bandiera con l'ingranaggio.

**L'insediamento sulla tappa.** Il **santuario**: anello di totem attorno al cumulo di relitti e alla pira, in un
lotto aperto lontano dalla strada. Nei settori del Culto le strade hanno totem ai bivi e relitti bruciati lungo il
bordo, e i lotti liberi pendono verso il terreno aperto.

**Che cosa offrono:**
- poteri psionici per le squadre (§3.4.1);
- armi senza tecnologia: lame, bottiglie, archi;
- la riparazione «benedetta», completa;
- con gli amici, un agguato del Culto contro un mezzo dell'Orda nella tappa.

### 3.4.1 I poteri psionici

Deciso dal direttore il 2026-12-20 (D6): «Poteri psionici». Il santuario dà a una squadra un potere psionico, come
abilità della squadra. Tutti i valori stanno nei dati (`data/base/rules/factions.toml`, chiavi `psi_*`).

**Come si ottiene.** Al santuario, con una delle due vie:
- l'obiettivo «Il santuario»: un sistema del carro consegnato alla pira (§4.1);
- da amici, l'offerta di rottami (`psi_cost`, proposta 60).

Il giocatore sceglie la squadra e il potere. Per ottenerlo la reputazione col Culto deve essere almeno neutrale.

**Regole**
- **Uno per squadra.** Un potere nuovo sostituisce il vecchio.
- **Lo porta la squadra, non l'uomo.** Resta finché la squadra ha almeno un uomo vivo; i rimpiazzi lo ereditano.
- **Si ritira.** Se il Culto diventa ostile (−30), il Ferro ritira il dono e i poteri si spengono.
- **Chi lo usa paga coi Ratti.** Il potere ottenuto costa reputazione con i Ratti, come scritto al §4.1.

**I poteri** (valori proposti, da tarare):

| Potere | Che cosa fa | Dura | Usi |
|---|---|---|---|
| **Senza paura** | la squadra non va nel panico e non è inchiodata; la soppressione sale ma non la ferma | 30 s (`psi_fearless_s`) | 1 per tappa |
| **Occhi della ruggine** | la squadra vede attraverso fumo, polvere e tempesta di sabbia, entro la sua portata di vista | 20 s (`psi_rusteye_s`) | 1 per tappa |
| **Pelle di ferro** | −50% di danno da schegge ed esplosioni agli uomini della squadra | 20 s (`psi_ironskin_s`, `psi_ironskin_k` 0,5) | 1 per tappa |

Il direttore aveva visto «Pelle di ferro» passiva per tutta una tappa. La propongo attiva come gli altri due: un potere
passivo non chiede mai una decisione, e i tre poteri si usano tutti allo stesso modo.

**Come si usa: dal menu contestuale.** Lo speciale di un mestiere si usa solo dal menu contestuale (destro tenuto,
`design/orders.md`; il direttore). Propongo che i poteri seguano la stessa strada:
- il potere è una voce in più nel menu contestuale della squadra che lo porta, accanto agli speciali dei mestieri;
- niente tasto proprio;
- la voce mostra quanti usi restano nella tappa, ed è spenta quando sono finiti.

È la regola che il giocatore conosce già, e non aggiunge tasti.

**Come si vede.** Mentre il potere dura, attorno alla squadra c'è una foschia color ruggine bassa, fatta con i
pennacchi (`plumes.rs`), che passa dal filtro pixel. Sulla scheda della squadra c'è l'icona dell'ingranaggio.

**Il profeta del Culto** usa gli stessi poteri per i suoi: «Senza paura» sui fanatici vicini. È la sua regola di
morale del §3.4.

### 3.5 Ratti del Deserto

Deciso dal direttore il 2026-12-20 (D1): «Confermo, sono scienziati e militari». Il direttore ha portato un
riferimento esterno per dire il **tipo** di fazione: un ordine armato che custodisce la tecnologia. Del riferimento si
prende solo il tipo. Nomi, simboli, gradi, divise e sagome sono nostri e seguono la bibbia artistica. La protezione del
Tecnico e del Guardiano è una corazza a piastre leggera sopra la tuta.

Dal 2026-12-23 il direttore aggiunge ai Ratti tre scafi, due super specialisti (uno con esoscheletro potenziato) e tre
moduli per il carro: `ratti-nuove-unita.md`. Il divieto di armature potenziate scritto qui prima non vale più.

**Chi sono.** Un ordine di scienziati in armi. Discendono dalle unità di ricerca dell'Esercito e dagli scienziati di
prima del Disastro, e hanno tenuto di entrambi: il metodo del laboratorio e la disciplina della caserma. Credono che il
potere spetti a chi sa come funziona il mondo: non agli oligarchi, non al popolo, non ai culti. Il loro compito, come
lo dicono loro, è **custodire il Sapere** finché il mondo sarà degno di riaverlo. Vivono in poche enclavi difesissime,
con tecnologie quasi miracolose. Odiano il Culto, che vuole bruciare ciò che loro custodiscono.

**L'ordine.** Gerarchia militare e sapere insieme: il grado si guadagna con ciò che si sa, non con gli anni.

| Grado | Chi è | In campo |
|---|---|---|
| **Allievo** | il più giovane: studia e porta i carichi | non combatte; esce solo con una scorta |
| **Tecnico** | il soldato dell'ordine: sa riparare ciò che usa | la truppa |
| **Guardiano** | il veterano che ha giurato di difendere un'enclave | squadre d'assalto e difesa degli accessi |
| **Lettore** | comanda un'enclave: tiene l'archivio e decide chi entra | non esce; è lui che tratta con il giocatore |

Il giuramento, il registro dei reperti e i gradi cuciti sulla spalla sono i tratti di caserma. L'archivio, la serra e
il generatore sono quelli del laboratorio.

**Ruolo nella corsa.** La tecnologia rara. Stanno nelle città morte, dove sono i reperti.

**Con l'Orda.** La tengono fuori con la tecnologia: torrette, campi minati, laser. Non cercano lo scontro, ma quando lo
accettano lo fanno da esercito: in formazione, con fuoco coordinato.

**Con il giocatore.** Freddi, neutrali di partenza. Rispettano chi porta reperti e chi combatte con disciplina; il
carro, per loro, è una macchina da registrare.

| La reputazione sale | La reputazione scende |
|---|---|
| consegnare reperti | aiutare il Culto |
| salvare un loro tecnico | entrare armati nell'enclave |
| prendere intatto un posto radio dell'Orda e cedere loro ciò che contiene | distruggere un prototipo |

**Come combattono.** Pochi, qualità 3-5, disciplinati: morale alto, non vanno nel panico finché il Guardiano è in
piedi. Si muovono in squadre ordinate e si coprono a vicenda. Le armi a energia passano la corazza leggera. Non
escono dall'enclave senza una ragione: fuori fanno la guardia torrette e droni.

**Unità**

| Unità | Ruolo | Lettura |
|---|---|---|
| **Tecnico** | carabina a energia | tuta grigio lamiera, casco a cupola rosa (il tratto più visto dall'alto), zaino-batteria squadrato, grado rosa sulla spalla |
| **Guardiano** | corazza a piastre leggera, arma ad arco a corto raggio; tiene il morale della squadra | corpo largo e squadrato per le piastre sul petto e sulle spalle, casco rosa con visiera nera, mantella corta grigio scuro sulle spalle |
| **Torretta automatica** | ferma, spara a chi entra nel perimetro | treppiede basso, cupola grigia con fascia rosa e canna lunga |

**Divisa e simboli.** Tutti in tuta grigio lamiera: il rosa sta sui caschi e sugli zaini, le superfici che si vedono
dall'alto. Il grado si legge dalla quantità di rosa: il tecnico ha il casco, il guardiano casco e spallacci. L'icona
resta la **mezzaluna** della bibbia: sulle bandiere, sui mezzi, sulle porte dell'enclave. Nessun altro simbolo.

**Veicoli.** Il **rover a sei ruote**: basso e lungo, cassone grigio, tetto rosa con la mezzaluna, con il laser del
carro come torretta (`arma_laser.glb`, c'è).

**Edifici e oggetti.** Cupola dell'enclave (lotto a voxel), antenne a traliccio spesse almeno 18 cm, generatore,
recinto di pannelli, serra, bandiera con la mezzaluna.

**L'insediamento sulla tappa.** L'**enclave**: un lotto recintato in città, con la cupola, due torrette agli accessi e
le antenne. Nei settori dei Ratti ci sono edifici sgomberati, zone recintate e sensori sui tetti.

**Che cosa offrono:**
- armi a energia (railgun, laser, arco, già nel gioco come armi del carro) a prezzo d'amico;
- scafi rari;
- esploratori e droni che rivelano la zona (la regola c'è: 60 m);
- l'accordo contro l'Orda: zittiscono un ponte radio (§4.3).

**I recuperatori dei dati**, con marmaglia e cani, passano all'Orda: sono già i suoi straccioni.

### 3.6 Esercito

Deciso dal direttore il 2026-12-20 (D2): «Fazione vera». È la sesta fazione: ha la sua reputazione, non ha territorio
sulla carta, ha pattuglie lungo la strada e il campo finale, e usa modelli che esistono già. Nei dati è una voce nuova,
`esercito`, senza radicamento né zona.

**Chi sono.** L'Esercito del giocatore, per ora senza nome: militarizzato, professionale, efficiente. Si crede la
forza del bene, ma è una forza coloniale.

**Ruolo nella corsa.** La meta. Il campo dell'Esercito è la fine della corsa; lungo la strada ci sono piccole
pattuglie.

**Con l'Orda.** La combatte.

**Con il giocatore.** Può unirsi o prenderlo per un disertore. Reputazione iniziale +10; non ha territorio sulla
carta.

| La reputazione sale | La reputazione scende |
|---|---|
| salvare una pattuglia | accogliere disertori |
| consegnare un disertore | farsi amici i Disertori (sono nemici: regola del terzo) |
| prendere intatto un posto radio | |

**Come combattono.** Come noi.

**Unità e veicoli.** Tutti già fatti: i nostri mestieri, jeep, semicingolato, cacciacarri, carro leggero.

**Edifici.** L'avamposto (il sito esiste) e il campo finale.

**Che cosa offrono:**
- una squadra veterana fino al campo;
- rifornimenti di colpi;
- mezzi militari (cacciacarri, semicingolato).

Più reputazione con l'Esercito rende il campo finale più facile: più difensori amici nell'ultima difesa.

---

## 4. Le fazioni nella tappa: obiettivi e operazioni

### 4.1 Gli obiettivi di fazione

Entrano tra gli obiettivi nascosti del generale (`ia-generale.md` §4.2): uno al massimo per tappa, due nei settori
della fazione. Seguono i tre stati di quel documento: nascosto, voce, scoperto.

**Due obiettivi per fazione:**
- il primo nasce nel settore della fazione;
- il secondo nasce da un'operazione dell'Orda o da un settore vicino.

| Fazione | Obiettivo | Si sblocca | Il giocatore ottiene | Se lo ignora |
|---|---|---|---|---|
| Popoli Liberi | **Borgo sotto attacco**: respingere la razzia dell'Orda per 120 s | scoperto entrando, se il borgo è in crisi o in guerra; altrimenti una voce dalla radio | reputazione +15, una recluta, cure | il borgo va in crisi; se l'«Assedio» riesce diventa una base dell'Orda (§4.2) |
| Popoli Liberi | **La gente dei pozzi**: liberare prigionieri dei Popoli Liberi da un convoglio o da una prigione | parlando con il borgo; dai prigionieri liberati in un'altra tappa | 2 reclute, reputazione +10 | spariscono dietro il fronte |
| Mercanti | **Scorta alla carovana**: l'autotreno attraversa la tappa, l'Orda gli tende l'agguato | scoperto: la carovana chiama alla radio | rottami, uno sconto del 10% per tre tappe, un'informazione | il carico va all'Orda: un convoglio di rifornimenti riuscito |
| Mercanti | **Il carico rubato**: riportare intatto il camion dei rifornimenti fermato | fermando un convoglio di rifornimenti | da amici, il riscatto (rottami) e reputazione +15; tenuto, colpi e rottami e reputazione −10 | — |
| Disertori | **Il posto di blocco**: pagare, combattere o accordarsi | scoperto: è sulla strada | con l'accordo, una banda di veterani attacca con te una struttura dell'Orda della tappa | restano dove sono |
| Disertori | **Il capo che conoscono**: un disertore dell'Orda sa dov'è il capo della caccia al carro | accogliendo disertori sulla strada; da una banda arresa | il capo della caccia segnato sulla mappa quando entra | — |
| Culto | **Il santuario**: consegnare un sistema del carro alla pira, o passare lontano | parlando; da un esploratore che lo vede | un potere per una squadra (§3.4.1), reputazione +20; Ratti −10 | un agguato lungo la via |
| Culto e Ratti | **Il relitto conteso**: un prototipo nel relitto; i Ratti lo vogliono intatto, il Culto bruciato sulla pira | da un esploratore, dall'altura, dalla radio | consegnato ai Ratti, un'arma a energia a prezzo d'amico; bruciato, un potere del Culto. L'altra fazione −15 | lo prende l'Orda: la prossima ondata ha un mezzo in più |
| Ratti | **Il tecnico disperso**: un tecnico dei Ratti inchiodato dall'Orda | dalla radio dei Ratti; da un prigioniero liberato | il suo drone rivela la tappa (i campi segnati); reputazione +15 | lo prendono: un convoglio di prigionieri in più |
| Esercito | **La pattuglia dispersa**: raggiungerla prima dei cacciatori | dalla radio dell'Esercito | una squadra veterana fino al campo | nessuna |
| Esercito | **Il disertore ricercato**: consegnare un disertore all'Esercito | accogliendo un disertore | Esercito +15, rifornimenti; Disertori −20 | — |

**Come si sbloccano, oltre ai modi del generale:**
- parlando con l'insediamento: gratis dagli amici, 15 rottami dai neutrali, niente dagli ostili;
- un prigioniero liberato indica l'obiettivo della sua fazione nella tappa;
- i Mercanti vendono gli obiettivi della tappa dopo;
- gli esploratori dei Ratti e il drone del tecnico danno le voci di tutta la tappa.

### 4.2 Le operazioni dell'Orda toccano le fazioni

| Operazione | Che cosa c'entrano le fazioni |
|---|---|
| **Avamposto in costruzione (FOB)** | sorge su un borgo occupato, se nel settore ce n'è uno; distruggerlo accanto a un borgo dei Popoli Liberi vale reputazione con loro; i Disertori possono sabotarlo (accordo) |
| **Convoglio di prigionieri** | i prigionieri sono gente della fazione che tiene il settore da cui parte il convoglio: quasi sempre Popoli Liberi, a volte un tecnico dei Ratti o un mercante. Liberarli dà reclute e reputazione con quella fazione |
| **Convoglio di rifornimenti** | il carico è dei Mercanti: «Il carico rubato» (§4.1). Con i Mercanti amici, una loro banda tende l'agguato con il giocatore |
| **Rinforzo del fronte** | i Popoli Liberi amici lo dicono tra le notizie; l'Esercito sa dove sono le pattuglie in più |
| **Caccia al carro** | i Disertori conoscono il capo: nome, mezzo, da dove entra. I Popoli Liberi nascondono il carro: la prima ondata non arriva in anticipo nella loro tappa |
| **Ponte radio** | i Ratti amici lo zittiscono per una tappa (accordo); l'Esercito lo vuole preso intatto (reputazione) |

**Settima operazione, «Assedio a un insediamento».** Decisa dal direttore il 2026-12-20 (D7: «Si»). Si aggiunge alle
sei di `ia-generale.md` §3.1 con le stesse regole: sta nella lista del salvataggio, si scopre come le altre e muove la
pressione come le altre. Quel documento non lo cambia questa sessione: il coordinamento avvisa la sessione del
generale, e la riga qui sotto è quella da portare nella sua tabella.

| Operazione | Dura | Se riesce | Nella tappa | Se il giocatore la ferma |
|---|---|---|---|---|
| **Assedio a un insediamento** | 2 mosse | il borgo diventa una base dell'Orda (con le regole della base di `ia-generale.md` §4); la fazione perde un punto di forza; l'insediamento passa a «occupato» | il borgo è sotto attacco: 2 bande dell'Orda e un mezzo contro i difensori della fazione; è l'obiettivo «Borgo sotto attacco» (§4.1) reso operazione | il borgo torna tranquillo; reputazione +20 con la sua fazione; pressione −1 |

**Quando parte.** Il generale la sceglie su un settore che ha un insediamento di una fazione, entro due mosse dal
giocatore, come le altre. Si preferiscono gli insediamenti già in crisi. Ha senso solo per chi ha un insediamento da
prendere: Popoli Liberi, Culto (il santuario), Ratti (l'enclave) e Disertori (il posto di blocco). I Mercanti se ne
vanno e l'Esercito non ha territorio.

**Come si scopre.** Come le altre (`ia-generale.md` §3.1). In più, la fazione assediata chiama aiuto alla radio se è
amica o neutrale: l'operazione è scoperta per chi le è amico, una voce per chi è neutrale.

**Che cosa sostituisce.** La «crisi» di oggi (regolamento §11.3: 2 turni prima di essere presa o bruciata) diventa
questa operazione: la politica della carta non fa più cadere un insediamento da sola, lo fa l'Orda con un assedio
che si può fermare.

**Con le altre operazioni.** Il borgo preso è il luogo dove sorge l'«Avamposto in costruzione» quando il generale ne
avvia uno in quel settore (§4.2, prima riga).

**Quando entra.** Nel passo F3 delle fazioni, sopra l'ossatura delle operazioni del generale (G6). Chi la scrive, se
questa sessione o quella del generale, lo decide il coordinamento.

### 4.3 Le fazioni rispondono

- **Notizie.** Gli amici dicono quali operazioni l'Orda ha nei settori vicini; i Mercanti le vendono. Un'operazione
  saputa così è «scoperta» (`ia-generale.md` §3.1).
- **Accordi per rallentare l'Orda** (deciso in `design/nemici.md` §1, mai costruito):

  | Fazione | Accordo | Prezzo | Effetto |
  |---|---|---|---|
  | Disertori | sabotano un'operazione scoperta su un altro settore, mai quella della tappa in corso | 60 rottami | l'operazione fallisce; pressione −1 |
  | Popoli Liberi | nascondono il carro | amici | +120 s all'orologio nella loro tappa |
  | Ratti | zittiscono un ponte radio | un reperto o 80 rottami | il ponte radio tace per una tappa |
  | Mercanti | pagano il pedaggio all'Orda per te | 50 rottami | la prima tappa della strada principale dove l'Orda ha pattuglie in più, senza quelle |

- **Uomini in campo.** Una fazione amica che tiene il settore mette una sua banda accanto al giocatore quando l'Orda
  entra. Non la comanda il giocatore: difende il suo insediamento e spara all'Orda.

### 4.4 Le regole nuove che servono

1. **Un terzo lato.** Oggi ci sono solo noi e i predoni. Serve il lato «fazione», con la fazione scritta sull'uomo.
   - Amica: non spara a noi, spara all'Orda.
   - Neutrale: spara solo a chi le spara o entra nel suo recinto armato.
   - Ostile: spara a noi a vista.
   - Il lato cambia nella tappa, se la reputazione passa una soglia.
2. **Fazioni e Orda si combattono in tappa** (deciso dal direttore il 2026-12-20, D4: «Si combattono»): chi si vede
   si spara, secondo la tabella del §2.1, e un insediamento attaccato si difende. Chi «tollera» l'Orda (il Culto) o le
   paga il pedaggio (i Mercanti) non spara per primo ai suoi uomini, ma risponde al fuoco e difende il proprio luogo;
   il Culto spara sempre alle sue macchine.
3. **Una mente piccola per le fazioni**, non il generale. Quattro compiti:
   - difendi il luogo;
   - scorta il mezzo;
   - segui il carro, per gli alleati;
   - pattuglia la strada.

   Le bande usano gli stessi stati delle bande dell'Orda (`src/horde/`).
4. **Gli uomini di fazione non sono ondate**: pagano secondo la tabella di ciascuna fazione, e uccidere un amico costa
   reputazione.
5. **La nebbia vale per tutti:** una fazione si vede solo quando uno dei nostri la vede. I suoi uomini, anche amici, non
   ci fanno da occhi (fatto il 2026-12-22, `Squad::our_eyes`, prove `tests/faction_fog.rs`): fuori vista non si vedono né
   i loro uomini, né i loro mezzi, né le barre, né i punti sulla minimappa; il terreno già scoperto resta scoperto.

### 4.5 Come è costruito (F2) e che cosa resta da collegare (F3)

**F2, gli obiettivi di fazione** (`src/campaign/factobj.rs`, prove `tests/faction_objectives.rs`; numeri `fobj_*`,
`obj_fac_max`, `obj_fac_max_home`, `raid_hold_s` in `data/base/rules/factions.toml`). Ogni obiettivo entra nella lista
del generale come tipo «fazione», in coda, al posto dell'ultimo (i campi) se la lista è piena: i sette modi del
generale lo scoprono come gli altri, e un prigioniero liberato indica anche il suo.

| Obiettivo | Quando c'è | Come comincia | Come finisce |
|---|---|---|---|
| Borgo sotto attacco | settore dei Popoli Liberi con il borgo in campo | scoperto se il borgo è in crisi, altrimenti voce; la razzia parte a 90 s o col carro entro 70 m | respinta col carro vicino: reputazione +15, una recluta, cure; respinta dalla sola milizia: niente; caduta la milizia o il carro mai venuto in 120 s: il borgo va in crisi |
| Il posto di blocco | settore dei Disertori | scoperto | pedaggio pagato o sfondato: passato; con l'accordo (scelta nuova) una banda di veterani attacca la struttura dell'Orda più vicina |
| Il santuario | settore del Culto | nascosto | un sistema del carro sulla pira (scelta nuova): Culto +20, Ratti −10, un potere tenuto nel salvataggio fino a F6; trovato e ignorato, agguato del Culto vicino all'uscita |
| Il relitto conteso | settore del Culto o dei Ratti con un relitto | voce | il carro a 8 m prende il prototipo; ai Ratti intatto (sconto sulle armi a energia, nel salvataggio; dal 2026-12-24 anche l'addestramento speciale di un nostro soldato, una volta per campagna, e l'Orda assedia la loro enclave successiva: [ratti-nuove-unita.md](ratti-nuove-unita.md) §2) o sulla pira del Culto (un potere); l'altra fazione −15 |
| La pattuglia dispersa | un quarto delle tappe, Esercito non ostile | voce dalla radio dell'Esercito | raggiunta prima dei cacciatori diventa una nostra squadra veterana; arrivati i cacciatori, è perduta |
| Il disertore ricercato | pattuglia dell'Esercito in tappa e un disertore tra i nostri | scoperto | consegnato (scheda nuova `esercito_ricercato`): Esercito +15, Disertori −20, 40 rottami |

Non ancora: il prototipo ignorato che passa all'Orda (tocca le ondate del generale), i poteri del Culto e lo sconto
dei Ratti usabili (F6, F7).

**F3, le regole fatte** (`src/campaign/factobj/hooks.rs`, prove `tests/faction_ops.rs`; numeri `siege_rep`,
`freed_rep`, `cargo_*`, `deal_*`, `hide_s`): dove può partire l'assedio (insediamento di Popoli Liberi, Culto, Ratti o
Disertori, non occupato, prima quelli in crisi), chi chiama aiuto (amico: nota; neutrale: una voce; ostile: niente),
l'assedio riuscito (occupato, forza −1) e fermato (tranquillo, reputazione +20, pressione −1), i prigionieri di un
convoglio (gente della fazione del settore, se no Popoli Liberi), il carico dei Mercanti (riscatto 50 e +15, tenuto 70
e −10), i quattro accordi con prezzo e condizioni, le notizie degli amici.

**I super specialisti dei Ratti** (il direttore, 2026-12-24: «Approvo»; `src/campaign/gifts.rs` e `rats_men.rs`, prove
`tests/rats_gifts.rs` e `tests/rats_men.rs`): li danno il relitto conteso (addestramento) e l'assedio della loro enclave
rotto da amici (un uomo formato). In battaglia i Ratti ne schierano uno al posto di un mezzo, con noi se amici, contro se
ostili, nessuno se neutrali. Le regole sono in [ratti-nuove-unita.md](ratti-nuove-unita.md) §2.

**F3, i fili.** Fatti il 2026-12-21: 1, 2, 7 e l'orologio del 6 dal generale (`a0a28f8d`: l'assedio parte sul primo
di `siege_spots`, riuscito ne fa una base, fermato per ora con la missione della tappa); il 3 in `territory.rs`
(l'insediamento in crisi cade solo all'assedio; uno preso dall'Orda non è travolto di nuovo dal fronte né razziato da
una fazione forte). Del 6, negli incontri: la finestra dei Disertori offre il sabotaggio (60 rottami) finché c'è
un'operazione nota ancora in corso su un altro settore (quella della tappa in corso, di qualunque tipo, la ferma il
giocatore: da sola non fa offrire l'accordo), e quella dei Popoli Liberi amici il nascondiglio finché i cacciatori non
sono arrivati: +120 s all'orologio della tappa in corso, «nella loro tappa». Quella dei Ratti offre il silenzio (80
rottami) finché c'è un ponte radio noto e in funzione: nella tappa dopo (`jam_stages`) l'orologio dell'Orda non sente
i ponti radio (la tappa in corso ha l'orologio già fissato). Il reperto come prezzo aspetta che il gioco abbia i
reperti. Del 5, i prigionieri: il convoglio del generale (`bb62446f`, `convoy.rs`) preso intero chiama
`prisoners_freed` una volta sola, e i nemici di quella fazione perdono un terzo dei punti. La fazione è quella del
settore da cui il convoglio parte: con due mosse (`ops_moves_prisoners`) lo si incontra solo lì, e una prova lo
controlla. Il carico dei Mercanti: il convoglio di rifornimenti (`f03e6170`, `supply_taken`) preso intero chiama `cargo`
una volta sola: agli amici il riscatto (50 rottami, +15, e −5 con i Popoli Liberi), agli altri il carico (70 rottami,
−10, e +3 con i Popoli Liberi; la cassa di colpi solo quando i colpi si contano). Prove `tests/faction_cargo.rs`, con
il sistema della tappa. Il 4 è del generale (`820b7fd0`, `siege.rs`): l'assedio rotto sulla tappa chiama
`siege_stopped` una volta sola (+20 con la fazione, −6 con i suoi nemici). Il pedaggio: la finestra dei Mercanti lo offre
(50 rottami) se non sono ostili, se non ce n'è già uno pagato che aspetta e se c'è ancora una tappa della strada grande
davanti; la prima di quelle con le pattuglie in più del fronte rinforzato non le ha (`toll_stage`, del generale: il segno
aspetta quella tappa e si spende quando la si lascia). I sette fili sono fatti.

**L'insediamento occupato** (fatto il 2026-12-22, `encounters.rs` `settlement` e `peopled`, scheda `ins_occupato`).
Dove l'Orda tiene il borgo (`horde_holds`: preso con un assedio) non c'è più la gente della fazione, né la sua milizia,
né il posto di blocco: c'è la base dell'Orda, che si abbatte come le altre. La finestra dice che il posto è occupato e
offre solo di andarsene: niente commercio, cure, incarichi o accordi, qualunque fosse la reputazione. Vale subito anche
se il borgo cade durante la tappa: l'incarico di difenderlo finisce senza paga, e la razzia di «Borgo sotto attacco»
persa nello stesso momento non lo riporta in crisi (`raid_lost`). Un insediamento che una fazione ha
tolto a un'altra è «occupato» anche lui, ma non è dell'Orda: tiene la finestra di chi lo ha preso.

**Le ultime righe del §4.2 e del §4.3** (fatte il 2026-12-22, `hooks.rs`, numeri in `factions.toml`):
- *Avamposto accanto a un borgo:* fermato il cantiere sulla tappa (genieri, campo o missione) o abbattuta la base di
  quello costruito, se sul settore o su uno collegato c'è un borgo dei Popoli Liberi vivo e non dell'Orda: +10 con loro
  (`outpost_rep`), −3 con i Mercanti. Una volta sola. Il sabotaggio dei Disertori non lo paga: non è opera del carro.
- *Ponte radio per l'Esercito:* il posto radio preso intero, non distrutto: +10 con l'Esercito (`relay_rep`), −3 con i
  Disertori.
- *Il capo della caccia:* con una caccia sulle tracce del carro, e il capo ancora da entrare nella tappa, i Disertori lo
  raccontano: nome, mezzo e da dove entra, con un anello rosso sulle mappe (una freccia sul bordo, se è fuori da
  quel che la mappa mostra) che si sposta se il carro sta vicino a quel lato. Gratis agli amici, 15 rottami ai neutrali (`tip_leader`). La caccia diventa nota.
- *Le notizie dei Mercanti:* finché c'è un'operazione non nota ne vendono una, la più vicina (`tip_news`, 25 rottami,
  con lo sconto o il rincaro della reputazione). Una per insediamento.

Come erano stati proposti i fili:
1. `ops.rs`, `start`: l'assedio tra i tipi tirati a sorte solo sui settori di `siege_spots`; partito, `siege_started`.
2. `ops.rs`, `advance`: un assedio arrivato alla fine chiama `siege_fallen`, e il settore preso ha la base dell'Orda
   (in `mod.rs` accanto a `base_here`).
3. La «crisi» del regolamento §11.3 in `territory.rs` non fa più cadere l'insediamento da sola: lo fa l'assedio.
4. Nella tappa con un assedio in corso: due bande e un mezzo contro il borgo, comandate come un attacco coordinato
   (§2.4 del generale); il borgo che regge chiama `siege_stopped` (oggi la regola provvisoria `ops_stop_mission`).
5. I convogli (G6c): i prigionieri liberati chiamano `prisoners_freed` con `convoy_people`; il carico dei rifornimenti
   apre «Il carico rubato» con `cargo`.
6. Gli accordi: le scelte nelle finestre di Disertori, Popoli Liberi, Ratti e Mercanti (dati, `encounters.toml`)
   con `deal_open` e `deal_made`; i segni nel salvataggio (`deal_hide_s`, `deal_jam_stages`, `deal_toll`) letti
   dall'orologio dell'Orda, dal ponte radio e dalle pattuglie della tappa dopo.
7. Le notizie: `friends_tell` a ogni mossa sulla carta, dopo `ops::turn`.

---

## 5. I modelli nuovi

**La pipeline:**
- veicoli, edifici e oggetti: tavola di concept di Gemini nello Studio, poi il modello fatto a mano in Blender con l'MCP;
- **soldati** (il direttore, 2026-12-22: «i modelli di esseri umani li devo fare in Meshy come sempre, e poi tu
  ricalchi»): ogni soldato di fazione ha il **suo** GLB Meshy, generato dal direttore dalla sua tavola, poi il ricalco
  in Blender e le animazioni di Mixamo. Non si parte dal calco di un altro mestiere;
- nessuno genera in Meshy al posto del direttore.

Le regole di lettura sono quelle della pipeline (`design/pipeline-modelli.md` §2, §6, §8).

**Le controfigure.** Ogni unità ha una controfigura: un modello che c'è, con i colori della fazione. Il primo passo
(§6, F0) gira solo con quelle.

Ordine di priorità, cioè l'ordine in cui le fazioni entrano (deciso dal direttore il 2026-12-20, §9 D3: «Inizia coi
popoli liberi»):

| # | Modello | Tipo | Fazione | Riuso | Controfigura |
|---|---|---|---|---|---|
| 1 | Miliziano | soldato | Popoli Liberi | il suo GLB Meshy, poi il ricalco: poncho e coppola | recluta ricolorata blu |
| 2 | Guaritore | soldato | Popoli Liberi | il suo GLB Meshy, poi il ricalco: poncho | medico ricolorato blu |
| 3 | Vedetta | soldato | Popoli Liberi | il suo GLB Meshy, poi il ricalco: poncho, niente ghillie | cecchino ricolorato blu |
| 4 | Palizzata con cancello | riparo a voxel | Popoli Liberi | lotto nuovo | muretto del borgo |
| 5 | Bandiera e insegna con icona, sei varianti di colore | oggetto | tutte | una sola mesh | cartello di oggi |
| 6 | Guardia di carovana | soldato | Mercanti | il suo GLB Meshy, poi il ricalco: spolverino e tesa | fuciliere ricolorato viola |
| 7 | Mercante | soldato, non combatte | Mercanti | il suo GLB Meshy, poi il ricalco: cappello alto e bisaccia | recluta ricolorata, disarmata |
| 8 | Mitragliere di scorta | soldato | Mercanti | il suo GLB Meshy, poi il ricalco: spolverino | mitragliere ricolorato viola |
| 9 | Autotreno-negozio corazzato | mezzo | Mercanti | nuovo; il camion dell'Orda dà la scala | camion dell'Orda ricolorato |
| 10 | Blindo di scorta | mezzo | Mercanti | nuovo | jeep ricolorata |
| 11 | Tettoia a strisce, container | oggetti | Mercanti | da `settlements.rs` | quelli in codice |
| 11b | Drappo dell'Orda, sulle facciate | oggetto poligonale, distrutto intero | Orda, negli insediamenti occupati | nuovo | nessuna |
| 11c | Bandiera dell'Orda su asta | oggetto poligonale, distrutto intero | Orda, negli insediamenti occupati | l'asta della n. 5, un telo in più | nessuna |
| 12 | Fuciliere, mitragliere, anticarro disertori | soldati | Disertori | i nostri modelli dipinti di nero con la X bianca, senza GLB loro né cappotto (il direttore, 2026-12-23) | i nostri ricolorati di nero |
| 13 | Predone disertore | soldato | Disertori | il fuciliere dell'Orda senza spuntoni, dipinto di nero con la X bianca | predone ricolorato |
| 14 | Semicingolato e jeep neri | mezzi | Disertori | `unit_htrack`, `unit_jeep` con insegne raschiate | ricolorati |
| 15 | Zelota | soldato | Culto | il suo GLB Meshy, poi il ricalco: tunica e cappuccio ruggine floscio | predone straccione ricolorato osso |
| 16 | Profeta | soldato | Culto | il suo GLB Meshy, poi il ricalco: tunica, ruota dentata, bastone | predone ricolorato osso |
| 17 | Portatore di ruggine, fiamma del Culto | soldati | Culto | il suo GLB Meshy, poi il ricalco: kamikaze e lanciafiamme dell'Orda nella tunica | ricolorati osso |
| 18 | Totem, pira, cumulo di relitti | oggetti | Culto | relitti esistenti; totem e pira nuovi | scatole e fuoco di oggi |
| 19 | Tecnico | soldato | Ratti | il suo GLB Meshy, poi il ricalco: tuta e casco a cupola | esploratore ricolorato grigio e rosa |
| 20 | Guardiano | soldato | Ratti | il suo GLB Meshy, poi il ricalco: corazza a piastre leggera sopra la tuta, mantella corta; mai un esoscheletro | mitragliere ricolorato |
| 20b | Lettore | soldato, non combatte | Ratti | il suo GLB Meshy, poi il ricalco: il tecnico con mantella lunga, senza arma | tecnico ricolorato, disarmato |
| 21 | Torretta automatica | oggetto che spara | Ratti | nuovo | — (entra con i modelli veri) |
| 22 | Rover a sei ruote | mezzo | Ratti | nuovo, con `arma_laser.glb` come torretta | buggy dell'Orda ricolorato |
| 23 | Cupola, antenne, generatore | lotto e oggetti | Ratti | nuovi | campo dei Ratti di oggi |
| 24 | Furgone agricolo | mezzo di sfondo | Popoli Liberi | nuovo, basso costo | camion dell'Orda ricolorato |
| — | Esercito | soldati e mezzi | Esercito | **tutto c'è** | — |

**I lotti a voxel** (in `config/modules.toml`; li fa il codice, non la pipeline):
- borgo del pozzo: il borgo c'è; si aggiungono pozzo, torre dell'acqua blu, palizzata e orti;
- mercato della strada: da portare da `settlements.rs`;
- posto di blocco: c'è;
- santuario: da portare da `settlements.rs`;
- enclave: nuovo;
- avamposto dell'Esercito: il sito c'è.

Ogni lotto ha le varianti di stato: fiorente, in crisi, occupato, distrutto.

**In tutto:** 14 soldati, ognuno con il suo GLB Meshy; 6 mezzi, di cui 3 nuovi e 3 ricolorati; circa 10
oggetti; 6 lotti. A questi si sommano i modelli del generale (base, gabbia, antenna, cantiere, camion dei convogli),
che non sono in questa lista.

### 5.1 Le basi dei soldati

**Deciso dal direttore il 2026-12-22:** ogni soldato di fazione ha il suo GLB Meshy, fatto dal direttore, e poi il
ricalco in Blender. Vale per tutti, anche per quelli già rifatti sui calchi vecchi (guardia, mitragliere e mercante;
miliziano, vedetta e guaritore): si rifanno.

**In partita dal 2026-12-23.** Il gioco sceglie il modello da fazione e ruolo insieme, mai dal ruolo da solo: le tabelle
sono `faction_trades` e `faction_people` in `config/game.toml` (`[soldier_model]`). I nostri soldati e l'Orda non le
guardano. Una coppia che non c'è tiene la controfigura ricolorata.

| Fazione | Chi combatte | Chi non combatte |
|---|---|---|
| Mercanti | fuciliere: guardia; mitragliere: mitragliere | mercante |
| Popoli Liberi | recluta: miliziano; cecchino: vedetta | guaritore |
| Disertori | fuciliere, mitragliere, anticarro: i loro tre | nessuno |
| Culto | fuciliere predone: zelota; lanciafiamme: fiamma; kamikaze: portatore | nessuno |
| Ratti | esploratore: tecnico; mitragliere: guardiano | lettore |

Lo zelota spara, quindi per ora ha in mano il fucile dell'Orda: è provvisorio, finché non c'è la sua lama. Il portatore
è il kamikaze delle bande del Culto. Predone disertore e profeta stanno solo nel visore: nessuno li manda. Le bande che
il Culto manda negli agguati hanno anche mitraglieri, lanciarazzi e cecchini: un modello loro non c'è, quindi restano
controfigure ricolorate.

---

## 6. Piano di build

Ogni passo si gioca e si misura. Le foto vanno in `production/qa/evidence/fazioni-*`. Il banco e la suite restano
verdi.

**Le dipendenze dal generale:**
- F0 e F1 toccano fanteria e predoni (il terzo lato), che la sessione del generale sta cambiando nel suo passo G1.
  Partono quando il coordinamento dice che non si pestano i piedi: dopo G1, o in un intervallo concordato.
- F2 aspetta G5b, gli obiettivi sbloccabili.
- F3 aspetta G6 e G6c, le operazioni e i convogli.

| Passo | Che cosa | Si misura | Modello e impegno |
|---|---|---|---|
| **F0** | **I Popoli Liberi si vedono, con le controfigure.** Il terzo lato (fazione, amica, neutrale o ostile dalla reputazione); il borgo del pozzo come lotto nelle tappe a moduli dei loro settori; miliziani, vedetta e guaritore come controfigure ricolorate nel blu della bibbia; la palette nuova nei dati per tutte e cinque; nomi nuovi; la tabella delle relazioni nei dati; la razzia «difendi il borgo» con i miliziani che combattono accanto a noi | su 10 semi della campagna: il borgo c'è in ogni settore dei Popoli Liberi e si vede dalla telecamera di gioco; i miliziani non sono rossi; con reputazione −40 sparano, con +40 combattono l'Orda; foto da vicino, normale e lontano col filtro F12 | Opus 5.5, alto |
| **F1** | **Le altre fazioni si vedono, con le controfigure:** mercato e autotreno parcheggiato, posto di blocco con i disertori in nero, santuario con gli zeloti, enclave con i tecnici; la pattuglia dell'Esercito sulla strada. Le finestre di oggi restano, aperte dalla gente vera | come F0, per ogni fazione; una foto per fazione col filtro; le sei si distinguono a colpo d'occhio, anche in modalità daltonici | Sonnet 5.5, alto |
| **F2** | **Gli obiettivi di fazione** del §4.1 sopra gli obiettivi sbloccabili del generale: borgo sotto attacco, posto di blocco, santuario, relitto conteso, pattuglia dispersa, disertore ricercato | ogni obiettivo si sblocca, si compie e paga sul banco; foto della lista sotto la minimappa | Opus 5.5, alto |
| **F3** | **I ganci con le operazioni:** prigionieri della fazione, carico rubato, base sul borgo occupato, il capo che conoscono, accordi (sabotaggio, nascondiglio, ponte zittito, pedaggio), notizie; l'«Assedio a un insediamento» (§4.2) | un'operazione fermata cambia reputazione e pressione come scritto; banco | Opus 5.5, alto |
| **M1** | Modelli veri dei Popoli Liberi (1-5), poi Mercanti e bandiere dell'Orda (6-11c) | controlli della pipeline; foto in gioco | tavole e prompt: Sonnet 5.5, medio; Blender: Opus 5.5, alto |
| **F4** | **Mercanti in profondità:** l'autotreno che viaggia sulla strada e si ferma a fare mercato; la scorta alla carovana con l'autotreno in movimento (sopra il convoglio del generale, G6c); il carico rubato | la carovana arriva all'uscita in N partite su M con il giocatore che scorta; banco | Opus 5.5, alto |
| **M2, F5** | Disertori: modelli (12-14) e i veterani in campo | come sopra | Sonnet 5.5, alto |
| **M3, F6** | Culto: modelli (15-18), profeta e poteri (§3.4.1) | il morale dei fanatici sul banco; foto | Opus 5.5, alto |
| **M4, F7** | Ratti: modelli (19-23), torrette, rover, armi a energia in vendita | foto; banco della torretta | Opus 5.5, alto |
| **F8** | Esercito: pattuglie, il disertore ricercato, la reputazione nel campo finale | campo finale con più o meno difensori amici | Sonnet 5.5, alto |
| **F9** | Taratura dei numeri (§8) sul banco, poi la prova del direttore | — | Sonnet 5.5, medio |

**L'ordine** è deciso dal direttore il 2026-12-20 (D3, «Inizia coi popoli liberi»): F0 i Popoli Liberi, F1 le altre
con le controfigure, poi in profondità Mercanti, Disertori, Culto, Ratti, Esercito.

**Dal 2026-12-22 l'ordine tiene conto dei modelli.** Il direttore: «aspetta i modelli; aggiorna lo Studio Asset così
posso generarli con gemini». Lo stesso giorno, visti bandiera, drappo, autotreno e blindo: F4 comincia da ciò che non ha
bisogno dei soldati dei Mercanti; loro arrivano dopo, ognuno con il suo GLB Meshy (§5.1).

### 6.1 F4, i Mercanti in profondità (in corso)

1. **L'autotreno viaggia.** Percorre la strada principale verso l'uscita e si ferma una volta, a metà via, a fare
   mercato: da fermo la finestra dei Mercanti si apre lì. Passata la sosta riparte.
2. **«Scorta alla carovana»** (§4.1). La carovana chiama alla radio, l'Orda le tende un agguato. All'uscita: rottami, uno
   sconto del 10% per tre tappe, un'informazione. Perso l'autotreno, il carico conta come un convoglio di
   rifornimenti arrivato all'Orda.
3. **Le guardie** difendono il carico e non inseguono: con l'autotreno al sicuro smettono di sparare.
4. **Con i Mercanti amici**, una loro banda tende l'agguato al convoglio di rifornimenti insieme a noi (§4.2).
5. **Vendono gli obiettivi della tappa dopo** (§3.2). Le notizie sulle operazioni ci sono già.
6. **Un mercato in crisi** chiude le serrande e se ne va (§3.2).

«Il carico rubato» è fatto (F3). Si misura sul banco: quante carovane arrivano all'uscita, con e senza la scorta.

**La scorta, com'è costruita** (F4 passo 3, 2026-12-22, `src/campaign/caravan/escort.rs`, prove
`tests/faction_escort.rs`):
- nasce con ogni carovana, se la tappa ha posto per un altro obiettivo di fazione (`obj_fac_max`); è scoperta subito,
  perché la carovana chiama alla radio, e ha il segno sul posto del mercato;
- l'agguato è una banda dell'Orda ferma accanto alla strada, oltre il mercato (circa `escort_k` della via che resta),
  dove vede meglio la strada e, se può, lontano dai nostri amici (`escort_clear_m`), fin dall'inizio: si può cercarla e batterla
  prima;
- a `escort_halt_m` da quegli uomini, se lo vedono, l'autotreno si ferma sotto il fuoco e dice dov'è: il punto resta segnato sulla
  minimappa. Riparte quando l'agguato è battuto, o dopo `escort_halt_s` secondi in tutto;
- uscito dalla tappa con il carro passato vicino a lui o all'agguato (`escort_near_m`): rottami, lo sconto dei Mercanti
  per tre tappe, una notizia sull'Orda se ce n'è una. Uscito da solo: niente, né premio né danno;
- distrutto, o lasciato indietro finendo la tappa: il carico è dell'Orda, come un convoglio di rifornimenti arrivato (un
  punto di pressione, più razzi ai cacciatori). Rapinato: la scorta si chiude senza premio.

**L'autotreno, com'è costruito** (F4 passo 2, 2026-12-22, `src/campaign/caravan.rs`):
- capita su una parte delle tappe della grande strada (`caravan_p`), se i Mercanti ci sono ancora e non ci sono ostili,
  mai insieme a un convoglio dell'Orda;
- la via è quella del convoglio dell'Orda (`convoy::route`) percorsa al contrario, dal lato del nostro carro all'uscita.
  `convoy.rs` e la flotta dell'Orda non cambiano: motrice e rimorchio stanno fra i nostri mezzi (`transport.rs`) con la
  loro fazione, quindi l'Orda li vede e spara loro, ma noi non li selezioniamo, non ci saliamo e i nostri genieri non li
  riparano con i nostri rottami;
- parte dopo `caravan_start_s` secondi, si ferma nel punto della strada più vicino alla metà che ha terreno piano
  intorno, e lì il rimorchio si apre a negozio e il mercante (per ora la controfigura del mercato) scende al banco, dal lato del nostro carro. Il mercato dura
  `caravan_market_s` secondi: colpi, riparazioni, un sistema, le notizie sull'Orda. Poi risale e l'autotreno esce;
- il rimorchio segue il gancio e taglia le curve; i due hanno una vita sola;
- rapinato, chiude e scappa subito;
- si vede, anche sulla minimappa, solo quando uno dei nostri lo vede (§4.4, regola 5). Il posto del mercato, annunciato
  per radio, resta segnato finché il banco è aperto.

### 6.2 Gli altri quattro passi in breve (proposta, 2026-12-22)

| Passo | Regole nuove | Già in gioco |
|---|---|---|
| **F5, Disertori** | al posto di blocco combattono da soldati: ripari usati con metodo, due nidi, un anticarro; con reputazione bassa, agguato sulla strada; jeep e semicingolato neri quando la fazione è forte; il capo della caccia raccontato anche da un disertore accolto sulla strada o da una banda arresa | posto di blocco, pedaggio, veterani che attaccano con noi, sabotaggio, il capo raccontato al posto di blocco |
| **F6, Culto** | i tre poteri psionici dal menu contestuale, uno per squadra (§3.4.1); fanatici che non cedono finché vive il profeta; assalti corti con lame e bottiglie incendiarie; da amici, un agguato contro un mezzo dell'Orda | santuario, pira, il dono tenuto nel salvataggio, l'agguato vicino all'uscita |
| **F7, Ratti** | torrette automatiche agli accessi dell'enclave; carabine a energia che passano la corazza leggera; il rover; armi a energia a prezzo d'amico; i reperti, da trovare e consegnare; l'obiettivo «Il tecnico disperso» | enclave, esploratori, ponte radio zittito, prototipo, lo sconto tenuto nel salvataggio |
| **F8, Esercito** | più reputazione, più difensori amici nel campo finale; reputazione anche per un posto radio qualunque preso intero; mezzi militari in vendita | pattuglia sulla strada, pattuglia dispersa, disertore ricercato, ponte radio preso intero |

**I modelli.** Ogni soldato ha il suo GLB Meshy fatto dal direttore, poi il ricalco in Blender (§5). Un passo comincia
da ciò che non ha bisogno dei suoi soldati.

| Passo | Soldati, ognuno con il suo GLB Meshy | Nuovi, fatti in Blender | Senza tavola |
|---|---|---|---|
| **F4** | guardia, mitragliere, mercante | fatti: bandiera, drappo, autotreno, blindo | — |
| **F5** | fuciliere, mitragliere e anticarro disertori; predone disertore | tenda militare nera | jeep e semicingolato, ricolorati con la X bianca; nidi e bunker di sacchi, a voxel |
| **F6** | zelota, profeta, portatore di ruggine, fiamma del Culto | totem di lamiera, pira | cumulo di relitti e recinto di pali |
| **F7** | tecnico, lettore, guardiano | torretta automatica, rover a sei ruote, antenna a traliccio, generatore | la cupola, a voxel; il laser del rover (`arma_laser.glb`) |
| **F8** | — | — | tutto c'è |

**Il primo passo, F0:**
- mostra i Popoli Liberi in gioco senza modelli nuovi: ricolori, lotti che ci sono e una regola nuova, il terzo lato;
- dà subito il primo obiettivo di fazione che esiste già come regola, la difesa del borgo;
- è il passo con più codice, perché il terzo lato è nuovo; F1 lo riusa per le altre quattro.

---

## 7. Che cosa non fa questo documento

- Non cambia l'Orda, il generale o le sue operazioni: sono di `ia-generale.md`. Le proposte che lo toccano (l'«Assedio»,
  i prigionieri con una fazione) passano dal coordinamento.
- Non decide la storia dell'Esercito né il filo conduttore Esercito-Orda: qui c'è solo ciò che serve a giocare.
- Non tara i prezzi: i numeri del §8 sono da provare.

---

## 8. Numeri da tarare

Tutti in `data/base/rules/factions.toml` o `data/base/factions.toml`. Gli esistenti restano.

| Chiave | Valore proposto | Che cosa |
|---|---|---|
| `faction.<f>.colour` | la palette dell'art bible §5 | il colore principale |
| `faction.<f>.rep_start` | Culto −20, Esercito +10, gli altri 0 | la reputazione di partenza |
| `relation` (tabella) | §2.1 | le coppie di nemici, che passano un terzo |
| `deserter_shame_k` | 0,05 | quanto alzano i prezzi le altre fazioni a chi è amico dei Disertori |
| `fac_band_min`, `fac_band_max` | 3, 6 | uomini di una banda di fazione |
| `flag_from_m`, `flag_to_m` | 3-14 m | quanto lontano dalla gente sta l'asta della bandiera (§3.1) |
| `drape_max`, `drape_reach_m` | 4; 30 m | i drappi dell'Orda su un insediamento occupato e fin dove |
| `drape_up_m`, `drape_up_min_m`, `drape_up_max_m` | 3,3; 2,6; 5,5 m | l'altezza del drappo, e l'intervallo se il muro non lo permette |
| `settle_fort_by_str` | forza 1-2: livello 0; 3-4: 1; 5: 2 | la fortificazione dell'insediamento |
| `raid_hold_s` | 120 | borgo sotto attacco |
| `escort_disc_k`, `escort_disc_stages` | 0,10 e 3 | lo sconto della scorta |
| `escort_men`, `escort_men_col`, `escort_rpg` | 6; 0,6 per colonna; 0,3 | l'agguato alla carovana e quanti dei suoi hanno i razzi |
| `escort_halt_m`, `escort_halt_s`, `escort_hold_s`, `escort_near_m` | 22 m, 120 s, 12 s, 60 m | dove l'autotreno si ferma sotto il fuoco, quanto al massimo, quanto resta giù dopo che non lo vedono più, e quanto vicino vale come scorta |
| `cargo_ransom` | 50 | il riscatto del carico riportato |
| `deal_sabotage`, `deal_jam`, `deal_toll` | 60, 80, 50 | gli accordi |
| `hide_s` | 120 | il nascondiglio dei Popoli Liberi |
| `obj_fac_max`, `obj_fac_max_home` | 1, 2 | gli obiettivi di fazione per tappa |
| `caravan_*` | 30% delle tappe della grande strada; parte a 45 s; mercato di 90 s; 1200 punti vita, 5,5 m/s (`unit.m_truck`) | la carovana dei Mercanti (§6.1): quante volte la si incontra, e se si fa in tempo a raggiungerla |

---

## 9. Decisioni del direttore

Le prime sette risposte il 2026-12-20, D8 il 2026-12-22. Le decisioni si chiamano D1-D8, per non confonderle con i passi di build
F0-F9 del §6.

| # | Domanda | Opzioni | Consiglio |
|---|---|---|---|
| D1 | I Ratti (è la Q13 di `ia-generale.md`) | **Deciso il 2026-12-20: «Confermo, sono scienziati e militari».** I Ratti del Deserto sono un ordine di scienziati in armi, con disciplina e gradi militari (§3.5); i recuperatori con marmaglia e cani passano all'Orda. Dal riferimento esterno del direttore si prende solo il tipo: identità, gradi, divise e simboli sono nostri | — |
| D2 | L'Esercito | **Deciso il 2026-12-20: «Fazione vera».** Sesta fazione con reputazione, senza territorio: pattuglie lungo la strada e il campo finale, con i modelli che ci sono (§3.6) | — |
| D3 | Il primo passo e l'ordine (è la Q14) | **Deciso il 2026-12-20: «Inizia coi popoli liberi».** Prima i Popoli Liberi da soli con le controfigure (F0: il borgo del pozzo e i miliziani che lo difendono dalle razzie), poi le altre con le controfigure (F1), poi in profondità: Mercanti, Disertori, Culto, Ratti, Esercito (§6) | — |
| D4 | Fazioni e Orda nella tappa | **Deciso il 2026-12-20: «Si combattono».** Quando si vedono si sparano, secondo le relazioni del §2.1; un insediamento attaccato si difende (§4.4) | — |
| D5 | Le relazioni tra fazioni | **Deciso il 2026-12-20: «Le mie idee, ma esercito e mercanti non sono alleati e i disertori sono disprezzati da tutti (ma non nemici) e nemici dell'orda e dell'esercito».** Nemici: Popoli Liberi e Mercanti, Culto e Ratti, Disertori ed Esercito; Disertori e Orda in campo. Esercito e Mercanti neutri. Che cosa vuol dire «disprezzati» nelle regole: proposta al §2.1 | — |
| D6 | I poteri del Culto | **Deciso il 2026-12-20: «Poteri psionici».** Abilità di squadra, una per squadra, dal santuario: «Senza paura», «Occhi della ruggine», «Pelle di ferro»; valori nei dati. Proposta: si usano dal menu contestuale, come gli speciali dei mestieri (§3.4.1) | — |
| D7 | L'«Assedio a un insediamento» | **Deciso il 2026-12-20: «Si».** Settima operazione dell'Orda: riuscita, il borgo diventa una base. Si attacca alle operazioni del generale come scritto al §4.2; il coordinamento avvisa quella sessione | — |
| D8 | F4 con le controfigure o con i modelli | **Deciso il 2026-12-22: «aspetta i modelli; aggiorna lo Studio Asset così posso generarli con gemini».** I mezzi e le bandiere ci sono: F4 è partito da lì (§6.1); i soldati dei Mercanti dopo, dai loro GLB Meshy (§5.1) | — |

Altre domande, quando si arriva lì: i prezzi (§8). Le basi dei soldati nuovi sono decise (§5.1).
