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
| D-3 | La coassiale scende a **un terzo** | 30-35 danni al secondo continuati, 30 m di gittata |
| D-4 | I caduti sono **persi per sempre** | recupero dopo aver perso le squadre in tre o quattro settori |
| D-5 | **Élite a metà corsa** (settore 4-5) | l'esperienza va ritarata perché resti vero con il doppio dei predoni |

## Righe misurate dal banco

Stato al 2026-12-17 dopo la correzione del riparo e prima della taratura: **15 verdi, 16 rossi su 31**
(`production/qa/banco/01-riparo/obiettivi.md`). Il primo banco, con il difetto, dava 14 verdi e 19 rossi su 33
(`00-oggi`, con la vecchia misura dei gradi).

### Uomini (fonte D-1)

Il valore di un uomo si misura a squadre, come si gioca. Uno contro due è un duello di Lanchester: col tiro mirato la
forza di una parte cresce col quadrato del suo numero, e un uomo solo è sempre in svantaggio. Perché un uomo solo
pareggi con due servirebbe quattro volte il fuoco per la vita del predone, e allora vincerebbe sempre uno contro uno
(U2). Per questo «un Base vale 2 predoni» vuol dire: quattro Base reggono otto predoni.

| Id | Obiettivo | Misura | Atteso | Oggi |
|---|---|---|---|---|
| U1 | Una recluta vale un predone | punteggio contro 1, allo scoperto a 15 m | 40-60% | 🔴 37% |
| U2 | Un fuciliere Base batte un predone quasi sempre | punteggio contro 1 | 85-95% | 🔴 83% |
| U3 | 4 Base al riparo leggero reggono 8 predoni (Base = 2) | pareggio | 7-9 | 🔴 oltre 14 |
| U4 | 4 Esperti reggono 9,6 (Esperto = 2,4) | pareggio | 9-10,5 | 🔴 oltre 14 |
| U5 | 4 Veterani reggono 11,6 (Veterano = 2,9) | pareggio | 10,5-12,5 | 🔴 oltre 18 |
| U6 | 4 Élite reggono 14 (Élite = 3,5) | pareggio | 13-15 | 🔴 oltre 22 |
| U7 | Allo scoperto, a 20 m, la squadra Base vale meno | pareggio | 5-7 | 🔴 8,4 |

«Oltre» vuol dire che la squadra regge anche la riga più grande. Le bande arrivano da 45 m, allo scoperto, e il
morale le fa ripiegare dopo due o tre caduti: il riparo leggero e la scala dei gradi valgono troppo.

### Durata degli scontri (fonte: piano)

| Id | Obiettivo | Atteso | Oggi |
|---|---|---|---|
| D1 | Forze pari (4 fucilieri Base contro 8 predoni) allo scoperto finiscono in 15-25 s | 15-25 s | 🔴 12,6 s |
| D2 | Forze pari al riparo pesante finiscono in 40-60 s | 40-60 s | 🔴 34,8 s |
| D3 | Al riparo pesante, partite bloccate fino a 90 s | al più 5% | 🟢 0% |

### Carro (fonte D-3 e piano)

| Id | Obiettivo | Atteso | Oggi |
|---|---|---|---|
| C1 | Carro solo contro 6 predoni con lanciarazzi, a 30 m | al più 40% | 🔴 100% |
| C2 | Lo stesso con una squadra di 4 a fargli schermo | almeno 75% | 🟢 100% |

C1 è rosso perché la coassiale di oggi rompe la banda in un secondo: si corregge con D-3, al passo 4.

### Ruoli: forze e debolezze (fonte: piano, tabella dei ruoli)

Duelli uno contro uno, grado Base, 200 partite. «Il nostro soffre» vuol dire punteggio al più 35%; «il nostro
vince» almeno 65%.

| Id | Duello | Riparo, distanza | Atteso | Oggi |
|---|---|---|---|---|
| R1 | fuciliere contro mitragliere predone | scoperto, 20 m | al più 35% | 🟢 0% |
| R2 | esploratore contro cane | scoperto, 20 m | al più 35% | 🟢 26% |
| R3 | mitragliere contro cane | scoperto, 10 m | almeno 65% | 🟢 100% |
| R4 | mitragliere contro kamikaze | scoperto, 20 m | almeno 65% | 🟢 94% |
| R5 | mitragliere contro marmaglia | scoperto, 10 m | almeno 65% | 🟢 100% |
| R6 | mitragliere contro cecchino predone | scoperto, 35 m | al più 35% | 🟢 23% |
| R7 | mitragliere contro mortaista | scoperto, 35 m | al più 35% | 🟢 0% |
| R8 | cecchino contro lanciarazzi | scoperto, 35 m | almeno 65% | 🟢 100% |
| R9 | cecchino contro mitragliere predone | scoperto, 35 m | almeno 65% | 🔴 42% |
| R10 | cecchino contro mortaista | scoperto, 35 m | almeno 65% | 🟢 100% |
| R11 | cecchino contro cane | scoperto, 10 m | al più 35% | 🔴 92% |
| R12 | cecchino contro predone, da vicino | scoperto, 10 m | al più 80% | 🔴 99% |
| R13 | medico contro predone | scoperto, 20 m | al più 35% | 🟢 0% |
| R14 | fuciliere al riparo pesante contro lanciafiamme | pesante, 10 m | al più 35% | 🔴 100% |
| R15 | fuciliere contro lanciafiamme allo scoperto | scoperto, 35 m | almeno 65% | 🔴 0% |
| R16 | fuciliere contro lanciarazzi, da vicino | scoperto, 10 m | almeno 65% | 🔴 26% |
| R17 | medico contro cecchino predone | scoperto, 35 m | al più 35% | 🟢 22% |
| R18 | fuciliere contro mortaista | scoperto, 35 m | al più 35% | 🟢 0% |
| R19 | fuciliere contro kamikaze | scoperto, 20 m | al più 35% | 🟢 2% |

