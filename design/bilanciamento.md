# Bilanciamento: il contratto dei numeri

Questo è il contratto tra il direttore e il gioco: ogni riga dice un comportamento che vogliamo, come si misura e
quale intervallo è accettato. Il banco di prova (`rustline --banco <cartella>`, valori in `config/banco.toml`) segna
ogni riga misurabile 🟢 o 🔴 in `obiettivi.md`. Gli obiettivi vengono da
[production/piano-ia-bilanciamento.md](../production/piano-ia-bilanciamento.md) e dalle cinque decisioni del
direttore del 2026-12-17.

## Come si legge

- **Unità:** il predone fuciliere comune vale 1.
- **Punteggio:** le nostre vittorie, più i respingimenti, più metà dei pareggi, diviso le partite. Per un tipo
  dell'Orda il punteggio è il complemento.
- **Pareggio:** quanti predoni servono perché il punteggio scenda al 50%, letto tra le righe della tabella.
- **Errore:** con 200 partite per riga, circa 7 punti. Un valore a 3 punti dal bordo non va corretto da solo.
- **Le cinque decisioni** non si cambiano senza il direttore. Gli intervalli che non vengono da una decisione si
  possono stringere o allargare, motivandolo qui.

### Le cinque decisioni del direttore

| # | Decisione | Conseguenza nei numeri |
|---|---|---|
| D-1 | Un fuciliere Base vale **2 predoni** | scala dei gradi 2,0 / 2,4 / 2,9 / 3,5; squadra di 4 al riparo leggero contro 8 / 12 / 14 |
| D-2 | L'Orda cresce **solo per numero** e composizione | niente moltiplicatori di vita per settore; fino a 60-90 predoni sulla mappa |
| D-3 | La coassiale scende a **un terzo** (2026-12-17); la cadenza è superata il **2026-12-23**: «Più cadenza, con cadenza che aumenta col miglioramento della coassiale dal menu k» | 30 m di gittata e 16,7 di danno restano; un colpo ogni 0,150 s al livello 0, 0,123 al 1, 0,104 al 2, 0,090 al 3 (`std_coax_rate_k` 0,22 a livello) |
| D-4 | I caduti sono **persi per sempre** | recupero dopo aver perso le squadre in tre o quattro settori |
| D-5 | **Élite a metà corsa** (settore 4-5) | l'esperienza va ritarata perché resti vero con il doppio dei predoni |

## Righe misurate dal banco

Stato al 2026-12-18 dopo la fine del passo 4 (duelli di carri, anticarro): **53 verdi su 53**
(`production/qa/banco/06-carri/obiettivi.md`). Dopo il passo 5 erano 45 su 45 (`05-ia`), dopo la decisione del direttore su C1 erano 38 su 38 (`04-cacciatori`),
dopo il passo 4 erano 36 su 37 (`03-mezzi`), dopo il passo 3
30 su 31 (`02-fanti`), prima della taratura 15 e 16 (`01-riparo`); il primo banco, con il difetto del riparo, 14 e
19 su 33 (`00-oggi`).

### Uomini (fonte D-1)

Il valore di un uomo si misura a squadre, come si gioca. Uno contro due è un duello di Lanchester: col tiro mirato la
forza di una parte cresce col quadrato del suo numero, e un uomo solo è sempre in svantaggio. Perché un uomo solo
pareggi con due servirebbe quattro volte il fuoco per la vita del predone, e allora vincerebbe sempre uno contro uno
(U2). Per questo «un Base vale 2 predoni» vuol dire: quattro Base reggono otto predoni.

| Id | Obiettivo | Misura | Atteso | Oggi | Prima |
|---|---|---|---|---|---|
| U1 | Una recluta vale un predone | punteggio contro 1, allo scoperto a 15 m | 40-60% | 🟢 45% | 37% |
| U2 | Un fuciliere Base batte un predone quasi sempre | punteggio contro 1 | 85-95% | 🟢 88% | 83% |
| U3 | 4 Base al riparo leggero reggono 8 predoni (Base = 2) | pareggio | 7-9 | 🟢 8,8 | oltre 14 |
| U4 | 4 Esperti reggono 9,6 (Esperto = 2,4) | pareggio | 9-10,5 | 🟢 10,4 | oltre 14 |
| U5 | 4 Veterani reggono 11,6 (Veterano = 2,9) | pareggio | 10,5-12,5 | 🟢 11,9 | oltre 18 |
| U6 | 4 Élite reggono 14 (Élite = 3,5) | pareggio | 13-15 | 🟢 14,1 | oltre 22 |
| U7 | Allo scoperto, a 20 m, la squadra Base vale meno | pareggio | 5-7 | 🟢 6,9 | 8,4 |

### Durata degli scontri (fonte: piano)

| Id | Obiettivo | Atteso | Oggi | Prima |
|---|---|---|---|---|
| D1 | Forze pari (4 Base contro 8 predoni) allo scoperto | 15-25 s | 🟢 20,6 s | 12,6 s |
| D2 | Forze pari, tutti al riparo pesante | 40-60 s | 🟢 44,0 s | 34,8 s |
| D3 | Al riparo pesante, partite ferme fino a 90 s | al più 5% | 🟢 1% | 0% (67% col difetto) |

### Carro (fonte D-3 e la decisione del direttore su C1)

