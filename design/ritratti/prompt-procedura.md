# Ritratti: i prompt della procedura per Gemini (Nano Banana 3)

Copia di consultazione: i prompt si usano dallo **Studio asset**, vista «Ritratti · procedura», un passo alla volta. Fonte: `tools/ritratti/scrivi_prompt.py`; fogli da allegare in `riferimento/foglio-*.png` (`tools/ritratti/fogli.py`). Progetto: [../ritratti.md](../ritratti.md).

| Codice | Sesso | Età | Corporatura e cranio | Origine | Fisionomia | Barba |
|---|---|---|---|---|---|---|
| F01 | donna | giovane, 20 | magra, stretto | Nord Europa | viso lungo e stretto, fronte alta, naso dritto e sottile, labbra piccole, lentiggini |  |
| F02 | donna | adulta, 35 | media, medio | Africa occidentale | viso tondo, zigomi forti, naso largo, labbra piene |  |
| F03 | donna | anziana, 60 | robusta, largo | Mediterraneo | viso largo e squadrato, doppio mento, naso aquilino, palpebre pesanti, rughe profonde |  |
| F04 | donna | giovane, 19 | media, medio | Asia orientale | viso a cuore, radice del naso bassa, occhi a palpebra singola, bocca piccola, guance tonde |  |
| F05 | donna | adulta, 32 | magra, stretto | Asia meridionale | viso ovale, grandi occhi a mandorla, naso lungo con gobba, sopracciglia folte, guance scavate |  |
| F06 | donna | adulta, 40 | robusta, largo | Ande (indigena) | viso largo e piatto, zigomi larghi, occhi stretti, naso dritto e largo, collo corto |  |
| F07 | donna | anziana, 58 | magra, stretto | Corno d'Africa | viso lungo e stretto, zigomi alti, naso sottile, occhi infossati, rughe, viso scavato |  |
| F08 | donna | giovane, 24 | robusta, largo | Europa orientale | viso tondo, naso piccolo all'insù, occhi chiari distanti, guance piene |  |
| F09 | donna | adulta, 38 | media, medio | Nord Africa / Medio Oriente | mascella angolosa, naso aquilino forte, sopracciglia arcuate e folte, occhi scuri |  |
| F10 | donna | anziana, 62 | media, medio | Sud-est asiatico | viso largo, naso basso, occhi tondi, labbra piene, mascella squadrata, rughe |  |
| F11 | donna | anziana, 65 | robusta, largo | Nord Europa | viso largo, guance cadenti, labbra piccole, occhi piccoli, naso prominente |  |
| F12 | donna | giovane, 22 | magra, stretto | africana ed europea | viso ovale, lentiggini, naso largo, occhi castano chiaro, collo lungo |  |
| M01 | uomo | giovane, 21 | magro, stretto | Sud Italia | viso stretto, naso lungo, occhi scuri, pomo d'Adamo evidente |  |
| M02 | uomo | adulto, 36 | robusto, largo | Africa centrale | viso molto tondo, naso largo e piatto, labbra piene, collo grosso, orecchie piccole |  |
| M03 | uomo | anziano, 60 | medio, medio | Nord Europa | mascella squadrata, naso rotto e storto, sopracciglia cespugliose, rughe sulla fronte, guance cadenti | sì |
| M04 | uomo | adulto, 33 | magro, stretto | Asia orientale | viso lungo e angoloso, zigomi alti, occhi stretti a palpebra singola, labbra sottili, mento a punta |  |
| M05 | uomo | giovane, 18 | medio, medio | Asia meridionale | viso tondo da ragazzo, grandi occhi scuri, mascella morbida, naso dritto |  |
| M06 | uomo | adulto, 40 | robusto, largo | Polinesia | viso largo, naso largo, arcata sopraccigliare forte, labbra piene, collo grosso | sì |
| M07 | uomo | anziano, 63 | magro, stretto | Medio Oriente | viso lungo e scavato, grande naso adunco, occhi infossati, orecchie grandi | sì |
| M08 | uomo | adulto, 34 | medio, medio | America Latina | viso ovale, bocca larga, mento forte con fossetta, naso medio | sì |
| M09 | uomo | giovane, 23 | robusto, largo | Europa orientale | viso largo e squadrato, occhi piccoli, naso largo e piatto, fronte bassa, collo grosso | sì |
| M10 | uomo | giovane, 20 | medio, medio | Africa occidentale | viso angoloso, zigomi forti, naso largo, fronte alta | sì |
| M11 | uomo | anziano, 61 | robusto, largo | Asia orientale | viso largo e tondo, palpebre gonfie, naso piatto, guance cadenti |  |
| M12 | uomo | anziano, 57 | magro, stretto | Asia centrale | zigomi larghi e piatti, occhi stretti, naso piccolo, mascella angolosa, pelle segnata |  |

