// Development tool: derives character buffs (passives, constellations, talent-scaled
// team buffs) from Genshin Optimizer's character formula files (MIT, pinned commit)
// into gamedata/char_buffs.json.
//
// Safety: files are only PARSED (TypeScript AST), never executed. Unsupported
// expressions are listed as `unmodelled` with their source text.
//
// Value model (evaluated by miga-engine::team):
//   num | scalar{talent,index} (constant from the talent tables)
//   talent{talent,row:{talent,index}} (table read at the source's talent level)
//   stat{of} (a stat of the SOURCE character: base_atk, final_hp, final_eleMas, …)
//   prod{factors} | sum{terms} | min{a,b} | max{a,b}
//   cons{n,inner} | asc{n,inner} | cond{name,inner} | stack{name,max,inner}
//   gate{name,inner} (on-field / in-area style gates, assumed met)
//   targetEle{ele,inner} (only for targets of that element)
//   indexByCount{eles,table} (table indexed by the number of team members of those elements)
//   teamCount{ele,n,eq,inner} (team has ≥ n — or exactly n — members of that element; ele may be an element or a faction tag)
//   stackCount{name,max} (number of stacks)
//
// Usage: node tools/extract-char-buffs.mjs <char-dir>

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { readDm, resolveDm } from "./lib/dm.mjs";

const require = createRequire(import.meta.url);
const ts = require("../app/node_modules/typescript");
const COMMIT = "39eccbe92791c5ca4f43d52dbfc91c93378f6bd0";
const ELEMENTS = ["pyro", "hydro", "electro", "cryo", "dendro", "anemo", "geo", "physical"];
const BASES = new Set(["ownBuff", "teamBuff", "notOwnBuff", "enemyDebuff"]);
const ELEMENT_LISTS = { absorbableEle: ["pyro", "hydro", "electro", "cryo"], allElementKeys: ELEMENTS.slice(0, 7), allElementWithPhyKeys: ELEMENTS };
// Gate meaning "the buffed character is the active one": assumed met for team buffs.
const GATES = /^destIsActive$/;