Il 17 dicembre il direttore ha deciso: **il carro da solo deve temere una banda con lanciarazzi**. La coassiale a un
terzo (D-3) non bastava: le bande ripiegavano dopo due o tre caduti e il razziere arrivava a tiro troppo tardi. Ora
le ondate di cacciatori, che l'Orda manda quando ha trovato il carro, portano il 60% di razzieri
(`horde.hunter_rpg`) e tengono duro: perdono il 30% del morale di una banda qualunque per un compagno o il capo
caduto, e ripiegano solo a perdite ben più alte (`horde.hunter_steady` 0,3).

| Id | Obiettivo | Atteso | Oggi |
|---|---|---|---|
| C1 | Il carro da solo contro 6 cacciatori perde almeno metà dello scafo | almeno 50% | 🟢 52% |
| C3 | Contro 8 cacciatori il carro da solo viene distrutto almeno una volta su cinque | punteggio al più 80% | 🟢 72% (scafo perso: 93%) |
| C2 | Con una squadra di 4 a fargli schermo, contro 6 cacciatori, vince | almeno 75% | 🟢 100% |

C1 prima diceva «vince al più 4 volte su 10» contro una banda qualunque: con 6 razzi necessari di fronte al Leggero,
una banda di 6 non lo distrugge mai, e la misura giusta di «temere» è lo scafo che perde. La banda qualunque contro
il carro solo gli toglie il 9% (`tests/bench.rs`, cacciatori contro banda).

La coassiale è passata a un terzo (D-3, 2026-12-17): un colpo ogni 0,23 s invece di 0,09, 30 m di gittata invece di
46; col calore faceva circa 32 danni al secondo continuati. Dal 2026-12-23 la cadenza cresce col livello della
coassiale nel menu K: 6,7 colpi al secondo al livello 0, 8,1 al 1, 9,6 al 2, 11,1 al 3 (la cadenza di prima del 17).
Il calore dipende dal tempo di fuoco, non dai colpi: si inceppa dopo gli stessi secondi a ogni cadenza.

### Mezzi: razzi dell'Orda per distruggere il nostro carro (fonte: piano)

Ogni razzo che colpisce in pieno, contato con le regole del gioco (`own_take`, HEAT, `damage.pen_heat`,
`dk_heat_veh`).

| Id | Scafo, lato | Atteso | Oggi | Prima |
|---|---|---|---|---|
| MAf | APC, fronte | 5 | 🟢 5 | 3 |
| MAr | APC, retro | 2 | 🟢 2 | 3 |
| MLf | Leggero, fronte | 6 | 🟢 6 | 3 |
| MLr | Leggero, retro | 3 | 🟢 3 | 3 |
| MPf | Pesante, fronte | 12 | 🟢 12 | 58 |
| MPr | Pesante, retro | 5 | 🟢 5 | 5 |

### Mezzi: il nostro carro contro i corazzati dell'Orda, e l'anticarro (fonte: piano)

**Duello di carri** (`[[tank_duel]]`, `tank_duel` in `src/bench.rs`): il nostro carro e i mezzi dell'Orda fermi,
fronte contro fronte a 35 m, cannone contro cannone, con le regole di danno del gioco (piastre, penetrazione,
ricarica, dispersione del colpo). Il nostro spara AP col cannone di partenza. Chi carica per primo lo decide il
caso. Non entrano la guida, lo scafo coperto e gli errori dei serventi: il giocatore che manovra fa meglio.

| Id | Obiettivo | Atteso | Oggi | Prima |
|---|---|---|---|---|
| V1 | Leggero contro un carro rottame | 75-95% | 🟢 85% | 100% (2 colpi AP bastavano) |
| V2 | Leggero contro due carri rottame insieme | 15-40% | 🟢 24% | 100% |
| V3 | Leggero contro il carro rottame di un signore della guerra (×1,6 la vita) | 50-85% | 🟢 69% | 100% |

Il piano chiedeva 70% contro uno e 30% contro due. Fermi, i due numeri insieme non si ottengono: col cannone la
forza cresce col quadrato del numero, e un carro rottame che perde 7 volte su 10 da solo, in due vince quasi sempre.
Si è tenuto il secondo (due carri rottame sono una minaccia vera), e il primo è salito all'85%: un mezzo dell'Orda da
solo resta meno capace del nostro, come vuole il direttore.

**Razzi del nostro anticarro** (`at_rockets`): quanti razzi a segno distruggono un mezzo, tutti sulla stessa faccia.

| Id | Mezzo, lato | Atteso | Oggi | Prima |
|---|---|---|---|---|
| V4 | Carro rottame, fianco | al più 6 | 🟢 6 | 127 |
| V5 | Carro rottame, fronte | almeno 12: meglio di fianco | 🟢 64 | 190 |
| V6 | Camion | al più 2 | 🟢 2 | 3 |
| V7 | Fuoristrada | 1 | 🟢 1 | 2 |
| V8 | Carro del Capo, retro | 6-12 | 🟢 8 | — |

**Il Capo.** Col cannone di partenza non si buca di fronte né di fianco (220 e 120 mm contro 110), e il duello fermo
finisce bloccato. Si batte da dietro, con l'anticarro (8 razzi) o con un cannone migliore. L'obiettivo «battibile al
50-60% col carro atteso al settore 8, in 4-6 minuti» chiede il carro con le sue migliorie, cioè la corsa simulata
(passi 6-8).

### Ruoli: forze e debolezze (fonte: piano, tabella dei ruoli)

Duelli uno contro uno, grado Base, 200 partite. «Il nostro soffre» vuol dire punteggio al più 35%; «il nostro
vince» almeno 65%.