Cosa dicono i rossi:

- **Il lanciafiamme è rovesciato** (R14, R15): vince allo scoperto e perde contro chi è al riparo. Dovrebbe essere
  il contrario.
- **Il cecchino non ha un punto debole da vicino** (R11, R12): vince anche a 10 m e contro i cani; e dopo la
  correzione perde contro il mitragliere predone a 35 m (R9).
- **Il lanciarazzi batte il fuciliere da vicino** (R16).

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
| Razzi dell'Orda per distruggere di fronte APC / Leggero / Pesante | 5 / 6 / 12 | 4 |
| Gli stessi da dietro | 2 / 3 / 5 | 4 |
| Carro rottame contro il nostro Leggero, di fronte a 40 m | vinciamo il 70%; contro due il 30% | 4 |
| Carro del Capo con l'arma di partenza | battibile: 50-60% con il carro atteso al settore 8, in 4-6 minuti | 4 |
| Coassiale, danni al secondo continuati e gittata | 30-35 e 30 m (D-3) | 4 |
| Anticarro: il suo razzo e il suo bersaglio preferito | batte i mezzi, meglio di fianco | 4 |
| Mestieri dei nostri: cure, sacchi, nido, granate | ognuno cambia un esito di almeno 10 punti | 3 |
| A pari costo ogni tipo batte almeno uno al 65% e perde con almeno uno al 65%; nessuno sopra il 60% di media | sempre | 3 |
| Banda colpita allo scoperto cerca riparo entro 3 s | 90% | 5 |
| Qualità 3+ tenta l'aggiramento entro 40 s; qualità 1-2 inchioda e carica | 70% | 5 |
| Ripiega a perdite del 60% o morale sotto 30, poi si riorganizza | 95% | 5 |
| Carro avvistato: il comandante manda i lanciarazzi entro due pensieri | 80% | 5 |
| Banda ferma in ingaggio senza sparare né muoversi per più di 20 s | meno del 3% | 5 |
| Ondata che entra a meno di 60 m dal carro o da una squadra | mai | 5 |
| L'Orda sa solo ciò che ha visto o sentito | sempre | 5 (c'è già la prova `knowledge`) |
| Gradi: Esperto al settore 2, Veterano al 3, Élite al 4-5 (D-5) | anche con il doppio dei predoni | 6 |
| Un grado vale circa +15% misurato, più un'abilità del mestiere | — | 6 |
| Combinazioni (esploratore + cecchino, mitragliere + fucilieri, geniere + mitragliere, carro + anticarro, carro + squadra) | almeno 20 punti in più dello stesso valore senza combinazione | 6 |
| Perdere una squadra di 4 a metà corsa | il settore dopo cala di 10-15 punti | 6 |
| Perdere tutte le squadre | col solo carro almeno il 25%; entro 10 punti in tre o quattro settori (D-4) | 6 |
| Passare il settore con l'esercito atteso | dal 75% al primo al 55% all'ottavo (D-2) | 7 |
| Bilancio di forza dell'Orda per settore | da 1,2 a 1,8 volte il valore atteso del nostro esercito | 7 |
| Fluidità con 90 predoni sulla mappa, qualità «bassa» sull'iGPU | come oggi con 60 | 7 |

## Limiti del banco

- Il campo è piatto; i ripari sono blocchi di altezza fissa.
- I nostri eseguono un ordine fisso (fermi, teniamo, assaltiamo) con la loro IA: il banco misura le unità e l'Orda,
  non la bravura di chi gioca.
- Non gioca ancora i mestieri dei nostri, la loro ricerca del riparo, i mezzi e il cannone del carro.
- Le bombe non fanno crateri.

## Come si cambia un numero

1. Si cambia un valore in `config/*.toml` o `data/base/rules/*.toml`, mai nel codice.
2. Si rigira il banco: `cargo run --profile fast -- --banco production/qa/banco/<data>`.
3. Si guarda che i rossi corretti diventino verdi e che nessun verde diventi rosso.
4. Nel commit si scrivono i valori prima e dopo, e le righe che cambiano colore.
