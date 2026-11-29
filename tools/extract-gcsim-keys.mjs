// Lists the character, weapon and artifact-set keys gcsim knows (its catalog,
// generated from game data), so M.I.G.A. can tell which items it can simulate.
//
// Usage: node tools/extract-gcsim-keys.mjs <gcsim repo> <release tag> <commit>
// Output: gamedata/gcsim_keys.json (names only; no code copied).
import fs from "node:fs";
import path from "node:path";

const [repo, tag, commit] = process.argv.slice(2);
if (!repo || !tag || !commit) throw new Error("usage: extract-gcsim-keys.mjs <repo> <tag> <commit>");
const keys = (file) =>
  [...fs.readFileSync(path.join(repo, "pkg/catalog", file), "utf8").matchAll(/Key:\s*"(\w+)"/g)].map((m) => m[1]).sort();
const out = {
  note: "Keys known to gcsim (pkg/catalog, generated from game data). A character, weapon or set missing here cannot be simulated by this gcsim version.",
  source: { name: "gcsim", release: tag, commit, url: `https://github.com/genshinsim/gcsim/tree/${commit}/pkg/catalog` },
  characters: keys("character.dm.go"),
  weapons: keys("weapon.dm.go"),
  sets: keys("artifact.dm.go"),
};
fs.writeFileSync("gamedata/gcsim_keys.json", JSON.stringify(out, null, 1) + "\n");
console.log(`characters ${out.characters.length}, weapons ${out.weapons.length}, sets ${out.sets.length}`);
