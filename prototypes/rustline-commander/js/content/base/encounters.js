// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-12-01
// The schede (iteration 157): the people met on the road and the windows of the five factions' settlements, as data
// read by js/systems/storylets.js. They were EVENTS in campaign.js and factionEvent in factions.js; what happens in the
// game is the same, plus the risk words on the risky choices (decision 3) and the engineer's help at the buried depot.
//
// A scheda:   dove 'strada' | { insediamento: faction }; fazione (on the road: whose people); figura, figure;
//             titolo; testo (a string, or [{ se, testo }]: the first that holds); aggiunte [{ se, testo }];
//             richiede [...]; priorita (settlements: the highest that holds wins); scelte [...].
// A scelta:   testo ({costo} and the like are filled); costo; mostra [...] (hidden unless it holds);
//             richiede [...] (shown, greyed out unless it holds); ripeti 'insediamento' | 'campagna' with a chiave;
//             effetti [...] (on choosing); esiti [{ se, p, testo, effetti, se_fallisce }]; esito (the text with no
//             esiti); aiuto [{ se, p, chi }] (who raises the chance); nascondi_rischio; uscita (leave for free).
// Conditions and effects: js/systems/storylets.js, sCond and sEff.
'use strict';

// ---- On the road --------------------------------------------------------------------------------------------------
registerScheda('disertori', { dove: 'strada', fazione: null, figura: 'r_rifle', titolo: 'Disertori dell\'Orda',
  testo: 'Due uomini con le insegne dell\'Orda strappate alzano le mani. "Ne abbiamo abbastanza del Capo. Prendeteci con voi, sappiamo sparare."',
  scelte: [
    { testo: 'Accoglili nel gruppo', nascondi_rischio: true, esiti: [ // from the second sector on, one time in five a trap
      { se: [['settore', 2]], p: 0.2, testo: 'Era una trappola! Altri predoni escono dai cespugli.', effetti: [['imboscata', 5]] },
      { p: 0.8, testo: 'Si mettono in fila dietro al carro: due reclute in più.', effetti: [['arruola', ['recruit', 'recruit'], 'Disertori']] }] },
    { testo: 'Prendi le loro armi e mandali via (+20 rottami)', effetti: [['rottami', 20]], esito: 'Lasciano fucili e munizioni e spariscono tra le rovine.' },
    { testo: 'Tira dritto', uscita: true, esito: 'Li lasci al loro destino.' },
  ] });
registerScheda('cecchino', { dove: 'strada', fazione: null, figura: 'sniper', figure: 1, titolo: 'Il cecchino solitario',
  testo: 'Un tiratore scelto ti osserva da un tetto. "Ho una buona canna e la mira ferma. Per 60 rottami lavoro per te fino alla fine."',
  scelte: [
    { testo: 'Paga 60 rottami', costo: 60, effetti: [['arruola', ['sniper'], 'Occhio di Falco', { d: 3, rank: 2 }]], esito: 'Un veterano in più: scende dal tetto e si unisce a te.' },
    { testo: 'Non ci serve', esito: 'Alza le spalle e torna a guardare l\'orizzonte.' },
  ] });
registerScheda('affamati', { dove: 'strada', fazione: 'coloni', figura: 'medic', titolo: 'Coloni affamati',
  testo: 'Una famiglia di coloni accanto a un fuoco spento. "Non mangiamo da giorni. Se ci aiutate, mio figlio viene con voi: è sveglio e sa curare."',
  scelte: [
    { testo: 'Dividi le scorte (30 rottami)', costo: 30, effetti: [['arruola', ['medic'], 'Medico dei coloni', { d: 3 }]], esito: 'Il ragazzo prende la borsa del medico e sale dietro al carro.' },
    { testo: 'Indica loro un avamposto e prosegui', uscita: true, esito: 'Ti ringraziano comunque.' },
  ] });
registerScheda('capovillaggio', { dove: 'strada', fazione: 'coloni', figura: 'rifle', titolo: 'Il capo villaggio',
  testo: '"I predoni del campo qui vicino ci portano via tutto. Distruggetelo e vi pagheremo, e i nostri giovani vi seguiranno."',
  scelte: [
    { testo: 'Accetta l\'incarico', richiede: [['campo_vicino']],
      effetti: [['incarico', { kind: 'camp', site: 'campo_vicino', scrap: 45, recruits: ['recruit', 'recruit'], giver: 'Capo villaggio', text: 'Distruggi {campo}' }]],
      esito: 'Incarico: distruggi {campo}. Ricompensa: 45 rottami e due volontari.' },
    { testo: 'Non abbiamo tempo', uscita: true, esito: 'Il vecchio abbassa lo sguardo.' },
  ] });
