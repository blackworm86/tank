// PROTOTYPE - NOT FOR PRODUCTION
// Rustline Commander - quality.js: the graphics quality, picked by itself. At start it reads which GPU the browser
// gave the game and begins at a level that GPU can hold (an integrated Intel low, a small NVIDIA MX medium); then it
// watches the frame rate in play (on a focused page only) and steps down when it stays under QUALITY_AUTO.down, up again when it stays over
// QUALITY_AUTO.up, never back to a level it had to leave. The level reached is remembered for that GPU.
// ?quality=0..3 (or minima, bassa, media, alta) fixes it and turns the automatic choice off.
'use strict';

/** The levels, cheapest first. ratio: the most screen pixels drawn per CSS pixel; shadows: the sun's shadow map size (0 off). */
const QUALITY_LEVELS = [
  { name: 'minima', ratio: 0.6, shadows: 0, bloom: false, aa: false },
  { name: 'bassa', ratio: 0.8, shadows: 0, bloom: false, aa: false },
  { name: 'media', ratio: 1.0, shadows: 1024, bloom: true, aa: true },
  { name: 'alta', ratio: 1.5, shadows: 2048, bloom: true, aa: true },
];
/**
 * The automatic choice: fps under down for downS seconds steps down; over up for upS seconds steps up; warm: seconds
 * ignored after a start or a change. A step down that does not raise the fps by gain (x) nor above down is followed by
 * the next; when not even the lowest helps, the level it started from comes back and the automatic choice stops: the
 * frame rate is held by something else (a browser's energy saver caps at 30, a slow screen).
 */
const QUALITY_AUTO = { down: 40, up: 57, downS: 3, upS: 10, warm: 4, gain: 1.15 };
const QUALITY = { level: 3, auto: true, ceil: 3, gpu: '', fps: 0, trial: null, last: 0, warm: QUALITY_AUTO.warm, sum: 0, n: 0, good: 0, bloom0: null };
const QUALITY_KEY = 'rustline.quality.2'; // .2: levels saved before the focus check (iteration 99) may come from a throttled page, so they are not read

/** The name of the GPU the browser hands to WebGL (ANGLE's string on Windows), or ''. */
function qualityGpu() {
  try {
    const c = document.createElement('canvas'), g = c.getContext('webgl2', { powerPreference: 'high-performance' }) || c.getContext('webgl');
    if (!g) return '';
    const e = g.getExtension('WEBGL_debug_renderer_info'), s = e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : g.getParameter(g.RENDERER);
    const lose = g.getExtension('WEBGL_lose_context'); if (lose) lose.loseContext();
    return String(s || '');
  } catch (err) { return ''; }
}
/** A first guess from the GPU's name: software 0, integrated 1, small dedicated 2, anything else 3. */
function qualityGuess(gpu) {
  if (/swiftshader|basic render|llvmpipe|software/i.test(gpu)) return 0;
  if (/intel|mali|adreno|powervr|videocore/i.test(gpu)) return 1;
  if (/\bMX\s?\d{3}|\d{3}MX\b|\b9\d0M\b|GT\s?\d{3,4}M?\b|GTX\s?(9[56]0|10[56]0)M?\b|Radeon(\(TM\))?\s(Vega|Graphics|R[57])/i.test(gpu)) return 2;
  return 3;
}
function qualityLoad() { try { return JSON.parse(localStorage.getItem(QUALITY_KEY) || 'null'); } catch (err) { return null; } }
function qualitySave() { try { localStorage.setItem(QUALITY_KEY, JSON.stringify({ gpu: QUALITY.gpu, level: QUALITY.level })); } catch (err) { /* private window: not remembered */ } }

/** Picks the starting level (before the renderer exists: antialiasing is fixed when the context is made). */
function qualityStart() {
  QUALITY.gpu = qualityGpu();
  const p = typeof params !== 'undefined' ? params.get('quality') : null, named = QUALITY_LEVELS.findIndex(L => L.name === p);
  if (p !== null && (named >= 0 || /^[0-3]$/.test(p))) { QUALITY.level = named >= 0 ? named : Number(p); QUALITY.auto = false; }
  else {
    const saved = qualityLoad();
    QUALITY.level = saved && saved.gpu === QUALITY.gpu && saved.level >= 0 && saved.level < QUALITY_LEVELS.length ? saved.level : qualityGuess(QUALITY.gpu);
  }
  if (QUALITY.auto) requestAnimationFrame(qualityTick);
  return QUALITY_LEVELS[QUALITY.level];
}

