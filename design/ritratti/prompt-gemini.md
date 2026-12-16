# Ritratti: prompt delle teste per Gemini (Nano Banana 3)

Copia di consultazione: i prompt si usano dallo **Studio asset**, gruppo «Ritratti». Fonte: `tools/ritratti/scrivi_prompt.py`. Progetto: [../ritratti.md](../ritratti.md).

Allegati: `riferimento/ritratto-prova-16x.png` (stile), poi `riferimento/manichino-<cranio>-16x.png`.

| Codice | Sesso | Età | Corporatura e cranio | Origine | Fisionomia |
|---|---|---|---|---|---|
| F01 | donna | giovane, 20 | magra, stretto | Nord Europa | viso lungo e stretto, fronte alta, naso dritto e sottile, labbra piccole, lentiggini |
| F02 | donna | adulta, 35 | media, medio | Africa occidentale | viso tondo, zigomi forti, naso largo, labbra piene |
| F03 | donna | anziana, 60 | robusta, largo | Mediterraneo | viso largo e squadrato, doppio mento, naso aquilino, palpebre pesanti, rughe profonde |
| F04 | donna | giovane, 19 | media, medio | Asia orientale | viso a cuore, radice del naso bassa, occhi a palpebra singola, bocca piccola, guance tonde |
| F05 | donna | adulta, 32 | magra, stretto | Asia meridionale | viso ovale, grandi occhi a mandorla, naso lungo con gobba, sopracciglia folte, guance scavate |
| F06 | donna | adulta, 40 | robusta, largo | Ande (indigena) | viso largo e piatto, zigomi larghi, occhi stretti, naso dritto e largo, collo corto |
| F07 | donna | anziana, 58 | magra, stretto | Corno d'Africa | viso lungo e stretto, zigomi alti, naso sottile, occhi infossati, rughe, viso scavato |
| F08 | donna | giovane, 24 | robusta, largo | Europa orientale | viso tondo, naso piccolo all'insù, occhi chiari distanti, guance piene |
| F09 | donna | adulta, 38 | media, medio | Nord Africa / Medio Oriente | mascella angolosa, naso aquilino forte, sopracciglia arcuate e folte, occhi scuri |
| F10 | donna | anziana, 62 | media, medio | Sud-est asiatico | viso largo, naso basso, occhi tondi, labbra piene, mascella squadrata, rughe |
| F11 | donna | anziana, 65 | robusta, largo | Nord Europa | viso largo, guance cadenti, labbra piccole, occhi piccoli, naso prominente |
| F12 | donna | giovane, 22 | magra, stretto | africana ed europea | viso ovale, lentiggini, naso largo, occhi castano chiaro, collo lungo |
| M01 | uomo | giovane, 21 | magro, stretto | Sud Italia | viso stretto, naso lungo, occhi scuri, pomo d'Adamo evidente |
| M02 | uomo | adulto, 36 | robusto, largo | Africa centrale | viso molto tondo, naso largo e piatto, labbra piene, collo grosso, orecchie piccole |
| M03 | uomo | anziano, 60 | medio, medio | Nord Europa | mascella squadrata, naso rotto e storto, sopracciglia cespugliose, rughe sulla fronte, guance cadenti |
| M04 | uomo | adulto, 33 | magro, stretto | Asia orientale | viso lungo e angoloso, zigomi alti, occhi stretti a palpebra singola, labbra sottili, mento a punta |
| M05 | uomo | giovane, 18 | medio, medio | Asia meridionale | viso tondo da ragazzo, grandi occhi scuri, mascella morbida, naso dritto |
| M06 | uomo | adulto, 40 | robusto, largo | Polinesia | viso largo, naso largo, arcata sopraccigliare forte, labbra piene, collo grosso |
| M07 | uomo | anziano, 63 | magro, stretto | Medio Oriente | viso lungo e scavato, grande naso adunco, occhi infossati, orecchie grandi |
| M08 | uomo | adulto, 34 | medio, medio | America Latina | viso ovale, bocca larga, mento forte con fossetta, naso medio |
| M09 | uomo | giovane, 23 | robusto, largo | Europa orientale | viso largo e squadrato, occhi piccoli, naso largo e piatto, fronte bassa, collo grosso |
| M10 | uomo | giovane, 20 | medio, medio | Africa occidentale | viso angoloso, zigomi forti, naso largo, fronte alta |
| M11 | uomo | anziano, 61 | robusto, largo | Asia orientale | viso largo e tondo, palpebre gonfie, naso piatto, guance cadenti |
| M12 | uomo | anziano, 57 | magro, stretto | Asia centrale | zigomi larghi e piatti, occhi stretti, naso piccolo, mascella angolosa, pelle segnata |

