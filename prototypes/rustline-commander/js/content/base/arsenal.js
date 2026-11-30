// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-27
// Content pack "base": the main weapons and the advanced systems (the registries: js/loadout.js).
'use strict';

// ---- Main weapons ------------------------------------------------------------------------------------------
registerWeapon('ac25', { name: 'Cannoncino 25mm', cost: 0, desc: 'Raffiche rapide e precise anche in corsa: per chi non si ferma mai. Buono su fanteria e mezzi leggeri, quasi inutile sui carri.' });
registerWeapon('gl', { name: 'Lanciagranate a tamburo', cost: 180, desc: 'Granate a parabola alta: scavalcano muri e ripari e cadono dietro. Per stanare chi si nasconde, restando al coperto.' });
registerWeapon('c75', { name: 'Cannone 75mm', cost: 280, desc: 'Il cannone equilibrato: buca anche i carri, ricarica svelto e si usa bene in movimento.' });
registerWeapon('c105', { name: 'Cannone 105mm', cost: 460, desc: 'Il colpo più duro: distrugge tutto, ma ricarica lento, in corsa sbaglia molto e pesa sullo scafo. Fermati e spara.' });
registerWeapon('rl', { name: 'Lanciarazzi a carica cava', cost: 380, desc: 'Razzi HEAT: bucano qualsiasi corazza a ogni distanza. Il cacciacarri: poco scoppio, debole sulla fanteria.' });
registerWeapon('flamer', { name: 'Lanciafiamme', cost: 200, desc: 'Getto di fuoco a 16 m: brucia la fanteria anche dietro i ripari, incendia legno e fieno e la fa fuggire. Carburante che torna da solo; quasi nulla sui mezzi.' });
// iteration 105 (design/vehicle-modules-v2.md, section F); every weapon fits every hull for now (a hulls list would limit it: weaponFits)
registerWeapon('railgun', { name: 'Railgun', cost: 650, desc: 'Tieni premuto per caricare, rilascia per sparare: il proiettile trapassa in linea retta muri, rocce e più mezzi. Da fermo carica in fretta; il lampo ti rivela. Quasi nulla sulla fanteria sparsa.' });
registerWeapon('laser', { name: 'Laser', cost: 520, desc: 'Raggio continuo, esatto anche in corsa, che segue la torretta e taglia ciò su cui passa: più resta su un bersaglio, più brucia. Si surriscalda; fumo, polvere e fuoco lo attenuano.' });
registerWeapon('howitzer', { name: 'Obice', cost: 500, desc: 'Tiro a parabola su qualsiasi punto che tu o una squadra in contatto radio vedete, anche dietro le colline. Lo scoppio più grande, ma non sotto i 22 m, colpo lento e solo da fermo.' });
registerWeapon('mlrs', { name: 'Lanciamissili multiplo', cost: 420, desc: 'Tieni Maiusc e clicca fino a 12 bersagli (destro: togli l\'ultimo): al rilascio parte un razzo per bersaglio. Il cassone si ricarica solo vuoto e da fermo; il soffio ferisce chi sta dietro.' });

// ---- Advanced systems (passive ones are read where they act, by id: modOn('cage')...) ---------------------
registerSystem('cage', { name: 'Gabbia antirazzo', short: 'Gabbia', desc: 'Passivo: -45% danni da razzi.' });
registerSystem('skirts', { name: 'Minigonne', short: 'Gonne', desc: 'Passivo: -30% danni su fianchi e retro.' });
registerSystem('era', { name: 'Corazza reattiva a cariche', short: 'ERA', desc: 'Passivo: annulla i primi 3 colpi pesanti di ogni settore.' });
registerSystem('thermal', { name: 'Visore termico', short: 'Termico', desc: 'Passivo: il mezzo vede il 40% più lontano.' });
registerSystem('autorep', { name: 'Kit autoriparante', short: 'Autorip', desc: 'Passivo: lontano dal fuoco lo scafo si ripara.' });
registerSystem('rack', { name: 'Rastrelliera extra', short: 'Rastrel', desc: 'Passivo: +50% colpi trasportati.' });
registerSystem('blade', { name: 'Lama apripista', short: 'Lama', look: 'f_blade', desc: 'Passivo: -25% danni frontali, sale +0.5 m.' });
registerSystem('radar', { name: 'Radar di scoperta', short: 'Radar', look: 'r_radar', desc: 'Passivo: rivela la mappa fino a 95, blip dei nemici entro 85 ogni 5 s.' });
registerSystem('medbay', { name: 'Infermeria da campo', short: 'Infermer', desc: 'Passivo: i soldati entro 8 m dal mezzo guariscono.' });
registerSystem('smoke', { name: 'Lanciafumogeni', short: 'Fumo', active: true, cd: 30, desc: 'Attivo: premi il tasto, tieni Maiusc, clicca il punto (destro: toglilo) e rilascia: una granata fumogena fa una cortina larga e lunga che i nemici non attraversano con lo sguardo.',
  // iteration 108: aimed with Shift; the reticle shows where it lands (hit) and how far the cloud spreads (cloud)
  aim: { n: 1, range: () => tune.smoke_launch_range, hit: 1.2, cloud: () => tune.smoke_radius, col: 0xcfc8bd },
  useAt(tk, pts) {
    const p = pts[0], P = tankPivot(tk), M = { x: P.x, y: tk.vy + 2.2, z: P.z }, D = Math.hypot(p.x - M.x, p.z - M.z);
    launch({ kind: 'mortar', grenade: true, smoke: true, smokeR: tune.smoke_radius, smokeT: tune.smoke_time, team: 0, owner: tk, dmg: 0, blast: 0.1, dtype: 'frag', endD: D + 0.5 }, M.x, M.y, M.z, p.x, p.y + 0.3, p.z, D / (1.0 + D / 30), 14);
    muzzle(M.x, M.y, M.z, 0.4); sfx('rpg', tk.x, tk.z);
  }
});
registerSystem('turbo', { name: 'Iniezione d\'azoto', short: 'Azoto', active: true, cd: 25, desc: 'Attivo: +60% velocità per 5 s.',
  use(tk) { state.turboUntil = state.t + 5; state.stats = null; sfx('cannon', tk.x, tk.z); }
});
registerSystem('repair', { name: 'Saldatrice automatica', short: 'Saldat', active: true, cd: 60, desc: 'Attivo: ripara il 35% dello scafo in 4 s.',
  use(tk) { state.repairUntil = state.t + 4; }
});
registerSystem('ping', { name: 'Impulso radar', short: 'Impulso', active: true, cd: 40, desc: 'Attivo: mostra tutti i nemici entro 140 per 6 s.',
  use(tk) { for (const e of state.ents) if (e.alive && e.team === 1 && dist2(e, tk) < 140 * 140) e.pingT = state.t + 6; sfx('radio'); }
});
registerSystem('salvo', { name: 'Lanciarazzi a salve', short: 'Salva', active: true, cd: 20, desc: 'Attivo: premi il tasto, tieni Maiusc, clicca fino a 4 punti (destro: togli l\'ultimo) e rilascia: i 4 razzi anticarro si dividono fra i punti.',
  aim: { n: 4, range: () => tune.sys_rocket_range, hit: () => tune.sys_rocket_scatter + 1.5, col: 0xffb040 }, // iteration 108: aimed with Shift
  useAt(tk, pts) { state.salvo = { n: 4, next: state.t, pts }; }
});
