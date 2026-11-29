// Builds gamedata/actions.json: for each character, what each rotation token does
// (frames of each damage instance, which kit hit it is, and cancel frames), from
// gamedata/frames.json (measured frames) and gamedata/kits.json (hit ids).
//
// Usage: node tools/build-actions.mjs
//
// Only exact matches are emitted automatically: the number of damage instances
// measured for an attack must equal the number the kit expects (a "×2" row counts
// 2). Everything else is listed in `unmapped` with the reason, and can be supplied
// in gamedata/manual/actions.json (each entry with its source). Nothing is guessed.
import fs from "node:fs";

const frames = JSON.parse(fs.readFileSync("gamedata/frames.json", "utf8"));
const kitsFile = JSON.parse(fs.readFileSync("gamedata/kits.json", "utf8"));
const kits = kitsFile.characters ?? kitsFile;
const manual = JSON.parse(fs.readFileSync("gamedata/manual/actions.json", "utf8"));
const summons = JSON.parse(fs.readFileSync("gamedata/manual/mechanics.json", "utf8")).summons;
const icd = JSON.parse(fs.readFileSync("gamedata/icd.json", "utf8"));

// Element application of an attack (gcsim AttackInfo): element, gauge units, ICD tag/group.
const appOf = (a) => a && a.durability !== null && a.element && a.icdTag && a.icdGroup
  ? { element: a.element.toLowerCase(), units: a.durability / 25, icdTag: a.icdTag, icdGroup: a.icdGroup }
  : null;
