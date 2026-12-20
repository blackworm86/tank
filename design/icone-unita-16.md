# Icone sopra le unità, 16×16: le decisioni del direttore

Le icone stanno sopra la testa in una riga: prima il tipo, a destra gli stati (direttore, 2026-12-20). Tutte 16×16.

- **Icone del tipo:** quadrato nero arrotondato, segno bianco, bordo bianco, come `assets/ui/v01/Units_Small.png`.
- **Icone di stato:** segno colorato senza sfondo, con contorno nero di 1 pixel, come `Enemy_*.png`.

Le risposte del direttore, una per icona:

1. **Lanciafiamme** (tipo): fiammella, **arancione** invece che bianca.
2. **Mortaio** (tipo): arco bianco a campana (la traiettoria) dal basso a sinistra, con un puntino pieno dove cade.
3. **Kamikaze** (tipo): bomba tonda bianca piena, miccia corta in alto a destra con una scintilla in punta.
4. **Cane** (tipo): testa bianca di profilo verso destra, muso allungato, orecchio a punta, occhio nero di 1 pixel.
5. **Capo dell'Orda con nome** (tipo): corona bianca a tre punte storte, di rottami, larga 10 pixel.
6. **Carro del giocatore:** nessuna icona («Il carro del giocatore non ha bisogno di nessuna icona»); solo la barra della vita sotto.
7. **Mezzi dell'Orda:** un'icona per tipo (moto, buggy, tecnica, camion corazzato, carro di rottami, semovente, carro del capo).
   - 7a **Moto:** bianca di lato, due ruote tonde vuote, telaio in diagonale, manubrio in alto a destra.
   - 7b **Buggy:** bianco di lato, due ruote grandi, telaio basso, rollbar ad arco sopra.
   - 7c **Tecnica:** pick-up bianco di lato, cabina a sinistra, cassone a destra con la mitragliera puntata in alto a destra.
   - 7d **Camion corazzato:** bianco di lato, alto e squadrato, tre ruote, cassone chiuso a piastre con due feritoie nere.
   - 7e **Carro di rottami:** bianco di lato, cingoli, torretta e cannone corto, sagoma irregolare con una piastra storta e un rattoppo nero.
   - 7f **Semovente:** scafo cingolato bianco basso senza torretta, di lato, cannone lungo alzato a circa 30° verso destra.
   - 7g **Carro del capo:** carro grande bianco di lato, torretta alta, cannone lungo, piccola corona a tre punte sopra la torretta.
8. **Nostri mezzi di trasporto:** un'icona per tipo (jeep, camion, semicingolato).
   - 8a **Jeep:** bianca scoperta di lato, due ruote, parabrezza verticale davanti, ruota di scorta dietro; più bassa del buggy, senza rollbar.
   - 8b **Camion:** bianco di lato, cabina a sinistra, tre ruote, cassone con telone ad arco (diverso dal camion a piastre dell'Orda).
   - 8c **Semicingolato:** bianco di lato, una ruota davanti a sinistra e un cingolo corto dietro, vano scoperto a sponde basse.
9. **Non combattenti delle fazioni:** un'icona per tipo (guaritrice, mercante, lettore).
   - 9a **Guaritrice:** foglia bianca con la nervatura nera al centro (non la croce del medico).
   - 9b **Mercante:** moneta, cerchio bianco con un segno nero al centro (un bullone: i rottami sono la moneta del gioco).
   - 9c **Lettore dei Ratti:** libro aperto bianco, due pagine a V larga, costola al centro, due righe nere per pagina.
10. **Allerta** (stato): il «!» rosso di `Enemy_Alert` rifatto uguale a 16×16, asta di 2 pixel e punto 2×2, contorno nero.
11. **Indaga** (stato): il «?» giallo di `Enemy_Investigate` rifatto uguale a 16×16; rosso quando la banda cerca.
12. **Inchiodato** (stato): un **pugno girato verso il basso**, rosso con contorno nero (sostituisce la freccia in giù).
13. **In ritirata** (stato): la freccia bianca di `Enemy_Retreat` rifatta uguale a 16×16, asta di 2 pixel, punta di 7; ruota verso dove la banda scappa.
14. **Radio che trasmette** (stato): le onde gialle di `Enemy_Radio` rifatte uguali a 16×16, 4 fotogrammi (punto, poi 1, 2, 3 onde), onde di 1 pixel, contorno nero.
15. **Occhio, stai per essere scoperto** (stato, sulle nostre squadre e sul carro): `Eye_Detection` rifatto uguale a 16×16, 5 fotogrammi da chiuso a spalancato.
16. **Resa** (stato): bandiera bianca su un'asta, drappo che sventola verso destra, contorno nero. La presa in consegna (4 s) è una **barra a parte, bianca, sotto la barra della salute**.
17. **Fuori portata radio:** nessuna icona; basta la squadra grigia nella sua scheda, come oggi.
18. **In cura** (stato): piccola croce verde (il verde della barra della salute) con contorno nero, finché la cura dura.
19. **Segno di fazione:** nessuna icona; bastano i colori dei vestiti.
20. **Potere psionico attivo:** da decidere quando si costruisce il Culto.

## Prima bozza (2026-12-20)

Disegnate dal coordinamento in `assets/ui/v01/icone16/` (34 file, un PNG per icona; radio e occhio un file per fotogramma), griglia in `design/icone-unita-16-griglia.png`, script `tools/icone16/disegna.py`. Il direttore: «Comincia a implementarle, le sistemerò poi io». Da qui in avanti i file si ritoccano a mano: non rilanciare lo script sopra i suoi ritocchi.
