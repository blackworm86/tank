# Combattimento sfoltito · 17 dicembre 2026

Prove della scelta del direttore sul punto 7 della revisione di giocabilità (design/interfaccia-v01.md, «Combattimento
sfoltito»). Le foto «prima» sono quelle della revisione: `production/qa/evidence/revisione-2026-12-17/`.

- `sandbox-attivi/att-027s.png` contro `revisione-2026-12-17/sandbox-attivi/att-027s.png`: spariti i coni bianchi dei
  predoni; la scheda della banda sotto la radio; il segno della squadra 1 (morale, numero, soppressione) con l'occhio a
  destra. Corsa: `RUSTLINE_SANDBOX_QA=<cartella> RUSTLINE_SANDBOX_QA_SCENARIO=attivi rustline --sandbox`, registro in
  `corsa.txt`.
- `campagna/`: `--campaign` lanciato due volte sulla stessa cartella. Obiettivo sotto la minimappa (tempo dell'Orda in
  giallo, campo e distanza); una sola scheda di banda, dentro lo schermo. Le linee bianche e blu e la riga «COMANDANTE
  ORDA» sono segni di sviluppo che questa corsa accende (F3), come nella revisione.
- `hud/porting-interfaccia-a-hud.png`: la squadra non scelta porta solo il suo segno.
- `aids/porting-gap-radio-piano.png`: in pausa tattica icone, scudi e barre di ogni uomo, il segno sopra (grigio: la
  squadra 2 è fuori portata radio). `aids/porting-gap-scudi-squadra.png`: lo scudo di squadra solo sulla squadra scelta.
  La corsa `--aids` esce con 1 per due controlli che fallivano già nella revisione («scheda sul posto, non segue»,
  «0 predoni soppressi»).
