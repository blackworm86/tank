# Città: la mappa e i sistemi che la rendono giocabile

**Stato:** scritto il 2026-12-13 su indicazione del direttore («Salva le regole e procedi»); il passo 1 è costruito
come prototipo, come per montagna, deserto e campagna (vedi «Stato del prototipo» in fondo).

Il direttore, 2026-12-12: *«la città un intrico di strade e palazzi semidistrutti in cui combattere un urban
warfare»*. Il gioco sa già far presidiare e assaltare un edificio (`src/systems/garrison.rs`: guarnigione, flashbang,
tiro dalle finestre, i predoni che prendono un palazzo vicino al bersaglio) e lo fa crollare a pezzi; manca la mappa
che metta questi sistemi al centro.

## U0. Principi

1. **Ogni palazzo è una stanza in verticale.** Il combattimento va di palazzo in palazzo: si prende un palazzo, si
   guarda la strada dai piani alti, si attraversa la strada, si prende il palazzo dopo.
2. **La strada è il corridoio del carro e la sua trappola.** Il carro domina la strada ma non vede dentro i palazzi:
   dai piani alti e dalle finestre i lanciarazzi lo colpiscono. La fanteria deve ripulire i palazzi sulla strada
   prima che il carro avanzi; il carro le apre la strada con l'HE contro le finestre e i muri.
3. **Dentro gli isolati, la via della fanteria.** Ogni isolato è chiuso da palazzi attorno a un cortile; ci si entra a
   piedi dagli androni (varchi di 3 m fra due palazzi), il carro no. Di cortile in cortile si attraversa il quartiere
   al coperto.
4. **Le macerie chiudono e coprono.** Barricate e palazzi crollati chiudono tratti di strada al carro (la fanteria le
   scavalca dove sono basse) e fanno da riparo. Resta sempre una via per il carro.
5. **Opere geometriche, anche in rovina.** Strade dritte su una griglia, isolati rettangolari; le rovine restano
   geometria rotta. Al massimo 5 piani (la regola del direttore). Poco verde: gli alberi dei viali e una piazza.

## U1. Impianti

| Impianto | Forma | La sfida |
|---|---|---|
| **Quartiere in rovina** | quadrata; una griglia di 4 × 4 isolati a corte di 50-60 m, strade di 10 m, un viale con mezzeria dalla partenza all'uscita, una piazza, barricate e palazzi crollati, il caposaldo dei predoni in un isolato in fondo | di palazzo in palazzo; la strada sotto i piani alti; di cortile in cortile dagli androni |
| **Fabbrica e ferrovia** | quadrata; capannoni, ciminiere, uno scalo con binari e vagoni, depositi | grandi spazi coperti; i vagoni come riparo; la ciminiera come posto del cecchino |
| **Lungofiume** | allungata; un canale fra banchine murate, due ponti (uno crollato), palazzi sulle rive | attraversare sotto il tiro dai palazzi dell'altra riva |
| **Periferia** | quadrata; villette con giardini, un centro commerciale, parcheggi con rottami | case basse e sparse, il parcheggio aperto, il centro commerciale come fortezza |

## U2. Il vocabolario dei lotti

| Lotto | Ripari | Pericoli | Chi passa |
|---|---|---|---|
| **Isolato a corte** | i palazzi (2-5 piani), il cortile | i piani alti sulla strada | la fanteria dagli androni; il carro no |
| **Piazza** | la fontana, il chiosco, i rottami | aperta da quattro lati | tutti |
| **Palazzo crollato** | il cumulo di macerie | | la fanteria lo scala, il carro no |
| **Barricata** | auto, sacchi, macerie alte 1,5-2 m | sorvegliata da un palazzo | la fanteria dove è bassa; il carro no |
| **Strada** | i rottami, i marciapiedi | i piani alti, le finestre | tutti |
| **Caposaldo** | un isolato fortificato: sacchi alle finestre, il cortile chiuso | | tutti dal suo portone |

## U3. I modi di attraversare la mappa

- **La strada**: veloce, per il carro, sotto i piani alti dei due lati.
- **Di cortile in cortile**: dagli androni, per la fanteria, al coperto ma lenta (e i cortili si difendono).
- **La breccia**: il carro (HE) o il genio (carica) apre un muro di un palazzo dove il nemico non se lo aspetta.
- Dall'ingresso all'obiettivo ci sono sempre almeno due vie per il carro, anche con una barricata in più.

## U4. Misure (la tappa viene rifatta se non le passa)

| Misura | Soglia |
|---|---|
| Il carro arriva all'uscita | sì |
| La fanteria arriva al caposaldo | sì |
| Ogni isolato a corte ha almeno un androne | sì |
| Nessun tratto allo scoperto lungo il cammino a piedi | oltre 40 m |
| Nessun palazzo oltre 5 piani | sì |

## S. I sistemi da adeguare insieme alla mappa

| Sistema | Oggi | Cosa serve |
|---|---|---|
| **U-S1. Palazzi presidiati** | i predoni addestrati prendono un palazzo libero vicino al bersaglio durante lo scontro | squadre di predoni già dentro i palazzi sul viale e sulla piazza all'inizio della tappa |
| **U-S2. Lanciarazzi dai piani alti** | il lanciarazzi dentro un palazzo cerca una finestra da cui il razzo esce | già pronto |
| **U-S3. Macerie dei crolli** | i palazzi crollano a pezzi | verificare che le macerie di un crollo chiudano la strada al carro come una barricata |
| **U-S4. Androni** | le case hanno porte; i cortili non esistono | varchi fra i palazzi di un isolato, verso il cortile |

## Ordine di costruzione proposto

1. **Quartiere in rovina**, con le misure U4, gli androni (U-S4) e i palazzi presidiati (U-S1).
2. **Lungofiume**.
3. **Fabbrica e ferrovia**.
4. **Periferia**.

## Stato del prototipo

**Passo 1, «Quartiere in rovina» (2026-12-13):** `src/world/urban.rs`, valori in `[citta]` di
`config/modules.toml`; aspetto «città in rovina» (un quarto dei semi), nel menu «Sviluppo: mappe (M)».

- 4 × 4 isolati fra strade larghe 10 m, con un viale dall'ingresso all'uscita; palazzi da 2 a 5 piani
  attorno a cortili chiusi, circa uno su tre in rovina e uno su dieci crollato in un cumulo di macerie.
- Ogni isolato ha 2 androni da 3 m verso il cortile: la fanteria entra nel cortile, il carro no.
- Una piazza in un isolato di mezzo lungo il viale; il caposaldo dei predoni in fondo al viale.
- Barricate (macerie, carcassa, sacchi) su circa un tratto di strada su tre, solo dove resta un'altra via:
  alte 1,75 m per il carro, con un capo basso da 0,75 m che la fanteria scavalca.
- U-S1: fino a 3 squadre di predoni in agguato **dentro** i palazzi sul viale e sulla piazza, entrate
  all'inizio della tappa (`garrison::house_ambushes`).
- Controlli: su 40 tappe di città nessuna rifatta; tratto più lungo allo scoperto a piedi 36 m.
- Da fare: U-S3 (macerie di un crollo che chiudono la strada) non verificato; impianti 2-4.