registerScheda('mercante', { dove: 'strada', fazione: 'mercanti', figura: 'rifle', titolo: 'La carovana dei mercanti',
  testo: 'Camion carichi di ferraglia e un mercante dal sorriso d\'oro. "Pezzi buoni, comandante. Prezzi onesti... quasi."',
  scelte: [
    { testo: 'Paga un miglioramento a sorpresa (90 rottami)', costo: 90, esiti: [{ testo: 'Il meccanico lavora sul carro: {modulo}.', effetti: [['modulo_gratis']],
        se_fallisce: { testo: 'Non ha niente di meglio di quello che hai: ti rende i rottami.', effetti: [['rottami', 90]] } }] },
    { testo: 'Riparazioni (50 rottami, +50% integrità)', costo: 50, richiede: [['scafo_danneggiato']], effetti: [['ripara', 0.5]], esito: 'Saldature fresche sullo scafo.' },
    { testo: 'Assolda una sua guardia (80 rottami)', costo: 80, effetti: [['arruola', ['mg'], 'Guardia della carovana', { d: 4, rank: 1 }]], esito: 'Una guardia esperta, con la sua mitragliatrice, passa al tuo servizio.' },
  ] });
registerScheda('contrabbando', { dove: 'strada', fazione: 'mercanti', figura: 'rifle', titolo: 'Il contrabbandiere',
  testo: '"Ho una cassa di munizioni speciali e nessuno a cui venderla. 40 rottami e la cassa è tua. Garantito... più o meno."',
  scelte: [
    { testo: 'Compra la cassa (40 rottami)', costo: 40, esiti: [
      { p: 0.6, testo: 'Dentro c\'è roba buona: la rivendi subito per 65 rottami.', effetti: [['rottami', 65]] },
      { p: 0.4, testo: 'La cassa esplode quando la apri. Il carro incassa il colpo.', effetti: [['danno_carro', 0.12]] }] },
    { testo: 'Lascia perdere', uscita: true, esito: 'Il contrabbandiere sputa per terra.' },
  ] });
registerScheda('ferito', { dove: 'strada', fazione: null, figura: 'rifle', figure: 1, titolo: 'Un soldato ferito',
  testo: 'Un soldato del tuo vecchio battaglione, ferito a una gamba. "Comandante... pensavo foste tutti morti. Portatemi con voi."',
  scelte: [
    { testo: 'Caricalo e curalo (20 rottami)', costo: 20, effetti: [['arruola', ['rifle'], 'Sopravvissuto', { d: 3, rank: 1 }]], esito: 'Un veterano esperto torna in servizio.' },
    { testo: 'Lascialo all\'ombra con dell\'acqua', esito: 'Ti saluta con la mano mentre ti allontani.' },
  ] });
registerScheda('deposito', { dove: 'strada', fazione: null, figura: 'rifle', figure: 1, titolo: 'Il deposito sepolto',
  testo: 'Un vecchio indica una botola mezza sepolta. "Roba dell\'esercito, prima della fine. Io non ci scendo: potrebbe essere minata."',
  scelte: [
    { testo: 'Apri la botola', aiuto: [{ se: ['gruppo', 'eng'], p: 0.3, chi: 'il geniere' }], esiti: [ // the engineer finds the mine first
      { p: 0.6, testo: 'Casse intatte: 35 rottami.', effetti: [['rottami', 35]] },
      { p: 0.4, testo: 'Una mina! Il carro è danneggiato.', effetti: [['danno_carro', 0.18]] }] },
    { testo: 'Lascia stare', uscita: true, esito: 'Meglio non rischiare.' },
  ] });