## Passo 1 · Fase A · Teste (1 di 6): donna giovane, Nord Europa (già fatta); uomo giovane, Sud Italia; donna adulta, Asia meridionale; uomo adulto, Asia orientale

Allegati: stile.png, foglio-teste-stretto-1.png.

```text
Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
Cell 1: this person is already drawn: leave the cell exactly as it is.
Cell 2: a 21-year-old Southern Italian man, thin build: narrow face, long straight nose, dark eyes, thick eyebrows, prominent Adam's apple, olive skin, thin neck, narrow shoulders. Clean-shaven. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.
Cell 3: a 32-year-old South Asian woman, thin build: oval face, large almond-shaped dark eyes, long nose with a slight bump, thick dark eyebrows, hollow cheeks, medium brown skin, long thin neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 4: a 33-year-old East Asian man, thin build: long angular face, high cheekbones, narrow monolid eyes, thin lips, pointed chin, light skin, thin neck. Clean-shaven. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. Men are clean-shaven unless their description gives them a beard or a moustache, drawn in its natural colour. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2.
```

## Passo 2 · Fase A · Teste (2 di 6): donna anziana, Corno d'Africa; uomo anziano, Medio Oriente; donna giovane, africana ed europea; uomo anziano, Asia centrale

Allegati: stile.png, foglio-teste-stretto-2.png.

```text
Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
Cell 1: a 58-year-old Somali woman, thin build: long narrow face, high sharp cheekbones, narrow thin nose, deep-set eyes, wrinkles around the eyes and mouth, gaunt cheeks, dark brown skin, long thin neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 2: a 63-year-old Middle Eastern man, thin build: gaunt long face, large hooked nose, hollow cheeks, deep-set dark eyes, large ears, deep wrinkles, light brown skin, thin neck. He has a long full beard and moustache, black streaked with grey, reaching the collar. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.
Cell 3: a 22-year-old woman of mixed African and European descent, thin build: oval face, freckles, broad nose, light brown eyes, full lips, light brown skin, long thin neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 4: a 57-year-old Central Asian (Kazakh) man, thin build: wide flat cheekbones, narrow dark eyes, small nose, angular jaw, weathered tan skin with wrinkles, thin neck. Clean-shaven. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. Men are clean-shaven unless their description gives them a beard or a moustache, drawn in its natural colour. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2.
```

## Passo 3 · Fase A · Teste (3 di 6): donna adulta, Africa occidentale; uomo anziano, Nord Europa; donna giovane, Asia orientale; uomo giovane, Asia meridionale

Allegati: stile.png, foglio-teste-medio-1.png.

```text
Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
Cell 1: a 35-year-old West African woman, average build: round face, strong high cheekbones, broad nose, full lips, dark brown eyes, dark brown skin, medium neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 2: a 60-year-old Northern European man, average build: square jaw, broken crooked nose, bushy eyebrows, deep forehead wrinkles, sagging cheeks, small pale eyes, fair weathered skin. He has a full grey beard, short and thick, with a moustache. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.
Cell 3: a 19-year-old East Asian woman, average build: heart-shaped face, low flat nose bridge, monolid dark eyes, small mouth, round soft cheeks, pointed chin, light skin. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 4: an 18-year-old South Asian man, average build: round boyish face, large dark eyes, soft jaw, straight nose, medium brown skin, medium neck. Clean-shaven. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. Men are clean-shaven unless their description gives them a beard or a moustache, drawn in its natural colour. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2.
```

