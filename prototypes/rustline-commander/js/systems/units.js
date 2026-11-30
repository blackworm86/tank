// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The unit types and their weapons (allies, the Horde's base raiders, vehicles). (split from sim.js: docs/architecture/rustline-modular-plan.md)
'use strict';

// ---- Units and weapons ----------------------------------------------------------------------------
/** Every unit kind. veh: a vehicle; rad: its body radius. The Horde's kinds join from the enemy registry (content/horde.js). */
const UT = {
  tank: { name: 'Carro comando', team: 0, veh: true, rad: 2.75 }, // iteration 145: the vehicles' radii x 1.25, drawn in true metres (model_veh_scale 1)
  recruit: { name: 'Recluta', team: 0, w: 'recruit', cost: 'cost_recruit' },
  rifle: { name: 'Fuciliere', team: 0, w: 'rifle', cost: 'cost_rifle' },
  sniper: { name: 'Cecchino', team: 0, w: 'sniper', cost: 'cost_sniper', climb: true },
  mg: { name: 'Mitragliere', team: 0, w: 'mg', cost: 'cost_mg' },
  medic: { name: 'Medico', team: 0, w: 'pistol', cost: 'cost_medic' },
  eng: { name: 'Geniere', team: 0, w: 'carbine', cost: 'cost_eng' },
  radio: { name: 'Operatore radio', team: 0, w: 'carbine', cost: 'cost_radio' },
  scout: { name: 'Esploratore', team: 0, w: 'scout', cost: 'cost_scout', climb: true },
  at: { name: 'Anticarro', team: 0, w: 'bazooka', cost: 'cost_at' },
  ltank: { name: 'Carro leggero', team: 0, veh: true, rad: 2.4, w: 'ltgun', coax: 'ltcoax', cost: 'cost_ltank' }, // iteration 128: a coaxial gun for men
  td: { name: 'Cacciacarri', team: 0, veh: true, rad: 2.5, w: 'tdgun', cost: 'cost_td' },
  jeep: { name: 'Jeep', team: 0, veh: true, rad: 1.75, w: 'jeepmg', cost: 'cost_jeep' },
  htrack: { name: 'Half Track', team: 0, veh: true, rad: 2.4, w: 'hmg', cost: 'cost_htrack' },
};
const INF_KINDS = ['recruit', 'rifle', 'scout', 'medic', 'eng', 'mg', 'sniper', 'radio', 'at'];
const VEH_KINDS = ['ltank', 'td', 'jeep', 'htrack'];
/** The transports a squad may have, one each, beside its soldiers: they take no squad slot (iteration 64). */
const TRANSPORTS = ['jeep', 'htrack'];
/** Vehicles whose hull shrugs off rifle fire. */
const HEAVY = new Set(['tank', 'ltank']); // and every enemy entry marked heavy
/** A weapon's numbers, read live from config. */
function weapon(k) {
  switch (k) {
    case 'rifle': return { kind: 'bullet', range: tune.rifle_range, dmg: tune.rifle_damage, rate: tune.rifle_rate, acc: tune.rifle_acc };
    case 'sniper': return { kind: 'bullet', range: tune.sniper_range, dmg: tune.sniper_damage, rate: tune.sniper_rate, acc: tune.sniper_acc, snd: 'sniper' };
    case 'mg': return { kind: 'bullet', range: tune.mg_range, dmg: tune.mg_damage, rate: tune.mg_rate, acc: tune.mg_acc, snd: 'mg', chip: 0.5, arc: tune.mg_arc, turn: tune.mg_turn };
    case 'bazooka': return { kind: 'rpg', range: tune.at_range, dmg: tune.at_damage, rate: tune.at_rate, blast: 1.2 }; // the Anti-tank's shaped charge: long between shots
    case 'ltgun': return { kind: 'shell', range: tune.ltank_range, dmg: tune.ltank_damage, rate: tune.ltank_reload, blast: 1.4 };
    case 'ltcoax': return { kind: 'bullet', range: tune.tank_mg_range, dmg: tune.tank_mg_damage, rate: tune.tank_mg_rate, acc: tune.mg_acc, snd: 'mg', chip: 0.5 }; // iteration 128: the support tank's coax, the command tank's numbers
    case 'recruit': return { kind: 'bullet', range: tune.rifle_range * 0.9, dmg: tune.rifle_damage * tune.recruit_k, rate: tune.rifle_rate * 1.1, acc: tune.rifle_acc * tune.recruit_k };
    case 'carbine': return { kind: 'bullet', range: tune.rifle_range * 0.85, dmg: tune.rifle_damage * 0.8, rate: tune.rifle_rate * 0.9, acc: tune.rifle_acc * 0.95 };
    case 'scout': return { kind: 'bullet', range: tune.rifle_range * 0.95, dmg: tune.rifle_damage * 0.85, rate: tune.rifle_rate, acc: tune.rifle_acc };
    case 'pistol': return { kind: 'bullet', range: 14, dmg: 4, rate: 1.4, acc: 0.45 };
    case 'hmg': return { kind: 'bullet', heavy: true, range: tune.mg_range * 1.1, dmg: tune.mg_damage * tune.hmg_k, rate: tune.mg_rate, acc: tune.jeep_acc, snd: 'mg', chip: 0.5 }; // the half-track's heavy machine gun
    case 'tdgun': return { kind: 'ap', range: tune.td_range, dmg: tune.td_damage, rate: tune.td_reload, blast: 0.6 }; // the tank destroyer's long gun: hulls, not men
    case 'jeepmg': return { kind: 'bullet', range: tune.mg_range, dmg: tune.mg_damage, rate: tune.mg_rate, acc: tune.jeep_acc, snd: 'mg', chip: 0.5 }; // the mounted machine gun: no tripod arc, it turns on its post
  }
  const W = registry('weapon')[k]; return W ? W() : null; // the Horde's weapons (content/horde.js, enemies.js)
}
