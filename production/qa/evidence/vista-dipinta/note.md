# Vista dipinta sul terreno · 17 dicembre 2026

Richiesta del direttore: i coni di vista sul terreno e sugli elementi che toccano, con punti ciechi e coperture, e un
velo per la gittata effettiva delle armi dei nostri (design/interfaccia-v01.md, «Vista dipinta sul terreno»).

- `squadra-scelta-fasce.png`: la squadra 1 (blu) dipinge dal suo occhio; più forte entro la gittata di ogni uomo, più
  tenue oltre; dietro il carro e i rilievi il terreno resta scoperto; a destra le facce del palazzo prese in colore.
- `pausa-tutte-le-squadre.png`: in pausa tattica tutte le squadre in portata radio (le facce alte della torre
  dell'acqua sono i muri che la squadra vede).
- `cono-predone-sul-terreno.png`, `cono-predone-zoom.png`: il cono giallo del predone che nota la squadra, sul terreno
  e sui muri, coi buchi dove case e carro coprono. Prima era fatto di linee nell'aria:
  `combattimento-sfoltito/sandbox-attivi/att-027s.png`.
- `squadra-fuori-radio-non-dipinta.png`: la squadra 2 è fuori portata radio (segno grigio): non si sa cosa vede e non
  si dipinge.
- Fotogramma, scontro «attivi» del sandbox (`RUSTLINE_SANDBOX_QA_SCENARIO=attivi`), due coppie di corse con e senza
  (`view_paint = false`): 17,09 contro 15,01 ms e 18,29 contro 17,71 ms medi; p99 33,1/33,4 e 32,7/33,3. La
  differenza fra corse uguali è di 1-2 ms: il costo sta sotto il millisecondo, i picchi non cambiano. Non misurato con
  T acceso (tutti i coni dei predoni).
- La corsa `--aids` esce con 1 per i due controlli che fallivano già prima («scheda sul posto, non segue»,
  «0 predoni soppressi»).
