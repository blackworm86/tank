"""The portraits' Gemini prompts (design/ritratti.md), one source for the Studio and the markdown copies.

    python tools/ritratti/scrivi_prompt.py

Writes design/ritratti/prompt-procedura.md, the reading copy of the director's 51-step procedure (`procedure_steps()`,
the Studio's ritpassi/rNN). tools/asset-pipeline/studio/seed.py imports `studio_docs()` and `studio_templates()` from
here to put the same templates and cards in the Studio's group "Ritratti", so a change made here reaches both.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SKULL = {'magra': 'stretto', 'magro': 'stretto', 'media': 'medio', 'medio': 'medio', 'robusta': 'largo', 'robusto': 'largo'}
WOMAN = ("She must read clearly as a woman even with a shaved head and later under a helmet: softer and finer features than a man "
         "of her age, fuller lips, thinner arched eyebrows, visible eyelashes, a smaller nose, a smooth rounded forehead, a slender "
         "neck with no Adam's apple, narrower shoulders.")
MAN = "He must read clearly as a man: a heavier brow, a stronger jaw and chin, thicker eyebrows, a visible Adam's apple."

# beards and moustaches are part of a head (the director, 2026-12-16): about half of the men are born with one, so it
# the beards Gemini drew on the first heads (approved procedure of 2026-12-16), to be shaved off by the redo of phase A;
# since the director's «Barbe separate» every head is bald and clean-shaven and beards are BEARDS
V1_BEARD = {
    'M03': 'a full grey beard, short and thick, with a moustache',
    'M06': 'long thick sideburns joined to a short black beard along the jaw',
    'M07': 'a long full beard and moustache, black streaked with grey, reaching the collar',
    'M08': 'a thick black moustache, no beard',
    'M09': 'an unkempt stubble of a few days on the jaw, the chin and above the lip',
    'M10': 'a neat black goatee: a moustache joined to a small beard on the chin',
}

# the beards (phase E, «Barbe separate», 2026-12-16): (code, Italian name, what to draw). Each on a face sheet of the
# eight expressions on the medium mannequin, medium brown; the game recolours it like the hair and shows the cell of
# the current expression
BEARDS = [
 ("C1", "barba piena", "a full beard, short and thick, with a moustache, covering the jaw, the chin and the cheeks up to the cheekbones"),
 ("C2", "basette con barba corta", "long thick sideburns joined to a short beard along the jaw and the chin, with no moustache"),
 ("C3", "barba lunga", "a long full beard and moustache, hanging below the chin down to the collar"),
 ("C4", "baffi", "a thick moustache above the upper lip, its ends reaching the corners of the mouth, and no beard"),
 ("C5", "barba incolta", "an unkempt stubble of a few days on the jaw, the chin and above the upper lip, drawn as scattered darker pixels on the skin"),
 ("C6", "pizzetto", "a neat goatee: a moustache joined to a small beard on the chin, the cheeks shaved"),
]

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
  ("A5", "cappello a tesa morbida", "a soft wide-brimmed olive bush hat, its brim slightly floppy", "it sits on the top of the skull, the brim all round at the eyebrows' height and 2-3 pixels wider than the skull on each side", 3),
  ("A6", "bandana sulla testa", "a red cloth bandana tied over the whole top of the head, the knot's two tails hanging behind the viewer's right ear", "it covers the skull down to the middle of the forehead, tight on the skull's outline", 3),
 ]),
 ("B", "Capelli", "I capelli toccano la sagoma della testa: tre ritratti, uno per cranio. Tutti castano medio: il colore lo cambia il gioco.", [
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

Same for every portrait: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. The head is shaved completely bald: smooth bare skin over the whole skull, the temples and the nape, lit and shaded like the forehead, with no hair and no shadow of stubble, so the shape of the skull is visible; hair is added later. The eyebrows stay. Every face is clean-shaven: no beard, no moustache, no stubble; beards are added later. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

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

TPL_SHEET_HEADS = """Create new pixel-art portraits of soldiers in one sheet, using the two attached images.

