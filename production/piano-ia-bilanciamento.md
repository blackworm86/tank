# Piano: IA dell'Orda, progressione e bilanciamento misurato

17 dicembre 2026 · bozza per il direttore · parte da `production/qa/revisione-giocabilita-2026-12-17.md` e da
`design/regolamento.md`.

Richiesta del direttore: un'IA dell'Orda funzionante e integrata, intelligente ma battibile; nemici (uomini e mezzi)
meno capaci dei nostri, forti nel numero; un piccolo esercito di specialisti in cui perdere un uomo o una squadra fa
male ma non chiude la partita; progressione che soddisfa per i nostri e resta una sfida per l'Orda; statistiche
misurate; ogni tipo di unità con forze, debolezze e combinazioni. Tutto sulla mappa attuale.

## Da dove si parte

- **L'IA c'è già quasi tutta**: stati delle bande, vista e udito, rapporti, comandante, dottrina «trova, inchioda,
  aggira, finisci», morale e ritirata, mezzi. Ha circa 150 prove automatiche, ma ognuna guarda un pezzo. Nessuna
  prova dice se uno scontro intero va come deve.
- **I numeri sono quelli del prototipo JS**, mai tarati. Oggi una recluta vale meno di un predone, la coassiale vale
  quasi sette squadre, tre razzi distruggono APC e Leggero, il Pesante di fronte è quasi immune, i nostri diventano
  Elite a metà corsa, l'Orda cresce gonfiando i punti vita.
- **Buchi noti dell'IA**: le ondate entrano anche a 18 m dal carro e crescono senza tetto; il comandante al livello 1
  è quasi fermo; i bonus di grado dei nemici non sono applicati; regole vecchie del JS convivono con il comandante;
  i mezzi dell'Orda attraversano gli alberi; i nostri non vanno mai in rotta.
- **Il banco si può fare sul gioco vero**: combattimento e IA passano da una funzione sola, senza finestra e con dadi
  a seme fisso. Lo stesso seme dà sempre lo stesso scontro.

## Come misuro

Un comando nuovo, `rustline --banco`, gioca scontri ripetuti senza finestra e scrive tabelle in
`production/qa/banco/` (Markdown e CSV). Tre famiglie:

1. **Duelli**: ogni tipo contro ogni tipo, a tre distanze e tre ripari (scoperto, leggero, pesante).
2. **Scontri**: una nostra squadra, con o senza carro, contro una banda che attacca o difende, su tre terreni fissi.
3. **Mezzi**: mezzo contro mezzo, razzi e cannoni contro ogni scafo, da fronte, fianco e retro.

Ogni casella è giocata **200 volte** con semi diversi: l'errore è di circa 7 punti percentuali, quindi differenze
sotto i 10 punti non contano. Ogni tabella riporta: chi vince, in quanto tempo, quanti cadono per parte, e se lo
scontro si è bloccato. La prima corsa è la fotografia di oggi; ogni modifica ai valori rifà le tabelle e le confronta.

Limite da sapere: nel banco i nostri eseguono un ordine fisso (tieni, avanza, assalta) con la loro IA. Misura le unità
e l'Orda, non la bravura di chi gioca. La prova finale resta una corsa giocata da te.

## I numeri che propongo (di partenza: il banco li corregge)

L'unità di misura è il **predone fuciliere comune = 1**.

### Uomini

| Misura | Oggi | Obiettivo |
|---|---|---|
| Recluta contro un predone, duello a 15 m allo scoperto | perde (3,5 contro 4,7 danni al secondo) | 50% di vittorie: una recluta vale un predone |
| Fuciliere Base contro **due** predoni, stesso duello | perde quasi sempre | 50%: un Base vale 2 predoni (deciso dal direttore) |
| Fuciliere Base contro un predone | circa pari | 85-90% |
| Valore di un nostro uomo: Base / Esperto / Veterano / Elite | — | 2,0 / 2,4 / 2,9 / 3,5 predoni |
| Banda che pareggia una squadra di 4 fucilieri al riparo leggero | circa 4 predoni | 8 (Base), 12 (Veterani), 14 (Elite) |
| Scontro tra forze pari allo scoperto | — | finisce in 15-25 s |
| Scontro tra forze pari, tutti al riparo pesante | oltre un minuto senza esito | 40-60 s; mai oltre 90 s; bloccati meno del 5% |