## Passo 4 · Fase A · Teste (4 di 6): donna adulta, Nord Africa / Medio Oriente; uomo adulto, America Latina; donna anziana, Sud-est asiatico; uomo giovane, Africa occidentale

Allegati: stile.png, foglio-teste-medio-2.png.

```text
Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
Cell 1: a 38-year-old North African woman, average build: angular jaw, strong aquiline nose, thick arched eyebrows, dark eyes, defined lips, light brown skin, medium neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 2: a 34-year-old Latin American mestizo man, average build: oval face, wide mouth, strong chin with a cleft, medium nose, dark brown eyes, tan skin, medium neck. He has a thick black moustache, no beard. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.
Cell 3: a 62-year-old Southeast Asian woman, average build: wide face, low flat nose, round dark eyes with wrinkles at the corners, full lips, square jaw, sagging skin under the chin, tan skin. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 4: a 20-year-old West African man, average build: angular face, strong cheekbones, broad nose, high forehead, full lips, dark brown skin, medium neck. He has a neat black goatee: a moustache joined to a small beard on the chin. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. Men are clean-shaven unless their description gives them a beard or a moustache, drawn in its natural colour. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2.
```

## Passo 5 · Fase A · Teste (5 di 6): donna anziana, Mediterraneo; uomo adulto, Africa centrale; donna adulta, Ande (indigena); uomo adulto, Polinesia

Allegati: stile.png, foglio-teste-largo-1.png.

```text
Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
Cell 1: a 60-year-old Mediterranean woman, heavy build: wide square face, double chin, hooked aquiline nose, heavy eyelids, deep lines from nose to mouth, wrinkles on the forehead, olive skin, thick short neck, broad shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 2: a 36-year-old Central African man, heavy build: very round face, broad flat nose, full lips, small ears, very dark brown skin, thick neck, broad heavy shoulders. Clean-shaven. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.
Cell 3: a 40-year-old Indigenous Andean woman, heavy build: broad flat face, very wide cheekbones, narrow dark eyes, straight wide nose, wide mouth, copper-brown skin, short thick neck, broad shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 4: a 40-year-old Polynesian man, heavy build: wide face, broad nose, strong brow ridge, full lips, dark eyes, brown skin, very thick neck, massive shoulders. He has long thick sideburns joined to a short black beard along the jaw. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. Men are clean-shaven unless their description gives them a beard or a moustache, drawn in its natural colour. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2.
```

## Passo 6 · Fase A · Teste (6 di 6): donna giovane, Europa orientale; uomo giovane, Europa orientale; donna anziana, Nord Europa; uomo anziano, Asia orientale

Allegati: stile.png, foglio-teste-largo-2.png.

```text
Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
Cell 1: a 24-year-old Slavic woman, heavy build: round full face, small upturned nose, wide-set pale grey eyes, full cheeks, small mouth, fair skin, thick neck, broad shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 2: a 23-year-old Eastern European man, heavy build: wide square face, small eyes, broad flat nose, low brow, fair skin, thick neck, broad shoulders. He has an unkempt stubble of a few days on the jaw, the chin and above the lip. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.
Cell 3: a 65-year-old Northern European woman, heavy build: broad face, sagging jowls, small lips, small light eyes, prominent nose, deep wrinkles, ruddy fair skin, thick neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.
Cell 4: a 61-year-old East Asian man, heavy build: broad round face, puffy eyelids, flat nose, jowls, thin lips, light tan skin, thick short neck. Clean-shaven. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. Men are clean-shaven unless their description gives them a beard or a moustache, drawn in its natural colour. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2.
```

## Passo 7 · Fase B · Espressioni di F01: donna giovane, Nord Europa