registerScheda('sopravvissuti', { dove: 'strada', fazione: null, figura: 'recruit', figure: 2, titolo: 'Sopravvissuti',
  testo: 'Due figure magre escono da un rudere con le mani alzate. "Non abbiamo niente, solo queste gambe e la voglia di farla pagare all\'Orda. Prendeteci con voi."',
  scelte: [
    { testo: 'Prendili con te', nascondi_rischio: true, esiti: [
      { p: 0.5, testo: 'Uno dei due è troppo debole per seguirvi; l\'altro sale dietro al carro.', effetti: [['arruola', ['recruit'], 'Sopravvissuti', { d: 3 }]] },
      { p: 0.5, testo: 'Si uniscono tutti e due: reclute, ma vive.', effetti: [['arruola', ['recruit', 'recruit'], 'Sopravvissuti', { d: 3 }]] }] },
    { testo: 'Indica loro la strada per i pozzi', effetti: [['rep', 'coloni', 5]], esito: 'Ti ringraziano e si incamminano verso i pozzi.' },
  ] });
registerScheda('segnale', { dove: 'strada', fazione: null, figura: 'rifle', figure: 1, titolo: 'Il radioamatore',
  testo: 'Un uomo con un\'antenna fatta di rottami. "Ascolto le frequenze dell\'Orda da mesi. Per 30 rottami vi dico dove sono i loro campi."',
  scelte: [
    { testo: 'Paga 30 rottami', costo: 30, effetti: [['campi_noti']], esito: 'Segna i campi sulla tua mappa: ora sono cerchiati sulla minimappa.' },
    { testo: 'Abbiamo i nostri occhi', uscita: true, esito: 'Torna alle sue cuffie.' },
  ] });
registerScheda('caccia', { dove: 'strada', fazione: null, figura: 'rifle', titolo: 'I cacciatori di taglie',
  testo: '"Il Capo paga per ogni testa dei suoi nemici; noi paghiamo per le teste dei suoi. Abbattete 8 predoni e vi diamo 70 rottami."',
  scelte: [
    { testo: 'Accetta', effetti: [['incarico', { kind: 'kills', n: 8, k0: 'uccisioni', scrap: 35, giver: 'Cacciatori di taglie', text: 'Abbatti 8 predoni' }]],
      esito: 'Incarico: abbatti 8 predoni. Ricompensa: 35 rottami.' },
    { testo: 'Non siamo mercenari', uscita: true, esito: '"Come volete."' },
  ] });

// ---- The settlements ------------------------------------------------------------------------------------------------
registerScheda('ins_mercanti', { dove: { insediamento: 'mercanti' },
  testo: [{ se: [['amici']], testo: '"Il nostro miglior cliente! Per te prezzi di favore, comandante."' },
    { testo: 'Bancarelle sotto i teloni, un camion carico e guardie con le mani sui fucili. "Si compra, si vende. Niente risse."' }],
  aggiunte: [{ se: [['qualita', 'mercanti_rob', '>=', 1], ['non', ['amici']]], testo: ' Le guardie ti riconoscono: la voce della carovana rapinata è arrivata fin qui.' }],
  scelte: [
    { testo: 'Compra 10 colpi, HE e AP ({costo} rottami)', costo: { base: 45, fazione: true }, richiede: [['munizioni_spazio']],
      effetti: [['colpi', 'he', 5], ['colpi', 'ap', 5], ['rep', 'fazione', 3]], esito: '{colpi} colpi caricati nelle rastrelliere.' },
    { testo: 'Riparazioni, +50% integrità ({costo})', costo: { base: 50, fazione: true }, richiede: [['scafo_danneggiato']],
      effetti: [['ripara', 0.5], ['rep', 'fazione', 3]], esito: 'Saldature fresche sullo scafo.' },
    { testo: 'Un sistema avanzato dal camion ({costo})', costo: { tune: 'sys_cost', fazione: true }, ripeti: 'insediamento', chiave: 'sys', richiede: [['sistema_libero']],
      effetti: [['sistema', false], ['rep', 'fazione', 5]], esito: 'Affare fatto: {sistema}.' },
    { testo: 'Incarico: porta una loro cassa all\'uscita (+{tune:job_scrap} rottami)', ripeti: 'insediamento', chiave: 'job',
      effetti: [['incarico', { kind: 'deliver', fac: 'fazione', scrap: 'tune.job_scrap', giver: 'fazione', text: 'Porta la cassa dei mercanti all\'uscita' }]],
      esito: 'La cassa è nel vano. Portala all\'uscita del settore.' },
    { testo: 'Rapina la carovana (+60 rottami, diventano ostili)', effetti: [['rottami', 60], ['qualita', 'mercanti_rob', '+', 1], ['gesta', 'rapine'], ['rep', 'fazione', -60], ['attacco', 'fazione', 4]],
      esito: 'Prendi quello che puoi. Le guardie aprono il fuoco!' },
  ] });
