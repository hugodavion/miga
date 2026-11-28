// Development tool: derives weapon and artifact-set buffs (stat, value per
// refinement, condition, stacks, scope) from Genshin Optimizer's formula files
// (MIT, pinned commit) and writes gamedata/buffs.json.
//
// Safety: upstream files are only PARSED (TypeScript AST), never executed. Any
// expression outside the supported shapes is recorded as `unmodelled` with its
// source text, so the UI can say "passive not modelled" instead of guessing.
//
// Usage: node tools/extract-buffs.mjs <weapon-dir> <artifact-dir>

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const ts = require("../app/node_modules/typescript");
const COMMIT = "39eccbe92791c5ca4f43d52dbfc91c93378f6bd0";
const ELEMENTS = ["pyro", "hydro", "electro", "cryo", "dendro", "anemo", "geo", "physical"];
const BASES = new Set(["ownBuff", "teamBuff", "notOwnBuff"]);

function analyse(file) {
  const src = fs.readFileSync(file, "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.ES2022, true, ts.ScriptKind.TS);
  const arrays = {};
  const exprs = {};
  const boolConds = new Set();
  const numConds = {};
  const listConds = new Set();
  const text = (n) => n.getText(sf).replace(/\s+/g, " ").slice(0, 160);

  // Pass 1: constants and conditionals.
  const scan = (n) => {
    if (ts.isVariableDeclaration(n) && n.initializer) {
      const init = n.initializer;
      if (ts.isIdentifier(n.name) && !ts.isArrayLiteralExpression(init)) exprs[n.name.text] = init;
      if (ts.isIdentifier(n.name) && ts.isArrayLiteralExpression(init)) {
        const vals = init.elements.map((e) => (ts.isNumericLiteral(e) ? Number(e.text)
          : ts.isPrefixUnaryExpression(e) && ts.isNumericLiteral(e.operand) ? -Number(e.operand.text) : null));
        if (vals.every((v) => v !== null)) arrays[n.name.text] = vals;
      }
      if (ts.isObjectBindingPattern(n.name) && ts.isCallExpression(init) && ts.isIdentifier(init.expression)) {
        const names = n.name.elements.map((e) => e.name.getText(sf));
        const fn = init.expression.text;
        if (fn === "allBoolConditionals") names.forEach((x) => boolConds.add(x));
        if (fn === "allNumConditionals") {
          const max = init.arguments[3] && ts.isNumericLiteral(init.arguments[3]) ? Number(init.arguments[3].text) : null;
          names.forEach((x) => (numConds[x] = max));
        }
        if (fn === "allListConditionals") names.forEach((x) => listConds.add(x));
      }
    }
    ts.forEachChild(n, scan);
  };
  scan(sf);

  const unwrap = (e) => { while (ts.isParenthesizedExpression(e) || ts.isAsExpression(e)) e = e.expression; return e; };
  const num = (e) => (ts.isNumericLiteral(e) ? Number(e.text) : null);

  // Value model of a buff expression.
  const value = (e, env) => {
    e = unwrap(e);
    const n = num(e);
    if (n !== null) return { k: "num", v: n };
    if (ts.isIdentifier(e) && e.text in exprs && !(env.__seen ?? []).includes(e.text)) {
      return value(exprs[e.text], { ...env, __seen: [...(env.__seen ?? []), e.text] });
    }
    if (ts.isCallExpression(e)) {
      const callee = e.expression;
      const name = ts.isIdentifier(callee) ? callee.text : ts.isPropertyAccessExpression(callee) ? callee.name.text : "";
      const args = e.arguments;
      if (name === "percent" && args.length === 1) return value(args[0], env);
      if (name === "subscript" && args[0]?.getText(sf).endsWith("refinement")) {
        const arr = ts.isIdentifier(args[1]) ? arrays[args[1].text] : ts.isArrayLiteralExpression(args[1]) ? args[1].elements.map(num) : null;
        if (arr && arr.length >= 6 && arr.slice(1, 6).every((x) => typeof x === "number")) return { k: "ref", v: arr.slice(1, 6) };
      }
      if (name === "ifOn" && ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression)
        && boolConds.has(callee.expression.text) && args.length === 1) {
        return { k: "cond", name: callee.expression.text, inner: value(args[0], env) };
      }
      if (name === "cmpGE" && args[0]?.getText(sf) === "count" && num(args[1]) !== null && args[2]) {
        return { k: "pieces", n: num(args[1]), inner: value(args[2], env) };
      }
      if (name === "cmpEq" && /(^own.char.ele$|^charEle$)/.test(args[0]?.getText(sf) ?? "") && ts.isIdentifier(args[1]) && args[1].text in env && args[2]) {
        return { k: "ownEle", inner: value(args[2], env) };
      }
      if ((name === "cmpEq" || name === "cmpGE") && ts.isIdentifier(args[0]) && args[0].text in numConds && num(args[1]) !== null && args[2]) {
        return { k: "atLeast", name: args[0].text, n: num(args[1]), max: numConds[args[0].text], inner: value(args[2], env) };
      }
      if (name === "prod" && args.length === 2) {
        const [a, b] = args.map(unwrap);
        for (const [x, y] of [[a, b], [b, a]]) {
          if (ts.isIdentifier(x) && x.text in numConds) return { k: "stack", name: x.text, max: numConds[x.text], inner: value(y, env) };
          // Gate "the wearer is the Traveler": lookup(own.char.charKey, objKeyMap(allTravelerKeys, ...), 0)
          if (ts.isIdentifier(x) && x.text in exprs && /^lookup\(\s*own\.char\.charKey,\s*objKeyMap\(\s*allTravelerKeys/.test(exprs[x.text].getText(sf))) {
            return { k: "travelerOnly", inner: value(y, env) };
          }
        }
        const va = value(a, env), vb = value(b, env);
        if (va.k === "num" && vb.k === "num") return { k: "num", v: va.v * vb.v };
        if (va.k === "num" && vb.k === "ref") return { k: "ref", v: vb.v.map((x) => x * va.v) };
        if (vb.k === "num" && va.k === "ref") return { k: "ref", v: va.v.map((x) => x * vb.v) };
      }
    }
    return { k: "unknown", text: text(e) };
  };

  const hasUnknown = (v) => v.k === "unknown" || (v.inner && hasUnknown(v.inner));

  // Pass 2: buff statements.
  const buffs = [];
  const unmodelled = [];
  const statPath = (target, env) => {
    // ownBuff.premod.dmg_.burst / teamBuff.premod.atk_ / ownBuff.premod.dmg_[ele]
    const parts = [];
    let cur = target;
    while (true) {
      if (ts.isPropertyAccessExpression(cur)) { parts.unshift(cur.name.text); cur = cur.expression; }
      else if (ts.isElementAccessExpression(cur) && ts.isIdentifier(cur.argumentExpression) && cur.argumentExpression.text in env) {
        parts.unshift(env[cur.argumentExpression.text]); cur = cur.expression;
      } else break;
    }
    if (!ts.isIdentifier(cur) || !BASES.has(cur.text)) return null;
    return { scope: cur.text === "ownBuff" ? "self" : cur.text === "teamBuff" ? "team" : "others", parts };
  };
  const statKey = (parts) => {
    const [layer, stat, sub] = parts;
    if (!["premod", "final"].includes(layer)) return null;
    if (stat === "dmg_") return sub ? `${sub}_dmg_` : "all_dmg_";
    if (sub) return `${sub}_${stat}`;
    return stat;
  };

  const visit = (n, env) => {
    // allElementKeys.map((ele) => ...) expands per element.
    if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && n.expression.name.text === "map"
      && /all(Element|ElementWithPhy)Keys/.test(n.expression.expression.getText(sf))) {
      const fn = n.arguments[0];
      if (fn && (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn))) {
        const p = fn.parameters[0].name.getText(sf);
        const list = n.expression.expression.getText(sf).includes("Phy") ? ELEMENTS : ELEMENTS.slice(0, 7);
        for (const ele of list) visit(fn.body, { ...env, [p]: ele });
        return;
      }
    }
    if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && ["add", "addOnce"].includes(n.expression.name.text)) {
      const target = statPath(n.expression.expression, env);
      if (target) {
        const key = statKey(target.parts);
        const expr = n.expression.name.text === "addOnce" ? n.arguments[1] : n.arguments[0];
        if (!key) { unmodelled.push({ what: target.parts.join("."), text: text(n) }); return; }
        const v = value(expr, env);
        if (hasUnknown(v)) unmodelled.push({ what: key, text: text(expr) });
        else buffs.push({ scope: target.scope, stat: key, once: n.expression.name.text === "addOnce", value: v });
        return;
      }
    }
    if (ts.isCallExpression(n) && ts.isIdentifier(n.expression) && n.expression.text === "customDmg") {
      unmodelled.push({ what: "extra damage", text: text(n.arguments[0]) });
      return;
    }
    ts.forEachChild(n, (c) => visit(c, env));
  };
  visit(sf, {});
  return { buffs, unmodelled, conditions: { bool: [...boolConds], num: numConds, list: [...listConds] } };
}