Allegati: foglio-espressioni-F01.png.

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 8 · Fase B · Espressioni di F02: donna adulta, Africa occidentale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 9 · Fase B · Espressioni di F03: donna anziana, Mediterraneo

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 10 · Fase B · Espressioni di F04: donna giovane, Asia orientale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 11 · Fase B · Espressioni di F05: donna adulta, Asia meridionale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 12 · Fase B · Espressioni di F06: donna adulta, Ande (indigena)

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 13 · Fase B · Espressioni di F07: donna anziana, Corno d'Africa

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 14 · Fase B · Espressioni di F08: donna giovane, Europa orientale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 15 · Fase B · Espressioni di F09: donna adulta, Nord Africa / Medio Oriente

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 16 · Fase B · Espressioni di F10: donna anziana, Sud-est asiatico

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 17 · Fase B · Espressioni di F11: donna anziana, Nord Europa

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 18 · Fase B · Espressioni di F12: donna giovane, africana ed europea

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 19 · Fase B · Espressioni di M01: uomo giovane, Sud Italia

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 20 · Fase B · Espressioni di M02: uomo adulto, Africa centrale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 21 · Fase B · Espressioni di M03: uomo anziano, Nord Europa

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 22 · Fase B · Espressioni di M04: uomo adulto, Asia orientale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 23 · Fase B · Espressioni di M05: uomo giovane, Asia meridionale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 24 · Fase B · Espressioni di M06: uomo adulto, Polinesia

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 25 · Fase B · Espressioni di M07: uomo anziano, Medio Oriente

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 26 · Fase B · Espressioni di M08: uomo adulto, America Latina

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 27 · Fase B · Espressioni di M09: uomo giovane, Europa orientale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 28 · Fase B · Espressioni di M10: uomo giovane, Africa occidentale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 29 · Fase B · Espressioni di M11: uomo anziano, Asia orientale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 30 · Fase B · Espressioni di M12: uomo anziano, Asia centrale

Allegati: il foglio del viso di questa testa (lo prepara Claude).

```text
Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
Cell 2: looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn.
Cell 3: looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn.
Cell 4: eyes closed, the eyelids relaxed, as in a blink.
Cell 5: a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down.
Cell 6: shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed.
Cell 7: a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed.
Cell 8: terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open.

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one.
```

## Passo 31 · Fase C · Copricapi (1 di 5): elmetto d'acciaio, come il prototipo, elmetto moderno con occhialoni

Allegati: stile.png, foglio-copricapi-1.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (narrow skull): a steel army helmet like the one in image 1, olive green, with its chin straps hanging down beside the ears; it sits on the skull with its brim at the eyebrows' height, about 6 pixels above the eye marks, and its sides stand 1-2 pixels outside the skull's outline.
Cell 2 (medium skull): a steel army helmet like the one in image 1, olive green, with its chin straps hanging down beside the ears; it sits on the skull with its brim at the eyebrows' height, about 6 pixels above the eye marks, and its sides stand 1-2 pixels outside the skull's outline.
Cell 3 (wide skull): a steel army helmet like the one in image 1, olive green, with its chin straps hanging down beside the ears; it sits on the skull with its brim at the eyebrows' height, about 6 pixels above the eye marks, and its sides stand 1-2 pixels outside the skull's outline.
Cell 4 (narrow skull): a modern combat helmet covered in worn olive cloth, with a pair of dusty goggles strapped on its front above the brim; it sits on the skull with its brim at the eyebrows' height and its sides 1-2 pixels outside the skull's outline.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 32 · Fase C · Copricapi (2 di 5): elmetto moderno con occhialoni, berretto di lana

Allegati: stile.png, foglio-copricapi-2.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (medium skull): a modern combat helmet covered in worn olive cloth, with a pair of dusty goggles strapped on its front above the brim; it sits on the skull with its brim at the eyebrows' height and its sides 1-2 pixels outside the skull's outline.
Cell 2 (wide skull): a modern combat helmet covered in worn olive cloth, with a pair of dusty goggles strapped on its front above the brim; it sits on the skull with its brim at the eyebrows' height and its sides 1-2 pixels outside the skull's outline.
Cell 3 (narrow skull): a tight knitted wool watch cap, dark grey, folded at the edge; it covers the top of the skull down to the middle of the forehead and the tops of the ears, following the skull's outline.
Cell 4 (medium skull): a tight knitted wool watch cap, dark grey, folded at the edge; it covers the top of the skull down to the middle of the forehead and the tops of the ears, following the skull's outline.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 33 · Fase C · Copricapi (3 di 5): berretto di lana, berretto con visiera

