# Niente corona sulle strutture dell'Orda (21 dicembre 2026)

Il direttore: «Togli la corona». Prima ogni mezzo dell'Orda con un titolo prendeva l'icona «capo». Deposito e posto
radio sono mezzi fermi (`unit.depot`, tratto `inert`) con un titolo, quindi avevano la corona
(`production/qa/evidence/generale-g5c/g5c-verde-base.png`).

Ora le strutture (tratto `inert`) non hanno icona di tipo, e la scritta del titolo resta. La corona va solo sul mezzo
di un signore della guerra. Il carro del capo tiene `carro_capo`. La regola è `veh_icon` in
`src/presentation/unit_marks.rs`.

`corona-deposito.png`: un deposito dell'Orda con la scritta «DEPOSITO» e sopra nessuna icona. È la prova P10 con
filtro acceso:

    RUSTLINE_P10=<prefisso> RUSTLINE_BASE=1 cargo run --features dev -- --moduli --test

Prova automatica: `the_crown_goes_over_a_warlords_vehicle_and_never_over_a_depot_or_the_radio_post` in
`tests/unit_marks.rs`. L'ho vista fallire con la regola vecchia (la corona sul posto radio).