| Id | Duello | Riparo, distanza | Atteso | Oggi | Prima |
|---|---|---|---|---|---|
| R1 | fuciliere contro mitragliere predone | scoperto, 20 m | al più 35% | 🟢 0% | 0% (50% col difetto) |
| R2 | esploratore contro cane | scoperto, 20 m | al più 35% | 🟢 29% | 26% |
| R3 | mitragliere contro cane | scoperto, 10 m | almeno 65% | 🟢 98% | 100% |
| R4 | mitragliere contro kamikaze | scoperto, 20 m | almeno 65% | 🟢 82% | 94% |
| R5 | mitragliere contro marmaglia | scoperto, 10 m | almeno 65% | 🟢 100% | 100% |
| R6 | mitragliere contro cecchino predone | scoperto, 35 m | al più 35% | 🟢 24% | 23% |
| R7 | mitragliere contro mortaista | scoperto, 35 m | al più 35% | 🟢 0% | 0% |
| R8 | cecchino contro lanciarazzi | scoperto, 35 m | almeno 65% | 🟢 94% | 100% |
| R9 | cecchino contro mitragliere predone | scoperto, 35 m | almeno 65% | 🟢 74% | 42% |
| R10 | cecchino contro mortaista | scoperto, 35 m | almeno 65% | 🟢 100% | 100% |
| R11 | cecchino contro cane | scoperto, 10 m | al più 35% | 🟢 22% | 92% |
| R12 | cecchino contro predone, da vicino | scoperto, 10 m | al più 80% | 🟢 71% | 99% |
| R13 | medico contro predone | scoperto, 20 m | al più 35% | 🟢 0% | 0% |
| R14 | fuciliere al riparo pesante contro lanciafiamme | pesante, 10 m | al più 35% | 🟢 0% | 100% |
| R15 | squadra di 4 Base contro un lanciafiamme allo scoperto | scoperto, 35 m | almeno 65% | 🟢 90% | — (1 contro 1: 0%) |
| R16 | fuciliere contro lanciarazzi, da vicino | scoperto, 10 m | almeno 65% | 🟢 100% | 26% |
| R17 | medico contro cecchino predone | scoperto, 35 m | al più 35% | 🟢 24% | 22% |
| R18 | fuciliere contro mortaista | scoperto, 35 m | al più 35% | 🟢 0% | 0% |
| R19 | fuciliere contro kamikaze | scoperto, 20 m | al più 35% | 🟢 6% | 2% |

R15 si misura contro una squadra: un fuciliere solo a 35 m non può fermare un lanciafiamme, che gli arriva a tiro
in quattro secondi; quattro sì.

### Comportamento dell'Orda (fonte: piano, «IA: intelligente ma battibile»)

Misurato su tre scontri nuovi: quattro nostri fucilieri Base al riparo leggero, una banda che arriva da 45 m su un
campo con un blocco di riparo leggero circa ogni 8 m (`scatter_m`), cioè ripari a cui correre. Ogni partita il banco
guarda la banda: quando è colpita con la maggior parte degli uomini allo scoperto, se in 3 s la maggior parte è a
terra, al riparo o in corsa verso un riparo; se aggira entro 40 s dal primo contatto; se carica; se resta in ingaggio
più di 20 s senza un uomo che si muova né un colpo sparato (`[ai]` in `config/banco.toml`).

| Id | Obiettivo | Atteso | Misura |
|---|---|---|---|
| A1 | Banda regolare di 8 colpita allo scoperto corre ai ripari entro 3 s | almeno 90% | 🟢 98% |
| A2 | Banda regolare di 8 tenta l'aggiramento entro 40 s | almeno 70% | 🟢 81% |
| A3 | Banda scelta (qualità 5) di 6 tenta l'aggiramento entro 40 s | almeno 70% | 🟢 99% |
| A4 | La marmaglia non aggira | al più 5% | 🟢 0% |
| A5 | La marmaglia inchioda e carica | almeno 70% | 🟢 98% |
| A6 | Nessuno stallo oltre 20 s, banda regolare di 6 tra i ripari sparsi | al più 3% | 🟢 0% |
| A7 | Nessuno stallo oltre 20 s, tutti al riparo pesante | al più 3% | 🟢 0% |

Una banda regolare di 6 aggira solo nel 62% dei casi: perde presto due uomini, scende sotto i 4 che servono per
dividersi in base di fuoco e manovra (`ai.ai_core_min`) e inchioda soltanto. È la regola, non un difetto: per questo
A2 si legge sulla banda di 8.

Gli altri comportamenti del piano hanno una prova automatica invece di una percentuale:

| Comportamento | Prova |
|---|---|
| Ripiega a perdite del 60% o morale basso, poi si riorganizza | `tests/ai.rs` `a_band_that_loses_heart_falls_back_to_its_rally_point_and_regroups_there`, `tests/mission.rs` `the_rabble_patrol_falls_back_at_its_first_wound_and_regroups_out_of_reach` |
| Carro avvistato: il comandante manda la banda con i lanciarazzi | `tests/commander.rs` `a_tank_report_sends_the_band_with_rockets` (al primo pensiero) |
| Un'ondata non entra mai a meno di 60 m dal carro o da un nostro uomo | `tests/knowledge.rs` `a_wave_never_comes_in_within_wave_clear_m_of_our_tank_or_our_men` (nuova) |
| L'Orda sa solo ciò che ha visto o sentito | `tests/knowledge.rs` |

### Che cosa è cambiato nella fine del passo 4

