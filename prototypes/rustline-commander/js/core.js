// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The core every system and content pack builds on: a registry of content by kind, and the events
// systems use to talk to each other. It names no enemy, module, mission or biome.
// (docs/architecture/rustline-modular-plan.md)
'use strict';

// ---- The registry: content by kind -----------------------------------------------------------------------
const REG = {};
/**
 * Adds a content entry (an enemy, a module, a mission...) under its kind. The table for a kind can be
 * handed in once (adopt) so existing catalogues and the registry are the same object.
 */
function register(kind, id, def) {
  const t = REG[kind] || (REG[kind] = {});
  if (id in t) console.warn('register: ' + kind + ' ' + id + ' replaced');
  t[id] = def; return def;
}
/**
 * Adds a tuning value for a content pack ({ value, min, max, step }), read like the others through
 * tune.<key>. config.js keeps the game's own values and wins: a key it already has is left as it is.
 */
function registerTune(key, def) {
  if (key in window.CONFIG) { console.warn('registerTune: ' + key + ' is in config.js, kept'); return window.CONFIG[key]; }
  window.CONFIG[key] = def; return def;
}
/** All entries of a kind ({} when none). */
function registry(kind) { return REG[kind] || (REG[kind] = {}); }
/** Makes an existing catalogue the registry's table for a kind (its entries stay where they are). */
function adopt(kind, table) { REG[kind] = table; return table; }

// ---- Events: how systems talk ------------------------------------------------------------------------------
const BUS = {};
/**
 * Subscribes fn to an event. Subscribers run in the order they subscribed, which is the order the
 * files load: the same seed plays the same game.
 */
function on(ev, fn) {
  const s = document.currentScript && document.currentScript.src; // the file that subscribed, named in the meter
  fn.perfName = s ? s.split('/').pop().replace(/\.js.*$/, '') : ev;
  (BUS[ev] || (BUS[ev] = [])).push(fn); return fn;
}
/** Calls every subscriber of ev with the arguments (timed, by the file that subscribed, while the meter is on). */
function emit(ev, ...args) {
  const L = BUS[ev]; if (!L) return;
  if (!PERF.on) { for (const fn of L) fn(...args); return; }
  for (const fn of L) { const t0 = performance.now(); fn(...args); perfAdd(fn.perfName, performance.now() - t0); }
}

// ---- The meter (iteration 146): what each system costs, shown in the F2 panel -------------------------------------
/**
 * PERF.on while the F2 panel is open. ms: milliseconds spent by each part this second; last: the same for the second
 * before, per frame, which the panel shows; lost: game time let go when a frame could not catch up (index.html tick).
 */
const PERF = { on: false, ms: {}, last: [], frames: 0, steps: 0, lost: 0, lostLast: 0, frameSteps: 0, maxStep: 0, maxStepLast: 0, t0: 0 };
/** Adds t milliseconds to part k of this second's count. */
function perfAdd(k, t) { PERF.ms[k] = (PERF.ms[k] || 0) + t; }
/** Once a second: this second's counts, per frame, become the ones shown, biggest first. */
function perfTick() {
  const now = performance.now(); if (!PERF.t0) PERF.t0 = now;
  if (now - PERF.t0 < 1000) return;
  const f = Math.max(1, PERF.frames);
  PERF.last = Object.entries(PERF.ms).map(([k, v]) => [k, v / f]).sort((a, b) => b[1] - a[1]);
  PERF.fps = PERF.frames * 1000 / (now - PERF.t0); PERF.spf = PERF.steps / f;
  PERF.lostLast = PERF.lost; PERF.maxStepLast = PERF.maxStep;
  PERF.ms = {}; PERF.frames = 0; PERF.steps = 0; PERF.lost = 0; PERF.maxStep = 0; PERF.t0 = now;
}