Allegati: stile.png, foglio-copricapi-3.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (wide skull): a tight knitted wool watch cap, dark grey, folded at the edge; it covers the top of the skull down to the middle of the forehead and the tops of the ears, following the skull's outline.
Cell 2 (narrow skull): a soft military patrol cap with a short visor, faded olive; it sits on the top of the skull, the visor's lower edge 5 pixels above the eye marks, its sides following the skull's outline.
Cell 3 (medium skull): a soft military patrol cap with a short visor, faded olive; it sits on the top of the skull, the visor's lower edge 5 pixels above the eye marks, its sides following the skull's outline.
Cell 4 (wide skull): a soft military patrol cap with a short visor, faded olive; it sits on the top of the skull, the visor's lower edge 5 pixels above the eye marks, its sides following the skull's outline.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 34 · Fase C · Copricapi (4 di 5): cappello a tesa morbida, bandana sulla testa

Allegati: stile.png, foglio-copricapi-4.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (narrow skull): a soft wide-brimmed olive bush hat, its brim slightly floppy; it sits on the top of the skull, the brim all round at the eyebrows' height and 2-3 pixels wider than the skull on each side.
Cell 2 (medium skull): a soft wide-brimmed olive bush hat, its brim slightly floppy; it sits on the top of the skull, the brim all round at the eyebrows' height and 2-3 pixels wider than the skull on each side.
Cell 3 (wide skull): a soft wide-brimmed olive bush hat, its brim slightly floppy; it sits on the top of the skull, the brim all round at the eyebrows' height and 2-3 pixels wider than the skull on each side.
Cell 4 (narrow skull): a red cloth bandana tied over the whole top of the head, the knot's two tails hanging behind the viewer's right ear; it covers the skull down to the middle of the forehead, tight on the skull's outline.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 35 · Fase C · Copricapi (5 di 5): bandana sulla testa

Allegati: stile.png, foglio-copricapi-5.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (medium skull): a red cloth bandana tied over the whole top of the head, the knot's two tails hanging behind the viewer's right ear; it covers the skull down to the middle of the forehead, tight on the skull's outline.
Cell 2 (wide skull): a red cloth bandana tied over the whole top of the head, the knot's two tails hanging behind the viewer's right ear; it covers the skull down to the middle of the forehead, tight on the skull's outline.
Cell 3: leave it exactly as it is.
Cell 4: leave it exactly as it is.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 36 · Fase D · Capelli (1 di 8): corti a spazzola, corti con la riga di lato

Allegati: stile.png, foglio-capelli-1.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (narrow skull): a short crew cut; the hair covers the skull 1 pixel thick on its outline, with a straight hairline across the forehead.
Cell 2 (medium skull): a short crew cut; the hair covers the skull 1 pixel thick on its outline, with a straight hairline across the forehead.
Cell 3 (wide skull): a short crew cut; the hair covers the skull 1 pixel thick on its outline, with a straight hairline across the forehead.
Cell 4 (narrow skull): short hair with a side parting on the viewer's left; the hair covers the skull 1-2 pixels outside its outline, the hairline across the upper forehead.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 37 · Fase D · Capelli (2 di 8): corti con la riga di lato, rasati ai lati, lunghi sopra

Allegati: stile.png, foglio-capelli-2.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (medium skull): short hair with a side parting on the viewer's left; the hair covers the skull 1-2 pixels outside its outline, the hairline across the upper forehead.
Cell 2 (wide skull): short hair with a side parting on the viewer's left; the hair covers the skull 1-2 pixels outside its outline, the hairline across the upper forehead.
Cell 3 (narrow skull): an undercut: the sides shaved, the top longer and swept back; the top stands 2-3 pixels above the skull, the sides stay on the skull's outline.
Cell 4 (medium skull): an undercut: the sides shaved, the top longer and swept back; the top stands 2-3 pixels above the skull, the sides stay on the skull's outline.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 38 · Fase D · Capelli (3 di 8): rasati ai lati, lunghi sopra, caschetto

