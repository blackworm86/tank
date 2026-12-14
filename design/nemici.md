# I nemici

Ripartenza dai fondamentali (vedi `loop.md`, `carro.md` e `soldati.md`). Qui ci sono solo le decisioni prese con il direttore, una alla volta.

## Decisioni

### 1. Orda e fazioni (2026-12-09)

In una tappa ci sono due tipi di presenza.

- **L'Orda** è il nemico che insegue.
  - Presidia la strada davanti al giocatore e, allo scadere del timer, entra nella mappa a ondate.
  - È sempre ostile, non tratta e cresce tappa dopo tappa.
- **Le fazioni** sono gruppi locali: predoni, milizie, culti, disertori.
  - Possono essere ostili, neutrali o alleate, a seconda di cosa fa il giocatore e di come le tratta.
  - Con loro si combatte, si commercia e si fanno accordi, per esempio per rallentare l'Orda. Da loro si reclutano uomini o si ottengono mezzi.

### 2. Il comandante dell'Orda (2026-12-09)

- **Ogni tappa ha un comandante dell'Orda.** Non è un'unità sul campo: è una mente che assegna compiti alle bande, per esempio bloccare il ponte, cacciare il carro con gli RPG, proteggere il deposito, aggirare da nord.
- **Reagisce a quello che vede**: sposta le riserve dove il carro sfonda, ripiega su una seconda linea se perde troppi uomini.
- **Il giocatore legge le sue intenzioni** dalle intercettazioni radio e dai movimenti.
- **Cresce con le tappe**: goffo all'inizio, astuto più avanti. Il Capo dell'Orda, nella battaglia finale, è il comandante migliore di tutti.
- **Parla da un posto radio** (2026-12-14): il comandante resta una mente, ma i suoi ordini partono da un posto radio sulla mappa. Chi lo distrugge toglie il coordinamento alle bande per quella tappa. Sa solo ciò che gli viene riferito. Vedi `design/percezione-informazione.md` §6 e §8.

### 3. Stesse regole dei nostri (2026-12-09)

- I soldati nemici sono squadre di uomini con un mestiere, e usano la stessa balistica, la stessa soppressione e lo stesso morale dei nostri.
- Le differenze vengono dalla qualità, cioè da reclute o veterani, e da alcune unità speciali che ha solo l'Orda (kamikaze, il Capo).
- **Eccezione, l'informazione** (2026-12-14): il giocatore è in svantaggio numerico e la sua forza è l'asimmetria d'informazione. I nostri vedono subito ciò che hanno nel cono, e il giocatore vede tutto ciò che vedono il carro, i soldati e i mezzi. Solo i predoni notano per gradi (contatore d'avvistamento) e devono riferire al comandante per radio, a voce o con una staffetta. Vedi `design/percezione-informazione.md` §3 e §6.

### 4. Nebbia di guerra (2026-12-09)

- Un nemico si vede solo quando qualcuno dei nostri lo avvista: il carro, una squadra, un mezzo.
- Chi è stato visto e poi sparisce resta segnato nella sua ultima posizione nota.
- Esploratori, binocoli, visori termici, jeep e intercettazioni radio servono a squarciare la nebbia.

### 5. La reputazione con le fazioni (2026-12-10)

- **Ogni fazione ha una reputazione con il giocatore che vale per tutta la corsa.**
- Quello che si fa a una fazione cambia le tappe successive: ostilità, prezzi, offerte di uomini e mezzi, accordi per rallentare l'Orda.
- Sulla carta del viaggio si vede quali fazioni controllano quali tappe, quindi la reputazione pesa anche sulla scelta della strada.

### 6. Le fazioni: prime idee del direttore (2026-12-10)

- **L'Esercito del giocatore.** Per ora senza nome: militarizzato, professionale, efficiente. Nei suoi viaggi il giocatore può incontrare piccolissime unità dell'Esercito. Possono unirsi a lui, oppure attaccarlo se lo credono un disertore.
- **L'Orda.** Una massa gigantesca di "punk" del Wasteland, il cui cuore però è fatto di soldati abili e ben organizzati.
- **Il filo conduttore.** Esercito e Orda sembrano opposti, ma giocando ci si accorge che sono praticamente la stessa cosa. L'Esercito si crede e si presenta come la forza del bene, ma è a tutti gli effetti una forza coloniale, dominante e spietata.
- **Popoli Liberi.** Una rete semi-anarchica di sopravvissuti al Disastro, di seconda e terza generazione, che cerca di sopravvivere e ricostruire frammenti di civiltà nelle terre martoriate dalla guerra nucleare. Stanziali, con poca tecnologia; la loro forza sono le persone e la solidarietà. Disprezzano i Mercanti.
- **Mercanti del Wasteland.** Anarco-capitalisti fino al midollo, sempre in viaggio sui loro convogli corazzati. Hanno un prezzo per tutto e difendono con forza quello che possiedono. Sono guidati dal Board of Stakeholders, un'oligarchia decentrata che accumula capitale quasi fine a sé stesso. Disprezzano i Popoli Liberi: per loro il mondo si ricostruisce per gentile concessione di pochi individui straordinari, gli Stakeholder, non per la "marmaglia" che crede nel bene comune.
- **Ratti del Deserto.** Discendono da unità di ricerca ad alta tecnologia dell'Esercito e da scienziati vissuti prima del Disastro. Credono che la tecnologia possa salvare il mondo, e che il potere spetti a chi sa come funziona il mondo: non agli oligarchi, non al popolo bue, non ai culti fanatici. Vivono in piccole enclavi difesissime, con tecnologie quasi miracolose. Odiano il Culto della Ruggine.
- **Culto della Ruggine.** Il culto più diffuso del Wasteland. Crede che il mondo si salvi con la scomparsa della tecnologia e il ritorno allo stato di natura, in un transumanesimo per cui è l'uomo che deve adattarsi al pianeta, non il contrario. Potrebbe aver sviluppato poteri psionici e abilità sovrumane. Odia i Ratti del Deserto.
- **Disertori.** Soldati dell'Esercito o dell'Orda che hanno abbandonato la lotta. Sono i più imprevedibili: possono unirsi alle squadre del giocatore per ricongiungersi all'Esercito, cercare una vita nuova in un'altra fazione, oppure attaccare il giocatore a vista. Disprezzati da tutti, cacciati dall'Esercito e dall'Orda.

### 7. Ogni fazione ha un'offerta propria (2026-12-10)

- Ogni fazione offre cose che le altre non danno. La reputazione diventa così una scelta di build: per avere il railgun servono i Ratti, e allora il Culto ti odierà.
- Proposta di partenza, da rifinire con gli elenchi:

| Fazione | Offerta |
|---|---|
| Esercito | rinforzi veterani, rifornimenti, mezzi militari (cacciacarri, semicingolato) |
| Popoli Liberi | uomini da reclutare, cure, riparo, informazioni sulle tappe |
| Mercanti | tutto, ma a caro prezzo: Colpi, armi, mezzi, riparazioni; convogli-negozio |
| Ratti del Deserto | armi a energia (railgun, laser, EMP), scafi rari |
| Culto della Ruggine | poteri psionici e abilità sovrumane per i soldati, armi senza tecnologia |
| Disertori | veterani dell'Esercito o dell'Orda, con il mestiere già formato |

## Da decidere (più avanti)

- Le unità speciali dell'Orda, e come l'Orda cresce di tappa in tappa (numero, qualità, mezzi, abilità del comandante).
- Le fazioni: quante, con quale carattere, cosa offrono.
- Il Capo dell'Orda e la battaglia finale.
- Le ondate allo scadere del timer: composizione e ritmo.
