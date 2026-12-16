"""The portraits' Gemini prompts (design/ritratti.md), one source for the Studio and the markdown copies.

    python tools/ritratti/scrivi_prompt.py

Writes design/ritratti/prompt-gemini.md (the 24 heads), design/ritratti/prompt-pezzi.md (pieces, wounds) and
design/ritratti/prompt-espressioni.md. tools/asset-pipeline/studio/seed.py imports `studio_docs()` from here to put
the same templates and cards in the Studio's group "Ritratti", so a change made here reaches both.
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SKULL = {'magra': 'stretto', 'magro': 'stretto', 'media': 'medio', 'medio': 'medio', 'robusta': 'largo', 'robusto': 'largo'}
WOMAN = ("She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man "
         "of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender "
         "neck with no Adam's apple, narrower shoulders.")
MAN = "He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple."

# (code, sex it, age it, build it, origin it, physiognomy it, english description)
H = [
("F01","donna","giovane, 20","magra","Nord Europa","viso lungo e stretto, fronte alta, naso dritto e sottile, labbra piccole, lentiggini",
 "a 20-year-old Northern European woman, thin build: long narrow face, high forehead, straight thin nose, pale blue eyes, small delicate lips, freckles on nose and cheeks, slender neck, narrow shoulders"),
("F02","donna","adulta, 35","media","Africa occidentale","viso tondo, zigomi forti, naso largo, labbra piene",
 "a 35-year-old West African woman, average build: round face, strong high cheekbones, broad nose, full lips, dark brown eyes, dark brown skin, medium neck"),
("F03","donna","anziana, 60","robusta","Mediterraneo","viso largo e squadrato, doppio mento, naso aquilino, palpebre pesanti, rughe profonde",
 "a 60-year-old Mediterranean woman, heavy build: wide square face, double chin, hooked aquiline nose, heavy eyelids, deep lines from nose to mouth, wrinkles on the forehead, olive skin, thick short neck, broad shoulders"),
("F04","donna","giovane, 19","media","Asia orientale","viso a cuore, radice del naso bassa, occhi a palpebra singola, bocca piccola, guance tonde",
 "a 19-year-old East Asian woman, average build: heart-shaped face, low flat nose bridge, monolid dark eyes, small mouth, round soft cheeks, pointed chin, light skin"),
("F05","donna","adulta, 32","magra","Asia meridionale","viso ovale, grandi occhi a mandorla, naso lungo con gobba, sopracciglia folte, guance scavate",
 "a 32-year-old South Asian woman, thin build: oval face, large almond-shaped dark eyes, long nose with a slight bump, thick dark eyebrows, hollow cheeks, medium brown skin, long thin neck"),
("F06","donna","adulta, 40","robusta","Ande (indigena)","viso largo e piatto, zigomi larghi, occhi stretti, naso dritto e largo, collo corto",
 "a 40-year-old Indigenous Andean woman, heavy build: broad flat face, very wide cheekbones, narrow dark eyes, straight wide nose, wide mouth, copper-brown skin, short thick neck, broad shoulders"),
("F07","donna","anziana, 58","magra","Corno d'Africa","viso lungo e stretto, zigomi alti, naso sottile, occhi infossati, rughe, viso scavato",
 "a 58-year-old Somali woman, thin build: long narrow face, high sharp cheekbones, narrow thin nose, deep-set eyes, wrinkles around the eyes and mouth, gaunt cheeks, dark brown skin, long thin neck"),
("F08","donna","giovane, 24","robusta","Europa orientale","viso tondo, naso piccolo all'insù, occhi chiari distanti, guance piene",
 "a 24-year-old Slavic woman, heavy build: round full face, small upturned nose, wide-set pale grey eyes, full cheeks, small mouth, fair skin, thick neck, broad shoulders"),
("F09","donna","adulta, 38","media","Nord Africa / Medio Oriente","mascella angolosa, naso aquilino forte, sopracciglia arcuate e folte, occhi scuri",
 "a 38-year-old North African woman, average build: angular jaw, strong aquiline nose, thick arched eyebrows, dark eyes, defined lips, light brown skin, medium neck"),
("F10","donna","anziana, 62","media","Sud-est asiatico","viso largo, naso basso, occhi tondi, labbra piene, mascella squadrata, rughe",
 "a 62-year-old Southeast Asian woman, average build: wide face, low flat nose, round dark eyes with wrinkles at the corners, full lips, square jaw, sagging skin under the chin, tan skin"),
("F11","donna","anziana, 65","robusta","Nord Europa","viso largo, guance cadenti, labbra piccole, occhi piccoli, naso prominente",
 "a 65-year-old Northern European woman, heavy build: broad face, sagging jowls, small lips, small light eyes, prominent nose, deep wrinkles, ruddy fair skin, thick neck"),
("F12","donna","giovane, 22","magra","africana ed europea","viso ovale, lentiggini, naso largo, occhi castano chiaro, collo lungo",
 "a 22-year-old woman of mixed African and European descent, thin build: oval face, freckles, broad nose, light brown eyes, full lips, light brown skin, long thin neck"),
("M01","uomo","giovane, 21","magro","Sud Italia","viso stretto, naso lungo, occhi scuri, pomo d'Adamo evidente",
 "a 21-year-old Southern Italian man, thin build: narrow face, long straight nose, dark eyes, thick eyebrows, prominent Adam's apple, olive skin, thin neck, narrow shoulders"),
("M02","uomo","adulto, 36","robusto","Africa centrale","viso molto tondo, naso largo e piatto, labbra piene, collo grosso, orecchie piccole",
 "a 36-year-old Central African man, heavy build: very round face, broad flat nose, full lips, small ears, very dark brown skin, thick neck, broad heavy shoulders"),
("M03","uomo","anziano, 60","medio","Nord Europa","mascella squadrata, naso rotto e storto, sopracciglia cespugliose, rughe sulla fronte, guance cadenti",
 "a 60-year-old Northern European man, average build: square jaw, broken crooked nose, bushy eyebrows, deep forehead wrinkles, sagging cheeks, small pale eyes, fair weathered skin"),
("M04","uomo","adulto, 33","magro","Asia orientale","viso lungo e angoloso, zigomi alti, occhi stretti a palpebra singola, labbra sottili, mento a punta",
 "a 33-year-old East Asian man, thin build: long angular face, high cheekbones, narrow monolid eyes, thin lips, pointed chin, light skin, thin neck"),
("M05","uomo","giovane, 18","medio","Asia meridionale","viso tondo da ragazzo, grandi occhi scuri, mascella morbida, naso dritto",
 "an 18-year-old South Asian man, average build: round boyish face, large dark eyes, soft jaw, straight nose, medium brown skin, medium neck"),
("M06","uomo","adulto, 40","robusto","Polinesia","viso largo, naso largo, arcata sopraccigliare forte, labbra piene, collo grosso",
 "a 40-year-old Polynesian man, heavy build: wide face, broad nose, strong brow ridge, full lips, dark eyes, brown skin, very thick neck, massive shoulders"),
("M07","uomo","anziano, 63","magro","Medio Oriente","viso lungo e scavato, grande naso adunco, occhi infossati, orecchie grandi",
 "a 63-year-old Middle Eastern man, thin build: gaunt long face, large hooked nose, hollow cheeks, deep-set dark eyes, large ears, deep wrinkles, light brown skin, thin neck"),
("M08","uomo","adulto, 34","medio","America Latina","viso ovale, bocca larga, mento forte con fossetta, naso medio",
 "a 34-year-old Latin American mestizo man, average build: oval face, wide mouth, strong chin with a cleft, medium nose, dark brown eyes, tan skin, medium neck"),
("M09","uomo","giovane, 23","robusto","Europa orientale","viso largo e squadrato, occhi piccoli, naso largo e piatto, fronte bassa, collo grosso",
 "a 23-year-old Eastern European man, heavy build: wide square face, small eyes, broad flat nose, low brow, fair skin, thick neck, broad shoulders"),
("M10","uomo","giovane, 20","medio","Africa occidentale","viso angoloso, zigomi forti, naso largo, fronte alta",
 "a 20-year-old West African man, average build: angular face, strong cheekbones, broad nose, high forehead, full lips, dark brown skin, medium neck"),
("M11","uomo","anziano, 61","robusto","Asia orientale","viso largo e tondo, palpebre gonfie, naso piatto, guance cadenti",
 "a 61-year-old East Asian man, heavy build: broad round face, puffy eyelids, flat nose, jowls, thin lips, light tan skin, thick short neck"),
("M12","uomo","anziano, 57","magro","Asia centrale","zigomi larghi e piatti, occhi stretti, naso piccolo, mascella angolosa, pelle segnata",
 "a 57-year-old Central Asian (Kazakh) man, thin build: wide flat cheekbones, narrow dark eyes, small nose, angular jaw, weathered tan skin with wrinkles, thin neck"),
]


# (code, Italian name, English piece, how it sits, skulls: 3 = one per skull, 1 = medium only)
GROUPS = [
 ("A", "Copricapi", "Ogni copricapo tocca la sagoma della testa: tre immagini, una per cranio.", [
  ("A1", "elmetto d'acciaio, come il prototipo", "a steel army helmet like the one in image 1, olive green, with its chin straps hanging down beside the ears", "it sits on the skull with its brim at the eyebrows' height, about 6 pixels above the eye marks, and its sides stand 1-2 pixels outside the skull's outline", 3),
  ("A2", "elmetto moderno con occhialoni", "a modern combat helmet covered in worn olive cloth, with a pair of dusty goggles strapped on its front above the brim", "it sits on the skull with its brim at the eyebrows' height and its sides 1-2 pixels outside the skull's outline", 3),
  ("A3", "berretto di lana", "a tight knitted wool watch cap, dark grey, folded at the edge", "it covers the top of the skull down to the middle of the forehead and the tops of the ears, following the skull's outline", 3),
  ("A4", "berretto con visiera", "a soft military patrol cap with a short visor, faded olive", "it sits on the top of the skull, the visor's lower edge 5 pixels above the eye marks, its sides following the skull's outline", 3),
  ("A5", "basco", "a black beret tilted to the viewer's left", "it covers the top of the skull and leans over the left temple, its band just above the eyebrows", 3),
  ("A6", "bandana sulla testa", "a red cloth bandana tied over the whole top of the head, the knot's two tails hanging behind the viewer's right ear", "it covers the skull down to the middle of the forehead, tight on the skull's outline", 3),
 ]),
 ("B", "Capelli", "I capelli toccano la sagoma della testa: tre immagini, una per cranio. Tutti castano medio: il colore lo cambia il gioco.", [
  ("B1", "corti a spazzola", "a short crew cut", "the hair covers the skull 1 pixel thick on its outline, with a straight hairline across the forehead", 3),
  ("B2", "corti con la riga di lato", "short hair with a side parting on the viewer's left", "the hair covers the skull 1-2 pixels outside its outline, the hairline across the upper forehead", 3),
  ("B3", "rasati ai lati, lunghi sopra", "an undercut: the sides shaved, the top longer and swept back", "the top stands 2-3 pixels above the skull, the sides stay on the skull's outline", 3),
  ("B4", "caschetto", "a bob: straight hair down to the jaw, with a fringe over the forehead", "the hair frames the face down to the jaw and stands 1-2 pixels outside the skull's outline; the ears are hidden", 3),
  ("B5", "lunghi raccolti", "long hair pulled back tight into a bun at the back of the head, the bun just visible above the crown", "the hair covers the skull on its outline and the bun shows above the crown", 3),
  ("B6", "lunghi sciolti", "long straight hair falling loose onto the shoulders", "the hair frames the face and the neck down to the shoulders, 1-3 pixels outside the skull's outline", 3),
  ("B7", "ricci voluminosi (afro)", "a full round afro of tight curls", "the hair stands 3-4 pixels outside the skull's outline all round the top and the sides, the hairline across the upper forehead", 3),
  ("B8", "treccine aderenti", "tight cornrow braids running from the forehead to the back of the head", "the braids lie on the skull, on its outline, the hairline across the upper forehead", 3),
  ("B9", "cresta", "a short mohawk: the sides shaved, a crest of hair along the middle of the skull", "the crest stands 3 pixels above the skull, the sides stay bare", 3),
  ("B10", "stempiato", "a receding hairline: the top of the head bald, short hair left on the sides and the back", "the hair is only on the sides of the skull above the ears, on its outline", 3),
 ]),
 ("C", "Barbe e baffi", "La barba tocca la mascella: tre immagini, una per cranio. Tutte castano medio: il colore lo cambia il gioco.", [
  ("C1", "barba di qualche giorno", "a few days of stubble on the jaw, the chin and above the lip", "the stubble covers the lower face from the ears' bottom to the chin, inside the mannequin's outline", 3),
  ("C2", "barba corta", "a short full beard and moustache", "the beard follows the jaw 1 pixel outside the mannequin's outline, the mouth mark stays visible", 3),
  ("C3", "barba lunga", "a long thick beard and moustache reaching the collar", "the beard covers the jaw and the chin and falls 6-8 pixels below the chin, over the neck; the mouth mark stays visible", 3),
  ("C4", "baffi", "a thick moustache only", "the moustache sits between the nose mark and the mouth mark, a little wider than the mouth", 3),
  ("C5", "pizzetto", "a goatee: a moustache joined to a small beard on the chin", "around the mouth mark and on the chin only", 3),
 ]),
 ("D", "Occhiali e coperture", "Stanno sul viso, dentro la sagoma: una sola immagine, sul cranio medio.", [
  ("D1", "occhiali tondi", "small round metal-rimmed glasses", "the lenses centred on the eye marks, the arms reaching the ears", 1),
  ("D2", "occhiali da sole a goccia", "aviator sunglasses with dark lenses", "the lenses centred on the eye marks, the arms reaching the ears", 1),
  ("D3", "occhialoni da saldatore", "round welding goggles with a leather strap, worn over the eyes", "the goggles centred on the eye marks, the strap going round the head at that height", 1),
  ("D4", "benda su un occhio", "a black eye patch over the viewer's left eye, its strap crossing the forehead", "the patch on the left eye mark, the strap from it up across the forehead to the right temple", 1),
  ("D5", "fazzoletto sul viso", "a dusty cloth scarf tied over the nose and the mouth", "it covers the face from just under the eye marks down to the neck, following the jaw", 1),
 ]),
 ("E", "Segni", "Cicatrici, ustioni, tatuaggi, sporco: una sola immagine, sul cranio medio. Il gioco li adatta alla pelle di ogni testa.", [
  ("E1", "cicatrice sulla guancia", "a long pale scar running down the viewer's right cheek", "from under the right eye mark to the jaw", 1),
  ("E2", "cicatrice sul sopracciglio", "a short scar cutting through the viewer's left eyebrow and down to the cheekbone", "crossing just over and under the left eye mark", 1),
  ("E3", "ustione", "an old burn scar, shiny and uneven, on the viewer's left cheek and temple", "on the left side of the face, from the temple to the jaw", 1),
  ("E4", "tatuaggio sul collo", "a dark blue-green ink tattoo of a barbed wire band on the neck", "around the neck, under the chin", 1),
  ("E5", "tatuaggio sul viso", "a small dark ink teardrop tattoo under the viewer's right eye and two short lines on the left cheekbone", "on the cheekbones, just under the eye marks", 1),
  ("E6", "benda sulla fronte", "a dirty white bandage wrapped round the forehead, a small red stain on one side", "across the forehead above the eyebrows, round the skull", 1),
  ("E7", "sporco e fuliggine", "smudges of soot and dirt on the forehead and the cheeks", "patches on the forehead and both cheeks, inside the mannequin's outline", 1),
 ]),
]

# the wounds, one picture each on the medium skull: the face marks itself more as health drops (design/ritratti.md §7)
WOUNDS = [
 ("G1", "ferite 1: graffi e sporco", "a few light scratches and smudges of dirt and dust on the forehead and the cheeks", "patches inside the face, none on the eyes or the mouth", 1),
 ("G2", "ferite 2: lividi e un taglio", "a purple bruise on the viewer's left cheekbone, a small cut through the right eyebrow with dried blood, dirt", "on the cheekbone and the eyebrow, inside the face", 1),
 ("G3", "ferite 3: sangue", "blood running from a cut on the forehead down the viewer's right side of the face, a nosebleed, a swollen bruised left eye", "from the forehead down to the jaw on the right side, the nose, the left eye", 1),
 ("G4", "ferite 4: gravemente ferito", "a face badly hurt: blood over half the face from a head wound, the left eye swollen shut, cuts on the cheeks, grime", "over the whole face, more on the left; the right eye stays clear", 1),
]
GROUPS.append(("G", "Ferite", "Il viso si segna man mano che la salute scende: una sola immagine per grado, sul cranio medio.", WOUNDS))

# the expressions, edits of each head's own cleaned picture (design/ritratti.md §7)
EXPRESSIONS = [
 ("sx", "sguardo a sinistra", "looking to the viewer's left: only the pupils move into the left corners of the eyes; the head does not turn"),
 ("dx", "sguardo a destra", "looking to the viewer's right: only the pupils move into the right corners of the eyes; the head does not turn"),
 ("chiusi", "occhi chiusi", "eyes closed, the eyelids relaxed, as in a blink"),
 ("dolore", "dolore", "a grimace of pain: eyes squeezed half shut, the eyebrows pulled together and up, teeth clenched and bared, one corner of the mouth pulled down"),
 ("urlo", "urlo", "shouting a battle cry while firing: the mouth wide open showing the teeth, the eyebrows pulled down in anger, the eyes narrowed"),
 ("ghigno", "ghigno", "a fierce satisfied grin: one corner of the mouth raised showing some teeth, the eyes slightly narrowed, the eyebrows relaxed"),
 ("paura", "paura", "terror under fire: the eyes wide open with white visible all round the irises, the eyebrows raised high and pulled together, the mouth slightly open"),
]

TPL_HEAD = """Create a new pixel-art portrait of a soldier, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its pixel size, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the FRAMING guide: a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks. Put the new head exactly where the mannequin is: the eyes on the two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width, because hair and helmets will be fitted to it later. Below the cheekbones the jaw, the cheeks, the chin and the neck follow the description below and may differ from the mannequin. Do not draw the mannequin, its marks or any guide lines in the result.

