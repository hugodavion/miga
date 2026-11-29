// Extracts frame data (numeric facts) from gcsim character implementations.
//
// Usage: node tools/extract-frames.mjs <gcsim>/internal/characters <gcsim commit>
//
// gcsim is AGPL: its files are read as text and only numbers are kept (hit frames
// and cancel frames, with the file they come from). No code is copied or executed.
// Anything this reader cannot resolve is listed under `unparsed`, never guessed.
//
// Output: gamedata/frames.json
//   normal[i] = { hitmarks: [frames of each damage instance of N(i+1)],
//                 cancels: { default, attack, charge, skill, burst, dash, jump, swap, walk, aim } }
//   abilities.<name> = { default, <action>: frames }   (skillFrames, burstFrames, chargeFrames…)
//   hitmarks.<constName> = frames                      (skillHitmark, burstHitmark…)
// Frames are at 60 per second, from the start of the action. Cancel "x" = frames
// before action x can start; "default" = animation length (any other action).
import fs from "node:fs";
import path from "node:path";

const [dir, commit] = process.argv.slice(2);
const repo = path.resolve(dir, "..", "..");
// Original measurements credited by gcsim's docs (frame-count sheets and videos).
const frameDocs = (() => {
  try { return JSON.parse(fs.readFileSync(path.join(repo, "ui/packages/docs/src/components/Frames/character.dm.json"), "utf8")); } catch { return {}; }
})();
// Body type (sets the default dash length) from gcsim's generated catalog.
const bodies = {};
try {
  const cat = fs.readFileSync(path.join(repo, "pkg/catalog/character.dm.go"), "utf8");
  for (const m of cat.matchAll(/Key:\s*"(\w+)",[\s\S]*?Body:\s*model\.BodyType_BODY_(\w+)/g)) bodies[m[1]] = m[2].toLowerCase();
} catch {}
// Default dash (frames to any action / to jump) by body type: internal/template/character/stam.go.
const DASH = { boy: [21, 2], loli: [21, 4], male: [19, 3], lady: [22, 3], girl: [20, 4] };
if (!dir || !commit) throw new Error("usage: extract-frames.mjs <characters dir> <commit>");

const gd = JSON.parse(fs.readFileSync("gamedata/gamedata.json", "utf8"));
const goodKeys = Object.keys(gd.characters);
const byLower = Object.fromEntries(goodKeys.map((k) => [k.toLowerCase(), k]));

const ACTIONS = { ActionSkill: "skill", ActionBurst: "burst", ActionAttack: "attack", ActionCharge: "charge",
  ActionHighPlunge: "highPlunge", ActionLowPlunge: "lowPlunge", ActionAim: "aim", ActionDash: "dash",
  ActionJump: "jump", ActionSwap: "swap", ActionWalk: "walk", InvalidAction: "default" };