function analyse(file) {
  const src = fs.readFileSync(file, "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.ES2022, true, ts.ScriptKind.TS);
  const model = readDm(ts, sf);
  const dm = model?.dm ?? { obj: {} };
  const exprs = {};
  const boolConds = new Set();
  const numConds = {};
  const listConds = new Set();
  // Options of each list conditional, in source order (mutually exclusive states).
  const listOpts = {};
  const text = (n) => n.getText(sf).replace(/\s+/g, " ").slice(0, 160);

  const scan = (n) => {
    if (ts.isVariableDeclaration(n) && n.initializer) {
      const init = n.initializer;
      if (ts.isIdentifier(n.name) && n.name.text !== "dm") exprs[n.name.text] = init;
      if (ts.isObjectBindingPattern(n.name) && ts.isCallExpression(init) && ts.isIdentifier(init.expression)) {
        const names = n.name.elements.map((e) => e.name.getText(sf));
        const fn = init.expression.text;
        if (fn === "allBoolConditionals") names.forEach((x) => boolConds.add(x));
        if (fn === "allListConditionals") {
          const arr = init.arguments[1];
          const opts = arr && ts.isArrayLiteralExpression(arr) ? arr.elements.filter(ts.isStringLiteral).map((x) => x.text) : [];
          names.forEach((x) => { listConds.add(x); listOpts[x] = opts; });
        }
        if (fn === "allNumConditionals") {
          const max = init.arguments[3] && ts.isNumericLiteral(init.arguments[3]) ? Number(init.arguments[3].text) : null;
          names.forEach((x) => (numConds[x] = max));
        }
      }
    }
    ts.forEachChild(n, scan);
  };
  scan(sf);

  const unwrap = (e) => { while (ts.isParenthesizedExpression(e) || ts.isAsExpression(e) || ts.isNonNullExpression(e)) e = e.expression; return e; };
  const num = (e) => (ts.isNumericLiteral(e) ? Number(e.text)
    : ts.isPrefixUnaryExpression(e) && e.operator === ts.SyntaxKind.MinusToken && ts.isNumericLiteral(e.operand) ? -Number(e.operand.text) : null);
  const TAL = { auto: "auto", skill: "skill", burst: "burst" };
  const STAT = /^(?:own\.)?(base|final|premod)\.(atk|hp|def|eleMas|enerRech_|critRate_|critDMG_)(?:\.sheet\(\x27\w+\x27\))?$/;

  const value = (e, env) => {
    e = unwrap(e);
    const n = num(e);
    if (n !== null) return { k: "num", v: n };
    const t = e.getText(sf);
    const sm = STAT.exec(t);
    if (sm) return { k: "stat", of: `${sm[1] === "base" ? "base" : "final"}_${sm[2]}` };
    if (ts.isIdentifier(e) && GATES.test(e.text)) return { k: "gate", name: e.text, inner: { k: "num", v: 1 } };
    if (ts.isIdentifier(e) && e.text in numConds) return { k: "stackCount", name: e.text, max: numConds[e.text] };
    if (ts.isIdentifier(e) && e.text in exprs && !(env.__seen ?? []).includes(e.text)) {
      return value(exprs[e.text], { ...env, __seen: [...(env.__seen ?? []), e.text] });
    }
    if (ts.isElementAccessExpression(e) && ts.isIdentifier(e.expression) && ts.isIdentifier(e.argumentExpression)
      && e.argumentExpression.text in env && e.expression.text in exprs && ts.isObjectLiteralExpression(unwrap(exprs[e.expression.text]))) {
      const ele = env[e.argumentExpression.text];
      const prop = unwrap(exprs[e.expression.text]).properties.find((p) => p.name?.getText(sf) === ele);
      if (prop && ts.isPropertyAssignment(prop) && ts.isIdentifier(prop.initializer)) {
        const c = prop.initializer.text;
        if (boolConds.has(c) || listConds.has(c)) return { k: "cond", name: c, inner: { k: "num", v: 1 } };
        if (c in exprs) return value(exprs[c], env);
      }
    }
    if (ts.isPropertyAccessExpression(e) || ts.isElementAccessExpression(e)) {
      const r = resolveDm(ts, dm, e, sf, env);
      if (r && r.scalar && r.talent !== undefined) return { k: "scalar", talent: r.talent, index: r.index, sub: 0, ...(r.neg ? { neg: true } : {}) };
      // Passive/constellation tables are flat lists of constants.
      if (r && r.talent !== undefined && !(r.talent in TAL)) return { k: "scalar", talent: r.talent, index: r.index, ...(r.neg ? { neg: true } : {}) };
      if (r && r.num !== undefined) return { k: "num", v: r.num };
    }
    if (ts.isCallExpression(e)) {
      const callee = e.expression;
      const name = ts.isIdentifier(callee) ? callee.text : ts.isPropertyAccessExpression(callee) ? callee.name.text : "";
      const a = e.arguments;
      if (name === "percent" && a.length === 1) return value(a[0], env);
      // cond.map({ key: value, ... }) on a list/bool conditional: value when the condition holds
      // (several options: the largest numeric one, as for "max stacks").
      if (name === "map" && ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression)
        && (listConds.has(callee.expression.text) || boolConds.has(callee.expression.text)) && a[0] && ts.isObjectLiteralExpression(a[0])) {
        const opts = a[0].properties.filter(ts.isPropertyAssignment).map((p) => value(p.initializer, env));
        if (!opts.length) return { k: "unknown", text: text(e) };
        const nums = opts.filter((o) => o.k === "num");
        const ci = nums.length === opts.length ? opts.indexOf(nums.reduce((x, y) => (y.v > x.v ? y : x))) : opts.length - 1;
        const cname = callee.expression.text;
        const out = { k: "cond", name: cname, inner: opts[ci] };
        // List conditionals are exclusive states: remember which one this value belongs to,
        // so that only one state of the list is applied (not the sum of all of them).
        if (listConds.has(cname) && listOpts[cname]?.length) {
          out.opt = a[0].properties.filter(ts.isPropertyAssignment)[ci].name.getText(sf).replace(/^['"]|['"]$/g, "");
          out.opts = listOpts[cname];
        }
        return out;
      }
      if (name === "ifOn" && ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression) && listConds.has(callee.expression.text) && a.length >= 1) {
        return { k: "cond", name: callee.expression.text, inner: value(a[0], env) };
      }
      if (name === "talentSubscript" && a.length === 2 && ts.isIdentifier(a[0]) && a[0].text in TAL) {
        const row = resolveDm(ts, dm, a[1], sf, env);
        if (row && row.talent !== undefined && !row.scalar) return { k: "talent", talent: TAL[a[0].text], row: { talent: row.talent, index: row.index } };
      }
      if (name === "ifOn" && ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression) && boolConds.has(callee.expression.text) && a.length >= 1) {
        return { k: "cond", name: callee.expression.text, inner: value(a[0], env) };
      }
      if ((name === "cmpGE" || name === "cmpEq") && a.length >= 3) {
        const lhs = a[0].getText(sf);
        const thr = num(a[1]);
        if (lhs === "constellation" && thr !== null) return { k: "cons", n: thr, inner: value(a[2], env) };
        if (lhs === "ascension" && thr !== null) return { k: "asc", n: thr, inner: value(a[2], env) };
        if (ts.isIdentifier(a[0]) && a[0].text in numConds && thr !== null) return { k: "atLeast", name: a[0].text, n: thr, max: numConds[a[0].text], inner: value(a[2], env) };
        if (GATES.test(lhs)) return { k: "gate", name: lhs, inner: value(a[2], env) };
        const tc = /^team\.common\.count\.(\w+)$/.exec(lhs);
        if (tc && thr !== null) return { k: "teamCount", ele: tc[1], n: thr, eq: name === "cmpEq", inner: value(a[2], env) };
        if (/^(target|own)\.char\.ele$|charEle$/.test(lhs) && ts.isStringLiteral(a[1])) return { k: "targetEle", ele: a[1].text, inner: value(a[2], env) };
        if (/^(target|own)\.char\.ele$|charEle$/.test(lhs) && ts.isIdentifier(a[1]) && a[1].text in env) return { k: "targetEle", ele: env[a[1].text], inner: value(a[2], env) };
      }
      if (name === "cmpNE" && a.length >= 3 && GATES.test(a[0].getText(sf))) return { k: "gate", name: a[0].getText(sf), inner: value(a[2], env) };
      if (name === "subscript" && a.length === 2) {
        let idx = unwrap(a[0]);
        if (ts.isIdentifier(idx) && idx.text in exprs) idx = unwrap(exprs[idx.text]);
        const eles = [];
        const collect = (x) => { const m = /^team\.common\.count\.(\w+)$/.exec(x.getText(sf)); if (m) eles.push(m[1]); else eles.push(null); };
        if (ts.isCallExpression(idx) && idx.expression.getText(sf) === "sum") idx.arguments.forEach(collect); else collect(idx);
        let tbl = unwrap(a[1]);
        let rows = null;
        if (ts.isArrayLiteralExpression(tbl)) {
          const el = tbl.elements;
          if (el.length === 1 && ts.isSpreadElement(el[0])) {
            const arr = resolveDm(ts, dm, el[0].expression, sf, env);
            if (arr?.arr) rows = arr.arr.map((x) => (x.num !== undefined ? { k: "num", v: x.num } : x.talent !== undefined ? { k: "scalar", talent: x.talent, index: x.index, ...(x.neg ? { neg: true } : {}) } : { k: "unknown", text: "table" }));
          }
        }
        if (eles.length && eles.every(Boolean) && rows) return { k: "indexByCount", eles, table: rows };
      }
      if (name === "prod" && a.length >= 1) {
        const factors = [];
        for (const x of a) {
          const ux = unwrap(x);
          if (ts.isIdentifier(ux) && ux.text in numConds) { factors.push({ k: "stackCount", name: ux.text, max: numConds[ux.text] }); continue; }
          factors.push(value(x, env));
        }
        return { k: "prod", factors };
      }
      if (name === "sum" && a.length >= 1) return { k: "sum", terms: a.map((x) => value(x, env)) };
      if ((name === "min" || name === "max") && a.length === 2) return { k: name, a: value(a[0], env), b: value(a[1], env) };
    }
    return { k: "unknown", text: text(e) };
  };
  const hasUnknown = (v) => {
    if (!v || typeof v !== "object") return false;
    if (v.k === "unknown") return true;
    return Object.values(v).some((x) => (Array.isArray(x) ? x.some(hasUnknown) : typeof x === "object" && hasUnknown(x)));
  };

  const firstUnknown = (v) => {
    if (!v || typeof v !== "object") return null;
    if (v.k === "unknown") return v.text;
    for (const x of Object.values(v)) {
      for (const y of Array.isArray(x) ? x : [x]) { const r = typeof y === "object" ? firstUnknown(y) : null; if (r) return r; }
    }
    return null;
  };

  const statPath = (target, env) => {
    const parts = [];
    let cur = target;
    while (true) {
      if (ts.isPropertyAccessExpression(cur)) { parts.unshift(cur.name.text); cur = cur.expression; }
      else if (ts.isElementAccessExpression(cur) && ts.isIdentifier(cur.argumentExpression) && cur.argumentExpression.text in env) {
        parts.unshift(env[cur.argumentExpression.text]); cur = cur.expression;
      } else if (ts.isElementAccessExpression(cur) && ts.isStringLiteral(cur.argumentExpression)) {
        parts.unshift(cur.argumentExpression.text); cur = cur.expression;
      } else break;
    }
    if (!ts.isIdentifier(cur) || !BASES.has(cur.text)) return null;
    const scope = { ownBuff: "self", teamBuff: "team", notOwnBuff: "others", enemyDebuff: "enemy" }[cur.text];
    return { scope, parts };
  };
  const statKey = (parts) => {
    if (parts[0] === "common" && parts[1] === "preRes" && parts[2]) return `${parts[2]}_enemyRes_`;
    if (parts[0] === "common" && parts[1] === "defRed") return "enemyDefRed_";
    if (parts[0] === "common" && parts[1] === "defIgn") return "enemyDefIgn_";
    const [layer, stat, sub] = parts;
    if (layer === "formula" && stat === "base" && sub) return `${sub}_dmgInc`;
    if (!["premod", "final", "enemy", "reaction"].includes(layer)) return null;
    if (stat === "dmg_") return sub ? `${sub}_dmg_` : "all_dmg_";
    if (/^(\w+)_enemyRes_$/.test(stat)) return stat; // e.g. pyro_enemyRes_ (negative = shred)
    if (stat === "enemyDefRed_" || stat === "enemyDefIgn_") return stat;
    if (sub) return `${sub}_${stat}`;
    return stat;
  };

  const buffs = [];
  const unmodelled = [];
  const visit = (n, env) => {
    if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && ["map", "flatMap"].includes(n.expression.name.text)
      && n.expression.expression.getText(sf) in ELEMENT_LISTS) {
      const fn = n.arguments[0];
      if (fn && (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn))) {
        const p = fn.parameters[0].name.getText(sf);
        const list = ELEMENT_LISTS[n.expression.expression.getText(sf)];
        for (const ele of list) visit(fn.body, { ...env, [p]: ele });
        return;
      }
    }
    if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && ["add", "addOnce"].includes(n.expression.name.text)) {
      const target = statPath(n.expression.expression, env);
      if (target) {
        if (target.parts[0] === "char") return; // talent level boosts: handled by kits
        const key = statKey(target.parts);
        const expr = n.expression.name.text === "addOnce" ? n.arguments[1] : n.arguments[0];
        if (!key || !expr) { unmodelled.push({ what: target.parts.join("."), text: text(n) }); return; }
        const v = value(expr, env);
        if (hasUnknown(v)) unmodelled.push({ what: key, text: text(expr), blocker: firstUnknown(v) });
        else buffs.push({ scope: target.scope, stat: key, value: v });
        return;
      }
    }
    ts.forEachChild(n, (c) => visit(c, env));
  };
  visit(sf, {});
  return { buffs, unmodelled };
}

const [dir] = process.argv.slice(2);
const out = {
  note: "Character buffs (passives, constellations, team buffs). See the value model in tools/extract-char-buffs.mjs. Statically derived from Genshin Optimizer formula files (MIT), never executed.",
  source: { name: "Genshin Optimizer libs/gi/formula/src/data/char", commit: COMMIT, license: "MIT" },
  characters: {},
};
let b = 0, u = 0;
for (const f of fs.readdirSync(dir).filter((x) => x.endsWith(".ts")).sort()) {
  const r = analyse(path.join(dir, f));
  out.characters[path.basename(f, ".ts")] = r;
  b += r.buffs.length; u += r.unmodelled.length;
}
fs.writeFileSync("gamedata/char_buffs.json", JSON.stringify(out, null, 1) + "\n");
console.log(`characters ${Object.keys(out.characters).length}: ${b} buffs, ${u} unmodelled`);
