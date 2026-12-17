# Banco di prova · fotografia del 17 dicembre 2026

Passo 1 di `production/piano-ia-bilanciamento.md`. È il gioco di oggi, con i valori di oggi, prima di qualsiasi
taratura.

- **Comando:** `rustline --banco <cartella>`.
- **Cosa gioca:** gli scontri di `config/banco.toml`, ciascuno 200 volte con semi diversi, senza finestra.
- **Tempi:** 187.800 partite in circa 80 s.
- **Ripetibilità:** stessi valori e stesso seme danno le stesse tabelle.
- **File:** `duelli.md` (un uomo contro un uomo), `scontri.md` (squadre, bande, carro), `banco.csv` (tutto, per il
  foglio di calcolo).

## Cosa il banco gioca e cosa no

**Gioca:**
- il combattimento vero del gioco: tiro, ripari, soppressione, morale, ritirata;
- l'IA delle bande: vista, contatore, dottrina;
- i mestieri dell'Orda: razzi, mortai, cariche, fiamme, cani;
- la coassiale del carro, con la torretta che gira alla sua velocità.

**Non gioca ancora:**
- i mestieri dei nostri: cure, sacchi, nido, granate, razzo dell'anticarro;
- la ricerca del riparo dei nostri: stanno dove li mette lo scenario;
- i mezzi e il cannone;
- terreni diversi dal campo piatto.

Misura le unità e l'Orda, non la bravura di chi gioca.

## Le sei cose che dice

**1. Un difetto del gioco falsa tutti gli scontri al riparo.**
- **Il difetto:** il tiro mira sempre a 1,7 m dai piedi del bersaglio, ma un uomo accucciato è alto 1,17 m, e ogni
  colpo ben mirato gli passa sopra la testa.
- **Chi lo subisce:** chi sta fermo dietro un riparo, o è inchiodato, praticamente non si colpisce col fucile.
- **Gli effetti:**
  - le squadre al riparo leggero non perdono mai un uomo, contro qualsiasi numero di fucilieri;
  - i duelli al riparo pesante non finiscono mai;
  - il mitragliere predone inchioda ma non uccide;
  - due gruppi al riparo pesante si sparano per 90 s senza esito.
- **Rimedio:** mirare al petto del bersaglio come sta (in piedi o accucciato). È la prima correzione del passo 3.
- **Prova:** `tests/bench.rs` ha già la prova che oggi fallisce (ignorata finché non è corretta).

**2. Quanto vale un nostro fuciliere, in predoni (allo scoperto, 15 m).**

| Grado | Oggi | Obiettivo deciso |
|---|---|---|
| Recluta | meno di 1 (vince il 37% contro uno) | 1 |
| Base | 1,6 | 2,0 |
| Esperto | 1,8 | 2,4 |
| Veterano | 2,3 | 2,9 |
| Élite | 2,4 | 3,5 |

I gradi alti crescono poco: da Veterano a Élite non cambia quasi nulla.

**3. La coassiale rompe qualsiasi banda di fucilieri in un secondo.**
- Abbatte due uomini; la banda, inchiodata, ripiega. Il risultato non cambia con 6 o con 20 predoni.
- Conferma la scelta di ridurla a un terzo.

**4. Un solo razziere distrugge il carro fermo.**
- Contro il carro fermo, con la coassiale spenta:
  - un razziere lo distrugge in 26 s;
  - due in 14 s;
  - tre in 7 s.

**5. I ruoli di oggi.**

Le percentuali sono le vittorie del nostro, a grado Base, allo scoperto.

- **Mitragliere nostro:** vince quasi tutto. 100% contro predoni e cecchini, 70-98% contro i cani; perde solo col
  lanciafiamme a 10 m e col kamikaze.
- **Cecchino nostro:** vince il 99% anche a 10 m, dove dovrebbe soffrire. Un colpo da 93 abbatte un predone.
- **Medico, geniere, operatore radio:** sono fucilieri più deboli; il medico non arriva a 20 m.
- **Lanciafiamme e cane:** battono chiunque si lasci avvicinare, tranne mitragliere e cecchino.
- **Kamikaze:**
  - porta con sé chiunque, tranne mitragliere e cecchino che lo fermano prima;
  - al riparo pesante la metà dei mitraglieri non lo ferma.
- **Straccione:** perde sempre. È l'Orda «del numero» come la vogliamo.

**6. Squadra di 4 fucilieri Base al riparo leggero contro una banda regolare.**
- La banda regolare di qualità 3 ha mitragliere e razzieri.
- La squadra regge fino a circa 7 predoni; l'obiettivo deciso è 8.
- Il numero vale poco finché c'è il difetto del punto 1: oggi i caduti vengono quasi solo dai razzi.

## Cosa viene dopo

| Passo | Cosa | Modello · impegno |
|---|---|---|
| 2 | `design/bilanciamento.md`: ogni obiettivo del piano diventa una riga che il banco segna verde o rossa | Fable 5.2 · alto |
| 3 | Fanteria: correggere il difetto del punto 1 (tocca `combat.rs`, dopo la «balistica»), poi armi, vita, mira e gradi fino agli obiettivi | Sonnet 5.5 · alto |
