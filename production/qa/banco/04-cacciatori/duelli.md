# Banco di prova: duelli

Un nostro uomo contro un predone, fermi uno di fronte all'altro alla distanza detta, il predone già in ingaggio.
Ogni casella: quante volte su 100 vince il nostro (predone abbattuto o messo in fuga; un pareggio vale mezzo).
`*`: più di una partita su cinque non è finita entro 90 s.

200 partite per casella, seme 1955; errore di circa 7 punti.

Non giocati qui: i mestieri dei nostri (cure, sacchi, nido, granate, razzo dell'anticarro), la loro ricerca del riparo, mezzi. Vedi `src/bench.rs`.

## Grado Base · riparo nessuno · 10 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 50 | 100 | 0 | 13 | 100 | 98 | 0 | 0 | 4 |
| Fuciliere | 92 | 100 | 0 | 35 | 100 | 100 | 0 | 0 | 26 |
| Esploratore | 80 | 100 | 0 | 24 | 100 | 100 | 0 | 0 | 21 |
| Mitragliere | 100 | 100 | 66 | 86 | 100 | 100 | 0 | 6 | 98 |
| Cecchino | 71 | 93 | 21 | 40 | 100 | 98 | 14 | 19 | 22 |
| Medico | 36 | 99 | 0 | 3 | 100 | 94 | 0 | 0 | 4 |
| Geniere | 78 | 100 | 0 | 21 | 100 | 100 | 0 | 0 | 20 |
| Operatore radio | 76 | 100 | 0 | 26 | 100 | 100 | 0 | 0 | 19 |

## Grado Base · riparo nessuno · 20 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 50 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 3 |
| Fuciliere | 92 | 100 | 0 | 24 | 3 | 100 | 0 | 6 | 36 |
| Esploratore | 80 | 100 | 0 | 14 | 0 | 100 | 0 | 2 | 29 |
| Mitragliere | 100 | 100 | 66 | 100 | 90 | 100 | 90 | 82 | 100 |
| Cecchino | 88 | 98 | 48 | 68 | 70 | 100 | 40 | 42 | 44 |
| Medico | 0 | 98 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| Geniere | 77 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 28 |
| Operatore radio | 74 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 21 |

## Grado Base · riparo nessuno · 35 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 48 | 100 | 0 | 24* | 0 | 0 | 0 | 0 | 7 |
| Fuciliere | 86 | 100 | 0 | 27* | 6 | 0 | 0 | 3 | 38 |
| Esploratore | 82 | 100 | 0 | 24* | 0 | 0 | 0 | 2 | 22 |
| Mitragliere | 100 | 100 | 66 | 24* | 100 | 0 | 100 | 98 | 100 |
| Cecchino | 98 | 100 | 74 | 94 | 94 | 100 | 71 | 82 | 77 |
| Medico | 0 | 99 | 0 | 24* | 0 | 0 | 0 | 0 | 5 |
| Geniere | 72 | 100 | 0 | 26* | 0 | 0 | 0 | 0 | 24 |
| Operatore radio | 84 | 100 | 0 | 24* | 0 | 0 | 0 | 0 | 23 |

## Grado Base · riparo pesante · 10 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 50 | 96 | 0 | 74 | 78* | 80* | 0 | 0 | 4 |
| Fuciliere | 82 | 100 | 0 | 94 | 98 | 99 | 0 | 0 | 19 |
| Esploratore | 71 | 99 | 0 | 86 | 95 | 98 | 0 | 0 | 12 |
| Mitragliere | 100 | 100 | 100 | 98 | 100 | 100 | 0 | 4 | 96 |
| Cecchino | 77 | 89* | 22 | 45 | 88* | 88* | 6 | 4 | 4 |
| Medico | 36* | 90 | 0 | 80 | 68* | 73* | 0 | 0 | 2 |
| Geniere | 71 | 99 | 0 | 90 | 95 | 96 | 0 | 0 | 8 |
| Operatore radio | 77 | 100 | 0 | 88 | 96 | 97 | 0 | 0 | 8 |

## Grado Base · riparo pesante · 20 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 37* | 50* | 0 | 2 | 50* | 50* | 0 | 0 | 12 |
| Fuciliere | 82 | 99 | 0 | 28 | 89* | 95 | 0 | 0 | 33 |
| Esploratore | 70* | 98 | 0 | 21 | 83* | 85* | 0 | 0 | 20 |
| Mitragliere | 100 | 100 | 70 | 97 | 100 | 100 | 14 | 48 | 99 |
| Cecchino | 94 | 96 | 20 | 72 | 98 | 98 | 18 | 14 | 13 |
| Medico | 39* | 50* | 0 | 3 | 50* | 50* | 0 | 0 | 2 |
| Geniere | 34* | 50* | 0 | 5 | 50* | 50* | 0 | 0 | 24 |
| Operatore radio | 38* | 50* | 0 | 2 | 50* | 50* | 0 | 0 | 28 |

## Grado Base · riparo pesante · 35 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 100 | 100 | 0 | 48* | 100 | 50* | 0 | 0 | 12 |
| Fuciliere | 100 | 100 | 0 | 48* | 100 | 50* | 0 | 2 | 38 |
| Esploratore | 100 | 100 | 0 | 48* | 100 | 50* | 0 | 0 | 29 |
| Mitragliere | 100 | 100 | 100 | 48* | 100 | 50* | 72 | 76 | 100 |
| Cecchino | 100 | 100 | 64 | 97 | 100 | 100 | 48 | 41 | 28 |
| Medico | 32* | 100 | 0 | 49* | 50* | 50* | 0 | 0 | 2 |
| Geniere | 100 | 100 | 0 | 48* | 100 | 50* | 0 | 0 | 26 |
| Operatore radio | 98 | 100 | 0 | 48* | 100 | 50* | 0 | 0 | 26 |

## Grado Élite · riparo nessuno · 10 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 43 | 100 | 0 | 6 | 100 | 98 | 0 | 0 | 5 |
| Fuciliere | 100 | 100 | 0 | 82 | 100 | 100 | 0 | 0 | 78 |
| Esploratore | 100 | 100 | 0 | 70 | 100 | 100 | 0 | 0 | 70 |
| Mitragliere | 100 | 100 | 90 | 100 | 100 | 100 | 8 | 26 | 100 |
| Cecchino | 90 | 100 | 32 | 64 | 100 | 100 | 26 | 22 | 24 |
| Medico | 89 | 100 | 0 | 27 | 100 | 100 | 0 | 0 | 20 |
| Geniere | 100 | 100 | 0 | 67 | 100 | 100 | 0 | 0 | 69 |
| Operatore radio | 100 | 100 | 0 | 67 | 100 | 100 | 0 | 0 | 67 |

## Grado Élite · riparo nessuno · 20 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 44 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 6 |
| Fuciliere | 100 | 100 | 0 | 64 | 17 | 100 | 0 | 10 | 84 |
| Esploratore | 99 | 100 | 0 | 54 | 4 | 100 | 0 | 4 | 72 |
| Mitragliere | 100 | 100 | 86 | 100 | 99 | 100 | 100 | 99 | 100 |
| Cecchino | 100 | 100 | 56 | 90 | 86 | 100 | 54 | 46 | 48 |
| Medico | 0 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 29 |
| Geniere | 100 | 100 | 0 | 0 | 0 | 0 | 0 | 1 | 73 |
| Operatore radio | 100 | 100 | 0 | 0 | 0 | 0 | 0 | 1 | 80 |

## Grado Élite · riparo nessuno · 35 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 51 | 100 | 0 | 22* | 0 | 0 | 0 | 0 | 8 |
| Fuciliere | 100 | 100 | 0 | 40* | 22 | 0 | 1 | 16 | 84 |
| Esploratore | 100 | 100 | 0 | 40* | 4 | 0 | 0 | 1 | 68 |
| Mitragliere | 100 | 100 | 88 | 39* | 100 | 0 | 100 | 100 | 100 |
| Cecchino | 100 | 100 | 80 | 100 | 96 | 100 | 91 | 92 | 86 |
| Medico | 0 | 100 | 0 | 44* | 0 | 0 | 0 | 0 | 21 |
| Geniere | 100 | 100 | 0 | 40* | 4 | 0 | 0 | 0 | 69 |
| Operatore radio | 99 | 100 | 0 | 39* | 1 | 0 | 0 | 0 | 76 |

## Grado Élite · riparo pesante · 10 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 44* | 95 | 0 | 75 | 79* | 79* | 0 | 0 | 2 |
| Fuciliere | 100 | 100 | 4 | 99 | 100 | 100 | 0 | 0 | 73 |
| Esploratore | 98 | 100 | 0 | 97 | 100 | 100 | 0 | 0 | 60 |
| Mitragliere | 100 | 100 | 100 | 100 | 100 | 100 | 8 | 14 | 100 |
| Cecchino | 92 | 93 | 36 | 80 | 91 | 93 | 8 | 5 | 8 |
| Medico | 84* | 98 | 0 | 94 | 87* | 91 | 0 | 0 | 20 |
| Geniere | 99 | 100 | 2 | 98 | 100 | 100 | 0 | 0 | 61 |
| Operatore radio | 100 | 100 | 0 | 98 | 99 | 100 | 0 | 0 | 68 |

## Grado Élite · riparo pesante · 20 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 35* | 50* | 0 | 5 | 50* | 50* | 0 | 0 | 10 |
| Fuciliere | 98 | 100 | 0 | 66 | 98 | 99 | 0 | 2 | 86 |
| Esploratore | 95 | 99 | 0 | 57 | 95 | 95 | 0 | 2 | 75 |
| Mitragliere | 100 | 100 | 96 | 100 | 100 | 100 | 86 | 82 | 100 |
| Cecchino | 100 | 100 | 20 | 85 | 99 | 100 | 23 | 16 | 11 |
| Medico | 49* | 50* | 0 | 11* | 50* | 50* | 0 | 0 | 36 |
| Geniere | 48* | 50* | 0 | 11* | 50* | 50* | 0 | 0 | 79 |
| Operatore radio | 48* | 50* | 0 | 9 | 50* | 50* | 0 | 0 | 82 |

## Grado Élite · riparo pesante · 35 m

| Nostro | Predone | Straccione | Mitragliere predone | Cecchino predone | Razziere | Mortaista predone | Lanciafiamme | Kamikaze | Cane dell'Orda |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recluta | 99 | 100 | 0 | 48* | 100 | 50* | 0 | 0 | 10 |
| Fuciliere | 100 | 100 | 1 | 49* | 100 | 50* | 1 | 18 | 84 |
| Esploratore | 100 | 100 | 0 | 50* | 100 | 50* | 0 | 4 | 82 |
| Mitragliere | 100 | 100 | 100 | 50* | 100 | 50* | 100 | 96 | 100 |
| Cecchino | 100 | 100 | 80 | 100 | 100 | 100 | 62 | 47 | 42 |
| Medico | 48* | 100 | 0 | 50* | 50* | 50* | 0 | 0 | 26 |
| Geniere | 100 | 100 | 0 | 50* | 100 | 50* | 0 | 2 | 75 |
| Operatore radio | 100 | 100 | 0 | 50* | 100 | 50* | 0 | 2 | 73 |