## F01 · Donna giovane, magra, Nord Europa (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 20-year-old Northern European woman, thin build: long narrow face, high forehead, straight thin nose, pale blue eyes, small delicate lips, freckles on nose and cheeks, slender neck, narrow shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F02 · Donna adulta, media, Africa occidentale (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 35-year-old West African woman, average build: round face, strong high cheekbones, broad nose, full lips, dark brown eyes, dark brown skin, medium neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F03 · Donna anziana, robusta, Mediterraneo (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 60-year-old Mediterranean woman, heavy build: wide square face, double chin, hooked aquiline nose, heavy eyelids, deep lines from nose to mouth, wrinkles on the forehead, olive skin, thick short neck, broad shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F04 · Donna giovane, media, Asia orientale (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 19-year-old East Asian woman, average build: heart-shaped face, low flat nose bridge, monolid dark eyes, small mouth, round soft cheeks, pointed chin, light skin. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F05 · Donna adulta, magra, Asia meridionale (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 32-year-old South Asian woman, thin build: oval face, large almond-shaped dark eyes, long nose with a slight bump, thick dark eyebrows, hollow cheeks, medium brown skin, long thin neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F06 · Donna adulta, robusta, Ande (indigena) (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 40-year-old Indigenous Andean woman, heavy build: broad flat face, very wide cheekbones, narrow dark eyes, straight wide nose, wide mouth, copper-brown skin, short thick neck, broad shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F07 · Donna anziana, magra, Corno d'Africa (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 58-year-old Somali woman, thin build: long narrow face, high sharp cheekbones, narrow thin nose, deep-set eyes, wrinkles around the eyes and mouth, gaunt cheeks, dark brown skin, long thin neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F08 · Donna giovane, robusta, Europa orientale (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 24-year-old Slavic woman, heavy build: round full face, small upturned nose, wide-set pale grey eyes, full cheeks, small mouth, fair skin, thick neck, broad shoulders. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F09 · Donna adulta, media, Nord Africa / Medio Oriente (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 38-year-old North African woman, average build: angular jaw, strong aquiline nose, thick arched eyebrows, dark eyes, defined lips, light brown skin, medium neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F10 · Donna anziana, media, Sud-est asiatico (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 62-year-old Southeast Asian woman, average build: wide face, low flat nose, round dark eyes with wrinkles at the corners, full lips, square jaw, sagging skin under the chin, tan skin. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F11 · Donna anziana, robusta, Nord Europa (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 65-year-old Northern European woman, heavy build: broad face, sagging jowls, small lips, small light eyes, prominent nose, deep wrinkles, ruddy fair skin, thick neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## F12 · Donna giovane, magra, africana ed europea (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 22-year-old woman of mixed African and European descent, thin build: oval face, freckles, broad nose, light brown eyes, full lips, light brown skin, long thin neck. She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender neck with no Adam's apple, narrower shoulders.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M01 · Uomo giovane, magro, Sud Italia (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 21-year-old Southern Italian man, thin build: narrow face, long straight nose, dark eyes, thick eyebrows, prominent Adam's apple, olive skin, thin neck, narrow shoulders. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M02 · Uomo adulto, robusto, Africa centrale (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 36-year-old Central African man, heavy build: very round face, broad flat nose, full lips, small ears, very dark brown skin, thick neck, broad heavy shoulders. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M03 · Uomo anziano, medio, Nord Europa (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 60-year-old Northern European man, average build: square jaw, broken crooked nose, bushy eyebrows, deep forehead wrinkles, sagging cheeks, small pale eyes, fair weathered skin. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M04 · Uomo adulto, magro, Asia orientale (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 33-year-old East Asian man, thin build: long angular face, high cheekbones, narrow monolid eyes, thin lips, pointed chin, light skin, thin neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M05 · Uomo giovane, medio, Asia meridionale (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: an 18-year-old South Asian man, average build: round boyish face, large dark eyes, soft jaw, straight nose, medium brown skin, medium neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M06 · Uomo adulto, robusto, Polinesia (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 40-year-old Polynesian man, heavy build: wide face, broad nose, strong brow ridge, full lips, dark eyes, brown skin, very thick neck, massive shoulders. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M07 · Uomo anziano, magro, Medio Oriente (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 63-year-old Middle Eastern man, thin build: gaunt long face, large hooked nose, hollow cheeks, deep-set dark eyes, large ears, deep wrinkles, light brown skin, thin neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M08 · Uomo adulto, medio, America Latina (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 34-year-old Latin American mestizo man, average build: oval face, wide mouth, strong chin with a cleft, medium nose, dark brown eyes, tan skin, medium neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M09 · Uomo giovane, robusto, Europa orientale (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 23-year-old Eastern European man, heavy build: wide square face, small eyes, broad flat nose, low brow, fair skin, thick neck, broad shoulders. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M10 · Uomo giovane, medio, Africa occidentale (cranio medio)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 20-year-old West African man, average build: angular face, strong cheekbones, broad nose, high forehead, full lips, dark brown skin, medium neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M11 · Uomo anziano, robusto, Asia orientale (cranio largo)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 61-year-old East Asian man, heavy build: broad round face, puffy eyelids, flat nose, jowls, thin lips, light tan skin, thick short neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```

## M12 · Uomo anziano, magro, Asia centrale (cranio stretto)

```text
Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: a 57-year-old Central Asian (Kazakh) man, thin build: wide flat cheekbones, narrow dark eyes, small nose, angular jaw, weathered tan skin with wrinkles, thin neck. He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple.

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image.
```