Image 1 is the STYLE reference only: copy its pixel-art style, its colour palette, its shading, its dark outlines and its lighting. Do NOT copy its face or its helmet.

Image 2 is the sheet to fill: 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks. Replace each mannequin with the person listed for its cell, exactly where the mannequin is: the eyes on its two dark eye marks, the tip of the nose on the nose mark, the mouth on the mouth mark, and the chin, the neck and the shoulders at the same height. The top of the skull, the temples and the ears must have exactly the mannequin's outline and width. Below the cheekbones the jaw, the cheeks, the chin and the neck follow each person's description and may differ from the mannequin. Do not draw the mannequins, their marks or any guide lines in the result.

The people, all clearly different individuals:
{SUBJECT}

Same for all: front view, looking straight at the viewer, neutral expression, mouth closed, eyes open. Every head is shaved completely bald: smooth bare skin over the whole skull, the temples and the nape, lit and shaded like the forehead, with no hair and no shadow of stubble, so the shape of the skull is visible; hair is added later. The eyebrows stay. Every face is clean-shaven: no beard, no moustache, no stubble; beards are added later. No glasses, no hat, no helmet, no jewellery, no scars, no tattoos, no make-up. Plain olive-drab military shirt with an open collar, like image 1. Light from the upper left. Strong contrast like image 1: a dark brown outline around the head, the ears, the jaw and the neck, deep shadows under the eyebrows, under the nose, under the lower lip and under the chin, dark well-defined eyebrows and eyes.

Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background, and one flat magenta #FF00FF everywhere inside the cells outside the figures. No numbers, labels, text or watermark.

Style rules: true pixel art, every pixel a perfectly square 8 x 8 block aligned to the grid of the cells, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, at most 32 colours. Vertical 9:16 image, the same size as image 2."""

TPL_SHEET_PIECES = """Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds a grey mannequin on magenta, 40 x 71 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mannequins have different skull widths: narrow, medium or wide.

Draw in each cell what is listed for it, fitted exactly to that cell's mannequin and its own outline:
{SUBJECT}

Leave every other pixel of image 2 exactly as it is: the grey mannequins, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add a face, skin, shadows on the mannequins, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each piece. Vertical 9:16 image, the same size as image 2."""

TPL_SHEET_MARKS = """Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 8 cells in 2 rows of 4, each framed in black on a light grey background. Every cell holds the same grey mannequin face on magenta, 32 x 42 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The cells are numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8.

Draw one thing on the mannequin face of each cell, as listed:
{SUBJECT}

Leave every other pixel of image 2 exactly as it is: the grey faces, their dark marks, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add skin, hair, shadows on the faces, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours for each thing. Landscape 16:9 image, the same size as image 2."""

# the redo of phase A («Barbe separate», 2026-12-16): the director's first heads, shaved and with their beards removed
TPL_SHAVE_SHEET = """Edit the attached image. It is a sheet of 4 pixel-art portraits of soldiers in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each portrait is 40 x 71 pixels drawn as 8 x 8 blocks, on flat magenta.

Shave every head completely bald: remove all the hair from the top of the skull, the temples, the sides and the nape, and paint the whole skull in bare skin of the same colour as the forehead, with the same light from the upper left, the same shading and the same dark outline. The outline of the skull keeps exactly its present shape and size: do not make the head smaller, taller or narrower. No shadow of stubble on the skull. Keep the eyebrows.

Every face must be clean-shaven: no beard, no moustache, no stubble. Cell by cell:
{SUBJECT}

Keep everything else exactly as it is: the same people and identities, the eyes, the eyebrows, the nose, the mouth, the ears, the wrinkles, the skin colours, the neck, the shirt, the lighting, the position and the size of every portrait. Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames, the light grey background and the flat magenta #FF00FF inside the cells. No numbers, labels, text or watermark.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as the attached image. Vertical 9:16 image, the same size as the attached one."""

