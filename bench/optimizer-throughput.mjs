// Micro-benchmark (Gate 0): how many artifact-build evaluations per second can plain
// JavaScript do on one core? Each evaluation = sum 5 artifact stat vectors + set bonus
// lookup + expected-damage formula. Synthetic numbers only; no game data.
const NSTAT = 16, PER_SLOT = 60, SLOTS = 5;
const rnd = (() => { let s = 42; return () => (s = (s * 1664525 + 1013904223) >>> 0) / 2 ** 32; })();
const slots = Array.from({ length: SLOTS }, () => Array.from({ length: PER_SLOT }, () => {
  const v = new Float64Array(NSTAT); for (let i = 0; i < NSTAT; i++) v[i] = rnd() * 50; return { v, set: (rnd() * 8) | 0 };
}));
const acc = new Float64Array(NSTAT), setCount = new Int8Array(8);
let best = 0, n = 0;
const t0 = performance.now();
for (const a of slots[0]) for (const b of slots[1]) for (const c of slots[2]) for (const d of slots[3]) for (const e of slots[4]) {
  for (let i = 0; i < NSTAT; i++) acc[i] = a.v[i] + b.v[i] + c.v[i] + d.v[i] + e.v[i];
  setCount.fill(0); setCount[a.set]++; setCount[b.set]++; setCount[c.set]++; setCount[d.set]++; setCount[e.set]++;
  let dmgBonus = acc[3] / 100; for (let s = 0; s < 8; s++) if (setCount[s] >= 4) dmgBonus += 0.15;
  const atk = 900 * (1 + acc[0] / 100) + acc[1] + 311;
  const cr = Math.min(1, 0.05 + acc[4] / 100), cd = 0.5 + acc[5] / 100;
  const dmg = atk * 2.5 * (1 + dmgBonus) * (1 + cr * cd) * 0.5 * 0.9;
  if (dmg > best) best = dmg; n++;
}
const s = (performance.now() - t0) / 1000;
console.log(`${n.toExponential(2)} builds in ${s.toFixed(1)} s -> ${(n / s / 1e6).toFixed(1)} M builds/s/core (best=${best.toFixed(0)})`);