// --- tiny arithmetic evaluator over numbers and known constants -------------------
function evalExpr(src, consts) {
  let s = src.replace(/\/\/.*$/, "").trim();
  // conversions: int(x), float64(x)
  s = s.replace(/\b(int|float64)\(/g, "(");
  const toks = s.match(/\d+\.\d+|\d+|[A-Za-z_]\w*(?:\[\d+\])*|[-+*/()]/g);
  if (!toks || toks.join("").length !== s.replace(/\s+/g, "").length) return null;
  let i = 0;
  const peek = () => toks[i];
  const num = () => {
    const t = toks[i++];
    if (t === "(") { const v = add(); if (toks[i++] !== ")") throw 0; return v; }
    if (t === "-") return -num();
    if (/^\d/.test(t)) return Number(t);
    if (t in consts && typeof consts[t] === "number") return consts[t];
    throw 0;
  };
  const mul = () => { let v = num(); while (peek() === "*" || peek() === "/") { const o = toks[i++]; const r = num(); v = o === "*" ? v * r : v / r; } return v; };
  const add = () => { let v = mul(); while (peek() === "+" || peek() === "-") { const o = toks[i++]; const r = mul(); v = o === "+" ? v + r : v - r; } return v; };
  try { const v = add(); return i === toks.length && Number.isFinite(v) ? v : null; } catch { return null; }
}

// Splits a Go composite literal body "{...}" into nested arrays of expression strings.
function parseLiteral(s) {
  let i = 0;
  const lit = () => {
    if (s[i] !== "{") throw 0;
    i++;
    const out = [];
    let cur = "";
    while (i < s.length) {
      const ch = s[i];
      if (ch === "{") { out.push(lit()); cur = ""; continue; }
      if (ch === "}") { if (cur.trim()) out.push(cur.trim()); i++; return out; }
      if (ch === ",") { if (cur.trim()) out.push(cur.trim()); cur = ""; i++; continue; }
      cur += ch; i++;
    }
    throw 0;
  };
  return lit();
}

function literalAfter(text, name) {
  const re = new RegExp(`\\b${name}\\s*(?:=|:=)\\s*(?:\\[\\][\\[\\]\\w]*)?\\s*\\{`);
  const m = re.exec(text);
  if (!m) return null;
  let i = m.index + m[0].length - 1, depth = 0, j = i;
  for (; j < text.length; j++) {
    if (text[j] === "{") depth++;
    else if (text[j] === "}" && --depth === 0) break;
  }
  try { return parseLiteral(text.slice(i, j + 1).replace(/\/\/[^\n]*/g, "")); } catch { return null; }
}

function analyse(charDir) {
  const files = fs.readdirSync(charDir).filter((f) => f.endsWith(".go") && !f.startsWith("zz_"));
  const texts = Object.fromEntries(files.map((f) => [f, fs.readFileSync(path.join(charDir, f), "utf8")]));
  const all = Object.values(texts).join("\n");
  const unparsed = [];

  // Constants: "name = expr" inside const/var blocks and single const lines; resolved
  // iteratively since they may refer to each other.
  const raw = {};
  for (const m of all.matchAll(/^\s*(?:const\s+)?([A-Za-z_]\w*)\s*(?:int|float64)?\s*=\s*([^\n{]+)$/gm)) {
    if (!(m[1] in raw)) raw[m[1]] = m[2].trim();
  }
  const consts = {};
  for (let pass = 0; pass < 6; pass++) {
    for (const [k, e] of Object.entries(raw)) {
      if (k in consts) continue;
      const v = evalExpr(e, consts);
      if (v !== null) consts[k] = v;
    }
  }

  const resolve = (e) => {
    const m = /^([A-Za-z_]\w*)((?:\[\d+\])+)$/.exec(e.trim());
    if (m && arrays[m[1]]) {
      let v = arrays[m[1]];
      for (const ix of m[2].match(/\d+/g)) v = v?.[Number(ix)];
      return typeof v === "number" ? v : null;
    }
    return evalExpr(e, consts);
  };
  const evalTree = (t) => (Array.isArray(t) ? t.map(evalTree) : evalExpr(t, consts));
  const arrays = {};
  for (const m of all.matchAll(/\b(\w*Hitmarks)\s*(?:=|:=)/g)) {
    if (arrays[m[1]]) continue;
    const lit = literalAfter(all, m[1]);
    if (lit) arrays[m[1]] = evalTree(lit);
  }

  // Attack chains: X[i] = frames.InitNormalCancelSlice(hit, anim); X[i][action.Y] = n.
  // Chain "attack" pairs attackFrames with attackHitmarks; "attackSkill" pairs
  // attackSkillFrames with attackSkillHitmarks; and so on.
  const chains = {};
  const chainOf = (frameName) => frameName.replace(/Frames$/, "");
  for (const m of all.matchAll(/\b(\w+Frames)\[(\d+)\]\s*=\s*frames\.InitNormalCancelSlice\(([^,]+),\s*([^)]+)\)/g)) {
    const c = chainOf(m[1]), i = Number(m[2]);
    chains[c] ??= [];
    chains[c][i] ??= { hitmarks: [], cancels: {} };
    const hit = resolve(m[3]), anim = resolve(m[4]);
    if (hit === null || anim === null) { unparsed.push(`${m[1]}[${i}] init`); continue; }
    Object.assign(chains[c][i].cancels, { default: anim, aim: hit, skill: hit, burst: hit, dash: hit, jump: hit, swap: hit });
  }
  for (const m of all.matchAll(/\b(\w+Frames)\[(\d+)\]\[action\.(\w+)\]\s*=\s*([^\n]+)/g)) {
    const c = chainOf(m[1]), i = Number(m[2]), act = ACTIONS[m[3]];
    if (!chains[c]?.[i] || !act) continue;
    const v = resolve(m[4].replace(/\/\/.*$/, ""));
    if (v === null) { unparsed.push(`${m[1]}[${i}][${m[3]}]`); continue; }
    chains[c][i].cancels[act] = v;
  }
  for (const [c, steps] of Object.entries(chains)) {
    const hm = arrays[c + "Hitmarks"];
    if (!hm) { unparsed.push(`${c}Hitmarks (missing or layout)`); continue; }
    steps.forEach((st, i) => {
      const h = hm[i];
      st.hitmarks = h === undefined ? [] : Array.isArray(h) ? h : [h];
      if (!st.hitmarks.length || st.hitmarks.some((x) => x === null)) unparsed.push(`${c}Hitmarks[${i}]`);
    });
  }
  const normal = chains.attack ?? [];
  delete chains.attack;

  // Ability frame tables: xFrames = frames.InitAbilSlice(n); xFrames[action.Y] = n.
  const abilities = {};
  for (const m of all.matchAll(/\b(\w*Frames\w*)(\[\w+\])?\s*=\s*frames\.InitAbilSlice\(([^)]+)\)/g)) {
    const name = m[1] + (m[2] ?? "");
    const v = resolve(m[3]);
    if (v === null) { unparsed.push(`${name} init`); continue; }
    abilities[name] = { default: v };
  }
  for (const m of all.matchAll(/\b(\w*Frames\w*)(\[\w+\])?\[action\.(\w+)\]\s*=\s*([^\n]+)/g)) {
    const name = m[1] + (m[2] ?? "");
    const act = ACTIONS[m[3]];
    if (!abilities[name] || !act) continue;
    const v = resolve(m[4].replace(/\/\/.*$/, ""));
    if (v === null) { unparsed.push(`${name}[${m[3]}]`); continue; }
    abilities[name][act] = v;
  }

  // Named hitmarks (constants whose name says so).
  const hitmarks = {};
  for (const [k, v] of Object.entries(consts)) if (/hitmark/i.test(k)) hitmarks[k] = v;

  const hitmarkLists = Object.fromEntries(Object.entries(arrays).filter(([k]) => !/^attack(Skill)?Hitmarks$/.test(k) || !chains[k.replace(/Hitmarks$/, "")]));
  delete hitmarkLists.attackHitmarks;
  // Hit frames written directly in attack calls: QueueAttack(..., N, N) with the
  // same literal (or constant) twice (snapshot and hit frame), per file, in order.
  const inlineHitmarks = {};
  // Top-level arguments of the call starting at `open` (index of "(").
  const callArgs = (text, open) => {
    const args = [];
    let depth = 0, cur = "";
    for (let i = open; i < text.length; i++) {
      const ch = text[i];
      if ("({[".includes(ch)) { if (depth++ > 0) cur += ch; continue; }
      if (")}]".includes(ch)) { if (--depth === 0) { args.push(cur.trim()); return args; } cur += ch; continue; }
      if (ch === "," && depth === 1) { args.push(cur.trim()); cur = ""; continue; }
      cur += ch;
    }
    return null;
  };
  for (const [file, text] of Object.entries(texts)) {
    const list = [];
    for (const m of text.matchAll(/\.QueueAttack(WithSnap)?\(/g)) {
      const args = callArgs(text, m.index + m[0].length - 1);
      if (!args) continue;
      // QueueAttack(ai, pattern, snapshotDelay, damageDelay, ...);
      // QueueAttackWithSnap(ai, snap, pattern, damageDelay, ...).
      const d = m[1] ? args[3] : args[3];
      if (d === undefined) continue;
      const v = /^\d+$/.test(d) ? Number(d) : consts[d];
      list.push(typeof v === "number" ? v : null);
    }
    if (list.some((x) => x !== null)) inlineHitmarks[file.replace(/\.go$/, "")] = list;
  }
  // Other timing constants (lengths, delays, durations, intervals), for manual entries.
  const timings = {};
  for (const [k, v] of Object.entries(consts)) if (/(length|delay|duration|dur|interval|tick)/i.test(k)) timings[k] = v;
  const customDash = /func \(c \*char\) Dash\(/.test(all);
  return { normal: normal.filter(Boolean), chains, abilities, hitmarks, hitmarkLists, inlineHitmarks, timings, customDash, unparsed: [...new Set(unparsed)] };
}

const out = {
  note: "Frame data (60 per second, from the start of each action) read from gcsim as numeric facts; no code copied or executed. See tools/extract-frames.mjs. Attack speed bonuses shorten normal attack frames (not applied here).",
  source: { name: "gcsim internal/characters", url: `https://github.com/genshinsim/gcsim/tree/${commit}/internal/characters`, commit, license: "AGPL-3.0 (facts cited, code not copied)" },
  characters: {},
  notMatched: [],
};
for (const d of fs.readdirSync(dir).sort()) {
  const cfg = path.join(dir, d, "config.yml");
  if (!fs.existsSync(cfg)) continue;
  const name = /^name:\s*(\S+)/m.exec(fs.readFileSync(cfg, "utf8"))?.[1];
  const key = name && byLower[name.toLowerCase()];
  if (!key) { out.notMatched.push(`${d} (${name})`); continue; }
  const body = bodies[name.toLowerCase()] ?? null;
  const dash = body && DASH[body] ? { default: DASH[body][0], jump: DASH[body][1] } : null;
  const measured = (frameDocs[name.toLowerCase()] ?? []).map((x) => ({ sheet: x.count ?? null, sheetCredit: x.count_credit ?? null, video: x.video ?? null, videoCredit: x.video_credit ?? null }));
  out.characters[key] = { gcsimDir: d, body, defaultDash: dash, measuredBy: measured, ...analyse(path.join(dir, d)) };
}
fs.writeFileSync("gamedata/frames.json", JSON.stringify(out, null, 1) + "\n");
const cs = Object.values(out.characters);
console.log(`characters ${cs.length}; with normal chain ${cs.filter((c) => c.normal.length).length}; unparsed items ${cs.reduce((n, c) => n + c.unparsed.length, 0)}; not matched: ${out.notMatched.join(", ")}`);
