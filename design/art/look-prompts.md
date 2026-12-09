# Prompt per le immagini di riferimento del look (Nano Banana)

Richiesta del direttore, 2026-12-04. Servono a scegliere il fotogramma obiettivo (`design/visual-quality-plan.md`, punto 0).

## Come usarli

- **Stessa scena, stile diverso.** Tutte le opzioni descrivono la stessa scena, così le immagini si confrontano fra loro.
  Cambia solo il blocco **STILE**.
- **Due modi d'uso:**
  1. **Da zero:** incolla la *scena comune* più uno *stile*.
  2. **Ridipingendo il gioco:** allega uno screenshot, per esempio
     `production/qa/evidence/porting-v5-casa.png` o `porting-v4-scontro.png`, e usa il prompt della sezione
     "Ridipingi lo screenshot". Così inquadratura e composizione restano quelle vere.
- **Formato:** chiedi sempre il 16:9. Genera 2-3 immagini per stile e tieni la migliore.
- **Lingua:** i prompt sono in inglese, perché il modello lo segue meglio.
- **Dove salvarle:** `references/look/` con il nome dello stile, per esempio `look-f-ps1-01.png`.

## Scena comune (da incollare prima dello stile)

```
Isometric real-time-tactics game screenshot, camera looking down at about 55 degrees, 16:9.
A ruined small European village in a rust-coloured post-apocalyptic desert: ochre sand, burnt earth,
reddish rock outcrops, a murky green stream with a ford. Old two-storey houses with plaster flaking
off to bare brick, rusted corrugated sheet patches, sandbags, a wooden watchtower added later.
In the centre an old rusty light tank with mismatched welded armour plates, a faded military-green
stripe and a hand-painted number on the turret, its long barrel firing: muzzle flash, orange tracer.
A dashed cyan ring on the ground around the tank (radio range).
Three small squads of our soldiers in patched faded olive uniforms and round helmets, crouched behind
a low wall and a burnt car wreck.
Attacking from the right: raiders of "the Horde" in leather and scrap armour, masks, spikes,
blood-red and yellow paint, a spiked buggy with a mounted machine gun.
A house corner has just collapsed into chunky cubic debris that scatters on the ground; a fresh
crater; black smoke rising and drifting; dusty peach-coloured sky, late afternoon low warm sun,
long shadows.
Clear readable silhouettes from above; saturated colours only for factions, fire and UI signals,
the environment muted and warm. No text, no logos, no watermark.
```

## Gli stili

### A · Current-gen stilizzato, un po' cartoon
```
STYLE: modern stylized 3D game art, slightly cartoon proportions (chunky shapes, slightly oversized
heads and weapons), clean hand-painted textures with soft gradients, bevelled edges, strong rim light,
soft global illumination and ambient occlusion, vivid but controlled colour, crisp outlines on units
only. Feels like a polished current-generation stylized strategy game.
```

### B · Current-gen realistico e sporco
```
STYLE: grounded realistic current-generation 3D, physically based materials, detailed weathering
(rust streaks, dust, mud, chipped paint), volumetric smoke and dust, atmospheric haze, cinematic colour
grading in warm desaturated tones, realistic soldiers and vehicles at miniature scale. Gritty WW2-style
strategy game look transplanted to a post-apocalypse.
```

### C · Voxel ad alta definizione
```
STYLE: high-fidelity voxel art, the terrain and buildings made of small visible cubes (about 25 cm),
every destroyed piece breaks into cubes, path-traced soft lighting, ambient occlusion in the cube
crevices, realistic smoke and fire over a cubic world; vehicles and soldiers smooth low-poly models
that stand out from the cubic world.
```

### D · Low-poly moderno, flat shading
```
STYLE: modern low-poly indie 3D, flat-shaded faceted geometry with no textures, carefully chosen
flat colour palette per material, soft shadows and gentle ambient occlusion, light fog in the
distance, minimal clean shapes, very readable; stylized but not childish.
```

### E · Era PS2 / primi anni 2000
```
STYLE: early-2000s console 3D game (sixth generation), modest polygon counts, mid-resolution
textures with painted-in lighting, simple vertex lighting and blob shadows under units,
distance fog, slightly soft image, saturated sky gradient. Looks like a 2003 tactical game.
```

### F · Look PlayStation 1
```
STYLE: authentic 1990s PlayStation 1 game, 320x240 resolution upscaled with crisp pixels,
very low polygon models, tiny 64x64 pixelated textures with visible affine texture warping,
vertex wobble and jitter, no texture filtering, ordered dithering in the gradients, heavy
dark distance fog, limited colour depth, flat vertex lighting, chunky pixel UI.
```

### G · Diorama in miniatura (tilt-shift)
```
STYLE: tabletop miniature diorama photographed with tilt-shift lens, shallow depth of field
blurring top and bottom of the frame, painted resin miniatures and model-railway terrain,
dry-brushed rust and dust, soft studio daylight, tactile handmade feel.
```

### H · Graphic novel con contorni
```
STYLE: stylized 3D with comic-book graphic treatment, bold ink outlines, cel-shaded flat colour
with two-tone shadows, halftone dots in the smoke and sky, strong silhouettes, muted earthy palette
with punchy faction colours, like an illustrated war comic brought to life.
```

## Ridipingi lo screenshot (con l'immagine allegata)

```
Repaint this game screenshot keeping exactly the same camera, composition, terrain shapes, buildings,
units and their positions. Do not add or remove objects. Only change the rendering style to:
[INCOLLA QUI UNO DEGLI STILI A-H]
Keep factions readable: our units faded military green, enemy raiders blood-red and yellow,
fire orange, the radio ring dashed cyan. Post-apocalyptic rust desert mood, late afternoon light.
```

## Varianti per stato e bioma (da aggiungere alla scena comune)

- **Pausa tattica:**
  ```
  Time frozen: the world desaturated and cooler, darker fog of war at the edges; only the cyan radio ring, order markers and unit outlines stay bright; particles hang in mid-air.
  ```
- **Foresta:**
  ```
  Replace the desert with a muted olive-green forest edge and a muddy road; cool greenish shadows, filtered light.
  ```
- **Ghiaccio:**
  ```
  Replace the desert with a frozen grey-blue landscape, snow on the ruins, blue shadows; the warm signal colours stand out strongly.
  ```
- **Ultima difesa:**
  ```
  Blood-red sunset turning to dusk, sky covered with smoke, fires on the horizon, rubble everywhere, extreme contrast.
  ```

## Cosa guardare quando confronti

- Allo zoom di gioco si capisce subito chi è nostro e chi è nemico (sezione 1, P1)?
- Il mondo sembra vecchio e usato (P2)? La distruzione si nota (P3)?
- Si può fare con i budget scelti: 600 triangoli per soldato, 3000 per il carro (sezione 8)?
  Gli stili E e F ci stanno larghi. A e D sono realistici, se la qualità passa dalle texture. B e C sono i più cari.