| Valore | Prima | Ora | Perché |
|---|---|---|---|
| `unit.r_tank.hp` | 1000 | 2100 | V1-V3: due colpi AP del Leggero bastavano |
| `horde.shell_scatter` (nuovo, era nel codice) | 0,035 | 0,06 | i cannonieri dell'Orda mirano peggio dei nostri: il caso entra nel duello |
| `horde.shell_hull_k` (nuovo) | — | 4,1 | il colpo del cannone dell'Orda sul nostro scafo vale 4,1 volte il suo danno; lo scoppio sui fanti resta uguale |
| razzo dell'anticarro | scoppio qualunque (HE, `pen_he`) | carica cava, HEAT | era un difetto: 190 razzi per un carro rottame di fronte |
| `weapon.bazooka.pen_mm` (nuovo) | — | 90 | V4-V5: buca il fianco e il retro del carro rottame (60 e 30 mm), non il fronte (100) |

La prova del razzo HEAT è in `src/systems/jobs.rs`
`an_anti_tank_man_fires_a_rocket_at_a_raiders_vehicle_in_reach_and_waits`: fallisce col vecchio razzo.

### Che cosa è cambiato nel passo 5

Tre regole nuove dell'IA, ognuna con la sua prova vista fallire senza la regola:

| Regola | Dove | Prima | Ora |
|---|---|---|---|
| Un predone allo scoperto, appena la sua banda è colpita, corre al riparo più vicino rivolto al nemico (entro `enemy.cover_cells`), una volta per stato della banda; senza ripari vicino va avanti come prima | `src/systems/combat.rs` | aspettava il suo prossimo «ripensamento» (fino a 3 s), poi spesso sceglieva un posto scoperto: 62% a terra in tempo | 98% (`tests/bench.rs` `a_band_fired_on_in_the_open_runs_for_the_cover_round_it_within_three_seconds`) |
| Una banda in ingaggio che per `ai.ai_idle_s` (15 s, nuovo) non spara e non è colpita va a cercare il nemico | `src/systems/combat.rs` | due file di uomini accucciati si vedevano la testa sopra i ripari ma non il corpo: nessuno sparava, la banda continuava a «vedere» il nemico e restava ferma (10-15% degli scontri) | 0% (`an_engaged_band_that_can_neither_hit_nor_be_hit_goes_looking_instead_of_standing`) |
| Un'ondata non entra a meno di `ai.ai_wave_clear` (60 m, nuovo) dal carro o da un nostro uomo: l'altro capo della strada, se no il punto del bordo più lontano da noi | `src/campaign/sector.rs` `wave_start` | entrava al capo della strada dietro di noi anche con il carro ancora lì | prova sopra |

Con queste regole le bande stanno di più al riparo e le soglie della squadra al riparo leggero si erano alzate (U4
10,6 contro al più 10,5): la mira del fuciliere dell'Orda passa da 0,36 a **0,37** (`weapon.horde_r_rifle.accuracy`),
e U3-U7 tornano in mezzo alle loro bande (8,5 / 10,3 / 12,0 / 13,8 / 6,9).

### Che cosa è cambiato nel passo 3