The person: {SUBJECT}

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Style rules: true pixel art on a 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Background: one flat magenta #FF00FF everywhere outside the figure, with no shadow, no vignette, no border, no text and no watermark. Vertical 9:16 image."""

TPL_PIECE = """Edit image 2, and use image 1 only as the style reference: its pixel-art style, its pixel size, its shading, its dark outlines and its palette.

Image 2 is a grey mannequin on magenta, 40 x 71 pixels drawn as 16 x 16 blocks, with dark marks for the eyes, the nose and the mouth. {SUBJECT}

Leave every other pixel of image 2 exactly as it is: the grey mannequin, its dark marks and the magenta background must not change at all, not even their colour. Do not add a face, skin, hair, shadows on the mannequin or anything else.

Style rules: true pixel art on the same 40 x 71 grid, every pixel a perfectly square block aligned to the grid, the same pixel density as image 1, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for the new piece. Same framing as image 2, no text, no watermark. Vertical 9:16 image."""

TPL_FACE = """Edit the attached image: a pixel-art portrait of a soldier, 40 x 71 pixels drawn as big square blocks, on a flat magenta background.

Change only the facial expression to: {SUBJECT}

Keep everything else exactly the same: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. The head stays frontal and in exactly the same place; only the eyes, the eyebrows, the mouth and the muscles around them change.

Style rules: true pixel art on the same 40 x 71 grid, every pixel a perfectly square block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette. The magenta #FF00FF background stays flat and unchanged. No text, no watermark. Vertical 9:16 image."""