const [wdir, adir] = process.argv.slice(2);
const out = {
  note: "Weapon and artifact-set buffs. value model: num | ref (R1..R5) | cond (on/off) | stack (per stack, max) | atLeast (needs n stacks) | pieces (set threshold) | ownEle (wearer's element only) | travelerOnly. Statically derived from Genshin Optimizer formula files (MIT), never executed. `unmodelled` lists effects not yet supported.",
  source: { name: "Genshin Optimizer libs/gi/formula/src/data/{weapon,artifact}", commit: COMMIT, license: "MIT" },
  weapons: {},
  sets: {},
};
const run = (dir, target) => {
  let b = 0, u = 0;
  for (const f of fs.readdirSync(dir).filter((x) => x.endsWith(".ts")).sort()) {
    const r = analyse(path.join(dir, f));
    target[path.basename(f, ".ts")] = r;
    b += r.buffs.length; u += r.unmodelled.length;
  }
  return [Object.keys(target).length, b, u];
};
const [wn, wb, wu] = run(wdir, out.weapons);
const [sn, sb, su] = run(adir, out.sets);
fs.writeFileSync("gamedata/buffs.json", JSON.stringify(out, null, 1) + "\n");
console.log(`weapons ${wn}: ${wb} buffs, ${wu} unmodelled | sets ${sn}: ${sb} buffs, ${su} unmodelled`);