# the narrow heads redone (the director, 16 December: «Rifalle strette»): their shaved heads came out as wide as the
# wide skull; the guide sheet (fogli.narrow_guide) holds each head cut to the narrow mannequin with a cyan band outside
TPL_NARROW_SHEET = """Edit image 2. Image 1 shows the same four people as they were drawn before, too wide: use it only to keep each person's identity, skin and features.

Image 2 is a sheet of 4 cells in 2 rows of 2, each framed in black on a light grey background, numbered left to right: top row 1, 2; bottom row 3, 4. Each cell holds one of these people, 40 x 71 pixels drawn as 8 x 8 blocks, already cut to the right narrow skull: around the top of the head and the sides of the face a flat cyan #00FFFF band marks where the head must NOT be.

In every cell:
- Turn every cyan pixel into flat magenta #FF00FF background. Nothing of the head may stay in the place of the cyan band, and nothing cyan may remain.
- Finish the head inside the cut: a dark brown outline along the cut edge, the bald skull rounded and shaded as before, and the ears drawn smaller, against the cut edge, between the eye row and the nose row, still inside the cut.
- Do not widen the head. It is exactly as wide as the cut: 24 pixels (3 cells of the 8 x 8 grid less than before on each side) at the temples, 28 pixels with the ears. The top of the skull stays at the same height.
- Keep the face exactly as it is in image 2: the eyes, the eyebrows, the nose, the mouth, the skin, the wrinkles and the freckles, in the same place and size. The neck, the shirt and everything below the cyan band stay unchanged.

The heads stay shaved bald and clean-shaven. Keep the sheet itself unchanged: the same 4 cells in the same places and sizes, the black frames and the light grey background. No numbers, labels, text or watermark.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, the same palette as image 2. Vertical 9:16 image, the same size as image 2."""

# the beards (phase E): one beard on the eight expressions of the medium mannequin face
TPL_SHEET_BEARDS = """Edit image 2, and use image 1 only as the style reference: its pixel-art style, its shading, its dark outlines and its palette.

Image 2 is a sheet of 8 cells in 2 rows of 4, each framed in black on a light grey background, numbered left to right: top row 1, 2, 3, 4; bottom row 5, 6, 7, 8. Every cell holds the same grey mannequin face on magenta, 32 x 42 pixels drawn as 8 x 8 blocks, with dark marks for the eyes, the nose and the mouth. The mouth mark is different in each cell, because each cell is one facial expression: cells 1 to 4 the mouth closed (neutral, looking left, looking right, eyes closed), cell 5 a grimace of pain with clenched teeth, cell 6 a shout with the mouth wide open, cell 7 a grin raised on one side, cell 8 fear with the mouth slightly open.

Draw the same beard on all 8 faces: {SUBJECT}

The beard follows the mouth of its own cell: it frames the dark mouth mark and never covers it, it opens around an open mouth, and in cell 6 the lower beard drops 1-2 pixels with the open jaw. The beard is the same in every cell otherwise: the same shape, length, thickness and colour. It is medium brown, because the game recolours it, with darker strands and a dark outline like image 1.

Leave every other pixel of image 2 exactly as it is: the grey faces, their dark marks for the eyes, the nose and the mouth, the magenta inside the cells, the black frames and the light grey background must not change at all, not even their colour. Do not add skin, hair on the head, shadows on the faces, numbers, labels or text.

Style rules: true pixel art on the same grid, every pixel a perfectly square 8 x 8 block aligned to the grid, hard edges, no anti-aliasing, no blur, no smooth gradients, no noise, a dark outline like image 1, at most 16 colours. Landscape 16:9 image, the same size as image 2."""