# the sprite sheets (design/ritratti.md § Fogli, tools/ritratti/fogli.py): fewer pictures, each a whole set
TPL_SHEET_FACES = """Edit the attached image. It is a sprite sheet of 8 cells in 2 rows of 4, each cell framed in black on a light grey background. Every cell holds the same pixel-art face of a soldier, 32 x 42 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Leave cell 1 exactly as it is. In each of the cells 2 to 8 change only the facial expression, as listed:
{SUBJECT}

In every cell keep everything else exactly as in cell 1: the same person and identity, the skin, the skull, the hair, the ears, the neck, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the face stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 8 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as cell 1. Landscape 16:9 image, the same size as the attached one."""

TPL_SHEET_TRIO = """Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of three cells side by side, each framed in black on a light grey background. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 10 x 10 blocks, with dark marks for the eyes, the nose and the mouth: the left one has a narrow skull, the middle one a medium skull, the right one a wide skull.

Draw the same piece on all three mannequins. {SUBJECT} Fit it to each mannequin's own outline: the same piece, narrower on the narrow skull and wider on the wide one.

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, hair, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 10 x 10 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for the piece. Landscape 16:9 image, the same size as image 2."""

TPL_SHEET_HEADS = """Create three new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: three cells side by side, each framed in black on a light grey background, each holding a grey mannequin on magenta, 40 x 71 pixels drawn as 10 x 10 blocks. Replace each mannequin with a new person, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly that mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The three people, three clearly different individuals:
{SUBJECT}

Same for all three: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Hair buzzed very short (2-3 mm), so the shape of the skull is visible. No beard, no moustache, no stubble, no glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same three cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 10 x 10 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Landscape 16:9 image, the same size as image 2."""