/** Puts the current level on the renderer: pixel ratio, the sun's shadows, the bloom. */
function qualityApply() {
  if (typeof CHEAP !== 'undefined' && CHEAP) return;
  if (!R3.renderer || !R3.sun) return;
  const L = QUALITY_LEVELS[QUALITY.level], r = R3.renderer, sun = R3.sun, sh = L.shadows > 0;
  r.setPixelRatio(Math.min(devicePixelRatio || 1, L.ratio));
  if (sh && sun.shadow.mapSize.x !== L.shadows) { sun.shadow.mapSize.set(L.shadows, L.shadows); if (sun.shadow.map) { sun.shadow.map.dispose(); sun.shadow.map = null; } }
  if (r.shadowMap.enabled !== sh) { r.shadowMap.enabled = sh; R3.scene.traverse(o => { if (o.material) for (const m of [].concat(o.material)) m.needsUpdate = true; }); } // the shaders change with shadows on or off
  sun.castShadow = sh;
  const B = typeof CONFIG !== 'undefined' && CONFIG.fx_bloom; // js/post.js reads it through tune: 0 draws straight to the screen
  if (B) {
    if (!L.bloom) { if (QUALITY.bloom0 === null) QUALITY.bloom0 = B.value; B.value = 0; }
    else if (QUALITY.bloom0 !== null) { B.value = QUALITY.bloom0; QUALITY.bloom0 = null; }
  }
}

/** Moves to level l, says so and remembers it. */
function qualitySet(l, why) {
  l = Math.max(0, Math.min(QUALITY_LEVELS.length - 1, l));
  if (l === QUALITY.level) return;
  QUALITY.level = l; qualityApply(); qualitySave();
  QUALITY.warm = QUALITY_AUTO.warm; QUALITY.sum = 0; QUALITY.n = 0; QUALITY.good = 0;
  const text = 'qualità ' + QUALITY_LEVELS[l].name + ' (automatica, ' + why + ')';
  if (typeof state !== 'undefined' && state && state.msgs) say('Grafica', text, '#9fd0e8');
  if (typeof events !== 'undefined') events.push({ type: 'quality', level: l, why });
}

/**
 * True when the frame rate says something about the drawing: the page is shown and has the focus (a window in the
 * background, or a page shown in a pane that is hidden, is slowed by the browser while still "visible") and a match
 * is being played (menus and loading screens are not the game's load).
 */
function qualityMeasurable() {
  if (document.hidden || (document.hasFocus && !document.hasFocus())) return false;
  return typeof scene === 'undefined' || scene === 'play';
}
/** Every frame: the frame time, averaged over the windows QUALITY_AUTO names; hidden or unfocused pages, menus and long stalls do not count. */
function qualityTick(t) {
  requestAnimationFrame(qualityTick);
  const dt = QUALITY.last ? (t - QUALITY.last) / 1000 : 0; QUALITY.last = t;
  if (!QUALITY.auto || dt <= 0 || dt > 0.25) return;
  if (!qualityMeasurable()) { QUALITY.sum = 0; QUALITY.n = 0; QUALITY.warm = QUALITY_AUTO.warm; return; } // coming back, it waits again before it counts
  if (QUALITY.warm > 0) { QUALITY.warm -= dt; return; }
  QUALITY.sum += dt; QUALITY.n++;
  if (QUALITY.sum < QUALITY_AUTO.downS) return;
  const fps = QUALITY.fps = QUALITY.n / QUALITY.sum; QUALITY.sum = 0; QUALITY.n = 0;
  const T = QUALITY.trial; // stepping down: from which level, at what fps
  if (T) {
    if (fps >= T.fps * QUALITY_AUTO.gain || fps >= QUALITY_AUTO.down) { QUALITY.trial = null; QUALITY.ceil = QUALITY.level; } // it helped: stay
    else if (QUALITY.level > 0) qualitySet(QUALITY.level - 1, Math.round(fps) + ' fps');                                   // not enough yet: one more
    else { // no level helped: the cap is elsewhere (a browser's energy saver, the screen), not the drawing
      QUALITY.trial = null; QUALITY.ceil = T.level; qualitySet(T.level, 'nessun guadagno: ' + Math.round(fps) + ' fps anche al minimo, il limite non è la grafica'); QUALITY.auto = false;
    }
    return;
  }
  if (fps < QUALITY_AUTO.down && QUALITY.level > 0) { QUALITY.trial = { level: QUALITY.level, fps }; qualitySet(QUALITY.level - 1, Math.round(fps) + ' fps'); return; }
  QUALITY.good = fps >= QUALITY_AUTO.up ? QUALITY.good + QUALITY_AUTO.downS : 0;
  if (QUALITY.good >= QUALITY_AUTO.upS && QUALITY.level < QUALITY.ceil) qualitySet(QUALITY.level + 1, Math.round(fps) + ' fps');
}
