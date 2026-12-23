# Art Bible: Rustline Commander

> **Status**: Draft
> **Owned By**: art-director
> **Last Updated**: 2026-12-04
> **Art Director Sign-Off (AD-ART-BIBLE)**: [Not yet reviewed]

`/art-bible` writes these nine sections in this order and replaces each
section's `[To be designed]` line as that section is approved. A section still
holding its placeholder is incomplete; a later run fills only those.

## 1. Visual Identity Statement

> **Ferro vecchio che tiene duro in un mondo che crolla: tutto è usurato, ma ciò che conta si legge dall'alto.**

Approvata dal direttore il 2026-12-04.

- **P1 · Leggibile a 55° prima che bello**
  - Serve le piccole squadre disperate e il guinzaglio radio.
  - Il mondo resta in toni caldi e spenti: ocra, ruggine, pesca polveroso.
  - I colori saturi sono solo per i segnali:
    - il verde nostro;
    - il rosso e il giallo dell'Orda;
    - il ciano dell'interfaccia;
    - l'arancio del fuoco.
  - Riferimenti: Into the Breach (chiarezza dei segnali), Company of Heroes (sagome viste dall'alto).
  - **Test:** se un dettaglio o un colore è in dubbio, si sceglie la versione che si legge allo zoom normale, anche
    se da vicino perde ricchezza.
- **P2 · Niente è nuovo, tutto ha una storia**
  - Serve il carro arrugginito contro un mondo che si sbriciola (regole V6, S4, S6 del brief).
  - Ruggine, piastre spaiate saldate, uniformi rattoppate, intonaco che cade.
  - Il carro è vecchio come il mondo, solo più ostinato.
  - Riferimenti: Mad Max: Fury Road (il bricolage dell'Orda), Kenshi (la desolazione stanca).
  - **Test:** fra una superficie pulita e una consumata si sceglie quella consumata. L'unica cosa pulita resta il segno
    di fazione.
- **P3 · La distruzione è lo spettacolo**
  - Serve la regola che tutto è distruttibile e la torretta lenta: ogni colpo deve pesare.
  - Detriti cubici, muri che crollano, crateri che restano: il campo racconta cosa è successo.
  - Riferimento: Teardown (il danno ai voxel che resta).
  - **Test:** fra un effetto d'impatto sottile e uno visibile si sceglie quello che cambia per sempre la sagoma del
    mondo.

## 2. Mood & Atmosphere

Approvata dal direttore il 2026-12-04.

| Stato | Obiettivo | Luce | Descrittori | Energia | Elemento che porta l'umore |
|---|---|---|---|---|---|
| Azione col carro | Tensione ostinata, "teniamo ancora" | Pomeriggio tardo, sole caldo e basso, contrasto medio-alto, ombre lunghe che danno volume ai voxel | polveroso, caldo, granuloso, pesante | Alta, a impulsi | Polvere dei cingoli, detriti cubici che restano a terra |
| Pausa tattica | Calma fredda, controllo | Il mondo perde il 40% di saturazione e vira freddo; nebbia di guerra più scura; restano accesi solo i segnali | sospeso, freddo, nitido, da tavolo | Bassa, concentrata | Anello radio ciano e ordini sul mondo spento, particelle ferme a mezz'aria |
| Mappa della campagna | Viaggio lungo e incerto, peso delle scelte | Lampada su carta, giallastra, vignetta scura | cartaceo, consunto, intimo, ponderato | Bassa | Carta militare macchiata, rotta a matita, settori dell'Orda a inchiostro rosso |
| Officina da campo | Sollievo breve, cura del ferro | Lampada al tungsteno arancio nel buio blu-notte, contrasto alto e locale | raccolto, oleoso, caldo, artigiano | Medio-bassa | Scintille di saldatura, carro su cavalletti coi moduli smontati |
| Incontri | Incertezza morale, sospetto | Penombra, una sola luce laterale, toni seppia | sussurrato, ambiguo, stinto, umano | Bassa | Testo battuto a macchina, sagoma in controluce |
| Ultima difesa (settore 8) | Disperazione eroica | Tramonto rosso sangue che vira al crepuscolo, cielo di fumo, contrasto estremo | apocalittico, incandescente, assediato, finale | Massima, sostenuta | Incendi all'orizzonte, macerie ovunque |
| Vittoria | Sollievo esausto, non trionfo | Alba fredda e chiara dopo il fumo, contrasto basso | quieto, pulito, stanco, aperto | Bassa, che sale piano | Il carro fermo e fumante controsole, la polvere che si posa |
| Sconfitta | Perdita, silenzio | Grigio cenere quasi monocromo, solo braci arancio | spento, cinereo, immobile, definitivo | Nulla | Il relitto bruciato del carro, i segni di fazione anneriti |
| Titolo | Promessa ruvida, identità | Controluce pesca polveroso, sagome scure | iconico, polveroso, monumentale, solido | Media | La sagoma del carro contro il cielo, la scritta a stencil |

- **Da verificare:** il tramonto rosso dell'ultima difesa non deve coprire il rosso dell'Orda. Controllarlo sullo
  screenshot di riferimento.

## 3. Shape Language

Approvata dal direttore il 2026-12-04.

- **Sagome** (P1; regole V5 e S3 del brief)
  - Ogni ruolo si riconosce dalla massa vista a 55°, non dal dettaglio.
  - Un tratto distintivo per archetipo:
    - **MBT:** canna lunga oltre lo scafo, torretta larga.
    - **Mezzo leggero:** profilo basso, ruote scoperte.
    - **Semicingolato:** muso ruotato, coda cingolata.
    - **Mezzo dell'Orda:** spuntoni, lame e rottami che rompono il contorno.
    - **Fuciliere:** elmetto e zaino.
    - **Radiofonista:** antenna verticale.
    - **Medico:** croce sulla schiena.
    - **Cecchino:** ghillie, sagoma sfrangiata.
    - **Anticarro:** tubo in spalla.
    - **Genio:** cassetta.
  - Noi: masse squadrate e smussate, ferro pesante (P2).
  - Orda: contorni seghettati e asimmetrici, niente di uguale (S4).
- **Geometria dell'ambiente** (P2, P3)
  - **Voxel da 25 cm** per terreno, edifici e coperture: rampe oblique, pareti di roccia, cubi che si staccano. Si
    leggono come "materia che si rompe".
  - **Poligoni** per mezzi, soldati e props: spigoli smussati, piastre inclinate, sagoma continua. Si leggono come
    "cose che si muovono".
  - **Convivenza:**
    - la stessa patina e la stessa usura dei bordi;
    - la stessa luce e la stessa occlusione;
    - i poligoni gettano ombra sui voxel;
    - un relitto resta poligonale e si distrugge intero.
  - Il contrasto è voluto: il mondo è a blocchi, ciò che agisce è liscio, così ogni attore si stacca dal fondo.
- **Grammatica dell'interfaccia**
  - Rettangoli con angoli tagliati a 45° (stencil militare), linee sottili, nessun arrotondamento morbido.
  - Il tratteggio indica un raggio o un'area (anello radio, dispersione).
  - Il pieno indica uno stato.
  - Il contorno indica un'unità nascosta.
  - Forme di fazione: noi chevron o rettangolo, l'Orda rombo o triangolo appuntito.
- **Gerarchia delle forme**
  - **Eroe:** il carro del giocatore, l'unica sagoma col contorno più netto e la striscia verde più grande.
  - **Secondo piano:** le squadre.
  - **Supporto:** props e dettaglio voxel, a basso contrasto e senza silhouette spigolose che competano.

## 4. Color System

Approvata dal direttore il 2026-12-04.

**Palette primaria**

| Nome | Hex | Significato |
|---|---|---|
| Ocra polvere | #B08A5A | Il mondo, la terra stanca |
| Ruggine | #8A4A2B | Ferro vecchio, l'usura (P2) |
| Pesca cielo | #D9B89A | Aria polverosa, la distanza |
| Verde militare | #5E7A3A | Noi, ciò che tiene duro |
| Rosso Orda + giallo | #A3201C / #E3B21F | Il nemico, il predone |
| Ciano radio | #3FD0D8 | Comando, informazione |
| Arancio fuoco | #FF8A1F | Pericolo fisico, colpo, fiamma |

**Uso semantico**
- I colori saturi sono solo segnali (P1). L'ambiente non scende mai sotto il 50% di desaturazione.
- Il ciano esiste solo nell'interfaccia e nella radio diegetica, mai su un materiale.
- L'arancio è effimero (fuoco, traccianti). Le braci che restano virano al bruno.
- Unità nascoste: contorno verde per noi, rosso per il nemico.

**Temperatura per bioma**
- **Deserto:** dominante calda, ocra e ruggine, ombre bruno-violacee, cielo pesca.
- **Foresta:** verdi oliva spenti, mai saturi, per non competere col verde nostro. Ombre fredde verdastre, luce
  filtrata.
- **Ghiaccio:** dominante fredda blu-grigio, ombre blu. I segnali caldi risaltano di più. Il ciano va scurito o bordato
  per non confondersi con la neve.
- **Notte e fumo:** luminosità e saturazione scendono, la luce vira al blu-ardesia. Fuoco e segnali restano a piena
  intensità e diventano l'unica fonte di lettura.

**Palette dell'interfaccia**
- **Base:** nero-ferro #1E1D1A e carta #E8DCC2; testo stencil color carta su fondo ferro.
- **Accenti:**
  - ciano per comando e selezione;
  - ambra #E3B21F per gli avvisi;
  - rosso #C83A2A per il danno critico.
- **Regola dell'ambra** (approvata): l'ambra coincide col giallo dell'Orda. Nell'interfaccia sta sempre dentro
  un'icona di allerta, mai da sola come campitura.

**Sicurezza per daltonici**

| Coppia che fallisce | Chi | Segnale di riserva |
|---|---|---|
| Verde noi / rosso Orda | protanopia, deuteranopia | Forma: chevron contro rombo; contorno pieno contro seghettato; sagome V5/S4 |
| Rosso Orda / arancio fuoco | protanopia, deuteranopia | Il fuoco è animato e luminoso, l'Orda ha un'icona fissa; suono di fiamma |
| Ciano / verde | tritanopia | Anello ciano sempre tratteggiato e in movimento; le nostre unità mai tratteggiate |
| Ambra avviso / arancio | tutti, sotto stress | Icona triangolare più bip radio |
| Contorni nascosti verde/rosso | protanopia, deuteranopia | Icona nel contorno (chevron o rombo) più contorno a pattern per il nemico |

- **Modalità daltonici:**
  - l'Orda diventa magenta #C040C0, noi blu-verde #3A8FB0;
  - le altre fazioni, anche se ostili, tengono il proprio colore e la propria icona;
  - le forme non cambiano mai.
  - Modifica approvata il 2026-12-04 con le fazioni, sezione 5.

## 5. Character Design Direction

Approvata dal direttore il 2026-12-04.

- **Il protagonista è il carro.**
  - Il comandante non si vede fuori dal mezzo: al massimo il busto nella cupola.
  - Il carro del giocatore è la forma eroe:
    - il contorno più netto e la striscia verde più grande;
    - numero e nome di battaglia dipinti a mano sulla torretta;
    - ogni modulo montato si vede (V7).
- **Chi è chi a colpo d'occhio.** Tre livelli, in quest'ordine:
  1. **Colore** (sezione 4).
  2. **Forma:**
     - i nostri: sagome squadrate e ordinate, elmetti tondi, zaini quadrati;
     - l'Orda: sagome rotte e asimmetriche, spuntoni, maschere, creste.
  3. **Postura:**
     - i nostri: compatti e chinati;
     - l'Orda: scomposta e spavalda.
- **NPC e civili**
  - Neutri: sabbia e grigi sbiaditi.
  - Nessuna arma in vista e nessun colore di fazione.
- **Pose e animazioni**
  - Realistiche con un po' di enfasi, per leggersi a 55°:
    - al riparo il soldato si schiaccia;
    - inchiodato si copre la testa;
    - in corsa si piega in avanti.
  - Ogni stato si riconosce dalla sola silhouette: in piedi, in ginocchio, prono, in fuga.
  - Il ferito zoppica, il morto cade come ragdoll.
  - I mezzi hanno inerzia visibile:
    - beccheggio in frenata;
    - rinculo allo sparo;
    - sospensioni che lavorano.
- **Dettaglio alla distanza di gioco**
  - **Riferimento:** allo zoom normale un soldato è alto circa 40 px.
  - **Si vede:** sagoma, colore di fazione, il tratto del ruolo (antenna, croce, tubo), l'arma.
  - **Non serve:** volti, cinghie, tasche. Vanno nella texture o non si fanno.
  - **Mezzi:** restano canna, torretta, cingoli o ruote, striscia di fazione e moduli grandi. Bulloni e saldature sono
    cotti nella texture.
  - **Zoom massimo** (officina, foto): il dettaglio cresce, la sagoma non cambia.
- **Test:** se un dettaglio non cambia la lettura allo zoom normale, va nella texture o non si fa.

**Le altre fazioni** (richiesta del direttore, 2026-12-04)
- **Le fazioni:** Mercanti, Coloni (la Comune), Disertori, Culto, Ratti (`data/base/factions.toml`).
- **Cosa serve a ciascuna:**
  - una palette propria;
  - un kit di modelli: soldati, e i mezzi dove ne hanno;
  - un tratto di sagoma proprio, come per noi e per l'Orda.
- **Regole:**
  - Una palette di fazione non usa mai i colori riservati:
    - il verde nostro;
    - il rosso o il giallo dell'Orda;
    - il ciano dell'interfaccia;
    - l'arancio del fuoco.
  - Ogni fazione ha anche una forma-icona propria, accanto a chevron (noi) e rombo (Orda), che vale per la modalità
    daltonici.
- **Conflitti di oggi**, colori presi dal JS:

  | Fazione | Colore di oggi | Si confonde con |
  |---|---|---|
  | Mercanti | #ffd36a | il giallo dell'Orda |
  | Coloni | #b9f59a | il verde nostro |
  | Disertori | #9fd8ff | il ciano dell'interfaccia |
  | Culto | #e8905a | l'arancio del fuoco |
  | Ratti | #d0c0b0 | i civili neutri |

  Ridisegnati nell'aggiunta qui sotto.

**Aggiunta: le cinque fazioni** (approvata dal direttore il 2026-12-04)

- **Regole comuni**
  - Il colore principale porta la fazione.
  - Nero e bianco tornano come secondari o accenti, solo dentro un motivo proprio della fazione.
  - La sagoma riprende l'icona: icona e corpo dicono la stessa cosa.
  - Il triangolo non si usa come icona: è degli avvisi.

| Fazione | Palette (principale / secondario / accento) | Sagoma dall'alto | Icona | Mezzi |
|---|---|---|---|---|
| **Mercanti** | viola porpora #5E3F94 / bianco tela #F3EFE6 / porpora scura #33204F | cappello a tesa larga (disco), spolverino a strisce, bisaccia | cerchio (moneta) | camion carovana con telone a strisce e insegna dipinta |
| **Comune** (Coloni) | blu oltremare #2E63B8 / bruno noce #4A3324 / pervinca #9AAEE6 | poncho (trapezio largo), fazzoletto o coppola | pentagono a casa | nessuno in combattimento; trattore come prop |
| **Disertori** | nero carbone #222327 / bianco gesso #EEEDE8 / blu ardesia #3B4A63 | il nostro elmetto, fasce bianche incrociate a X su petto, schiena ed elmetto | X | da decidere nel gameplay (proposta: semicingolato nero, insegne raschiate) |
| **Culto della Ruggine** | bianco osso #E2D8C0 / nero pece #1D1719 / ruggine #8A4A2B | cappuccio ruggine basso e floscio, ruota dentata sulla schiena; ieratici, lenti | ingranaggio | nessuno; relitti-santuario e totem come props |
| **Ratti di Ferro** | rosa coda #D47FA3 / nero catrame #1E1B1C / grigio lamiera #7C7F84 | chini, sacco del bottino asimmetrico, occhiali sulla fronte | mezzaluna | moto e sidecar a serbatoi rosa, sagoma bassa |

- **Identità di ogni fazione**
  - **Mercanti:** ricchi a modo loro, merce in vista, ferro lucidato. È un'eccezione voluta a P2.
  - **Comune:** contadini armati per necessità, tela tinta a mano. Il blu è l'acqua del pozzo.
  - **Disertori:** soldati come noi, con l'uniforme tinta di nero e le mostrine cancellate da una X bianca.
  - **Culto:** venerano la corrosione. Tuniche osso con strisce di pece, totem di rottami.
  - **Ratti:** spazzini veloci, stracci sovrapposti. Il rosa della vernice da moto rubata è la loro firma.
- **Kit dei modelli**
  - Base: `soldier_kit.py` e `raider_kit.py`, senza spuntoni.
  - **Mercanti:** tesa, spolverino e bisaccia. Telone e insegna sul camion.
  - **Comune:** poncho e fazzoletto. Il medico porta la croce sul poncho.
  - **Disertori:** i nostri modelli tinti di nero, con la X di fasce bianche; niente cappotto.
  - **Culto:** tunica e cappuccio nuovi. Il lanciarazzi viene dall'Orda.
  - **Ratti:** postura e stracci dell'Orda. La moto deriva da quella del biker.
- **Lettura per bioma**
  - **Foresta:** le strisce bianche dei Mercanti e la X bianca dei Disertori sono obbligatorie.
  - **Ghiaccio:** per la Comune il bruno noce fa da massa scura; le strisce nere del Culto sono obbligatorie.
  - **Deserto:** le strisce nere del Culto rafforzano la lettura.
- **Il bianco condiviso** fra Mercanti e Disertori è accettato: motivo e icona li separano.

**Controllo daltonici fra le fazioni**

| Coppia che fallisce | Chi | Segnale di riserva |
|---|---|---|
| Mercanti / Comune | protanopia, deuteranopia | cerchio contro pentagono; strisce bianche contro poncho tinta unita |
| Ratti / Culto | deuteranopia | mezzaluna contro ingranaggio; strisce nere del Culto |
| Ratti / Orda | protanopia | mezzaluna contro rombo; nessuno spuntone sui Ratti |
| Disertori / Orda | protanopia | X contro rombo; bandoliere bianche |
| Comune / noi in modalità daltonici | modalità daltonici | pentagono contro chevron; contorno blu-verde solo per noi |
| Mercanti, Ratti / Orda in modalità daltonici | modalità daltonici | il magenta resta solo all'Orda (sezione 4) |

## 6. Environment Design Language

Approvata dal direttore il 2026-12-04.

- **Architettura: due strati**
  - **Il mondo di prima:** case di paese europee, fattorie, chiese, capannoni, palazzi.
  - **Le aggiunte di dopo:** lamiere, sacchi, barricate, torrette di legno, scritte.
  - Ogni edificio mostra tutti e due gli strati: si riconosce cos'era e si vede chi ci vive adesso.
  - L'usura segue la V5: intonaco che si stacca, ruggine, legno grigio.
- **Superfici**
  - Né fotorealismo né pittura a mano.
  - Colori piatti per materiale, con variazione per voxel, occlusione e patina procedurale.
  - Pochi materiali, tutti riconoscibili: mattone, intonaco, cemento, legno, lamiera, roccia, terra, erba, asfalto.
  - **Perché:** a 25 cm il dettaglio lo dà la forma dei voxel, non la texture.
  - I modelli poligonali usano trim sheet con la stessa palette.
- **Densità degli oggetti per zona**
  - **Aperta campagna:** rada. Si legge la geografia e il carro ha spazio per manovrare.
  - **Villaggio:** media, con una copertura ogni 10-15 m.
  - **Rovine urbane:** densa, con coperture continue ma corridoi liberi per il carro.
  - **Campi dell'Orda e delle fazioni:** densi e caratterizzati. Dal disordine si capisce chi ci vive (sezione 5).
  - **Punti chiave** (quest, uscite, partenza): la densità cala, così restano accessibili. È la regola di spazio
    libero di `design/visual-quality-plan.md`.
- **Racconto senza testo**
  - Relitti incolonnati dove c'è stata una battaglia.
  - Crateri vecchi coperti d'erba.
  - Scritte e simboli di fazione sui muri del loro territorio.
  - Confini di zona segnati da posti di blocco, filo spinato e cartelli.
  - Vicino all'Orda: roghi, pali con teschi, rottami appesi.
  - Lontano dagli scontri la natura si riprende i luoghi.
- **Test:** da un luogo visto da fermo si capisce chi lo controlla e cosa ci è successo.

## 7. UI/HUD Visual Direction

Approvata dal direttore il 2026-12-04.

**Parte artistica**
- **Interfaccia a schermo, poco diegetico.** Nel mondo restano solo:
  - l'anello radio;
  - i segni degli ordini;
  - i cerchi di dispersione;
  - il cerchio rosso dell'obice.

  Il resto sta in pannelli ai bordi.
- **Pannelli:** ferro scuro con angoli tagliati, testo color carta (sezioni 3 e 4). Le carte delle squadre sono schede
  da campo.
- **Caratteri:**
  - uno stencil militare solo per titoli e nomi;
  - un sans condensato e leggibile per tutto il resto.

  Tre grandezze: titoli, testo, numeri piccoli.
- **Icone:** piatte, a due toni, contorno spesso, nella grammatica della sezione 3 (chevron, rombo, icone di fazione).
- **Animazioni dell'interfaccia:** brevi e meccaniche, sotto i 150 ms. Otturatore, lampo radio, niente rimbalzi.

**Parte usabilità**
- **Combattimento:** stato del carro, munizioni e squadre sotto fuoco sono le cose più visibili. Lo stencil non si
  usa mai per i numeri da leggere in fretta.
- **Testo minimo:** 14 px a 1080p. Scala dell'interfaccia dall'80% al 150%.
- **Mai solo colore:** ogni stato ha un'icona o una forma (sezione 4).
- **Niente lampi forti** senza un'opzione per ridurli: lampi del railgun, scoppi.
- **Feedback:** ogni ordine ha una conferma radio e un segno a terra. Ogni ordine rifiutato dice perché (fuori
  portata radio, irraggiungibile).

**Conflitto deciso**
- **Il conflitto:** il lato artistico voleva carte delle squadre come piastrine piene, con texture e usura; il lato
  usabilità le voleva piatte, da leggere in fretta in pausa tattica.
- **Scelta del direttore:** carte di campo leggere, con bordo e titolo stencil e il fondo piatto.

## 8. Asset Standards

Approvata dal direttore il 2026-12-04.

**Parte artistica**
- **Formati:**
  - modelli in glTF binario (`.glb`) da Blender;
  - texture in PNG come sorgente, KTX2 compresso in gioco;
  - flipbook in atlanti PNG.
- **Nomi:** `categoria_nome_variante_lod.ext`. Esempi: `veh_mbt_rust_lod0.glb`, `char_rifleman_a_lod1.glb`,
  `prop_wreck_car_lod0.glb`.
- **Texture:** atlanti e trim sheet condivisi.
  - Mezzi: 1024 px.
  - Soldati: un atlante da 512 px per fazione.
  - Props: un trim sheet comune da 1024 px.
- **LOD:** tre livelli per mezzi e soldati (vicino, gioco, lontano), più un'icona piatta allo zoom massimo.
- **Esportazione:**
  - 1 unità = 1 m, Y in alto;
  - una mesh fusa per le parti fisse;
  - le parti mobili separate (torretta, canna, ruote).

**Parte tecnica**
- **Obiettivo:** 60 fps, 16,6 ms per fotogramma (`project.yaml`).
- **Budget di poligoni** (brief, V10 e S8):

  | Asset | Triangoli al massimo |
  |---|---|
  | Carro principale (MBT) | 3000 |
  | Mezzi leggeri | 1500 |
  | Soldati | 600 |

- **Budget non ancora fissati nel progetto:** memoria delle texture, chiamate di disegno, slot dei materiali. Vanno misurati
  sulla GTX 1080 Ti di riferimento.
- **Non verificato:** i limiti dell'importatore glTF di Bevy 0.20 (il progetto non ha `docs/engine-reference/bevy/`).

**Conflitto deciso**
- **Il conflitto:** il piano visivo voleva modelli più ricchi, mentre i budget sono stretti.
- **Scelta del direttore** (2026-12-04): restano i budget di oggi. La qualità passa da:
  - texture cotte (occlusione, curvatura, usura);
  - trim sheet;
  - sagoma.

  La geometria non cresce.

## 9. Reference Direction

[To be designed] — 3–5 references (games, films, art styles or artists). For
each: the specific element to take from it, and what to avoid so the result
does not read as a copy.