Tutti valori nei dati, salvo tre regole nuove nel codice (anch'esse lette dai dati).

| Valore | Prima | Ora | Perché |
|---|---|---|---|
| `weapon.horde_r_rifle.accuracy` | 0,40 | 0,36 | i predoni tirano peggio dei nostri (il direttore) |
| `weapon.rifle.accuracy` | 0,50 | 0,53 | U2 |
| `weapon.recruit.accuracy` | 0,375 | 0,40 | U1: la recluta vale un predone |
| `progression.rank_hp` / `rank_acc` / `rank_rate` | 0,10 / 0,10 / 0,07 | 0,20 / 0,05 / 0,06 | U3-U6: il grado vale soprattutto vita |
| `combat.dmg_spread` (nuovo) | 0 | 0,25 | ogni ferita ±25%: con ferite tutte uguali la vita contava solo a colpi interi (100 punti, 20 a colpo: 5 colpi; da 101 a 120: 6), ed Esperto e Veterano valevano uguale |
| `soldiers.cover_light` | 0,65 | 0,90 | col tiro corretto il riparo leggero valeva troppo (U3, U7) |
| `soldiers.cover_factor` (riparo pesante) | 0,35 | 0,25 | D2: al riparo pesante gli scontri duravano troppo poco |
| `ai.ai_mor_retreat` / `ai_mor_rout` | 30 / 15 | 18 / 8 | l'Orda è forte nel numero: le bande ripiegavano dopo due caduti |
| `jobs.mor_death` | 15 | 8 | come sopra |
| `tactics.lead_mor` | 40 | 25 | come sopra |
| `ai.sup_rifle` | 4 | 5 | il fuoco di fucile inchioda un po' di più |
| `weapon.sniper.damage` | 93,3 | 150 | R9: il cecchino abbatte con un colpo il mitragliere predone |
| `weapon.sniper.near_m` (nuovo) | — | 40 | R11-R12: sotto 40 m il cannocchiale mira peggio, × distanza / 40 |
| `weapon.horde_rpg.min_range_m` | — | 12 | R16: mai un razzo su un uomo a meno di 12 m |
| `horde.flame_over_m` (nuovo) | — | 0,8 | R14: la fiamma si lancia sopra il riparo, basta vedere la testa |

Il riparo leggero ora toglie solo il 10% dei colpi, ma ripara ancora dalla soppressione (`ai.sup_cover_light`) e
ferma i colpi sbagliati. Da riguardare giocando.

### Che cosa è cambiato nel passo 4

| Valore | Prima | Ora | Perché |
|---|---|---|---|
| `weapon.ltcoax.interval_s` | 0,09 | 0,23 | D-3: la coassiale a un terzo, circa 32 danni al secondo continuati (superata: 0,15 dal 2026-12-23, più veloce di `rules.upgrades.std_coax_rate_k` a livello) |
| `weapon.ltcoax.range_m` | 46 | 30 | D-3 |
| `damage.armor_front` / `armor_side` / `armor_rear` | 1 / 1 / 1 | 0,4 / 0,7 / 1 | MAf-MPr: di fronte il carro incassa due volte e mezzo più che da dietro |
| `damage.pen_heat` | 120 | 160 | MPf: il razzo buca anche il fronte del Pesante (prima 58 razzi) |
| `tank.hull_apc_hp` / `hull_light_hp` | 0,5 / 0,571 | 0,4 / 0,5 | MAr, MLf: il Pesante vale 1400 punti, l'APC 560, il Leggero 700 |
| `horde.hunter_rpg` (nuovo) | — | 0,6 | C1: i cacciatori del carro portano razzi |
| `horde.hunter_steady` (nuovo) | — | 0,3 | C1: i cacciatori perdono meno morale e ripiegano più tardi |

(Qui c'era scritto che `damage.pen_heat` valeva anche per il razzo del nostro anticarro: era sbagliato. Il suo razzo
arrivava sui mezzi come uno scoppio qualunque; corretto nella fine del passo 4, sotto.)

### L'Orda cresce di numero, non di vita (D-2, primo pezzo del passo 7)

| Valore | Prima | Ora |
|---|---|---|
| `horde.tier_scale` (vita per livello) | 0,25: fanti ×1,25 e ×1,5, mezzi la radice | 0: stessa vita a ogni livello |
| `horde.tier_men_k` (nuovo) | — | 0,11: uomini × (1 + 0,11 (livello − 1)), tende e ondate |
| predoni in una tenda, livello 1 / 2 / 3 | 9 / 11 / 14 | 9 / 13 / 17 |

Col tiro mirato la forza cresce col quadrato del numero: ×1,5 di vita valeva come ×1,22 di uomini, e tanti ne
aggiunge ora il livello 3. La difficoltà resta la stessa, ma si vede: più predoni, non predoni più duri. I mezzi
dell'Orda hanno perso la loro vita in più (×1,22 al livello 3) senza un compenso: il loro numero si tara con la
crescita per settore, al passo 7. Anche i numeri della tenda (4 e 2) ora sono nei dati (`horde.camp_men_base`,
`camp_men_tier`).

### Da guardare nei passi seguenti

- **La squadra mista** (fucilieri, mitragliere e specialisti) al riparo leggero regge 12 predoni al 76%: il
  mitragliere vale molto più di un fuciliere. Le combinazioni si misurano al passo 6.
- **Una banda regolare** (la composizione della dottrina, con mitragliere e lanciarazzi) batte la squadra Base già
  in 6 (36%): la composizione pesa quanto il numero. La crescita dell'Orda (passo 7) parte da qui.

## La corsa simulata (passi 6-8)

`rustline --banco` gioca anche una corsa intera di 8 settori, 100 volte (`[run]` di `config/banco.toml`,
`src/bench/run.rs`, tabelle in `production/qa/banco/08-curva/corsa.md`). Ogni settore ha le tende, le pattuglie, le
imboscate e le ondate che la campagna gli darebbe, con le stesse formule (`src/campaign/sector.rs`); ognuna è uno scontro del banco
contro tutti i nostri uomini e il carro. I caduti sono persi, l'esperienza e i rottami passano al settore dopo; tra un
settore e l'altro si ripara il carro, si riempiono le squadre di reclute e se ne compra una nuova.

Il giocatore simulato fa così:

- **Cannone:** manda i colpi sui gruppi più fitti che vede, ogni colpo dove fa di più. La rastrelliera è piena solo
  all'inizio della corsa e si porta da un settore all'altro, come nel gioco. Riprende 3 colpi tra un settore e
  l'altro (relitti, depositi) e la cassa che lascia una tenda caduta.
- **Tende:** ne assalta una solo se i suoi uomini e i colpi rimasti valgono almeno 1,5 volte i predoni che la
  tengono, contando un uomo per quanto vale il suo grado.
- **Tempo:** esce dal settore con la prima ondata di cacciatori (440 s).
- **Pattuglie:** ne incontra la metà di quelle che girano per il settore (da 3 a 9).
- **Ultima difesa:** i suoi uomini stanno al riparo pesante, per il minuto di preparazione speso in sacchi e nidi.

Per avere un confine sotto, la stessa corsa si gioca anche col cannone muto sui fanti, solo con la coassiale. La
corsa di un giocatore vero sta tra le due.

### La curva dei settori (prima taratura, 18 dicembre)

Il direttore ha chiesto di tarare la curva sul modello prima di giocare. La misura è il **giocatore medio**: la media
tra il cannoniere al meglio e il cannone muto.

| Settore | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 (ultima difesa) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Predoni incontrati | 45 | 52 | 53 | 94 | 96 | 92 | 129 | 45 |
| Prima: cannoniere al meglio | 100% | 100% | 100% | 99% | 96% | 92% | 71% | 11% |
| Prima: solo coassiale | 100% | 99% | 95% | 72% | 81% | 58% | 41% | 8% |
| **Ora: cannoniere al meglio** | 100% | 100% | 100% | 95% | 88% | 76% | 50% | 62% |
| **Ora: solo coassiale** | 92% | 95% | 83% | 53% | 53% | 40% | 62% | (5 corse) |
| **Ora: giocatore medio** | 96% | 97% | 91% | 74% | 71% | 58% | 56% | — |

Le corse finite col cannoniere al meglio restano una su cinque (20%, prima 19%), ma ora si perdono lungo la strada e
non tutte contro un muro alla fine.

| Valore (`data/base/rules/campaign.toml`) | Prima | Ora | Effetto |
|---|---|---|---|
| `wave_size` | 4 | 7 | la prima ondata di cacciatori ha 8 uomini invece di 5 |
| `wave_tier_cols` (nuovo) | 2 | 3 | i cacciatori salgono di livello al settore 4 e al 7, non al 3 e al 5 |
| `final_waves` | 6 | 5 | un'ondata in meno nell'ultima difesa |
| `final_size`, `final_grow` (nuovi) | 6 e 2 | 6 e 1 | ondate di 7-11 uomini, 45 in tutto (erano 8-18, 78 in tutto) |

| Id | Obiettivo | Misurato |
|---|---|---|
| P1 | Esperto al settore 2 | 2 |
| P2 | Veterano al settore 3 | 3 |
| P3 | Élite a metà corsa, settore 4-5 (D-5) | 5, il 56% degli uomini della prima squadra |
| P4 | Perse tutte le squadre al settore 5, il carro da solo passa almeno una volta su quattro | 78% |
| P5 | Il primo settore si passa quasi sempre (giocatore medio) | 96% |
| P6 | Il settore 4 si passa tre volte su quattro | 74% |
| P7 | Il settore 6 si passa sei volte su dieci | 58% |
| P8 | Il settore 7 non è un muro | 56% |
| P9 | L'ultima difesa col cannone usato bene: tra una volta su due e tre su quattro | 62% |

L'esperienza viene quasi tutta dai settori sopravvissuti (15 a settore, 8 a tenda presa). Con le soglie del prototipo
(15 / 40 / 80) un uomo della prima squadra era Élite già al settore 3. **Soglie nuove: 25 / 55 / 110**
(`data/base/progression.toml`).

### Primi settori più duri (seconda taratura, 18 dicembre)

Il direttore ha chiesto i primi settori più duri, e più leggeri quelli dal quarto in poi perché le corse arrivino in
fondo. Misura: `production/qa/banco/09-primi-settori/corsa.md`.

| Settore | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 (ultima difesa) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Predoni incontrati | 48 | 55 | 57 | 97 | 100 | 92 | 126 | 55 |
| Prima taratura: cannoniere al meglio | 100% | 100% | 100% | 95% | 88% | 76% | 50% | 62% |
| Prima taratura: solo coassiale | 92% | 95% | 83% | 53% | 53% | 40% | 62% | (5 corse) |
| **Ora: cannoniere al meglio** | 100% | 100% | 99% | 92% | 90% | 77% | 56% | 71% |
| **Ora: solo coassiale** | 70% | 66% | 65% | 50% | 33% | (5 corse) | (2 corse) | (nessuna) |
| **Ora: giocatore medio** | 85% | 83% | 82% | 71% | 62% | — | — | — |

Il giocatore medio scende dall'85% del primo settore al 62% del quinto senza gradini. Dal sesto settore col cannone
muto arriva meno di una corsa su dieci: lì la media non dice niente (un trattino) e vale la riga del cannoniere al
meglio, che scende al 56% del settore 7. Le corse finite col cannoniere al meglio passano dal 20% al 25%; col cannone
muto nessuna arriva in fondo (prima il 5%).

| Valore | Prima | Ora | Effetto |
|---|---|---|---|
| `campaign.wave_size` | 7 | 10 | la prima ondata di cacciatori ha 11 uomini invece di 8, già dal primo settore |
| `campaign.wave_col_grow` (nuovo) | — | 0,25 | un cacciatore in più ogni quattro settori: 11 al primo, 12 dal terzo, 13 dal settimo |
| `campaign.wave_tier_cols` | 3 | 8 | i cacciatori non salgono di livello lungo la corsa: crescono di numero (D-2) |
| `tactics.foe_q_late_col` (nuovo) | 6 | 0 (mai) | tolto il salto di qualità di tutte le bande dal settore 7, che si sommava al livello 3 del settore |
| `campaign.final_size` | 6 | 8 | ultima difesa: ondate di 9-13 uomini, 55 in tutto (erano 7-11, 45), ma senza il salto di qualità |
| i razzi dei cacciatori (`src/horde/trades.rs`) | solo ai fucilieri | anche alla marmaglia | una banda di qualità 1 è quasi tutta marmaglia: di 8 cacciatori ne portava il razzo 2, non i 5 della regola (60%) |

Provato e scartato: una sola imboscata al livello 3 invece di due (nessun effetto misurabile sul settore 7 a 200
corse: 53% contro 52%); tende di livello 2 e 3 con meno uomini (idem); ondate che crescono di un uomo a settore
(settore 6 al 70%, corse finite 24%).

| Id | Obiettivo | Misurato |
|---|---|---|
| P5 | Il primo settore: il giocatore medio lo passa tra otto e nove volte su dieci | 85% |
| P10 (nuovo) | Il settore 3 non è più facile del primo | 82% |
| P6 | Il settore 4 si passa sette volte su dieci (giocatore medio) | 71% |
| P7 | Il settore 6, col cannone usato bene, si passa tre volte su quattro | 77% |
| P8 | Il settore 7 non è un muro: col cannone usato bene, più di una volta su due | 56% |
| P9 | L'ultima difesa col cannone usato bene: tra una volta su due e quattro su cinque | 71% |

### La scoperta di questa taratura: la difficoltà sta nelle tende, e le tende si possono saltare

Nel modello il comandante assalta una tenda solo se le nostre forze valgono una volta e mezza i suoi uomini
(`assault_k` 1,5 in `config/banco.toml`). Cambiando solo questa prudenza, col cannoniere al meglio:

| Il comandante assalta se vale… | Tende assaltate a settore | Corse finite |
|---|---:|---:|
| 1,5 volte la tenda (il modello) | circa 1 | 25% |
| 2 volte la tenda | circa 0,4 | 78% |
| 3 volte la tenda (non assalta mai) | 0 | 88% |

Dal settore 4 in poi la corsa si perde quasi tutta **dopo** un assalto a una tenda: l'assalto costa uomini (2,5 al
settore 4, 4,5 al settore 7) e colpi della rastrelliera, e imboscate e cacciatori trovano il carro scoperto. Chi non
assalta niente e tiene i colpi per l'ondata passa quasi sempre. Due conseguenze:

- **I numeri dell'Orda non bastano a rendere duri i primi settori per chi usa bene il cannone**: il primo settore
  resta al 100% con qualsiasi ondata provata (fino a 13 cacciatori). Li rende duri per chi il cannone non lo usa.
- **Nel gioco le tende sono facoltative**: se anche lì conviene saltarle, la corsa è più facile di quanto dicano
  queste tabelle. È una scelta di regole (una missione che obbliga a prenderne una, un premio che serve davvero), non
  di numeri: resta al direttore, dopo la prova.

### Dove la curva non segue il contratto, e cosa resta alla prova del direttore

- **Il primo settore è all'85%, non al 75% del contratto.** Per scendere ancora dovrebbe perdere anche chi usa bene
  il cannone, contro tre uomini e un carro leggero: servirebbe una regola nuova, non un'ondata più grossa.
- **Chi non usa il cannone sui fanti non finisce la corsa** (0 corse su 100) e perde tre volte su dieci già al primo
  settore, se aspetta i cacciatori. È il prezzo dei primi settori più duri.
- **Perdere una squadra a metà corsa costa 1 punto** (90% → 89% al settore 5), non i 10-15 del contratto. Senza
  uomini il giocatore simulato lascia stare le tende, e il carro regge da solo pattuglie, imboscate e ondate.
