# Tasti e mouse: inventario (7 dicembre 2026)

Questi sono tutti i tasti che il gioco legge, presi dal codice (`src/`) e dalla tabella degli ordini
(`config/orders.toml`). Le righe segnate ⚠ sono conflitti: lo stesso tasto fa due cose. Va riorganizzato con il
direttore.

## In partita, guidando il carro

| Tasto | Cosa fa |
|---|---|
| W/S o ↑/↓ | avanti, indietro |
| A/D o ←/→ | gira il carro |
| Bloc Maiusc | passo o veloce |
| Mouse | mira la torretta |
| Click sinistro | spara il cannone |
| Click destro (tenuto) | mitragliatrice coassiale ⚠ |
| Tab | cambia colpo (HE, AP, INC) ⚠ |
| Shift (tenuto) | mira multipla: cannone e coassiale fermi; arma un sistema attivo ⚠ |
| 1-6 | sistemi attivi del carro ⚠ |
| Rotella | zoom |
| Q / E | ruota la telecamera ⚠ |
| Invio | esce dal settore, all'uscita ⚠ |
| K | schermata del carro |
| G | mappa del settore, poi della regione ⚠ |
| P o Esc | pausa ⚠ (Esc) |
| M | audio sì/no |
| F1 | pannello dei tasti |
| F2 | statistiche di sviluppo |
| F3 | sfere dell'IA (sviluppo) |

## Ordini: in pausa tattica (Spazio) o tenendo F (radio)

| Tasto | Cosa fa |
|---|---|
| Spazio | pausa tattica sì/no ⚠ |
| F (tenuto) | radio: ordini senza pausa |
| Click sinistro, riquadro | sceglie le squadre |
| 1-9 | sceglie la squadra; con Shift la aggiunge ⚠ |
| ` (tasto a sinistra di 1) | sceglie tutte le squadre |
| Alt + 1-9 | riforma: gli uomini scelti nella squadra N |
| Click destro | ordine sul bersaglio ⚠ |
| Click destro + trascina | ordine con settore |
| Click destro tenuto | menu delle alternative |
| Shift + ordine | in coda ⚠ |
| G | segui il carro ⚠ (fuori dagli ordini è la mappa) |
| Z | fermi qui |
| R | imboscata ⚠ |
| C | al riparo ⚠ |
| B | sali o scendi dal carro o dal mezzo |
| E | speciale del ruolo ⚠ (fuori dagli ordini ruota la telecamera) |
| X | postura: prudente, normale, aggressiva |
| V (tenuto, poi lasciato) | piano: gli ordini aspettano e partono insieme |
| Esc | annulla lo speciale armato o chiude il menu ⚠ |
| W/A/S/D (in pausa) | sposta la telecamera |

## Menu degli ordini (aperto)

| Tasto | Cosa fa |
|---|---|
| ↑/↓, Tab, Shift+Tab | scorre le voci ⚠ (Tab) |
| Invio o Spazio | sceglie ⚠ |
| 1-9 | sceglie la voce N ⚠ |
| Esc | chiude ⚠ |

## Schermate e menu

| Dove | Tasti |
|---|---|
| Titolo | frecce per il mezzo, C continua la run ⚠, Invio nuova run |
| Pausa | P o Esc riprende, Q salva ed esce al menu ⚠ |
| Officina | 1-3 schede, Invio o Esc parte, Backspace torna indietro |
| Viaggio | C o Esc |
| Mappa della campagna | 1-9 scelgono la tappa |
| Incontri | 1-9 scelgono la risposta, Invio continua |
| Fine partita | R o Invio ricomincia ⚠ |

## Conflitti

1. **E:** ruota la telecamera, e negli ordini dà lo speciale del ruolo.
2. **G:** apre la mappa, e negli ordini vuol dire «segui il carro».
3. **1-6 / 1-9:** in partita sono i sistemi attivi; in pausa scelgono le squadre; nel menu scelgono la voce.
4. **Shift:** mette in coda gli ordini, tiene ferma la mira multipla e arma i sistemi attivi.
5. **Invio:** esce dal settore, sceglie nel menu degli ordini e ricomincia a fine partita.
6. **Spazio:** dà la pausa tattica, e nel menu sceglie la voce.
7. **Esc:** apre la pausa, annulla lo speciale e chiude il menu.
8. **R:** imboscata, e a fine partita ricomincia.
9. **C:** al riparo, e sul titolo continua la run.
10. **Tab:** cambia colpo, e nel menu scorre le voci.
11. **Q:** ruota la telecamera, e nella pausa salva ed esce.
12. **Click destro:** guidando spara la coassiale; negli ordini dà l'ordine.
