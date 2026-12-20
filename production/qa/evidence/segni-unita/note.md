# Segni sulle unità: sopra la testa, la barra sotto i piedi (20 dicembre 2026)

Richiesta del direttore: «le icone del tipo e di status (rotta, resa ecc) devono stare tutte SOPRA la testa del
soldato, in modo da mostrare completamente il modello; sposta invece la barra della vita SOTTO al modello. La barra
della vita si deve vedere anche sotto ai soldati amici, e al carro del giocatore».

Foto in gioco a 1920×1080, con il filtro pixel acceso (di base) e la pausa tattica (si vedono le icone di tutti i
nostri). Le ha scattate la vetrina dei segni (`RUSTLINE_AI_VETRINA=1`, `--ai`): quattro bande negli stati «?» giallo,
«?» rosso, «!», rotta (freccia); una banda di tre arresa (bandiera bianca, presa in consegna a metà); la nostra
squadra con un uomo scosso; il carro ferito al 70%; un mezzo dell'Orda.

Sopra la testa una riga sola (seconda decisione del direttore, stesso giorno): il tipo centrato sulla testa, gli stati
a destra a passo fisso, con le icone 16 × 16 del direttore (rifatte le foto dopo averle collegate). Per i nostri: tipo,
«!» dello scosso, croce verde «in cura» (un uomo curato), scudo. Per i predoni in pausa tattica: tipo, poi il segno
della banda («?» giallo, «?» rosso, «!», freccia, bandiera) e la radio. La presa in consegna è la barra bianca sotto
la barra della salute del capo arreso.

| Foto | Zoom | Unità grandi | Cosa mostra |
|---|---|---|---|
| `segni-vicino-grandi.png` | vicino (35 m) | sì | segni delle bande e bandiera sopra i capi, barre rosse sotto i piedi dei predoni e la barra bianca della presa sotto quella del capo arreso, la riga dei nostri sopra le teste (anche col fucile alzato), barre verdi sotto i piedi |
| `segni-lontano-grandi.png` | lontano (160 m) | sì | tutta la scena: in più il carro con la sua barra verde sotto e il mezzo dell'Orda con la barra rossa sotto |
| `segni-vicino-normali.png` | vicino | no | gli stessi segni seguono le figure più piccole |
| `segni-carro-vicino.png` | vicino, sul carro | sì | la barra del carro sotto lo scafo |

Prova automatica: `tests/unit_marks.rs`. Usa la camera del gioco ai due capi dello zoom, con e senza unità grandi, e
prova l'uomo in piedi e accucciato, un camion, il capo e il carro con il cannone girato e l'antenna, in cinque punti
dello schermo. Ogni icona deve stare sopra la figura e ogni barra sotto, senza coprire un punto del modello; ogni
icona caricata dev'essere un PNG 16 × 16 sul disco. Con la
regola vecchia (icona a 2,5 m sui piedi) la prova dell'uomo fallisce; l'ho vista fallire prima della correzione.