/** The single application of a file, when all its attack definitions agree. */
function singleApp(key, file) {
  const list = icd.characters[key]?.[file] ?? [];
  const apps = list.map(appOf);
  if (!apps.length || apps.some((x) => !x)) return null;
  const sig = new Set(apps.map((x) => JSON.stringify(x)));
  return sig.size === 1 ? apps[0] : null;
}
/** "skill#2" (rank in file) or "skill:Frosty Parfait" (ability name). */
function refApp(key, ref) {
  const m = /^(\w+)(?:#(\d+)|:(.+))$/.exec(ref);
  if (!m) return null;
  const list = icd.characters[key]?.[m[1]] ?? [];
  const a = m[2] !== undefined ? list[Number(m[2])] : list.find((x) => x.abil === m[3]);
  return appOf(a);
}
const withApp = (hits, app) => hits.map((h) => (app ? { ...h, app } : h));

// Hits fired by summons are scheduled from the summon timings, not by the cast token.
const summonHits = new Set();
for (const s of Object.values(summons)) for (const h of Object.keys(s.hits)) summonHits.add(`${s.character}:${h}`);

/** Matches a chain of steps (instances per step) with kit hits in order. */
function mapChain(steps, kitHits) {
  const out = [];
  let j = 0;
  for (const st of steps) {
    const n = st.hitmarks.length;
    const h = kitHits[j];
    if (!h || !n) return null;
    if ((h.multi ?? 1) === n) {
      out.push({ ...st, hits: st.hitmarks.map((f) => ({ frame: f, hit: h.id })) });
      j++;
      continue;
    }
    if ((h.multi ?? 1) !== 1) return null;
    const hits = [];
    for (let q = 0; q < n; q++) {
      const k = kitHits[j];
      if (!k || (k.multi ?? 1) !== 1) return null;
      hits.push({ frame: st.hitmarks[q], hit: k.id });
      j++;
    }
    out.push({ ...st, hits });
  }
  return j === kitHits.length ? out.map(({ hitmarks, ...x }) => x) : null;
}

const out = {
  note: "Rotation tokens per character: damage instances (frame from the start of the action, kit hit id) and cancel frames. Built by tools/build-actions.mjs from gamedata/frames.json and gamedata/kits.json; exact matches only; manual entries from gamedata/manual/actions.json carry their own source.",
  frameSource: frames.source,
  characters: {},
};
let stats = { chars: 0, normal: 0, charged: 0, skill: 0, burst: 0 };
for (const [key, f] of Object.entries(frames.characters)) {
  const kit = kits[key];
  if (!kit) continue;
  const c = { measuredBy: f.measuredBy, tokens: {}, chains: {}, unmapped: [] };
  const hitsOf = (pred) => kit.hits.filter((h) => pred(h) && !h.conditional && !summonHits.has(`${key}:${h.id}`));

  // Normal attack chain → N1..Nn.
  const normals = hitsOf((h) => /^normal_\d+$/.test(h.id));
  const chain = f.normal.length ? mapChain(f.normal, normals) : null;
  if (chain) {
    const app = singleApp(key, "attack");
    c.chains.normal = chain.map((st) => ({ ...st, hits: withApp(st.hits, app) }));
    if (!app) c.unmapped.push({ token: "N", reason: "element application: attack definitions differ (infusion, states)" });
    stats.normal++;
  }
  else c.unmapped.push({ token: "N", reason: `measured instances per step [${f.normal.map((s) => s.hitmarks.length)}] vs kit [${normals.map((h) => h.multi ?? 1)}]` });

  // Charged attack: chargeFrames + chargeHitmarks (or a single chargeHitmark).
  const charged = hitsOf((h) => h.move === "charged" && /^charged/.test(h.id));
  const cMarks = f.hitmarkLists?.chargeHitmarks ?? (f.hitmarks.chargeHitmark !== undefined ? [f.hitmarks.chargeHitmark] : null);
  const cFrames = f.abilities.chargeFrames;
  if (cMarks && cFrames) {
    const m = mapChain([{ hitmarks: cMarks, cancels: cFrames }], charged);
    if (m) {
      const app = singleApp(key, "charge");
      c.tokens.C = { ...m[0], hits: withApp(m[0].hits, app) };
      if (!app) c.unmapped.push({ token: "C", reason: "element application: charge definitions differ" });
      stats.charged++;
    }
    else c.unmapped.push({ token: "C", reason: `measured ${cMarks.length} instance(s) vs kit [${charged.map((h) => h.id + "×" + (h.multi ?? 1))}]` });
  } else c.unmapped.push({ token: "C", reason: "no charged frame table or hitmark" });

  // Skill and burst: automatic only with one damaging hit and one hitmark constant.
  for (const [tok, move, table] of [["E", "skill", "skillFrames"], ["Q", "burst", "burstFrames"]]) {
    const hits = hitsOf((h) => h.move === move);
    const marks = Object.entries(f.hitmarks).filter(([k]) => k.toLowerCase().startsWith(move) && !/final|plunge|aligned|collision/i.test(k));
    const fr = f.abilities[table];
    if (fr && hits.length === 1 && (hits[0].multi ?? 1) === 1 && marks.length === 1) {
      const app = singleApp(key, move);
      c.tokens[tok] = { cancels: fr, hits: withApp([{ frame: marks[0][1], hit: hits[0].id }], app), from: marks[0][0] };
      if (!app) c.unmapped.push({ token: tok, reason: `element application: ${move}.go definitions differ` });
      stats[move]++;
    } else {
      c.unmapped.push({ token: tok, reason: `${hits.length} kit hit(s), hitmark constants [${marks.map((m) => m[0])}], frame table ${fr ? "yes" : "no"}` });
    }
  }

  // Dash: default length by body type unless the character has its own dash.
  if (!f.customDash && f.defaultDash) c.tokens.D = { cancels: { default: f.defaultDash.default, jump: f.defaultDash.jump }, hits: [] };
  else c.unmapped.push({ token: "D", reason: "character-specific dash" });

  // Manual entries (sourced) replace or complete the automatic ones. They point to
  // measured tables; numbers are resolved here, never typed by hand.
  const man = manual.characters?.[key];
  const kitHit = (id) => kit.hits.find((h) => h.id === id);
  const resolveToken = (tok, v) => {
    // Frames from a table, or from named timing constants ("@dash.jump" = default dash).
    let cancels = v.framesTable ? f.abilities[v.framesTable] : null;
    if (v.useDefaultDash) cancels = { default: f.defaultDash.default, jump: f.defaultDash.jump };
    if (v.cancelsFrom) {
      cancels = Object.fromEntries(Object.entries(v.cancelsFrom).map(([act, name]) => {
        const val = name === "@dash.jump" ? f.defaultDash?.jump : f.timings?.[name];
        if (val === undefined) throw new Error(`${key} ${tok}: unknown timing ${name}`);
        return [act, val];
      }));
    }
    if (!cancels) throw new Error(`${key} ${tok}: no frames (${v.framesTable})`);
    let marks = [];
    if (v.hitmarkList) marks = f.hitmarkLists?.[v.hitmarkList] ?? null;
    else if (v.hitmark) marks = f.hitmarks[v.hitmark] !== undefined ? [f.hitmarks[v.hitmark]] : null;
    else if (v.inlineHitmark) {
      // "burst#0": first attack call of burst.go with a literal hit frame.
      const [file, i] = v.inlineHitmark.split("#");
      const x = f.inlineHitmarks?.[file]?.[Number(i)];
      marks = x === undefined ? null : [x];
    }
    if (marks === null) throw new Error(`${key} ${tok}: missing hitmarks`);
    let hits = [];
    if (marks.length) {
      const m = mapChain([{ hitmarks: marks, cancels }], (v.kitHits ?? []).map(kitHit));
      if (!m) throw new Error(`${key} ${tok}: instances do not match ${v.kitHits}`);
      hits = m[0].hits;
    }
    const { framesTable, hitmark, hitmarkList, inlineHitmark, kitHits, useDefaultDash, cancelsFrom, ...rest } = v;
    // Application: an explicit gcsim attack reference (file#rank or file:Ability).
    const app = v.attackInfo ? refApp(key, v.attackInfo) : null;
    if (v.attackInfo && !app) throw new Error(`${key} ${tok}: attack ${v.attackInfo} not found`);
    const { attackInfo, ...rest2 } = rest;
    return { ...rest2, cancels, hits: withApp(hits, app) };
  };
  if (man) {
    for (const [tok, v] of Object.entries(man.tokens ?? {})) {
      c.tokens[tok] = resolveToken(tok, v);
      c.unmapped = c.unmapped.filter((u) => u.token !== tok);
    }
    for (const [sname, st] of Object.entries(man.states ?? {})) {
      // A state may keep the normal chain (no `chain`).
      let mapped = [];
      if (st.chain) {
        const ch = f.chains[st.chain.chain];
        mapped = ch && mapChain(ch, st.chain.kitHits.map(kitHit));
        if (!mapped) throw new Error(`${key} state ${sname}: chain ${st.chain.chain} does not match`);
        const capp = st.chain.attackInfo ? refApp(key, st.chain.attackInfo) : null;
        if (st.chain.attackInfo && !capp) throw new Error(`${key} state ${sname}: attack ${st.chain.attackInfo} not found`);
        mapped = mapped.map((x) => ({ ...x, hits: withApp(x.hits, capp) }));
      }
      c.states ??= {};
      c.states[sname] = {
        name: st.name,
        // Element forced by the state (e.g. Paramita Papilio: Pyro), with its quote.
        infusion: st.infusion ?? null,
        leaveOn: st.leaveOn ?? [],
        chain: mapped,
        tokens: Object.fromEntries(Object.entries(st.tokens ?? {}).map(([t, v]) => [t, resolveToken(t, v)])),
      };
    }
  }
  out.characters[key] = c;
  stats.chars++;
}
// Summon hits: application from the reference given in mechanics.json.
out.summonApps = {};
for (const [skey, sm] of Object.entries(summons)) {
  for (const [hit, h] of Object.entries(sm.hits)) {
    if (!h.attackInfo) continue;
    const app = refApp(sm.character, h.attackInfo);
    if (!app) throw new Error(`${skey} ${hit}: attack ${h.attackInfo} not found`);
    (out.summonApps[skey] ??= {})[hit] = app;
  }
}
out.icdGroups = icd.groups;
out.icdSource = icd.source;
fs.writeFileSync("gamedata/actions.json", JSON.stringify(out, null, 1) + "\n");
console.log(stats);