### Mezzi

| Misura | Oggi | Obiettivo |
|---|---|---|
| Razzi dell'Orda per distruggere di fronte APC / Leggero / Pesante | 3 / 3 / 58 | 5 / 6 / 12 |
| Gli stessi da dietro | — | 2 / 3 / 5 |
| Carro rottame contro il nostro Leggero, duello di fronte a 40 m | — | vinciamo il 70%; contro due rottami il 30% |
| Carro del Capo con l'arma di partenza | di fronte impossibile | battibile: 50-60% con il carro atteso al settore 8, in 4-6 minuti |
| Coassiale, danni al secondo continuati | 98 (186 a raffica), 46 m | 30-35, 30 m (deciso dal direttore) |
| Carro solo contro 6 predoni con un lanciarazzi, a 30 m | vince quasi sempre | 40% o meno |
| Lo stesso con una squadra a fargli schermo | — | 75% o più |

### Ruoli: forze, debolezze, combinazioni

Regola misurata: a pari costo ogni tipo ha **almeno un avversario che batte nel 65% dei casi e almeno uno da cui perde
nel 65%**; nessun tipo supera il 60% di media su tutti. Ogni combinazione deve dare **almeno 20 punti** in più dello
stesso valore speso senza combinazione.

| Nostri | Forte contro | Debole contro |
|---|---|---|
| Recluta | niente; costa poco e impara in fretta (+50% esperienza) | tutto |
| Fuciliere | fanti a 10-22 m, edifici | mitragliere allo scoperto, mezzi |
| Esploratore | vede per primo (54 m), sente la radio nemica | lo scontro a fuoco, i cani |
| Mitragliere | cariche: marmaglia, cani, kamikaze; inchioda | cecchino, mortaio; 4 s per piazzarsi |
| Cecchino | specialisti lontani: lanciarazzi, mitragliere, mortaista | chi gli arriva addosso: cani, moto, marmaglia |
| Medico | tiene in piedi la squadra | quasi disarmato |
| Geniere | ripari, muri, riparazioni al carro | corto raggio |
| Anticarro | mezzi, meglio di fianco | fanti; 8 s tra un razzo e l'altro |
| Carro | edifici, mezzi, ripari | razzi e kamikaze di fianco, se non ha fanti intorno |

| Orda | Forte contro | Debole contro |
|---|---|---|
| Predone fuciliere | il numero | uno contro uno |
| Marmaglia | bersagli inchiodati | mitragliere, coassiale |
| Mitragliere | fanti nel suo arco di 40° | aggiramento, cecchino |
| Lanciarazzi | il carro | cecchino, fanti vicini |
| Cecchino | i nostri specialisti | esploratore che lo trova, cannone |
| Mortaista | squadre ferme, nidi | chi si muove, esploratore |
| Lanciafiamme | edifici e ripari a 6 m | lo scoperto |
| Kamikaze | carro, uomini ammassati | mitragliere, coassiale |
| Cane | esploratori e cecchini isolati | fucili in gruppo |
| Moto, buggy, tecnica | fanti allo scoperto | mitragliere, coassiale, cannoncino |
| Camion | porta sei uomini | va distrutto prima che scarichi |
| Carro rottame | scafi leggeri di fronte | cannone, anticarro di fianco |
| Semovente | chi sta fermo, da 60 m | chi lo trova e lo raggiunge |

