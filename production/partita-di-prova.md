# Partita di prova

Cinque parti, da fare in ordine. Ogni parte sta in piedi da sola: puoi fermarti dopo una e riprendere un altro giorno.
Se qualcosa non va, basta una foto e il numero della riga. I prezzi in rottami non sono da giudicare: l'economia si rifà.

**Per cominciare:** «Aggiorna e gioca», poi il titolo del gioco.

## 1. I modelli da vicino (5 minuti)

Dal titolo: **Visore modelli (V)**. Frecce per cambiare, trascina per ruotare, rotella per lo zoom, F12 per il filtro.

- [ ] 1.1 I tuoi tre scafi, i nostri mezzi, l'Orda leggera e pesante, i Mercanti, il rover dei Ratti, il furgone dei
  Popoli Liberi: c'è un modello che stona con gli altri?
- [ ] 1.2 Sotto «Fazioni», gli oggetti di Ratti, Culto e Disertori (generatore, antenna, torretta, totem, pira, tenda
  nera). Per ora si vedono solo qui, non ancora sulle mappe.

## 2. Il poligono (20 minuti)

Dal titolo: **Sandbox di prova (T)**. F4 squadre, F5 nemici fermi o attivi, F7 carro di nuovo intero, F8 cambia scafo,
F9 invulnerabile.

**Il carro**
- [ ] 2.1 Guida i tre scafi (F8): cingoli, torretta e cannone si muovono bene, anche in salita e in curva.
- [ ] 2.2 F5, poi combatti sul serio. L'Orda è dura al punto giusto? Si capisce da dove ti sparano?
- [ ] 2.3 I mezzi dell'Orda distrutti restano anneriti a terra, col fumo.

**I soldati**
- [ ] 2.4 Ferma il mouse su una carta piccola: si apre la carta grande, con nome, mestiere e tasti dei poteri. I clic
  sulla carta grande non danno ordini al campo.
- [ ] 2.5 Premi un potere sulla carta grande e clicca il punto: ci va solo quell'uomo, poi torna dai compagni.
- [ ] 2.6 F4: fai una squadra di quattro cecchini. Deve essere permessa; un quinto uomo no.
- [ ] 2.7 Lascia sparare una squadra ai predoni fermi finché compare la freccia dorata su una carta. Cliccala: scegli il
  mestiere nuovo oppure «Resta».
- [ ] 2.8 Prova un potere per mestiere: colpo antimateriale del cecchino su un mezzo leggero (rallenta), Sopprimi del
  mitragliere, mine dell'anticarro (dal livello 2), ricognizione dell'esploratore in un edificio vuoto (entra e guarda).
- [ ] 2.9 Quando un soldato muore, la sua carta sparisce dopo 4 secondi e il posto si libera.

## 3. Le mappe (10 minuti)

Dal titolo: **Sviluppo: mappe (M)**.

- [ ] 3.1 «Altopiano a gradoni»: i triangolini scuri sono spariti? Rampe dolci e pareti di roccia col bordo dritto.
- [ ] 3.2 Una mappa di montagna: il bordo della neve è curvo, senza denti grossi.
- [ ] 3.3 Riga «Orda», **Base e prigione** (gabbia, palo, tenda, posto radio e deposito sono modelli nuovi: ti piacciono in
  partita?): prendi la base, libera i prigionieri, arrivano le reclute. Se l'allarme dura
  più di 90 secondi, i prigionieri vengono portati via.
  Prova anche a distruggere prima il posto radio: il suo fumo nero copre la gabbia lì accanto. Ti dà fastidio?
- [ ] 3.4 Riga «Orda», **Ponte radio**: distruggi il posto radio; la radio dice che le ondate tarderanno.
- [ ] 3.5 Riga «Orda», **Cantiere**: uccidi i genieri o prendi il campo accanto; il cantiere si ferma.

## 4. La carovana dei Mercanti (15 minuti)

Per averla di sicuro in ogni tappa della strada grande, apri il gioco con questa riga, poi **nuova campagna** e la prima
tappa:

```powershell
$env:RUSTLINE_AUTO_CARAVAN=1; .\target\release\rustline.exe
```

- [ ] 4.1 Dopo 45 secondi la carovana parte e segue la strada. Prende bene le curve strette?
- [ ] 4.2 A metà strada apre il mercato, segnato sulla minimappa. Avvicinati a meno di 10 m: si apre la finestra.
- [ ] 4.3 Accompagnala fino all'uscita: più avanti c'è l'imboscata. È troppo dura, troppo facile? Il premio vale il giro?
- [ ] 4.4 Resta lontano dalla carovana: quando nessuno dei nostri la vede, sparisce dalla vista.

## 5. La campagna normale (quanto vuoi)

Chiudi la finestra di prima e apri il gioco normalmente. Queste cose capitano da sole, non tutte in una partita.

- [ ] 5.1 Caserma, fra una tappa e l'altra: arruola, scegli le promozioni, compra un nostro mezzo.
- [ ] 5.2 **Jeep e semicingolato:** fai salire una squadra. Gli uomini sono seduti al loro posto?
- [ ] 5.3 **Cacciacarri:** spara solo in avanti e deve girare lo scafo per i fianchi. È comodo da usare?
- [ ] 5.4 **Un nostro mezzo distrutto:** si annerisce e resta come relitto.
- [ ] 5.5 **Borgo assediato:** rompi l'assedio, sale la reputazione con quella fazione.
- [ ] 5.6 **Convogli dell'Orda:** ferma il camion dei prigionieri senza distruggerlo.
- [ ] 5.7 **Resa:** i predoni in rotta alzano le mani; stai vicino 4 secondi per prenderli.
- [ ] 5.8 **Sbarramento dei genieri:** i ricci compaiono solo dove il carro non può girarci intorno, mai in mezzo ai prati.
- [ ] 5.9 **Carica dei genieri vicino ai nostri:** scappano da soli e poi tornano. Chi è in imboscata invece resta fermo
  e avverte per radio: ti va bene?
- [ ] 5.10 **Insediamenti:** bandiere della fazione, e bandiera dell'Orda dove ha vinto lei. Gli accordi si capiscono?
- [ ] 5.11 Salva, chiudi e ricarica: nomi, mestieri e reputazione sono rimasti.

## Alla fine, tre domande

1. Il gioco ti ha tenuto lì, o a un certo punto hai smesso di divertirti? Dove?
2. C'è stato un momento in cui non capivi che cosa fare?
3. È andato a scatti? Se sì, dove, e con quale qualità?

## Cose che sappiamo già, non serve segnalarle

- Il nostro camion non si vede: il modello c'è, ma il gioco non lo usa ancora.
- Generatore, antenna, torretta, totem, pira e tenda nera delle fazioni sono nel visore, non ancora sulle mappe.
- Alzati al massimo, i cannoni diversi dai tre di partenza mostrano una fessura alla base.
- Il carro principale può entrare un po' nei muri di lato.
- Un uomo da solo non può assaltare un edificio.
- Chi è inchiodato dal fuoco non riesce a scappare da una carica.
- Qualche deposito dell'Orda nei cortili stretti ha un angolo staccato da terra, e intorno alle piazzole spianate c'è
  qualche lineetta scura.
- I tre uomini dei Mercanti sono controfigure, finché non ci sono i loro modelli.
- Le icone di alcuni poteri sono da ritoccare.
- Il potere del Culto e lo sconto dei Ratti si guadagnano, ma non si possono ancora usare.