TEMPLATES = {
 'rtesta': {'name': 'Ritratto: testa base', 'v': 2, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il manichino del cranio di questa testa, tutte e due qui sotto (tieni premuto per salvarle). Chat nuova per ogni testa. Carica il PNG scaricato da Gemini, non uno screenshot.", 'text': TPL_HEAD},
 'rpezzo': {'name': 'Ritratto: pezzo sul manichino', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il manichino. Per i pezzi a tre crani lo stesso prompt tre volte, cambiando solo il manichino, e ogni immagine si carica nel riquadro del suo cranio.", 'text': TPL_PIECE},
 'rfoglio-espr': {'name': 'Ritratto: foglio delle espressioni', 'v': 1, 'attach': "Una sola immagine: il foglio con il viso di questa testa ripetuto 8 volte.", 'text': TPL_SHEET_FACES},
 'rteste4': {'name': 'Ritratto: foglio di quattro teste', 'v': 2, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio delle quattro teste.", 'text': TPL_SHEET_HEADS},
 'rpezzi4': {'name': 'Ritratto: foglio di quattro pezzi sulla testa', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio dei quattro manichini.", 'text': TPL_SHEET_PIECES},
 'rrasa4': {'name': 'Ritratto: quattro teste da rasare', 'v': 1, 'attach': "Una sola immagine: la prima versione di questo foglio, quella che hai già fatto.", 'text': TPL_SHAVE_SHEET},
 'rstretti4': {'name': 'Ritratto: quattro teste strette da rifinire', 'v': 1, 'attach': "Due immagini, in quest'ordine: il foglio delle teste rasate (le persone) e il foglio guida con le teste già tagliate strette.", 'text': TPL_NARROW_SHEET},
 'rbarba8': {'name': 'Ritratto: foglio di una barba sulle otto espressioni', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio degli otto visi.", 'text': TPL_SHEET_BEARDS},
 'rfoglio-segni': {'name': 'Ritratto: foglio di occhiali, segni e ferite', 'v': 1, 'attach': "Due immagini, in quest'ordine: il ritratto di prova (stile) e il foglio dei visi.", 'text': TPL_SHEET_MARKS},
 'respr': {'name': 'Ritratto: espressione', 'v': 1, 'attach': "Una sola immagine: la testa scelta di questa scheda (riquadro Neutra), scaricata dalla scheda stessa. Ogni espressione si carica nel suo riquadro.", 'text': TPL_FACE},
}


def head_subject(h):
    """A head's SUBJECT: its description and the line that makes its sex read (every head is bald and clean-shaven)."""
    return h[6] + '. ' + (WOMAN if h[0][0] == 'F' else MAN)


def piece_subject(piece, fit):
    """A piece's SUBJECT: what to draw and how it sits on the mannequin."""
    return 'Draw ' + piece + ' on the mannequin, fitted exactly to its head: ' + fit + '.'


def sheet_faces_subject():
    """The expression sheet's SUBJECT: what each of the cells 2-8 shows."""
    return '\n'.join(f'Cell {i}: {d}.' for i, (_, _, d) in enumerate(EXPRESSIONS, start=2))


def fill(tpl, subject):
    """A template's text with its SUBJECT."""
    return TEMPLATES[tpl]['text'].replace('{SUBJECT}', subject)


# ------------------------------------------------------------------------------------------------ markdown copies
def write_markdown():
    """The reading copy of the procedure's prompts, design/ritratti/prompt-procedura.md (the Studio is where they are
    used)."""
    out = ["# Ritratti: i prompt della procedura per Gemini (Nano Banana 3)\n\n",
           "Copia di consultazione: i prompt si usano dallo **Studio asset**, vista «Ritratti · procedura», un passo alla ",
           "volta. Fonte: `tools/ritratti/scrivi_prompt.py`; fogli da allegare in `riferimento/foglio-*.png` ",
           "(`tools/ritratti/fogli.py`). Progetto: [../ritratti.md](../ritratti.md).\n\n",
           "Le teste sono tutte rasate e senza barba: capelli (fase D) e barbe (fase E) si aggiungono sopra.\n\n",
           "| Codice | Sesso | Età | Corporatura e cranio | Origine | Fisionomia |\n|---|---|---|---|---|---|\n"]
    for c, sx, a, b, o, f, _ in H:
        out.append(f"| {c} | {sx} | {a} | {b}, {SKULL[b]} | {o} | {f} |\n")
    tpls = studio_templates('')
    for n, st in enumerate(procedure_steps().values(), 1):
        t = tpls[st['tpl']]
        att = ', '.join(a['file'] for a in st['attach']) or 'il foglio del viso di questa testa (lo prepara Claude)'
        out.append(f"\n## Passo {n} · Fase {st['phase']} · {st['title']}\n\nAllegati: {att}.\n\n```text\n"
                   f"{t['text'].replace('{SUBJECT}', st.get('subject', t.get('subject', '')))}\n```\n")
    (ROOT / 'design/ritratti/prompt-procedura.md').write_text(''.join(out), encoding='utf-8')


# ------------------------------------------------------------------------------------------------ the Studio
GROUP = 'Ritratti'
# reference cards: (id, name, file under design/ritratti/riferimento, what it is)
REFS = [
 ('rit:stile', 'Riferimento · stile (ritratto di prova)', 'ritratto-prova-16x.png', "Il ritratto di prova del direttore, 40 × 71 ingrandito 16 volte, su magenta: si allega come prima immagine a ogni prompt dei ritratti, solo per lo stile."),
 ('rit:man-stretto', 'Riferimento · manichino stretto', 'manichino-stretto-16x.png', "Il cranio stretto (magri): inquadratura, righe di occhi, naso e bocca, sagoma della calotta."),
 ('rit:man-medio', 'Riferimento · manichino medio', 'manichino-medio-16x.png', "Il cranio medio: inquadratura, righe di occhi, naso e bocca, sagoma della calotta."),
 ('rit:man-largo', 'Riferimento · manichino largo', 'manichino-largo-16x.png', "Il cranio largo (robusti): inquadratura, righe di occhi, naso e bocca, sagoma della calotta."),
]
# the reference pictures as uploaded to the Studio (2026-12-16): the page shows a card's `chosen` asset
REF_ASSETS = {'rit:stile': '2d0619b16f3a4913a745646e7fe5b33b', 'rit:man-stretto': 'bb0312c275db544351773bb161bb4a03',
              'rit:man-medio': 'd5444d52b16ad4c098d486fa53d57a25', 'rit:man-largo': 'cb48bf47f0e1f17943234dd7d58191db',
              'rit:foglio-F01': '438f07026535e278e7ad980b0fed071e', 'rit:foglio-segni': 'cf28794ee0be5f47483ef07790e8909a'}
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
    return docs


def studio_templates(today):
    """The group's prompt templates for the Studio's config/templates."""
    out = {k: dict(t, log=[{'v': 1, 'why': 'Ritratti: prima versione nello Studio (design/ritratti.md).', 'at': today}]) for k, t in TEMPLATES.items()}
    out['respr']['subjects'] = {k: d for k, _, d in EXPRESSIONS}
    out['rfoglio-espr']['subject'] = sheet_faces_subject()  # every expression sheet lists the same seven
    return out


# ------------------------------------------------------------------------------------------------ the procedure
# The director's view of the work (approved 2026-12-16, beards made separate the same day): 51 Gemini pictures in a fixed order, shown one at a time by
# the Studio's «Ritratti · procedura» (documents ritpassi/rNN). Two kinds of sheet (tools/ritratti/fogli.py):
# «ritratto intero», four 40 x 71 portraits 2 x 2, for the heads and everything on the head; «solo viso», eight faces,
# for what changes only on the face, pasted by the game on the whole head.
SKULLS = ['stretto', 'medio', 'largo']
PHASES = {'A': 'Teste', 'B': 'Espressioni', 'C': 'Copricapi', 'D': 'Capelli', 'E': 'Barbe', 'F': 'Viso'}
# the face sheets of group D, E and G, cell by cell
MARKS = {"segni1": ["D1", "D2", "D3", "D4", "D5", "E1", "E2", "E3"],
         "segni2": ["E4", "E5", "E6", "E7", "G1", "G2", "G3", "G4"]}
# heads whose expressions are kept: none since the narrow heads are redone («Rifalle strette», 16 December); F01's
# first expressions (design/ritratti/gemini/foglio-F01-prova1.png) are history
KEPT = set()
F01_SHEET = '20bfe16f2384f9ec6c6079b2b29b8f77'  # the director's F01 expression sheet in the Studio
# the director's first version of each head sheet (2026-12-16), with hair and some beards: phase A is redone by
# shaving these (template rrasa4), so the people stay the same; design/ritratti/gemini/foglio-<name>-v1.png
A_FIRST = {'teste-stretto-1': '4c1f82291f05f3ac56ff861b359adc2a', 'teste-stretto-2': '2a58de89bc17c81f905606303a034635',
           'teste-medio-1': '89fe15246c649fabfe57229670d42eb6', 'teste-medio-2': '33f810f31531f7c6c34541f07d4815c5',
           'teste-largo-1': '1c95eb3d1531b336268148b57a1065d0', 'teste-largo-2': '6e04591baa1f959debc7996859e64312'}
# the shaved narrow sheets (2026-12-16), too wide: the people to keep when they are redone narrow (template rstretti4)
A_SHAVED = {'teste-stretto-1': '02e29d08b064c77ac477662e71873db7', 'teste-stretto-2': '3d20ce73818de7be11ab82a00c403da6'}
NARROW = [h[0] for h in H if SKULL[h[3]] == 'stretto']


def sheet_plan():
    """The 53 sheets (51 and the two narrow redos, `extra`) in order: {'name', 'phase', 'kind' ('ritratti' or 'facce'), 'cells'}. A cell is ('testa', code,
    skull), ('pezzo', code, skull), ('espr', head, expression or None for the neutral face), ('barba', code, expression
    or None), ('segno', code), or None for a cell left as it is."""
    plan = []
    for sk in SKULLS:  # A: two sheets a skull, two women and two men each
        f = [h[0] for h in H if SKULL[h[3]] == sk and h[0][0] == 'F']
        m = [h[0] for h in H if SKULL[h[3]] == sk and h[0][0] == 'M']
        for i in range(2):
            plan.append({'name': f'teste-{sk}-{i + 1}', 'phase': 'A', 'kind': 'ritratti',
                         'cells': [('testa', c, sk) for c in (f[2 * i], m[2 * i], f[2 * i + 1], m[2 * i + 1])]})
    for i, name in enumerate(A_SHAVED, 1):  # A: the narrow heads redone, cut to the narrow skull
        cells = next(x for x in plan if x['name'] == name)['cells']
        plan.append({'name': f'stretti-{i}', 'phase': 'A', 'kind': 'ritratti', 'extra': True,
                     'cells': [('stretta', c[1], 'stretto') for c in cells]})
    for h in H:  # B: one sheet a head
        plan.append({'name': 'espr-' + h[0], 'phase': 'B', 'kind': 'facce',
                     'cells': [('espr', h[0], None)] + [('espr', h[0], e[0]) for e in EXPRESSIONS]})
    for g, phase in (('A', 'C'), ('B', 'D')):  # C and D: every piece on the three skulls, four portraits a sheet
        items = next(it for code, _, _, it in GROUPS if code == g)
        cells = [('pezzo', i[0], sk) for i in items for sk in SKULLS]
        for n in range(0, len(cells), 4):
            chunk = cells[n:n + 4]
            plan.append({'name': f'{PHASES[phase].lower()}-{n // 4 + 1}', 'phase': phase, 'kind': 'ritratti',
                         'cells': chunk + [None] * (4 - len(chunk))})
    for b in BEARDS:  # E: one beard a sheet, on the eight expressions of the medium face
        plan.append({'name': 'barba-' + b[0], 'phase': 'E', 'kind': 'facce',
                     'cells': [('barba', b[0], None)] + [('barba', b[0], e[0]) for e in EXPRESSIONS]})
    for name, codes in MARKS.items():  # F: the face pieces, eight a sheet on the medium face
        plan.append({'name': name, 'phase': 'F', 'kind': 'facce', 'cells': [('segno', c) for c in codes]})
    return plan


def plain(h):
    """A head in plain Italian words: «donna giovane, Nord Europa»."""
    return f"{h[1]} {h[2].split(',')[0]}, {h[4]}"


def sheet_assets():
    """The sheets to attach as uploaded to the Studio: {sheet name: asset id} (design/ritratti/riferimento/fogli-studio.json)."""
    path = ROOT / 'design/ritratti/riferimento/fogli-studio.json'
    return json.loads(path.read_text(encoding='utf-8')) if path.exists() else {}


def procedure_steps(assets=None):
    """The procedure's documents, {path: data}, in their order (`ord`). A step whose sheet needs Claude first (the
    expressions need the heads cleaned) is `ready: False`: the page asks the director to write «caricate». The last
    step of each phase has `phaseEnd`. The 51 sheets of the approved procedure are ritpassi/r01-r51 (ord n x 10); the
    two narrow redos are r06a and r06b (ord 62, 64), and the expressions of the narrow heads come last in phase B
    (ord 301-308), so the director can go on with the others while they wait."""
    a = dict(REF_ASSETS, **(assets or sheet_assets()))
    stile = {'asset': a['rit:stile'], 'label': 'stile', 'file': 'stile.png'}
    heads = {h[0]: h for h in H}
    allp = {code: (it, piece, fit) for *_, items in GROUPS for code, it, piece, fit, _ in items}
    plan, steps = sheet_plan(), []
    count = {ph: sum(1 for x in plan if x['phase'] == ph and not x.get('extra')) for ph in PHASES}
    seen = {ph: 0 for ph in PHASES}
    paths, n = [], 0
    for sh in plan:
        ph, cells = sh['phase'], sh['cells']
        if sh.get('extra'):
            k = int(sh['name'].split('-')[1])
            paths.append((f"ritpassi/r06{'ab'[k - 1]}", 60 + 2 * k))
        else:
            n += 1
            seen[ph] += 1
            narrow = ph == 'B' and cells[0][1] in NARROW
            paths.append((f'ritpassi/r{n:02d}', 300 + NARROW.index(cells[0][1]) + 1 if narrow else n * 10))
        sheet = {'asset': a.get('foglio-' + sh['name']), 'label': 'foglio da modificare', 'file': f"foglio-{sh['name']}.png"}
        d = {'phase': ph, 'phaseName': PHASES[ph], 'key': sh['name'], 'ready': True, 'done': False, 'result': None}
        if sh.get('extra'):
            k = int(sh['name'].split('-')[1])
            src = list(A_SHAVED)[k - 1]
            d.update(title=f"Teste strette ({k} di {len(A_SHAVED)}): " + '; '.join(plain(heads[c]) for _, c, _ in cells),
                     tpl='rstretti4', subject='',
                     attach=[{'asset': A_SHAVED[src], 'label': 'le persone (teste rasate, troppo larghe)', 'file': f'foglio-{src}-rasate.png'},
                             dict(sheet, label='foglio guida: teste già tagliate strette')])
        elif ph == 'A' and sh['name'] in A_FIRST:
            lines = []
            for i, (_, c, _) in enumerate(cells, 1):
                beard = V1_BEARD.get(c)
                lines.append(f"Cell {i}: shave the head bald" + (f"; remove all his facial hair (now {beard}) and draw the upper lip, the mouth, the chin, the cheeks and the jaw in clean skin, keeping the same person" if beard else '; the face is already clean-shaven') + '.')
            d.update(title=f"Teste rasate ({seen[ph]} di {count[ph]}): " + '; '.join(plain(heads[c]) for _, c, _ in cells),
                     tpl='rrasa4', subject='\n'.join(lines),
                     attach=[{'asset': A_FIRST[sh['name']], 'label': 'foglio da modificare (la tua prima versione)', 'file': f"foglio-{sh['name']}-v1.png"}])
        elif ph == 'A':
            lines = [f"Cell {i}: this person is already drawn: leave the cell exactly as it is." if c in KEPT
                     else f"Cell {i}: {head_subject(heads[c])}" for i, (_, c, _) in enumerate(cells, 1)]
            d.update(title=f"Teste ({seen[ph]} di {count[ph]}): " + '; '.join(plain(heads[c]) + (' (già fatta)' if c in KEPT else '') for _, c, _ in cells),
                     tpl='rteste4', subject='\n'.join(lines), attach=[stile, sheet])
        elif ph == 'B':
            h = heads[cells[0][1]]
            d.update(title=f"Espressioni di {h[0]}: {plain(h)}", tpl='rfoglio-espr', attach=[], ready=False)
            if a.get('foglio-' + sh['name']):
                d.update(attach=[dict(sheet, label='foglio del viso')], ready=True)
            if h[0] in KEPT:
                d.update(attach=[{'asset': a['rit:foglio-F01'], 'label': 'foglio del viso', 'file': 'foglio-espressioni-F01.png'}],
                         ready=True, done=True, result=F01_SHEET)
        elif ph in ('C', 'D'):
            lines, names = [], []
            for i, c in enumerate(cells, 1):
                if c is None:
                    lines.append(f"Cell {i}: leave it exactly as it is.")
                    continue
                it, piece, fit = allp[c[1]]
                lines.append(f"Cell {i} ({'narrow' if c[2] == 'stretto' else 'medium' if c[2] == 'medio' else 'wide'} skull): {piece}; {fit}.")
                names.append(it) if it not in names else None
            if ph == 'D':
                lines.append("All the hair is medium brown: the game recolours it.")
            d.update(title=f"{PHASES[ph]} ({seen[ph]} di {count[ph]}): " + ', '.join(names), tpl='rpezzi4',
                     subject='\n'.join(lines), attach=[stile, sheet])
        elif ph == 'E':
            b = next(x for x in BEARDS if x[0] == cells[0][1])
            d.update(title=f"Barbe ({seen[ph]} di {count[ph]}): {b[1]}", tpl='rbarba8', subject=b[2] + '.',
                     attach=[stile, dict(sheet, label='foglio degli otto visi')])
        else:
            codes = [c[1] for c in cells]
            d.update(title=f"Viso ({seen[ph]} di {count[ph]}): " + ', '.join(allp[c][0] for c in codes), tpl='rfoglio-segni',
                     subject='\n'.join(f"Cell {i}: {allp[c][1]}; {allp[c][2]}." for i, c in enumerate(codes, 1)),
                     attach=[stile, {'asset': a['rit:foglio-segni'], 'label': 'foglio dei visi', 'file': 'foglio-visi.png'}])
        steps.append(d)
    docs = {path: dict(d, ord=o) for (path, o), d in zip(paths, steps)}
    for ph in PHASES:  # the last step of each phase, in the order the page shows them
        last = max((p for p, d in docs.items() if d['phase'] == ph), key=lambda p: docs[p]['ord'], default=None)
        if last:
            docs[last]['phaseEnd'] = True
    return dict(sorted(docs.items(), key=lambda kv: kv[1]['ord']))


if __name__ == '__main__':
    write_markdown()
