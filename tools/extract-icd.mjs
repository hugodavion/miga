// Extracts ICD groups and per-attack application data (numeric facts) from gcsim.
//
// Usage: node tools/extract-icd.mjs <gcsim repo> <commit>
//
// gcsim is AGPL: files are read as text; only generated game-data tables and the
// literal values of attack definitions are kept. No code is copied or executed.
//
// Output: gamedata/icd.json
//   groups.<Name> = { resetFrames, application: [1,0,0,...], damage: [1,1,...] }
//     (gcsim pkg/core/attacks/icd_groups.dm.go, generated from game data)
//   characters.<GOOD key>.<file> = [ { abil, attackTag, icdTag, icdGroup, element,
//     durability } ] in file order (durability 25 = 1 gauge unit)
import fs from "node:fs";
import path from "node:path";

const [repo, commit] = process.argv.slice(2);
if (!repo || !commit) throw new Error("usage: extract-icd.mjs <gcsim repo> <commit>");

const groupsSrc = fs.readFileSync(path.join(repo, "pkg/core/attacks/icd_groups.dm.go"), "utf8");
const block = (name) => {
  const i = groupsSrc.indexOf(`var ${name} =`);
  if (i < 0) throw new Error(`missing ${name}`);
  const open = groupsSrc.indexOf("{", i);
  let depth = 0, j = open;
  for (; j < groupsSrc.length; j++) {
    if (groupsSrc[j] === "{") depth++;
    else if (groupsSrc[j] === "}" && --depth === 0) break;
  }
  return groupsSrc.slice(open + 1, j);
};
const groups = {};
for (const m of block("ICDGroupResetTimer").matchAll(/ICDGroup(\w+):\s*(\d+)/g)) (groups[m[1]] ??= {}).resetFrames = Number(m[2]);
for (const m of block("ICDGroupEleApplicationSequence").matchAll(/ICDGroup(\w+):\s*\{([^}]*)\}/g)) (groups[m[1]] ??= {}).application = m[2].split(",").map((x) => x.trim()).filter(Boolean).map(Number);
for (const m of block("ICDGroupDamageSequence").matchAll(/ICDGroup(\w+):\s*\{([^}]*)\}/g)) (groups[m[1]] ??= {}).damage = m[2].split(",").map((x) => x.trim()).filter(Boolean).map(Number);

// Character attack definitions.
const gd = JSON.parse(fs.readFileSync("gamedata/gamedata.json", "utf8"));
const byLower = Object.fromEntries(Object.keys(gd.characters).map((k) => [k.toLowerCase(), k]));
const charsDir = path.join(repo, "internal/characters");
const characters = {};
const FIELDS = { Abil: "abil", AttackTag: "attackTag", ICDTag: "icdTag", ICDGroup: "icdGroup", Element: "element", Durability: "durability" };
for (const d of fs.readdirSync(charsDir).sort()) {
  const cfg = path.join(charsDir, d, "config.yml");
  if (!fs.existsSync(cfg)) continue;
  const name = /^name:\s*(\S+)/m.exec(fs.readFileSync(cfg, "utf8"))?.[1];
  const key = name && byLower[name.toLowerCase()];
  if (!key) continue;
  const out = {};
  for (const f of fs.readdirSync(path.join(charsDir, d)).filter((x) => x.endsWith(".go") && !x.startsWith("zz_")).sort()) {
    const text = fs.readFileSync(path.join(charsDir, d, f), "utf8");
    const list = [];
    for (const m of text.matchAll(/info\.AttackInfo\{/g)) {
      let depth = 0, j = m.index + m[0].length - 1;
      for (; j < text.length; j++) {
        if (text[j] === "{") depth++;
        else if (text[j] === "}" && --depth === 0) break;
      }
      const body = text.slice(m.index, j);
      const a = {};
      for (const [go, js] of Object.entries(FIELDS)) {
        const fm = new RegExp(`\\b${go}:\\s*([^,\\n]+)`).exec(body);
        if (!fm) continue;
        let v = fm[1].trim();
        if (js === "durability") v = /^\d+(\.\d+)?$/.test(v) ? Number(v) : null;
        else if (js === "abil") v = /^"([^"]*)"$/.exec(v)?.[1] ?? null;
        else v = v.replace(/^(attacks|attributes)\./, "").replace(/^(ICDTag|ICDGroup|AttackTag)/, "");
        a[js] = v;
      }
      list.push(a);
    }
    if (list.length) out[f.replace(/\.go$/, "")] = list;
  }
  characters[key] = out;
}

const res = {
  note: "ICD groups (generated game data in gcsim) and per-attack element, gauge durability (25 = 1U), ICD tag and group, read from gcsim as numeric facts; no code copied. See tools/extract-icd.mjs.",
  source: { name: "gcsim", url: `https://github.com/genshinsim/gcsim/tree/${commit}`, commit, license: "AGPL-3.0 (facts cited, code not copied)" },
  groups,
  characters,
};
fs.writeFileSync("gamedata/icd.json", JSON.stringify(res, null, 1) + "\n");
console.log(`groups ${Object.keys(groups).length}; characters ${Object.keys(characters).length}; default ${JSON.stringify(groups.Default)}`);