- **L'ultima difesa simulata non ha** il Capo, il suo mezzo e le quattro squadre dell'esercito che arrivano in aiuto.
  Il regolamento dice che il finale non è mai stato giocato per intero: il 71% è il numero meno sicuro di tutti.
- **Il salto al settore 4** resta: i predoni passano da 57 a 97 (livello 2 del settore). **Il settore 7** resta il
  più duro (56%): livello 3 del settore, tende da 17 uomini, due imboscate con lanciarazzi.
- **Il giocatore simulato resta 440 s in ogni settore** e incontra la prima ondata. Chi esce prima dei 420 s non la
  vede: per lui i primi settori sono duri quanto prima.

### Una regola del prototipo che il porting aveva perso

Nel JS una tenda caduta lascia una cassa di 6 colpi il 35% delle volte, il 70% se catturata (`camps.js`). Il valore
c'era (`tank_weapons.ammo_drop_camp`), ma nessun codice Rust lo usava. Ora la cassa resta accanto al centro della
tenda e la radio lo dice; il carro la prende passandoci (`src/campaign/intel.rs`, `economy::camp_rounds`, prova
`a_fallen_camp_leaves_rounds_as_the_js`). Manca ancora la cassa di 6 colpi lungo la strada principale
(`ammo_crates`, `ammo_crate_size`): anche lei è nei dati senza codice, e le serve un modello da vedere.

### Abilità degli scafi e moduli iniziali (18 dicembre, decise dal direttore)

Il direttore ha dato a ogni scafo un'abilità e dei moduli iniziali (regolamento §2.1 e §4.10). La corsa simulata li gioca così:
- **Torretta Fortificata dell'MBT**: il carro degli scontri del banco sta fermo, quindi lo sconto sui danni vale sempre dopo i primi 2 s.
- **Torretta Robotizzata del leggero**: mira e avvistamento entrano con lo scafo.
- **Veicolo di Comando dell'APC**: valgono la velocità e il riparo minimo dei nostri entro 15 m.
- **Unità medica dell'APC**: è accesa dall'inizio e si riaccende appena è pronta.

Il banco non gioca il fumogeno, il NOS e la lama.

Corsa simulata, 100 corse per scafo, «prima» al commit `5db16399`:

| Scafo | Corse finite, cannone usato bene | Corse finite, cannone muto | Giocatore medio, settori 1-5 |
|---|---|---|---|
| APC | 19% → 14% | 0% → 0% | 85 80 76 66 57% → 85 80 76 70 57% |
| Leggero | 25% → 36% | 0% → 0% | 85 83 82 71 62% → 85 81 83 68 66% |
| MBT | 40% → 50% | 2% → 6% | 90 90 88 83 73% → 96 97 91 89 82% |

