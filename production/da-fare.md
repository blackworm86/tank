# Da fare: le richieste del direttore non ancora assegnate

Il coordinamento tiene qui le richieste finché una sessione non le prende. Quando una voce viene assegnata, accanto si
scrive a quale sessione. Quando è pubblicata, si scrive il commit; la voce si toglie al giro dopo.

## Corpi e tracce (direttore, 2026-12-20)

Pubblicate tutte e tre in a85c9dc9 (sessione «Corpi e tracce»): tracce in 60 s, cadaveri che affondano dopo 90 s, morti per esplosione, fuoco e schiacciamento.

1. **I cadaveri devono sparire dopo un po'.** Oggi restano tutti sulla mappa. `src/systems/infantry.rs` li fa solo
   scendere a terra (`corpse_fall_m_s`) e nessuno li toglie. Serve un tempo nei dati: passato quel tempo, il corpo
   sbiadisce o affonda e viene tolto. Vale anche per i nemici dell'Orda (`src/horde/mod.rs`).
2. **Morti per esplosione e per schiacciamento.** Mancano le animazioni di morte giuste:
   - **esplosione:** il corpo polverizzato o bruciato, invece della caduta normale;
   - **schiacciamento:** oggi un nemico investito dal carro cade come se fosse stato colpito da un proiettile. Deve
     essere una morte cruenta, con un'esplosione di sangue.

   La regola dello schiacciamento è in `design/regolamento.md`: sopra i 2 m/s, con un margine di 0,35 m.

   Vincoli:
   - gli effetti devono passare dal filtro pixel (F12);
   - il fuoco si fa con i pennacchi di `plumes.rs`, mai con poligoni.
3. **Le tracce dei veicoli nel terreno devono sparire dopo un po'.** Secondo il codice sbiadiscono già in 150 s
   (`fade_s` delle tracce in `config/game.toml`, e `src/systems/treads.rs`), ma il direttore le vede restare. Va
   verificato in gioco se lo sbiadimento funziona davvero, e su quale terreno o a quale qualità grafica non funziona.