TPL_SHEET_MARKS = """Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 8 cells in 2 rows of 4, each framed in black on a light grey background. Every cell holds the same grey mannequin face on magenta, 32 x 42 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8.

Draw one thing on the mannequin face of each cell, as listed:
{SUBJECT}

Leave every other pixel of image 2 exactly as it is: the grey faces, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add skin, hair, shadows on the faces, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each thing. Landscape 16:9 image, the same size as image 2."""

TPL_SHEET_FULL = """Edit the attached image. It is a sprite sheet of 4 cells in 2 rows of 2, each cell framed in black on a light grey background. Every cell holds the same pixel-art portrait of a soldier, head and shoulders, 40 x 71 pixels drawn as 8 x 8 blocks, on flat magenta.

The cells are numbered left to right: top row 1, 2; bottom row 3, 4. In each cell change only the facial expression, as listed:
{SUBJECT}

In every cell keep everything else exactly as it is: the same person and identity, the skin, the whole skull, the hair, the ears, the neck, the shoulders, the shirt, the lighting, the colours, the position and the size. Only the eyes, the eyebrows, the mouth and the muscles around them change; the head stays frontal and in the same place inside its cell.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. Do not add numbers, labels, text or anything between the cells.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette. Vertical 9:16 image, the same size as the attached one."""