- **L'MBT guadagna di più.** Da fermo prende un quarto di danni in meno, e lo scontro del banco è proprio un carro fermo che spara. Nel gioco vale solo quando il giocatore si ferma per tirare, quindi il guadagno reale sarà più basso.
- **Il leggero guadagna nei settori tardi.** Mira più in fretta e l'Orda lo vede più tardi: col cannone usato bene il settore 7 sale dal 56 al 69% e l'8 dal 71 all'86%.
- **L'APC nel banco non parte più forte.** La differenza tra 19% e 14% sta dentro il rumore (circa ±4 punti con 100 corse). Le ragioni:
  - nei settori 1-3 la corsa si perde quando i razzi distruggono il carro, e la copertura dei soldati non li ferma;
  - negli assalti alle tende i nostri escono dai 15 m e perdono sia la copertura sia l'unità medica;
  - un uomo colpito più spesso muore che restare ferito, quindi la cura serve poco;
  - il fumogeno, che nel gioco è la vera difesa dell'APC contro i razzi, il banco non lo gioca.
  
  Il vantaggio dell'APC va misurato nella prova del direttore, non qui.
- La capienza dell'unità medica (200 PV) è una proposta: il banco non la distingue. Va tarata in partita [DA TARARE].
- Unità medica e lama ora sono attive ma costano ancora 170 rottami, come i passivi [DA TARARE].

## Il difetto del riparo (corretto)

Il banco ha trovato un difetto del gioco, non del bilanciamento. Chi spara mira a 1,7 m dai piedi del bersaglio
(`eye_m`), ma un uomo accucciato è alto 1,17 m (`body_h_m` 1,8 × `crouch_k` 0,65). I tiri buoni gli passano sopra
la testa: chi è al riparo o inchiodato non viene quasi mai colpito. Ne seguono U7-U9, D2, D3 e in parte R14.

Corretto: un tiro a un uomo mira ai tre quarti della sua altezza com'è, in piedi o accucciato (`combat.aim_body_k`
0,75), e il riparo basso entro 1,5 m da lui non ferma il colpo buono (`combat.cover_pass_m`), perché il tiro di dado
ha già pesato il riparo. Un muro più alto dei suoi occhi lo ferma ancora. Le prove: `tests/bench.rs`
`a_man_crouched_in_light_cover_is_still_hit_by_aimed_fire` e, in `src/systems/combat.rs`,
`a_man_crouched_behind_low_cover_is_struck_by_a_good_roll_and_a_wall_over_him_still_stops_it`.

## Il difetto del ripiegamento (corretto)

Trovato insieme al primo: una banda che aveva perso il 60% degli uomini (`tactics.retreat_loss`) si riorganizzava e
ripiegava di nuovo subito dopo, ogni 15 secondi, per sempre. Prima non si vedeva perché i superstiti accucciati non
venivano colpiti. Ora, dopo la riorganizzazione, le perdite si contano dagli uomini con cui si è riorganizzata. La
prova è `tests/mission.rs` `the_rabble_patrol_falls_back_at_its_first_wound_and_regroups_out_of_reach`, che
falliva con la sola correzione del riparo.

## Righe non ancora misurabili

Restano obiettivi del contratto; il passo indicato aggiunge al banco la misura che serve.

| Obiettivo | Atteso | Passo |
|---|---|---|
| Carro del Capo | battibile: 50-60% con il carro atteso al settore 8, in 4-6 minuti | 6-8 (il carro con le sue migliorie) |
| Mestieri dei nostri: cure, sacchi, nido, granate | ognuno cambia un esito di almeno 10 punti | 3 |
| A pari costo ogni tipo batte almeno uno al 65% e perde con almeno uno al 65%; nessuno sopra il 60% di media | sempre | 3 |
| Un grado vale circa +15% misurato, più un'abilità del mestiere | — | 6 |
| Combinazioni (esploratore + cecchino, mitragliere + fucilieri, geniere + mitragliere, carro + anticarro, carro + squadra) | almeno 20 punti in più dello stesso valore senza combinazione | 6 |
| Perdere una squadra di 4 a metà corsa | il settore dopo cala di 10-15 punti | la prova del direttore (la corsa simulata: 1) |
| Tornare entro 10 punti in tre o quattro settori dopo aver perso tutte le squadre (D-4) | — | la prova del direttore |
| Passare il settore con l'esercito atteso | dal 75% al primo al 55% all'ottavo (D-2) | tarato sul modello due volte (P5-P10): dall'85% del primo al 56% del settimo, ultima difesa 71%; la prova del direttore lo conferma |
| Bilancio di forza dell'Orda per settore | da 1,2 a 1,8 volte il valore atteso del nostro esercito | la prova del direttore |
| Fluidità con 90 predoni sulla mappa, qualità «bassa» sull'iGPU | come oggi con 60 | 7 |

## Limiti del banco

- Il campo è piatto; i ripari sono blocchi di altezza fissa.
- I nostri eseguono un ordine fisso (fermi, teniamo, assaltiamo) con la loro IA: il banco misura le unità e l'Orda,
  non la bravura di chi gioca.
- Non gioca ancora i mestieri dei nostri e la loro ricerca del riparo. I mezzi e il cannone li gioca solo nel duello
  fermo (`tank_duel`) e nel conto dei razzi.
- Le bombe non fanno crateri.
- La corsa simulata non gioca la mappa e il percorso, i mezzi dell'Orda, il comandante, i mestieri dei nostri, le
  migliorie del carro, il Capo e i rinforzi dell'ultima difesa. Il suo giocatore segue regole fisse (cannone, tende,
  tempo, metà delle pattuglie).

## Come si cambia un numero

1. Si cambia un valore in `config/*.toml` o `data/base/rules/*.toml`, mai nel codice.
2. Si rigira il banco: `cargo run --profile fast -- --banco production/qa/banco/<data>`.
3. Si guarda che i rossi corretti diventino verdi e che nessun verde diventi rosso.
4. Nel commit si scrivono i valori prima e dopo, e le righe che cambiano colore.
