// Builds gamedata/windows.json: when each buff condition holds on a timeline.
//
// Usage: node tools/build-windows.mjs
//
// A condition (Genshin Optimizer name, e.g. Escoffier "a4SkillBurstHit") gets a rule:
//   on "cast": holds for `durationS` after the owner uses `what` (skill | burst)
//   on "hit":  holds for `durationS` after each hit of the owner whose move is in `moves`
// Rules are derived automatically from the game text of the talent the condition
// belongs to, only when that text has exactly one unambiguous phrasing, and they
// carry the sentence as evidence (tests check the quote and the number in it).
// gamedata/manual/windows.json adds or overrides rules, each with its evidence.
// Conditions without a rule keep the global assumption and are listed by the engine.
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { readDm } from "./lib/dm.mjs";

const require = createRequire(import.meta.url);
const ts = require("../app/node_modules/typescript");
// Genshin Optimizer character formula files (read, never executed), for durations
// named in its talent tables (`dm.burst.duration`): node tools/build-windows.mjs <go char dir>
const goDir = process.argv[2];
const gd = JSON.parse(fs.readFileSync("gamedata/gamedata.json", "utf8"));
const dmCache = {};
function dmValue(owner, dmPath) {
  if (!goDir) throw new Error(`${owner}: ${dmPath} needs the Genshin Optimizer character directory`);
  if (!dmCache[owner]) {
    const file = path.join(goDir, `${owner}.ts`);
    const sf = ts.createSourceFile(file, fs.readFileSync(file, "utf8"), ts.ScriptTarget.ES2022, true, ts.ScriptKind.TS);
    dmCache[owner] = readDm(ts, sf).dm;
  }
  let node = dmCache[owner];
  for (const k of dmPath.split(".")) node = node?.obj?.[k];
  if (node && node.num !== undefined) return { value: node.num, source: `Genshin Optimizer dm.${dmPath} (constant)` };
  if (!node || node.talent === undefined || !node.scalar) throw new Error(`${owner}: dm.${dmPath} is not a talent table scalar`);
  const row = gd.characters[owner].skillParams[node.talent][node.index];
  const vals = Array.isArray(row) ? row : [row];
  if (!vals.every((v) => v === vals[0])) throw new Error(`${owner}: dm.${dmPath} varies with the talent level`);
  return { value: vals[0], source: `Genshin Optimizer dm.${dmPath} = skillParams.${node.talent}[${node.index}]` };
}

const en = JSON.parse(fs.readFileSync("gamedata/texts/en.json", "utf8"));
const cb = JSON.parse(fs.readFileSync("gamedata/char_buffs.json", "utf8")).characters;
const manual = JSON.parse(fs.readFileSync("gamedata/manual/windows.json", "utf8"));

const strip = (s) => s.replace(/<[^>]+>/g, "").replace(/\s+/g, " ");
const sentences = (lines) => lines.map(strip).flatMap((l) => l.split(/(?<=\.)\s+(?=[A-Z])/));

// Talent a condition belongs to, from its name.
function talentOf(name) {
  let m = /^c(\d)/i.exec(name);
  if (m) return [`constellation${m[1]}`];
  if (/^(a1|asc1|ascension1)/i.test(name)) return ["passive1"];
  if (/^(a4|asc4|ascension4)/i.test(name)) return ["passive2"];
  if (/^burst/i.test(name)) return ["burst"];
  if (/^skill/i.test(name)) return ["skill"];
  return null;
}

const NUM = "(\\d+(?:\\.\\d+)?)s";
const CAST = new RegExp(`(?:for|within) ${NUM} after (?:\\w+ )?(?:uses?|using|unleash(?:es|ing)?|casts?|casting) (?:her |his |their |an |the )?Elemental (Skill|Burst)`, "i");
const CAST2 = new RegExp(`^After (?:\\w+ )?(?:uses?|using|unleash(?:es|ing)?|casts?|casting) (?:her |his |their |an |the )?Elemental (Skill|Burst)[^.]*? for ${NUM}`, "i");
const HIT = new RegExp(`hit by (?:her |his |their )?Elemental (Skill|Burst)(?:[^.]*? or (?:her |his |their )?Elemental (Skill|Burst))?[^.]*? for ${NUM}`, "i");

