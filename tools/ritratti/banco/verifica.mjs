// Checks the test bench's port (ritratto.js) against the game: the recipes of 300 seeds and the checksums of 600
// portraits at each wound degree, as `the_test_benchs_reference` in src/presentation/portrait.rs writes them.
//
//   python tools/ritratti/banco/costruisci.py
//   RUSTLINE_RITRATTI_REF=tools/ritratti/banco/dati/ref.json cargo test --profile fast --lib -- --ignored the_test_benchs_reference
//   node tools/ritratti/banco/verifica.mjs [tools/ritratti/banco/dati]
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { makeKit, makeCfg, choose, compose, fnv32 } from "./ritratto.js";

const dir = process.argv[2] || join(dirname(fileURLToPath(import.meta.url)), "dati");
const kit = makeKit(JSON.parse(readFileSync(join(dir, "kit.json"), "utf8")), new Uint8Array(readFileSync(join(dir, "kit.bin"))));
const cfg = makeCfg(JSON.parse(readFileSync(join(dir, "cfg.json"), "utf8")));
const ref = JSON.parse(readFileSync(join(dir, "ref.json"), "utf8"));
const f = Math.fround;
const same = (a, b) => Object.keys(b).every(k => (typeof b[k] === "number" && !Number.isInteger(b[k]) ? f(a[k]) === f(b[k]) : a[k] === b[k]));
let bad = 0, n = 0;
const check = (what, r, hashes) => {
  for (let w = 0; w <= 4; w++) {
    n++;
    const h = fnv32(compose(r, w, kit, cfg));
    if (h !== hashes[w]) { bad++; if (bad <= 10) console.log(`${what}, ferite ${w}: ${h} invece di ${hashes[w]}`); }
  }
};
for (const s of ref.seeds) {
  const r = choose(BigInt(s.seed), kit, cfg);
  if (!same(r, s.recipe)) { bad++; console.log(`seme ${s.seed}: ricetta ${JSON.stringify(r)} invece di ${JSON.stringify(s.recipe)}`); continue; }
  check(`seme ${s.seed}`, r, s.hashes);
}
ref.manual.forEach((m, i) => check(`combinazione ${i}`, m.recipe, m.hashes));
console.log(`banco dei ritratti: ${ref.seeds.length} ricette e ${n} ritratti confrontati col gioco, ${bad} diversi`);
process.exit(bad ? 1 : 0);