Combinazioni da far valere (e misurare): esploratore + cecchino (uno vede, l'altro tira oltre la propria vista);
mitragliere + fucilieri (inchioda, poi assalta); geniere + mitragliere (nido in metà tempo); carro + anticarro (il
carro tiene il fronte, il razzo arriva di fianco); carro + squadra (schermo contro i razzi, scafo come riparo). Per
l'Orda: mitragliere + marmaglia, camion + lanciafiamme, mortaio + cecchino, lanciarazzi + carro rottame.

### Progressione dei nostri

| Misura | Oggi | Obiettivo |
|---|---|---|
| Gradi di chi sopravvive e combatte | Elite al settore 4-5 | resta così (deciso dal direttore): Esperto al 2, Veterano al 3, Elite al 4-5, anche con il doppio dei predoni |
| Quanto vale un grado | bonus a mira, vita, cadenza | circa +15% misurato, più un'abilità del mestiere per livello (da `soldati.md`) |
| Perdere una squadra di 4 a metà corsa | — | la vittoria del settore dopo cala di 10-15 punti |
| Perdere tutte le squadre | — | col solo carro resta almeno il 25%; in tre o quattro settori si torna entro 10 punti (i caduti sono persi per sempre: si riparte dalle reclute) |

### Crescita dell'Orda

Per numero e composizione, non per punti vita (oggi i fanti passano a ×1,25 e ×1,5). Ogni settore ha un **bilancio di
forza** in predoni: da circa 1,2 volte il valore atteso del nostro esercito al settore 1 a 1,8 volte al settore 8,
sparso su campi, pattuglie e ondate, così che il singolo contatto sia vincibile e l'insieme no, se si sbaglia. In più:
qualità delle bande, livello del comandante, mezzi. Obiettivo misurato: probabilità di passare il settore dal 75%
(primo) al 55% (ottavo) con l'esercito atteso.

### IA: intelligente ma battibile

Ogni voce è uno scenario del banco, su 100 semi.

| Comportamento | Soglia |
|---|---|
| Banda colpita allo scoperto cerca riparo entro 3 s | 90% |
| Banda di qualità 3 o più tenta l'aggiramento entro 40 s; qualità 1-2 inchioda e carica | 70% |
| Ripiega a perdite del 60% o morale sotto 30, poi si riorganizza | 95% |
| Carro avvistato: il comandante manda una banda con lanciarazzi entro due pensieri | 80% |
| Banda in ingaggio ferma, senza sparare né muoversi, per più di 20 s | meno del 3% |
| Ondata che entra a meno di 60 m dal carro o da una squadra | mai |
| L'Orda sa solo ciò che ha visto o sentito (prova `knowledge` già esistente) | sempre |

Battibile vuol dire che sbaglia in modi che puoi sfruttare, e che già esistono in parte: ucciso il capo la banda
esita (12 s a qualità 1, 3 s a qualità 5); ucciso il radiofonista non riferisce; distrutto il posto radio il
comandante tace. Aggiungo tempi di reazione e mira per qualità (da 0,30 a 0,45; i nostri Base 0,50).

## I passi

| # | Passo | Cosa esce | Come si prova | Modello · impegno |
|---|---|---|---|---|
| 1 | **Banco di prova** | `rustline --banco`, le tre famiglie, la fotografia di oggi | stesso seme, stessa tabella; le tabelle in `production/qa/banco/` | Fable 5.2 · alto |
| 2 | **Contratto dei numeri** | `design/bilanciamento.md` con gli obiettivi qui sopra corretti dalle tue risposte; il banco segna ogni obiettivo verde o rosso | tabella degli obiettivi | Fable 5.2 · alto |
| 3 | **Fanteria** | armi, vita e mira dei nostri e dell'Orda; via i punti vita gonfiati | obiettivi «Uomini» e «Ruoli» verdi | Sonnet 5.5 · alto |
| 4 | **Mezzi e carro** | scafi, razzo, coassiale, carro rottame, Capo | obiettivi «Mezzi» verdi | Sonnet 5.5 · alto |
| 5 | **IA** | ondate (distanza, tetto), comandante ai primi livelli, regole vecchie tolte, mezzi con le bande, niente stalli, errori per qualità | obiettivi «IA» verdi; una prova automatica per comportamento | Fable 5.2 · alto |
| 6 | **Progressione dei nostri** | curva dei gradi, abilità di livello 2 e 3 dei mestieri (prima quelle che fanno combinazione), rimpiazzi | obiettivi «Progressione» verdi | Opus 5.5 · alto |
| 7 | **Crescita dell'Orda** | bilancio di forza per settore, composizioni, ondate | curva 75% → 55% | Fable 5.2 · alto |
| 8 | **Prova integrata** | una corsa intera automatica sulla mappa attuale, regolamento aggiornato, poi la giochi tu | corsa senza errori; il tuo giudizio | Sonnet 5.5 · medio |

Ogni passo: prove automatiche verdi, tabelle prima e dopo, un commit, pubblicazione su `tank main`.

## Stato

- **Passo 1 fatto (17 dicembre):** `rustline --banco`, prima fotografia in `production/qa/banco/00-oggi/` (leggere
  `lettura.md`).
- **Cosa ha trovato:** un difetto del gioco che falsa ogni scontro al riparo. Il tiro mira a 1,7 m e passa sopra chi
  è accucciato. È la prima correzione del passo 3.
- **Passo 2 fatto (17 dicembre, e6c353dc):** il contratto `design/bilanciamento.md`, 31 obiettivi segnati dal
  banco. Corretti il tiro sopra gli accucciati e una banda che ripiegava per sempre.
- **Passo 3 fatto (17 dicembre):** fanti tarati, 30 verdi su 31 (`production/qa/banco/02-fanti/`). Nuove regole:
  ferite ±25%, cannocchiale che mira peggio sotto 40 m, niente razzi su un uomo sotto 12 m, fiamma lanciata sopra
  il riparo. I mestieri dei nostri (cure, sacchi, nido, granate) restano da misurare: il banco non li gioca ancora.
- **Passo 4 in parte (17 dicembre):** coassiale a un terzo (D-3), razzi per distruggere APC / Leggero / Pesante
  5 / 6 / 12 di fronte e 2 / 3 / 5 da dietro, misurati dal banco (36 verdi su 37, `03-mezzi`). Resta rosso C1: il
  carro da solo respinge ancora una banda con lanciarazzi, e va deciso se deve temerla. Da finire: carro rottame,
  Capo e anticarro, che chiedono al banco i mezzi dell'Orda e il cannone.
- **C1 deciso dal direttore (17 dicembre): il carro da solo deve temere una banda con lanciarazzi.** Fatto con le
  ondate di cacciatori: 60% di razzieri e più tenaci. Il carro solo perde metà scafo contro 6, muore quasi una volta
  su tre contro 8; con una squadra vince sempre. Banco 38 su 38 (`04-cacciatori`).
- **D-2 applicato (17 dicembre):** vita dei predoni uguale a ogni livello, più uomini al suo posto (tende 9 / 13 / 17
  invece di 9 / 11 / 14; ondate ×1,22 al livello 3). Il resto del passo 7, il bilancio di forza per settore, chiede
  la corsa simulata.
- **Passo 5 fatto (18 dicembre):** il banco guarda le bande (riparo, aggiramento, carica, stalli) su un campo con
  ripari sparsi. Tre regole nuove: chi è colpito allo scoperto corre al riparo subito (98% entro 3 s, era 62%); una
  banda che per 15 s non spara e non è colpita va a cercare il nemico (stalli da 10-15% a 0); un'ondata non entra a
  meno di 60 m da noi. Mira del predone 0,36 → 0,37. Banco 45 su 45 (`05-ia`). Restano del passo 5 i mezzi con le
  bande e i tempi di reazione per qualità, che chiedono i mezzi nel banco.
- **Passo 4 finito (18 dicembre):** il banco gioca il duello di carri fermo e conta i razzi dell'anticarro. Carro
  rottame più duro (2100 punti vita) e col cannone che mira peggio ma colpisce forte lo scafo: il Leggero ne batte uno
  l'85% delle volte, due insieme il 24%. Il razzo dell'anticarro era uno scoppio qualunque (190 razzi per un carro
  rottame): ora è una carica cava da 90 mm, 6 razzi di fianco. Il Capo si batte da dietro o col carro migliorato
  (passi 6-8). Banco 53 su 53 (`06-carri`).
- **Passi 6-8, la corsa simulata (18 dicembre):** il banco gioca 100 corse di 8 settori con le tende, le imboscate
  e le ondate della campagna. I gradi venivano troppo presto (Élite al settore 3): soglie 15 / 40 / 80 → 25 / 55 /
  110, ora Esperto al 2, Veterano al 3, Élite al 4 (D-5). Rimessa una regola del JS persa nel porting: una tenda
  caduta lascia una cassa di colpi. Banco 57 su 57 (`07-corsa`). La curva dei settori e il peso di una squadra
  persa dipendono da come si gioca: la corsa simulata dice che i settori 1-6 sono facili e l'ultima difesa è un muro,
  e lo lascia alla prova del direttore (`design/bilanciamento.md`, «La corsa simulata»).
- **Curva dei settori tarata sul modello (18 dicembre, deciso dal direttore: «tara prima»):** le pattuglie sono
  entrate nella corsa simulata. Ondate di cacciatori più grosse (8 uomini la prima, erano 5) che salgono di livello
  più tardi (settori 4 e 7); ultima difesa di 5 ondate e 45 uomini (erano 6 e 78). Il giocatore medio passa i
  settori 1-7 al 96, 97, 91, 74, 71, 58, 56%, e l'ultima difesa si vince il 62% delle volte col cannone usato bene
  (era l'11%). Banco 62 su 62 (`08-curva`). I primi tre settori restano sopra il 75% del contratto. Ora tocca alla
  prova del direttore.
- **Primi settori più duri (18 dicembre, deciso dal direttore):** prima ondata di 11 cacciatori (erano 8) che
  cresce a 13 lungo la corsa senza salire di livello; il 60% di razzi vale anche per la marmaglia; tolto il salto di
  qualità dal settore 7; ultima difesa di 55 uomini (erano 45). Il giocatore medio passa i settori 1-5 all'85, 83,
  82, 71, 62%; col cannone usato bene i settori 6-8 al 77, 56, 71%; corse finite 25% (erano 20%). Banco 63 su 63
  (`09-primi-settori`). Scoperta: nel modello chi salta tutte le tende finisce l'88% delle corse, cioè la difficoltà
  dal settore 4 sta negli assalti alle tende, che sono facoltativi (`design/bilanciamento.md`, «La scoperta di
  questa taratura»). Ora tocca alla prova del direttore.

## Fuori da questo piano

Mappe a moduli in campagna, fazioni, sonoro, guida, interfaccia, economia del carro (armi e sistemi). L'economia entra
solo per ciò che tocca i soldati: costo dei rimpiazzi e premio per i nemici abbattuti.

## Domande per il direttore, una alla volta

1. Quanti predoni comuni deve valere un nostro fuciliere di grado Base? **Deciso il 17 dicembre: 2 predoni.**
   Conseguenze: all'Orda serve il doppio degli uomini in ogni scontro, quindi i settori avanzati mettono in campo
   60-90 predoni (da tenere d'occhio per la fluidità); il salto da recluta a Base raddoppia il valore dell'uomo, e
   perdere un soldato addestrato pesa di più.
2. L'Orda cresce solo per numero e composizione, o anche nei punti vita? **Deciso il 17 dicembre: solo numero.**
   Un predone ha gli stessi punti vita dal primo all'ultimo settore; via i moltiplicatori ×1,25 e ×1,5 dei fanti e
   quello dei mezzi. Crescono il numero, i tipi, la qualità delle bande e il livello del comandante.
3. La coassiale scende a circa un terzo, o resta com'è? **Deciso il 17 dicembre: un terzo.** 30-35 danni al
   secondo continuati e 30 m di gittata, poco più di un nostro mitragliere. Contro la fanteria servono le squadre.
4. I caduti sono persi per sempre, o una parte torna ferita dopo una tappa? **Deciso il 17 dicembre: persi per
   sempre.** L'unica protezione resta il medico sul campo. Il recupero dopo una squadra persa passa dalle reclute
   (+50% esperienza) e dai veterani trovati per strada.
5. Elite a fine corsa o a metà? **Deciso il 17 dicembre: a metà corsa**, come oggi (settore 4-5). Attenzione: con
   il doppio dei predoni in campo le uccisioni raddoppiano, quindi i punti esperienza vanno ritarati perché l'Elite
   resti al settore 4-5 e non arrivi al 2-3.