const rules = {};
const unresolved = [];
for (const [ch, src] of Object.entries(cb)) {
  const names = new Set();
  const walk = (v) => {
    if (!v || typeof v !== "object") return;
    if (v.k === "cond" && !v.opt) names.add(v.name);
    for (const y of Object.values(v)) walk(y);
  };
  for (const b of src.buffs) walk(b.value);
  for (const name of names) {
    const key = `${ch}:${name}`;
    if (manual.rules[key]) continue;
    const tal = talentOf(name);
    const talents = en.characters[ch]?.talents ?? {};
    if (!tal || !talents[tal[0]]) { unresolved.push({ key, reason: "talent not identified from the name" }); continue; }
    const found = [];
    for (const s of sentences(talents[tal[0]].lines)) {
      let m;
      // "Elemental Skill or (Elemental) Burst": both casts trigger it.
      const both = /Elemental Skill[^.]{0,80}? or (?:Elemental )?Burst/i.test(s) || /Elemental Skill [^.]{0,60}? or Elemental Burst/i.test(s);
      if ((m = CAST.exec(s))) found.push({ on: "cast", what: both ? "skillOrBurst" : m[2].toLowerCase(), durationS: Number(m[1]), evidenceEn: s });
      else if ((m = CAST2.exec(s))) found.push({ on: "cast", what: both ? "skillOrBurst" : m[1].toLowerCase(), durationS: Number(m[2]), evidenceEn: s });
      else if ((m = HIT.exec(s))) found.push({ on: "hit", moves: [m[1], m[2]].filter(Boolean).map((x) => x.toLowerCase()), durationS: Number(m[3]), evidenceEn: s });
    }
    // A sentence with a further condition (reaction, stacks, state change) is not a
    // plain window: left to a manual rule.
    const EXTRA = /trigger|stack|can gain|observe|replaced|when .* hits?|each time|every time|consum/i;
    if (found.length === 1 && EXTRA.test(found[0].evidenceEn.replace(/opponents hit by/i, ""))) {
      unresolved.push({ key, reason: "sentence has a further condition", sentence: found[0].evidenceEn });
      continue;
    }
    if (found.length === 1) rules[key] = { owner: ch, cond: name, talent: tal[0], by: ch, ...found[0], derived: "game text pattern" };
    else unresolved.push({ key, reason: found.length ? `${found.length} candidate sentences` : "no recognised phrasing" });
  }
}
for (const [key, r0] of Object.entries(manual.rules)) {
  const r = { ...r0, derived: "manual" };
  for (const [field, out] of [["durationDm", "durationS"], ["delayDm", "delayS"]]) {
    if (!r[field]) continue;
    const v = dmValue(r.owner, r[field]);
    r[out] = v.value;
    r[out.replace(/S$/, "Source")] = v.source;
  }
  if (r.ramp?.maxDm) {
    const v = dmValue(r.owner, r.ramp.maxDm);
    r.ramp = { everyS: r.ramp.everyS, max: v.value, maxSource: v.source };
  }
  rules[key] = r;
}

const out = {
  note: "When buff conditions hold on a timeline. Built by tools/build-windows.mjs from game text (one unambiguous sentence per rule, quoted) and gamedata/manual/windows.json. Conditions not listed keep the global assumption.",
  rules,
  triggerBuffs: manual.triggerBuffs ?? {},
  unresolved,
};
fs.writeFileSync("gamedata/windows.json", JSON.stringify(out, null, 1) + "\n");
const derived = Object.values(rules).filter((r) => r.derived !== "manual").length;
console.log(`rules ${Object.keys(rules).length} (derived ${derived}, manual ${Object.keys(manual.rules).length}); unresolved ${unresolved.length}`);