TEMPLATES = {
 'rtesta': {'name': 'Ritratto: testa base', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il manichino del cranio di questa testa, tutte e due qui sotto (tieni premuto per salvarle). Chat nuova per ogni testa. Carica il PNG scaricato da Gemini, non uno screenshot.", 'text': TPL_HEAD},
 'rpezzo': {'name': 'Ritratto: pezzo sul manichino', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il manichino. Per i pezzi a tre crani lo stesso prompt tre volte, cambiando solo il manichino, e ogni immagine si carica nel riquadro del suo cranio.", 'text': TPL_PIECE},
 'rfoglio-espr': {'name': 'Ritratto: foglio delle espressioni', 'v': 1, 'attach': "Una sola immagine: il foglio di questa testa qui sotto (tieni premuto per salvarlo). Carica il PNG scaricato da Gemini, non uno screenshot.", 'text': TPL_SHEET_FACES},
 'rfoglio-tre': {'name': 'Ritratto: foglio dei tre crani', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio dei tre crani, tutte e due qui sotto (tieni premuto per salvarle). Carica il PNG scaricato da Gemini, non uno screenshot.", 'text': TPL_SHEET_TRIO},
 'rfoglio-teste': {'name': 'Ritratto: foglio di tre teste', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio dei tre crani.", 'text': TPL_SHEET_HEADS},
 'rfoglio-segni': {'name': 'Ritratto: foglio di occhiali, segni e ferite', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio dei visi.", 'text': TPL_SHEET_MARKS},
 'rfoglio-ritratti': {'name': 'Ritratto: foglio di quattro ritratti interi', 'v': 1, 'attach': "Una sola immagine: il foglio di questa testa.", 'text': TPL_SHEET_FULL},
 'respr': {'name': 'Ritratto: espressione', 'v': 1, 'attach': "Una sola immagine: la testa scelta di questa scheda (riquadro Neutra), scaricata dalla scheda stessa. Ogni espressione si carica nel suo riquadro.", 'text': TPL_FACE},
}


def head_subject(h):
    """A head's SUBJECT: its description and the line that makes its sex read."""
    return h[6] + '. ' + (WOMAN if h[0][0] == 'F' else MAN)


def piece_subject(piece, fit):
    """A piece's SUBJECT: what to draw and how it sits on the mannequin."""
    return 'Draw ' + piece + ' on the mannequin, fitted exactly to its head: ' + fit + '.'


def sheet_faces_subject():
    """The expression sheet's SUBJECT: what each of the cells 2-8 shows."""
    return '\n'.join(f'Cell {i}: {d}.' for i, (_, _, d) in enumerate(EXPRESSIONS, start=2))


def full_sheet_subject(part):
    """A whole-portrait expression sheet's SUBJECT (fogli.FULL: sheet a or b of a head)."""
    from fogli import FULL
    text = {k: d for k, _, d in EXPRESSIONS}
    return '\n'.join(f'Cell {i}: {text[e]}.' if e else f'Cell {i}: leave it exactly as it is, the neutral face.'
                     for i, e in enumerate(FULL[part], start=1))


def full_test_steps(sheet_asset):
    """The step 1 redo with whole portraits (2026-12-16, the director: «il ritratto risulta tagliato»), two sheets of
    F01, after the second test; `ready` once the director chooses whole portraits."""
    att = [{'asset': sheet_asset, 'label': 'foglio dei ritratti', 'file': 'foglio-ritratti-F01.png'}]
    return {f'ritpassi/p01{part}': {'title': f"Prova, rifatta a ritratto intero ({n} di 2): le espressioni di una faccia",
                                    'tpl': 'rfoglio-ritratti', 'subject': full_sheet_subject(part), 'attach': att,
                                    'ready': False, 'key': f'prova-F01-{part}', 'ord': 20 + 2 * n}
            for n, part in enumerate(('a', 'b'), start=1)}


def sheet_piece_subject(piece, fit):
    """A three-skull piece sheet's SUBJECT."""
    return 'The piece: ' + piece + '. How it sits on each mannequin: ' + fit + '.'


def fill(tpl, subject):
    """A template's text with its SUBJECT."""
    return TEMPLATES[tpl]['text'].replace('{SUBJECT}', subject)


# ------------------------------------------------------------------------------------------------ markdown copies
def write_markdown():
    """The three markdown copies of the prompts, for reading outside the Studio."""
    head = ["# Ritratti: prompt delle teste per Gemini (Nano Banana 3)\n\n",
            "Copia di consultazione: i prompt si usano dallo **Studio asset**, gruppo «Ritratti». Fonte: `tools/ritratti/scrivi_prompt.py`. ",
            "Progetto: [../ritratti.md](../ritratti.md).\n\n",
            "Allegati: `riferimento/ritratto-prova-16x.png` (stile), poi `riferimento/manichino-<cranio>-16x.png`.\n\n",
            "| Codice | Sesso | Età | Corporatura e cranio | Origine | Fisionomia |\n|---|---|---|---|---|---|\n"]
    for c, s, a, b, o, f, _ in H:
        head.append(f"| {c} | {s} | {a} | {b}, {SKULL[b]} | {o} | {f} |\n")
    for h in H:
        head.append(f"\n## {h[0]} · {h[1].capitalize()} {h[2].split(',')[0]}, {h[3]}, {h[4]} (cranio {SKULL[h[3]]})\n\n```text\n{fill('rtesta', head_subject(h))}\n```\n")
    (ROOT / 'design/ritratti/prompt-gemini.md').write_text(''.join(head), encoding='utf-8')
    p = ["# Ritratti: prompt dei pezzi per Gemini (Nano Banana 3)\n\n",
         "Copia di consultazione: i prompt si usano dallo **Studio asset**, gruppo «Ritratti». Fonte: `tools/ritratti/scrivi_prompt.py`.\n\n",
         "| Gruppo | Pezzi | Crani | Immagini |\n|---|---|---|---|\n"]
    total = 0
    for g, name, _, items in GROUPS:
        n = sum(3 if k == 3 else 1 for *_, k in items); total += n
        p.append(f"| {g} · {name} | {len(items)} | {'3' if items[0][4] == 3 else '1 (medio)'} | {n} |\n")
    p.append(f"| **Totale** | | | **{total}** |\n")
    for g, name, note, items in GROUPS:
        p.append(f"\n## {g} · {name}\n\n{note}\n")
        for code, it, piece, fit, k in items:
            p.append(f"\n### {code} · {it}\n\n```text\n{fill('rpezzo', piece_subject(piece, fit))}\n```\n")
    (ROOT / 'design/ritratti/prompt-pezzi.md').write_text(''.join(p), encoding='utf-8')
    e = ["# Ritratti: prompt delle espressioni per Gemini (Nano Banana 3)\n\n",
         "Copia di consultazione: si usano dallo **Studio asset**, nella scheda di ogni testa. Si allega la testa scelta ",
         "(pulita da Claude); un'immagine per espressione e per testa.\n"]
    for k, it, d in EXPRESSIONS:
        e.append(f"\n## {k} · {it}\n\n```text\n{fill('respr', d)}\n```\n")
    (ROOT / 'design/ritratti/prompt-espressioni.md').write_text(''.join(e), encoding='utf-8')
    a1 = next(i for *_, items in GROUPS for i in items if i[0] == 'A1')
    f = ["# Ritratti: prompt dei fogli per Gemini (Nano Banana 3), in prova\n\n",
         "Copia di consultazione: si usano dallo **Studio asset**, schede «PROVA foglio». Modelli da allegare: ",
         "`riferimento/foglio-espressioni-<testa>.png` e `riferimento/foglio-tre-crani.png` (`tools/ritratti/fogli.py`).\n",
         f"\n## Espressioni di F01 (allegato: foglio-espressioni-F01.png)\n\n```text\n{fill('rfoglio-espr', sheet_faces_subject())}\n```\n",
         f"\n## A1 sui tre crani (allegati: ritratto-prova-16x.png, foglio-tre-crani.png)\n\n```text\n{fill('rfoglio-tre', sheet_piece_subject(a1[2], a1[3]))}\n```\n"]
    (ROOT / 'design/ritratti/prompt-fogli.md').write_text(''.join(f), encoding='utf-8')


# ------------------------------------------------------------------------------------------------ the Studio
GROUP = 'Ritratti'
# reference cards: (id, name, file under design/ritratti/riferimento, what it is)
REFS = [
 ('rit:stile', 'Riferimento · stile (ritratto di prova)', 'ritratto-prova-16x.png', "Il ritratto di prova del direttore, 40 × 71 ingrandito 16 volte, su magenta: si allega come prima immagine a ogni prompt dei ritratti, solo per lo stile."),
 ('rit:man-stretto', 'Riferimento · manichino stretto', 'manichino-stretto-16x.png', "Il cranio stretto (magri): inquadratura, righe di occhi, naso e bocca, sagoma della calotta."),
 ('rit:man-medio', 'Riferimento · manichino medio', 'manichino-medio-16x.png', "Il cranio medio: inquadratura, righe di occhi, naso e bocca, sagoma della calotta."),
 ('rit:man-largo', 'Riferimento · manichino largo', 'manichino-largo-16x.png', "Il cranio largo (robusti): inquadratura, righe di occhi, naso e bocca, sagoma della calotta."),
 ('rit:foglio-tre', 'Riferimento · foglio dei tre crani', 'foglio-tre-crani.png', "I tre manichini affiancati, 10 px per pixel, in riquadri neri su grigio (tools/ritratti/fogli.py): si allega ai fogli dei pezzi a tre crani."),
 ('rit:foglio-F01', 'Riferimento · foglio delle espressioni di F01', 'foglio-espressioni-F01.png', "Il viso neutro di F01 ripetuto in 8 riquadri, 8 px per pixel (tools/ritratti/fogli.py): Gemini cambia l'espressione nei riquadri 2-8."),
]
# the reference pictures as uploaded to the Studio (2026-12-16): the page shows a card's `chosen` asset
REF_ASSETS = {'rit:stile': '2d0619b16f3a4913a745646e7fe5b33b', 'rit:man-stretto': 'bb0312c275db544351773bb161bb4a03',
              'rit:man-medio': 'd5444d52b16ad4c098d486fa53d57a25', 'rit:man-largo': 'cb48bf47f0e1f17943234dd7d58191db',
              'rit:foglio-tre': '0c652a8d8b7c3a24a184f1937b479d3f', 'rit:foglio-F01': '438f07026535e278e7ad980b0fed071e',
              'rit:foglio-segni': 'cf28794ee0be5f47483ef07790e8909a', 'rit:foglio-ritratti-F01': '1d1e9c603ebdab19d314b7713754ca16'}
SKULLS3 = [('stretto', 'Cranio stretto'), ('medio', 'Cranio medio'), ('largo', 'Cranio largo')]


def _card(cid, name, tpl, subject, roles, today, **kw):
    """One Studio card of the group, in the Studio's card shape (see seed.py `card`)."""
    d = {'id': cid, 'name': name, 'group': GROUP, 'template': tpl, 'roles': roles, 'spec': None, 'budget': None,
         'status': 'abbozzo', 'phases': ['ok', 'todo', 'na', 'na', 'todo', 'todo', 'todo', 'na'],
         'subject': subject, 'subjectV': 1, 'log': [{'v': 'T1·D1', 'why': 'Gruppo Ritratti: prima versione (design/ritratti.md).', 'at': today}],
         'userNote': '', 'updated': today}
    d.update(kw)
    return d


def studio_docs(today, ref_assets=None):
    """The group's documents for the Studio's database: {path: data}. `ref_assets` maps a reference card's id to its
    uploaded picture's asset id (the page shows a card's `chosen`)."""
    ref_assets = ref_assets or REF_ASSETS
    docs = {}
    for cid, name, _, text in REFS:
        docs['cards/' + cid] = _card(cid, name, None, '', [], today, status='scelto', phases=['ok'] + ['na'] * 7, ref=text, chosen=ref_assets.get(cid))
    for h in H:
        sk = SKULL[h[3]]
        slots = [{'key': 'neutra', 'label': 'Neutra (testa base)', 'attach': ['rit:stile', 'rit:man-' + sk]}]
        slots += [{'key': k, 'label': it.capitalize(), 'tpl': 'respr'} for k, it, _ in EXPRESSIONS]  # texts in the template
        docs['cards/rit:' + h[0]] = _card('rit:' + h[0], f"{h[0]} · {h[1]} {h[2].split(',')[0]}, {h[3]}, {h[4]}", 'rtesta', head_subject(h),
                                          ['cranio ' + sk, h[5]], today, attach=['rit:stile', 'rit:man-' + sk], slots=slots,
                                          phases=['ok', 'todo', 'na', 'na', 'todo', 'todo', 'todo', 'todo'])
    for g, gname, note, items in GROUPS:
        for code, it, piece, fit, k in items:
            if k == 3:
                kw = {'attach': ['rit:stile'], 'slots': [{'key': s, 'label': lab, 'attach': ['rit:man-' + s]} for s, lab in SKULLS3]}
            else:
                kw = {'attach': ['rit:stile', 'rit:man-medio']}
            docs['cards/rit:' + code] = _card('rit:' + code, f"{code} · {it}", 'rpezzo', piece_subject(piece, fit), [f"{g} · {gname}", 'tre crani' if k == 3 else 'cranio medio'], today, **kw)
    # the sprite-sheet test (2026-12-16): one sheet for F01's seven expressions, one for A1 on the three skulls
    a1 = next(i for *_, items in GROUPS for i in items if i[0] == 'A1')
    why = [{'v': 'T1·D1', 'why': 'Prova dei fogli: meno immagini per Gemini (design/ritratti.md § Fogli).', 'at': today}]
    docs['cards/rit:prova-F01'] = _card('rit:prova-F01', 'PROVA foglio · F01, le 7 espressioni in una immagine', 'rfoglio-espr', sheet_faces_subject(),
                                        ['prova fogli', 'cranio stretto'], today, attach=['rit:foglio-F01'], log=why)
    docs['cards/rit:prova-A1'] = _card('rit:prova-A1', 'PROVA foglio · A1 elmetto sui tre crani in una immagine', 'rfoglio-tre', sheet_piece_subject(a1[2], a1[3]),
                                       ['prova fogli', 'tre crani'], today, attach=['rit:stile', 'rit:foglio-tre'], log=why)
    return docs


def studio_templates(today):
    """The group's prompt templates for the Studio's config/templates."""
    out = {k: dict(t, log=[{'v': 1, 'why': 'Ritratti: prima versione nello Studio (design/ritratti.md).', 'at': today}]) for k, t in TEMPLATES.items()}
    out['respr']['subjects'] = {k: d for k, _, d in EXPRESSIONS}
    out['rfoglio-espr']['subject'] = sheet_faces_subject()  # every expression sheet lists the same seven
    out['rfoglio-ritratti']['subjects'] = {k: full_sheet_subject(k) for k in ('a', 'b')}  # a step's `part` picks one  # a head card's expression slot takes its SUBJECT from here
    return out


# ------------------------------------------------------------------------------------------------ the procedure
# The director's view of the work (2026-12-16, «rendila una procedura più semplice e lineare»): numbered steps in a fixed
# order, one Gemini picture each, shown one at a time by the Studio's «Ritratti · procedura». Documents ritpassi/pNN.
SEX_IT = {'donna': ('donna', 'a'), 'uomo': ('uomo', 'o')}


def head_sheets():
    """The 24 heads in eight trios (narrow, medium, wide skull), women and men taking turns."""
    by = {k: [h for h in H if SKULL[h[3]] == k] for k in ('stretto', 'medio', 'largo')}
    for k, hs in by.items():  # women and men alternate inside each skull's list
        f, m = [h for h in hs if h[0][0] == 'F'], [h for h in hs if h[0][0] == 'M']
        by[k] = [x for pair in zip(f, m) for x in pair]
    return [[by['stretto'][i], by['medio'][(i + 1) % 8], by['largo'][(i + 2) % 8]] for i in range(8)]


def plain(h):
    """A head in plain Italian words: «donna giovane, Nord Europa»."""
    return f"{h[1]} {h[2].split(',')[0]}, {h[4]}"


def procedure_steps(assets=None):
    """The procedure's documents, {path: data}, in their order (`ord`). A step whose pictures do not exist yet
    (the expressions need the heads cleaned) is `ready: False`: the page asks the director to write «caricate»."""
    a = assets or REF_ASSETS
    stile = {'asset': a['rit:stile'], 'label': 'stile', 'file': 'stile.png'}
    tre = {'asset': a['rit:foglio-tre'], 'label': 'foglio delle tre teste', 'file': 'foglio-tre-teste.png'}
    segni = {'asset': a['rit:foglio-segni'], 'label': 'foglio dei visi', 'file': 'foglio-visi.png'}
    steps = []

    def add(title, tpl, attach, subject=None, ready=True, note=None, key=None, part=None):
        d = {'title': title, 'tpl': tpl, 'attach': attach, 'ready': ready, 'done': False, 'result': None, 'key': key}
        if part:
            d['part'] = part  # the template's subjects[part] (a whole-portrait sheet's four expressions)
        if subject is not None:
            d['subject'] = subject
        if note:
            d['note'] = note
        steps.append(d)

    a1 = next(i for *_, items in GROUPS for i in items if i[0] == 'A1')
    full = {'asset': a['rit:foglio-ritratti-F01'], 'label': 'foglio dei ritratti', 'file': 'foglio-ritratti-F01.png'}
    for n, part in enumerate(('a', 'b'), start=1):  # the director chose whole portraits (2026-12-16)
        add(f"Prova, rifatta a ritratto intero ({n} di 2): le espressioni di una faccia", 'rfoglio-ritratti', [full],
            key=f'prova-F01-{part}', part=part,
            note="Una prova: se viene bene, le espressioni di tutte le facce si fanno così, due immagini per faccia." if n == 1 else None)
    add("Prova: l'elmetto su tre teste in una sola immagine", 'rfoglio-tre', [stile, tre],
        sheet_piece_subject(a1[2], a1[3]), key='prova-A1', note="L'altra prova, per i pezzi.")
    for i, trio in enumerate(head_sheets(), 1):
        subj = '\n'.join(f"{side}: {h[6]}. {WOMAN if h[0][0] == 'F' else MAN}" for side, h in
                         zip(('Left cell', 'Middle cell', 'Right cell'), trio))
        add(f"Tre facce nuove ({i} di 8): " + '; '.join(plain(h) for h in trio), 'rfoglio-teste', [stile, tre], subj,
            ready=i > 1, key='teste' + str(i))  # the first waits for Claude to look at the two tests
    for h in H:
        for n, part in enumerate(('a', 'b'), start=1):
            add(f"Le espressioni di {h[0]} ({n} di 2): {plain(h)}", 'rfoglio-ritratti', [], ready=False,
                key=f'espr-{h[0]}-{part}', part=part)
    words = {'A': 'Copricapo', 'B': 'Capelli', 'C': 'Barba'}
    for g, _, _, items in GROUPS:
        if g not in words:
            continue
        for code, it, piece, fit, k in items:
            if code == 'A1':
                continue  # made by the second test
            add(f"{words[g]}: {it}, su tre teste", 'rfoglio-tre', [stile, tre], sheet_piece_subject(piece, fit), key=code)
    from fogli import MARKS  # the marks sheets' cell order lives with the slicer
    allp = {code: (it, piece, fit) for *_, items in GROUPS for code, it, piece, fit, _ in items}
    for n, (name, codes) in enumerate(MARKS.items(), 1):
        subj = '\n'.join(f"Cell {i}: {allp[c][1]}; {allp[c][2]}." for i, c in enumerate(codes, 1))
        add(f"Occhiali, cicatrici, tatuaggi e ferite ({n} di 2): " + ', '.join(allp[c][0] for c in codes), 'rfoglio-segni',
            [stile, segni], subj, key=name)
    return {f'ritpassi/p{n:02d}': dict(d, ord=n * 10) for n, d in enumerate(steps, 1)}


if __name__ == '__main__':
    write_markdown()