// a hamlet the tank stripped (iteration 156): it wins over the usual window while it holds
registerScheda('ins_coloni_derubato', { dove: { insediamento: 'coloni' }, priorita: 10, richiede: [['stato_insediamento', 'derubato']],
  testo: 'Le porte sono sbarrate. Dietro le finestre, gente che ti ha visto portare via le loro provviste. Nessuno esce.',
  scelte: [{ testo: 'Vattene', uscita: true, esito: 'Nessuno ti saluta.' }] });
registerScheda('ins_coloni', { dove: { insediamento: 'coloni' },
  testo: [{ se: [['amici']], testo: '"Gli amici dei pozzi sono sempre i benvenuti. Cosa possiamo fare per voi?"' },
    { testo: 'Case basse, un pozzo, gente magra e diffidente. "Qui abbiamo poco, e i predoni vengono a prenderselo."' }],
  aggiunte: [{ se: [['qualita', 'coloni_rob', '>=', 1], ['non', ['amici']]], testo: ' Qualcuno sussurra: "È il carro che ha svuotato il borgo dei pozzi."' }],
  scelte: [
    { testo: 'Lascia loro delle scorte (30 rottami)', costo: 30, ripeti: 'insediamento', chiave: 'gift', effetti: [['rep', 'fazione', 15]], esiti: [
      { se: [['non', ['fatto', 'campagna', 'medic']]], testo: 'Ti ringraziano. Il loro medico viene con te.', effetti: [['arruola', ['medic'], 'Medico dei pozzi', { d: 3 }], ['segna', 'campagna', 'medic']] },
      { testo: 'Ti ringraziano con le lacrime agli occhi.' }] },
    { testo: 'Incarico: difendi il borgo dalla prossima razzia', ripeti: 'insediamento', chiave: 'def',
      effetti: [['incarico', { kind: 'defend', site: 'qui', at: '+raid_delay', scrap: 'tune.job_scrap', giver: 'fazione', text: 'Difendi il borgo dei coloni' }]],
      esito: 'I predoni arriveranno tra poco. Prepara le difese attorno al borgo.' },
    { testo: 'Chiedi dei volontari', mostra: [['amici']], ripeti: 'insediamento', chiave: 'vol',
      effetti: [['arruola', ['recruit', 'recruit'], 'Volontari dei pozzi', { d: 4 }]], esito: 'Due giovani prendono i fucili e salgono dietro al carro.' },
    { testo: 'I fabbri del borgo: +30% integrità ({costo})', costo: { base: 30, fazione: true }, richiede: [['scafo_danneggiato']],
      effetti: [['ripara', 0.3]], esito: 'Lamiere battute a mano, ma reggono.' },
    { testo: 'Requisisci le provviste (+30 rottami, li tradisci)', effetti: [['rottami', 30], ['stato_insediamento', 'derubato'], ['qualita', 'coloni_rob', '+', 1], ['rep', 'fazione', -45]],
      esito: 'Prendi tutto. Ti guardano andare via in silenzio.' },
  ] });
registerScheda('ins_disertori', { dove: { insediamento: 'disertori' },
  testo: [{ se: [['amici']], testo: '"Passa pure, comandante. Chi combatte l\'Orda è dei nostri."' },
    { testo: 'Sacchetti di sabbia, una sbarra a strisce e mitragliatrici puntate. "Posto di blocco della 4ª. Si paga, o si torna indietro."' }],
  scelte: [
    { testo: 'Passa (sei un amico)', mostra: [['amici']], ripeti: 'insediamento', chiave: 'toll', effetti: [['sbarra'], ['rep', 'fazione', 5]], esito: 'La sbarra si alza. "Buona strada."' },
    { testo: 'Paga il pedaggio ({costo} rottami)', mostra: [['non', ['amici']]], costo: { tune: 'toll', fazione: true }, ripeti: 'insediamento', chiave: 'toll',
      effetti: [['sbarra'], ['rep', 'fazione', 5]], esito: 'La sbarra si alza. "Buona strada."' },
    { testo: 'Assolda una squadra di veterani ({costo})', costo: { base: 140, fazione: true }, ripeti: 'insediamento', chiave: 'vet', // iteration 76: a whole squad is rare
      mostra: [['tiro', 'vet', 'tune.vet_squad_chance'], ['non', ['fatto', 'campagna', 'vet']]],
      effetti: [['arruola', ['rifle', 'mg', 'at'], 'Veterani della 4ª', { d: 4, own: true, promuovi: 2 }], ['segna', 'campagna', 'vet'], ['rep', 'fazione', 5]],
      esito: 'Tre veterani salgono a bordo. Sanno il fatto loro.' },
    { testo: 'Colpi perforanti dal loro deposito (8 AP, 25)', mostra: [['amici']], ripeti: 'insediamento', chiave: 'ap', costo: 25, richiede: [['munizioni_spazio']],
      effetti: [['colpi', 'ap', 8]], esito: '{colpi} colpi AP caricati.' },
    { testo: 'Cannone 75mm a metà prezzo ({costo})', mostra: [['amici'], ['non', ['arma_posseduta', 'c75']]], ripeti: 'insediamento', chiave: 'gun', costo: { arma: 'c75', k: 0.5 },
      effetti: [['arma', 'c75']], esito: 'Il cannone è tuo: montalo all\'officina, all\'uscita dal settore (Arma e colpi).' },
    { testo: 'Passa con la forza', ripeti: 'insediamento', chiave: 'toll', effetti: [['sbarra'], ['rep', 'fazione', -40], ['attacco', 'fazione', 5]],
      esito: 'Sfondi la sbarra. Dal bunker partono le raffiche!' },
  ] });