Allegati: stile.png, foglio-capelli-3.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (wide skull): an undercut: the sides shaved, the top longer and swept back; the top stands 2-3 pixels above the skull, the sides stay on the skull's outline.
Cell 2 (narrow skull): a bob: straight hair down to the jaw, with a fringe over the forehead; the hair frames the face down to the jaw and stands 1-2 pixels outside the skull's outline; the ears are hidden.
Cell 3 (medium skull): a bob: straight hair down to the jaw, with a fringe over the forehead; the hair frames the face down to the jaw and stands 1-2 pixels outside the skull's outline; the ears are hidden.
Cell 4 (wide skull): a bob: straight hair down to the jaw, with a fringe over the forehead; the hair frames the face down to the jaw and stands 1-2 pixels outside the skull's outline; the ears are hidden.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 39 · Fase D · Capelli (4 di 8): lunghi raccolti, lunghi sciolti

Allegati: stile.png, foglio-capelli-4.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (narrow skull): long hair pulled back tight into a bun at the back of the head, the bun just visible above the crown; the hair covers the skull on its outline and the bun shows above the crown.
Cell 2 (medium skull): long hair pulled back tight into a bun at the back of the head, the bun just visible above the crown; the hair covers the skull on its outline and the bun shows above the crown.
Cell 3 (wide skull): long hair pulled back tight into a bun at the back of the head, the bun just visible above the crown; the hair covers the skull on its outline and the bun shows above the crown.
Cell 4 (narrow skull): long straight hair falling loose onto the shoulders; the hair frames the face and the neck down to the shoulders, 1-3 pixels outside the skull's outline.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 40 · Fase D · Capelli (5 di 8): lunghi sciolti, ricci voluminosi (afro)

Allegati: stile.png, foglio-capelli-5.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (medium skull): long straight hair falling loose onto the shoulders; the hair frames the face and the neck down to the shoulders, 1-3 pixels outside the skull's outline.
Cell 2 (wide skull): long straight hair falling loose onto the shoulders; the hair frames the face and the neck down to the shoulders, 1-3 pixels outside the skull's outline.
Cell 3 (narrow skull): a full round afro of tight curls; the hair stands 3-4 pixels outside the skull's outline all round the top and the sides, the hairline across the upper forehead.
Cell 4 (medium skull): a full round afro of tight curls; the hair stands 3-4 pixels outside the skull's outline all round the top and the sides, the hairline across the upper forehead.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 41 · Fase D · Capelli (6 di 8): ricci voluminosi (afro), treccine aderenti

Allegati: stile.png, foglio-capelli-6.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (wide skull): a full round afro of tight curls; the hair stands 3-4 pixels outside the skull's outline all round the top and the sides, the hairline across the upper forehead.
Cell 2 (narrow skull): tight cornrow braids running from the forehead to the back of the head; the braids lie on the skull, on its outline, the hairline across the upper forehead.
Cell 3 (medium skull): tight cornrow braids running from the forehead to the back of the head; the braids lie on the skull, on its outline, the hairline across the upper forehead.
Cell 4 (wide skull): tight cornrow braids running from the forehead to the back of the head; the braids lie on the skull, on its outline, the hairline across the upper forehead.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 42 · Fase D · Capelli (7 di 8): cresta, stempiato

Allegati: stile.png, foglio-capelli-7.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (narrow skull): a short mohawk: the sides shaved, a crest of hair along the middle of the skull; the crest stands 3 pixels above the skull, the sides stay bare.
Cell 2 (medium skull): a short mohawk: the sides shaved, a crest of hair along the middle of the skull; the crest stands 3 pixels above the skull, the sides stay bare.
Cell 3 (wide skull): a short mohawk: the sides shaved, a crest of hair along the middle of the skull; the crest stands 3 pixels above the skull, the sides stay bare.
Cell 4 (narrow skull): a receding hairline: the top of the head bald, short hair left on the sides and the back; the hair is only on the sides of the skull above the ears, on its outline.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 43 · Fase D · Capelli (8 di 8): stempiato

