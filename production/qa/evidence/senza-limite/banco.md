# Banco: armi senza limite di colpi, prima e dopo (2026-12-20)

Il direttore: «Vorrei provare a togliere il limite di proiettili alle armi. Lo gestiremo con diversi cooldown».

Stesso eseguibile, stessi dati, stessi semi. Cambia solo l'interruttore `rules.tank_weapons.ammo_limited`: 1 è il gioco di prima, 0 è la prova (di base). `rustline --banco`, 200 prove per duello e scontro, 100 corse da 8 settori.

## Cosa non cambia

Duelli, scontri e tappe sono identici riga per riga. Lì il carro non spara il cannone, o lo spara una volta sola.

## Cosa cambia: la corsa col cannone usato bene

| Settore | Passato, con il limite | Passato, senza limite | Carro perso all'uscita, con / senza |
|---:|---:|---:|---:|
| 1 | 100% | 100% | 0% / 0% |
| 2 | 93% | 100% | 11% / 0% |
| 3 | 86% | 100% | 19% / 0% |
| 4 | 74% | 100% | 23% / 0% |
| 5 | 81% | 100% | 20% / 0% |
| 6 | 79% | 100% | 15% / 0% |
| 7 | 55% | 100% | 36% / 0% |
| 8 | 52% | 100% | 39% / 0% |

Corse finite: **11%** con il limite, **100%** senza.

Obiettivi del banco: **62 verdi su 75** con il limite, **60 su 75** senza.

| Obiettivo | Con il limite | Senza limite |
|---|---|---|
| P6, settore 4 da giocatore medio (62–80%) | 🔴 61% | 🟢 74% |
| P10, settore 3 da giocatore medio (74–88%) | 🟢 75% | 🟢 82% |
| P4, il carro da solo passa il settore (25–100%) | 🟢 76% | 🟢 100% |
| P3, Élite al quarto o quinto settore | 🟢 5 | 🟢 4 |
| P7, settore 6 col cannone usato bene (65–88%) | 🟢 79% | 🔴 100% |
| P8, settore 7 col cannone usato bene (45–70%) | 🟢 55% | 🔴 100% |
| P9, l'ultima difesa col cannone usato bene (45–80%) | 🟢 52% | 🔴 100% |

## La cadenza del 75 mm non basta a frenarlo

Il banco spara il cannone di serie, il 75 mm, ogni `reload_s × free_reload_k`. Ho provato tre cadenze più lente, solo per misurare. Nei dati il 75 mm resta a ×1.

| 75 mm senza limite | Ricarica | Corse finite | P7 / P8 / P9 |
|---|---|---|---|
| ×1 (nei dati) | 3 s | 100% | 100% / 100% / 100% |
| ×1,5 | 4,5 s | 100% | 100% / 100% / 100% |
| ×2 | 6 s | 100% | 100% / 100% / 100% |
| ×3 | 9 s | 100% | 100% / 100% / 100% |

Con il limite il cannone si spendeva lungo la corsa: negli ultimi settori la rastrelliera era vuota. Senza limite ogni scontro comincia con il cannone pieno, e anche un colpo ogni 9 s basta a vincere. Il freno vero era il conto dei colpi, non la ricarica. Le rosse P7–P9 stanno con C1, C3 e U4: si tarano dopo la nuova IA dell'Orda (decisione del direttore, 2026-12-20).

## Le cadenze di partenza nei dati

`free_reload_k` in `data/base/weapons.toml`: obice, lancia-mine e i due missili ×1,5; mortaio, cannone a gas e lanciarazzi ×1,25; 105 mm, 120 mm e doppia canna ×1,15; alta velocità ×1,1. Le altre armi restano ×1. La Gatling ha già il calore, il tamburo la pausa del caricatore. La coassiale resta com'era, con il calore. Il banco non spara armi pesanti, perciò questi valori non sono misurati: sono un punto di partenza da provare in gioco.

## In gioco (foto in questa cartella, filtro pixel acceso)

- `senza-limite-scontro.png`: una banda di sei predoni a 22 m contro il 75 mm. Le quattro caselle AP, HE, FR e IN sono senza numero.
- `senza-limite-pannello-dopo.png`: il 75 mm tenuto 120 s ha sparato 41 colpi contro una rastrelliera di 30, spendendo 0 Colpi. Le caselle sono ancora tutte accese.
- `senza-limite-filoguidato.png`: la riga del missile dice «Missile pronto», non il conto dei missili.
- `senza-limite-obice.png`: l'obice al livello 3, «In batteria» tra un tiro e l'altro (il fumo è dei suoi colpi).
- `senza-limite-officina.png`: l'officina. «Colpi: senza limite, a ricarica», nessun acquisto, la rastrelliera extra non è tra i sistemi.