registerScheda('ins_culto', { dove: { insediamento: 'culto' },
  testo: [{ se: [['amici']], testo: '"Il Ferro ti riconosce, fratello. Le macchine antiche parlano di te."' },
    { testo: 'Totem di lamiera, fuochi e uomini con maschere di rottami che cantano attorno a un mucchio di relitti. "Il Ferro dorme qui. Non svegliarlo."' }],
  scelte: [
    { testo: 'Offerta di rottami al Ferro (40)', costo: 40, ripeti: 'insediamento', chiave: 'gift', effetti: [['rep', 'fazione', 15]], esito: 'Il sacerdote annuisce. Il Culto ti guarda con meno sospetto.' },
    { testo: 'Baratta un sistema antico ({costo})', mostra: [['rep', 'fazione', '>=', 0]], ripeti: 'insediamento', chiave: 'sys', costo: { tune: 'sys_cost', k: 1.1, fazione: true },
      richiede: [['sistema_libero', true]], effetti: [['sistema', true], ['rep', 'fazione', 5]], esito: 'Ti consegnano una reliquia funzionante: {sistema}.' },
    { testo: 'Benedizione del Ferro: ripara tutto ({costo})', mostra: [['amici']], costo: { base: 80, fazione: true }, richiede: [['scafo_danneggiato']],
      effetti: [['ripara', 1]], esito: 'Mani esperte e canti strani: lo scafo è come nuovo.' },
    { testo: 'Profana il santuario (+40 rottami, diventano ostili)', effetti: [['rottami', 40], ['rep', 'fazione', -60], ['attacco', 'fazione', 5]],
      esito: 'Spogli i relitti sacri. Le maschere imbracciano i lanciarazzi!' },
    { testo: 'Vattene in silenzio', uscita: true, esito: 'I canti riprendono alle tue spalle.' },
  ] });
registerScheda('ins_ratti', { dove: { insediamento: 'ratti' },
  testo: [{ se: [['amici']], testo: '"Ehi, socio! Abbiamo trovato roba buona, ne vuoi una parte?"' },
    { testo: 'Moto truccate, tende e cumuli di ferraglia. Un tipo magro con gli occhiali da saldatore ti squadra. "Questi relitti sono nostri. Chi arriva prima, prende."' }],
  scelte: [
    { testo: 'Spartisci il bottino (+20 rottami)', ripeti: 'insediamento', chiave: 'share', effetti: [['rottami', 20], ['rep', 'fazione', 15]],
      esito: 'Ti passano una parte del bottino: 20 rottami. "Alla prossima, socio."' },
    { testo: 'Assolda i loro esploratori ({costo}): rivelano la zona', ripeti: 'insediamento', chiave: 'scout', costo: { base: 50, fazione: true },
      effetti: [['rivela', 'tune.scout_reveal'], ['campi_noti'], ['rep', 'fazione', 5]], esito: 'Ti segnano campi e strade: la zona attorno è scoperta, i campi cerchiati.' },
    { testo: 'Cacciali via (i relitti tornano liberi)', effetti: [['rep', 'fazione', -35], ['attacco', 'fazione', 3], ['flag', 'rats', false]], esito: 'I Ratti montano in sella e aprono il fuoco!' },
    { testo: 'Lasciali in pace', uscita: true, esito: '"Saggio, comandante."' },
  ] });