Allegati: stile.png, foglio-capelli-8.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
Cell 1 (medium skull): a receding hairline: the top of the head bald, short hair left on the sides and the back; the hair is only on the sides of the skull above the ears, on its outline.
Cell 2 (wide skull): a receding hairline: the top of the head bald, short hair left on the sides and the back; the hair is only on the sides of the skull above the ears, on its outline.
Cell 3: leave it exactly as it is.
Cell 4: leave it exactly as it is.
All the hair is medium brown: the game recolours it.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2.
```

## Passo 44 · Fase E · Viso (1 di 2): occhiali tondi, occhiali da sole a goccia, occhialoni da saldatore, benda su un occhio, fazzoletto sul viso, cicatrice sulla guancia, cicatrice sul sopracciglio, ustione

Allegati: stile.png, foglio-visi.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 8 cells in 2 rows of 4, each framed in black on a light grey background. Every cell holds the same grey mannequin face on magenta, 32 x 42 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8.

Draw one thing on the mannequin face of each cell, as listed:
Cell 1: small round metal-rimmed glasses; the lenses centred on the eye marks, the arms reaching the ears.
Cell 2: aviator sunglasses with dark lenses; the lenses centred on the eye marks, the arms reaching the ears.
Cell 3: round welding goggles with a leather strap, worn over the eyes; the goggles centred on the eye marks, the strap going round the head at that height.
Cell 4: a black eye patch over the viewer's left eye, its strap crossing the forehead; the patch on the left eye mark, the strap from it up across the forehead to the right temple.
Cell 5: a dusty cloth scarf tied over the nose and the mouth; it covers the face from just under the eye marks down to the neck, following the jaw.
Cell 6: a long pale scar running down the viewer's right cheek; from under the right eye mark to the jaw.
Cell 7: a short scar cutting through the viewer's left eyebrow and down to the cheekbone; crossing just over and under the left eye mark.
Cell 8: an old burn scar, shiny and uneven, on the viewer's left cheek and temple; on the left side of the face, from the temple to the jaw.

Leave every other pixel of image 2 exactly as it is: the grey faces, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add skin, hair, shadows on the faces, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each thing. Landscape 16:9 image, the same size as image 2.
```

## Passo 45 · Fase E · Viso (2 di 2): tatuaggio sul collo, tatuaggio sul viso, benda sulla fronte, sporco e fuliggine, ferite 1: graffi e sporco, ferite 2: lividi e un taglio, ferite 3: sangue, ferite 4: gravemente ferito

Allegati: stile.png, foglio-visi.png.

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 8 cells in 2 rows of 4, each framed in black on a light grey background. Every cell holds the same grey mannequin face on magenta, 32 x 42 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8.

Draw one thing on the mannequin face of each cell, as listed:
Cell 1: a dark blue-green ink tattoo of a barbed wire band on the neck; around the neck, under the chin.
Cell 2: a small dark ink teardrop tattoo under the viewer's right eye and two short lines on the left cheekbone; on the cheekbones, just under the eye marks.
Cell 3: a dirty white bandage wrapped round the forehead, a small red stain on one side; across the forehead above the eyebrows, round the skull.
Cell 4: smudges of soot and dirt on the forehead and the cheeks; patches on the forehead and both cheeks, inside the mannequin's outline.
Cell 5: a few light scratches and smudges of dirt and dust on the forehead and the cheeks; patches inside the face, none on the eyes or the mouth.
Cell 6: a purple bruise on the viewer's left cheekbone, a small cut through the right eyebrow with dried blood, dirt; on the cheekbone and the eyebrow, inside the face.
Cell 7: blood running from a cut on the forehead down the viewer's right side of the face, a nosebleed, a swollen bruised left eye; from the forehead down to the jaw on the right side, the nose, the left eye.
Cell 8: a face badly hurt: blood over half the face from a head wound, the left eye swollen shut, cuts on the cheeks, grime; over the whole face, more on the left; the right eye stays clear.

Leave every other pixel of image 2 exactly as it is: the grey faces, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add skin, hair, shadows on the faces, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each thing. Landscape 16:9 image, the same size as image 2.
```
