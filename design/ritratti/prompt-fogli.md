# Ritratti: prompt dei fogli per Gemini (Nano Banana 3), in prova

Copia di consultazione: si usano dallo **Studio asset**, schede «PROVA foglio». Modelli da allegare: `riferimento/foglio-espressioni-<testa>.png` e `riferimento/foglio-tre-crani.png` (`tools/ritratti/fogli.py`).

## Espressioni di F01 (allegato: foglio-espressioni-F01.png)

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

## A1 sui tre crani (allegati: ritratto-prova-16x.png, foglio-tre-crani.png)

```text
Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of three cells side by side, each framed in black on a light grey background. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 10 x 10 blocks, with dark marks for the eyes, the nose and the mouth: the left one has a narrow skull, the middle one a medium skull, the right one a wide skull.

Draw the same piece on all three mannequins. The piece: a steel army helmet like the one in image 1, olive green, with its chin straps hanging down beside the ears. How it sits on each mannequin: it sits on the skull with its brim at the eyebrows' height, about 6 pixels above the eye marks, and its sides stand 1-2 pixels outside the skull's outline. Fit it to each mannequin's own outline: the same piece, narrower on the narrow skull and wider on the wide one.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, hair, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 10 x 10 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for the piece. Landscape 16:9 image, the same size as image 2.
```