// ---- What the region's turn leaves behind (iteration 159: js/systems/territory.js) ---------------------------------
// A settlement in crisis (any faction's), the people driven out of an occupied sector, the survivors in the ruins.
registerScheda('ins_crisi', { dove: { insediamento: '*' }, priorita: 20, richiede: [['stato_insediamento', 'crisi']],
  testo: 'Fumo dalle case, feriti sulla soglia. "I predoni sono passati due notti fa. Torneranno, e non abbiamo più niente."',
  scelte: [
    { testo: 'Lascia viveri e medicine ({costo} rottami)', costo: 40, ripeti: 'insediamento', chiave: 'aiuto_crisi',
      effetti: [['rep', 'fazione', 15], ['stato_insediamento', 'tranquillo'], ['forza', 'fazione', 1], ['orologio', 'fazione', 1]], esito: 'Il posto si rimette in piedi. Non lo dimenticheranno.' },
    { testo: 'Resta a difenderli dalla prossima razzia', ripeti: 'insediamento', chiave: 'def_crisi',
      effetti: [['incarico', { kind: 'defend', site: 'qui', at: '+raid_delay', scrap: 'tune.job_scrap', giver: 'fazione', text: 'Difendi l\'insediamento in crisi' }]],
      esito: 'Torneranno presto. Prepara le difese: se li respingi, il posto rifiorisce.' },
    { testo: 'Non possiamo fermarci', uscita: true, esito: 'Ti guardano andare via. Al prossimo turno, forse, non ci saranno più.' },
  ] });
registerScheda('profughi', { dove: 'strada', fazione: null, priorita: 10, richiede: [['stato_settore', 'occupato']], figura: 'recruit', figure: 3, titolo: 'Profughi',
  testo: 'Carretti, bambini, un vecchio con un fucile. "Eravamo dei {orig}. I nuovi padroni ci hanno cacciati dalle nostre case."',
  scelte: [
    { testo: 'Prendi con te chi sa combattere', effetti: [['arruola', ['recruit', 'recruit'], 'Profughi armati', { d: 3 }], ['gesta', 'accolti']], esito: 'Due di loro salgono sul carro. Gli altri riprendono la strada.' },
    { testo: 'Dai loro dei viveri (20 rottami)', costo: 20, effetti: [['rep', 'orig', 12]], esito: '"Lo racconteremo a chi è rimasto dei nostri."' },
    { testo: 'Non possiamo aiutarvi', uscita: true, esito: 'Si fanno da parte per lasciar passare il carro.' },
  ] });
registerScheda('superstiti_rovine', { dove: 'strada', fazione: null, priorita: 10, richiede: [['stato_settore', 'distrutto']], figura: 'recruit', figure: 2, titolo: 'Tra le rovine',
  testo: '"Era il nostro borgo. Dei {orig} di qui siamo rimasti noi." Tra le macerie, qualcosa si può ancora recuperare.',
  scelte: [
    { testo: 'Portali via con te', effetti: [['arruola', ['recruit', 'recruit'], 'Superstiti', { d: 3 }], ['gesta', 'accolti']], esito: 'Raccolgono quel poco che hanno e salgono dietro al carro.' },
    { testo: 'Scava tra le macerie', esiti: [
      { p: 0.6, testo: 'Casse intatte sotto un tetto crollato: 35 rottami.', effetti: [['rottami', 35]] },
      { p: 0.4, testo: 'I predoni aspettavano chi sarebbe venuto a scavare!', effetti: [['imboscata', 4]] }] },
    { testo: 'Lasciali alle loro rovine', uscita: true, esito: 'Il fumo resta dietro di te.' },
  ] });

// ---- What is said of the commander (iteration 160: the deeds, js/systems/territory.js) -----------------------------
registerScheda('ins_mercanti_chiuso', { dove: { insediamento: 'mercanti' }, priorita: 15, richiede: [['gesta', 'rapine', '>=', 2], ['non', ['amici']]],
  testo: 'I banchi si chiudono uno dopo l\'altro mentre il carro si avvicina. "Sappiamo chi sei. Qui non si vende ai predoni."',
  scelte: [{ testo: 'Vattene', uscita: true, esito: 'Le serrande restano abbassate finché non sei lontano.' }] });
