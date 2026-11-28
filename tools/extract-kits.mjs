// Development tool: derives M.I.G.A. base kits (which talent row each hit uses, its
// scaling stat, attack type and element) from Genshin Optimizer's per-character
// formula files (MIT, pinned commit), and writes gamedata/kits.json.
//
// Safety: the upstream files are only PARSED (TypeScript AST), never executed.
// Anything the static analysis cannot resolve is listed as `unresolved`, never
// guessed.
//
// Usage: node tools/extract-kits.mjs <dir-with-GO-char-ts-files>

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const ts = require("../app/node_modules/typescript");
const COMMIT = "39eccbe92791c5ca4f43d52dbfc91c93378f6bd0";
const TALENTS = new Set(["auto", "skill", "burst", "passive1", "passive2", "passive3", "passive",
  "constellation1", "constellation2", "constellation3", "constellation4", "constellation5", "constellation6"]);

const [dir] = process.argv.slice(2);

/** Static model of the `dm` object: path → {talent, index} | nested object | array. */
function readDm(sf) {
  const counters = {};
  let dmNode = null;
  const visit = (n) => {
    if (ts.isVariableDeclaration(n) && ts.isIdentifier(n.name)) {
      if (n.initializer && ts.isNumericLiteral(n.initializer)) counters[n.name.text] = Number(n.initializer.text);
      if (n.initializer && ts.isPrefixUnaryExpression(n.initializer) && n.initializer.operator === ts.SyntaxKind.MinusToken
        && ts.isNumericLiteral(n.initializer.operand)) counters[n.name.text] = -Number(n.initializer.operand.text);
      if (n.name.text === "dm" && n.initializer) {
        let init = n.initializer;
        while (ts.isAsExpression(init) || ts.isSatisfiesExpression?.(init) || ts.isParenthesizedExpression(init)) init = init.expression;
        if (ts.isObjectLiteralExpression(init)) dmNode = init;
      }
    }
    ts.forEachChild(n, visit);
  };
  visit(sf);
  if (!dmNode) return null;

  const problems = [];
  // Evaluates an index expression, applying ++/-- side effects in source order.
  const index = (e) => {
    if (ts.isNumericLiteral(e)) return Number(e.text);
    if (ts.isPostfixUnaryExpression(e) && ts.isIdentifier(e.operand)) {
      const v = counters[e.operand.text];
      counters[e.operand.text] = v + (e.operator === ts.SyntaxKind.PlusPlusToken ? 1 : -1);
      return v;
    }
    if (ts.isPrefixUnaryExpression(e) && ts.isIdentifier(e.operand)) {
      counters[e.operand.text] += e.operator === ts.SyntaxKind.PlusPlusToken ? 1 : -1;
      return counters[e.operand.text];
    }
    if (ts.isIdentifier(e) && e.text in counters) return counters[e.text];
    if (ts.isParenthesizedExpression(e)) return index(e.expression);
    if (ts.isBinaryExpression(e) && ts.isIdentifier(e.left) && e.left.text in counters && ts.isNumericLiteral(e.right)) {
      const k = e.operatorToken.kind;
      if (k === ts.SyntaxKind.PlusEqualsToken) return (counters[e.left.text] += Number(e.right.text));
      if (k === ts.SyntaxKind.MinusEqualsToken) return (counters[e.left.text] -= Number(e.right.text));
    }
    return null;
  };
  const value = (e) => {
    while (ts.isAsExpression(e) || ts.isParenthesizedExpression(e)) e = e.expression;
    // skillParam_gen.<talent>[i]  or  skillParam_gen.<talent>[i][j] (scalar)
    if (ts.isElementAccessExpression(e)) {
      const inner = e.expression;
      if (ts.isElementAccessExpression(inner)) {
        value(inner); // apply side effects of the row index
        return { scalar: true };
      }
      if (ts.isPropertyAccessExpression(inner) && ts.isIdentifier(inner.expression)
        && inner.expression.text === "skillParam_gen" && TALENTS.has(inner.name.text)) {
        const i = index(e.argumentExpression);
        if (i === null) { problems.push(`index ${e.argumentExpression.getText(sf)}`); return { unknown: true }; }
        return { talent: inner.name.text, index: i };
      }
      return { unknown: true };
    }
    if (ts.isObjectLiteralExpression(e)) {
      const o = {};
      for (const p of e.properties) {
        if (ts.isPropertyAssignment(p)) o[p.name.getText(sf).replace(/['"]/g, "")] = value(p.initializer);
      }
      return { obj: o };
    }
    if (ts.isArrayLiteralExpression(e)) return { arr: e.elements.map(value) };
    if (ts.isCommaListExpression?.(e) || ts.isBinaryExpression(e) && e.operatorToken.kind === ts.SyntaxKind.CommaToken) {
      value(e.left); return value(e.right);
    }
    // Counter side effects hidden in other expressions (e.g. `a++` alone) are applied.
    ts.forEachChild(e, (c) => { if (ts.isPostfixUnaryExpression(c) || ts.isPrefixUnaryExpression(c)) index(c); });
    return { unknown: true };
  };
  return { dm: value(dmNode), problems };
}

/** Resolves `dm.a.b`, `dm.a.b[2]` against the dm model. */
function resolveDm(dm, e, sf, env = {}) {
  const chain = [];
  let cur = e;
  while (true) {
    if (ts.isPropertyAccessExpression(cur)) { chain.unshift(cur.name.text); cur = cur.expression; }
    else if (ts.isElementAccessExpression(cur) && ts.isNumericLiteral(cur.argumentExpression)) {
      chain.unshift(Number(cur.argumentExpression.text)); cur = cur.expression;
    } else break;
  }
  if (ts.isIdentifier(cur) && cur.text in env) {
    let node = env[cur.text];
    for (const k of chain) node = node?.obj?.[k] ?? node?.arr?.[k];
    return node ?? null;
  }
  if (!ts.isIdentifier(cur) || cur.text !== "dm") return null;
  let node = dm;
  for (const k of chain) node = node?.obj?.[k] ?? node?.arr?.[k];
  return node ?? null;
}

const str = (e, env = {}) => {
  if (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) return e.text;
  if (ts.isIdentifier(e) && typeof env.__vars?.[e.text] === "string") return env.__vars[e.text];
  if (ts.isTemplateExpression(e)) {
    let s = e.head.text;
    for (const span of e.templateSpans) {
      const v = ts.isIdentifier(span.expression) && span.expression.text in env.__vars ? env.__vars[span.expression.text] : null;
      if (v === null || v === undefined) return null;
      s += String(v) + span.literal.text;
    }
    return s;
  }
  return null;
};

function optionsOf(arg, sf) {
  const o = { ele: null, conditional: false, extraMultiplier: false };
  if (arg && ts.isObjectLiteralExpression(arg)) {
    for (const p of arg.properties) {
      const name = p.name?.getText(sf);
      if (name === "ele" && ts.isPropertyAssignment(p) && ts.isStringLiteral(p.initializer)) o.ele = p.initializer.text;
      if (name === "cond") o.conditional = true;
      if (name === "baseMulti") o.extraMultiplier = true;
    }
  }
  return o;
}

function extract(file) {
  const src = fs.readFileSync(file, "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.ES2022, true, ts.ScriptKind.TS);
  const model = readDm(sf);
  if (!model) return { error: "no dm object", hits: [], unresolved: [] };
  const { dm } = model;
  const hits = [];
  const unresolved = model.problems.map((p) => ({ name: "dm", reason: p }));

  // Local helpers that forward to dmg(): name → { params, call }
  const helpers = {};
  const collectHelpers = (n) => {
    const fn = ts.isFunctionDeclaration(n) ? n
      : ts.isVariableDeclaration(n) && n.initializer && ts.isArrowFunction(n.initializer) ? n.initializer : null;
    const name = ts.isFunctionDeclaration(n) ? n.name?.text : ts.isVariableDeclaration(n) ? n.name.getText(sf) : null;
    if (fn && name && name !== "dmg") {
      let call = null;
      const find = (c) => { if (!call && ts.isCallExpression(c) && ts.isIdentifier(c.expression) && ["dmg", "splitScaleDmg", "customDmg"].includes(c.expression.text)) call = c; else ts.forEachChild(c, find); };
      find(fn.body);
      if (call) helpers[name] = { params: fn.parameters.map((p) => p.name.getText(sf)), call };
    }
    ts.forEachChild(n, collectHelpers);
  };
  collectHelpers(sf);

  const record = (call, env) => {
    const fname = call.expression.text;
    const a = call.arguments;
    const name = str(a[0], env);
    if (name === null) { unresolved.push({ name: a[0].getText(sf), reason: "dynamic name" }); return; }
    const statOf = (e) => (ts.isStringLiteral(e) ? e.text : ts.isIdentifier(e) && typeof env.__vars[e.text] === "string" ? env.__vars[e.text] : null);
    const moveOf = (e) => statOf(e);
    if (fname === "dmg") {
      const stat = statOf(a[2]);
      const table = resolveDm(dm, a[3], sf, env);
      const move = moveOf(a[4]);
      if (!stat || !move || !table || table.talent === undefined) { unresolved.push({ name, reason: "unresolved table/stat/move" }); return; }
      hits.push({ id: name, parts: [{ stat, talent: table.talent, index: table.index }], move, ...optionsOf(a[5], sf) });
    } else {
      const stats = ts.isArrayLiteralExpression(a[2]) ? a[2].elements.map(statOf) : [];
      const tables = ts.isArrayLiteralExpression(a[3]) ? a[3].elements.map((x) => resolveDm(dm, x, sf, env)) : [];
      const move = moveOf(a[4]);
      if (!stats.length || stats.some((s) => !s) || tables.length !== stats.length || tables.some((t) => !t || t.talent === undefined) || !move) {
        unresolved.push({ name, reason: "unresolved split scaling" }); return;
      }
      hits.push({ id: name, parts: stats.map((s, i) => ({ stat: s, talent: tables[i].talent, index: tables[i].index })), move, ...optionsOf(a[5], sf) });
    }
  };

  // customDmg whose base is prod(percent(talentSubscript(TALENT, table)), final.<stat>, ...extra)
  const recordCustom = (call, env) => {
    const a = call.arguments;
    const name = str(a[0], env);
    const fail = (reason) => unresolved.push({ name: name ?? a[0]?.getText(sf), reason });
    if (name === null) return fail("dynamic name");
    const ele = ts.isStringLiteral(a[1]) ? a[1].text : null;
    const move = ts.isStringLiteral(a[2]) ? a[2].text : typeof env.__vars[a[2]?.getText(sf)] === "string" ? env.__vars[a[2].getText(sf)] : null;
    const base = a[3];
    if (!ele || !move || !base || !ts.isCallExpression(base) || base.expression.getText(sf) !== "prod") return fail("custom formula");
    let table = null, stat = null, extra = 0;
    for (const f of base.arguments) {
      const t = f.getText(sf);
      const m = /^final.(atk|hp|def|eleMas)$/.exec(t);
      if (m && !stat) { stat = m[1]; continue; }
      if (ts.isCallExpression(f) && f.expression.getText(sf) === "percent" && ts.isCallExpression(f.arguments[0])
        && f.arguments[0].expression.getText(sf) === "talentSubscript" && !table) {
        table = resolveDm(dm, f.arguments[0].arguments[1], sf, env); continue;
      }
      if (ts.isSpreadElement(f) || t === "undefined") { extra++; continue; }
      extra++;
    }
    if (!stat || !table || table.talent === undefined) return fail("custom formula");
    hits.push({ id: name, parts: [{ stat, talent: table.talent, index: table.index }], move, ele, conditional: false, extraMultiplier: extra > 0 });
  };

  // Walks calls, expanding .map/.flatMap over dm arrays and Object.entries(dm.x).
  const walk = (n, env) => {
    if (ts.isCallExpression(n)) {
      const callee = n.expression;
      if (ts.isIdentifier(callee) && ["dmg", "splitScaleDmg"].includes(callee.text)) { record(n, env); return; }
      if (ts.isIdentifier(callee) && callee.text === "customDmg") { recordCustom(n, env); return; }
      if (ts.isIdentifier(callee) && helpers[callee.text]) {
        const h = helpers[callee.text];
        const vars = { ...env.__vars };
        const tableEnv = { ...env };
        h.params.forEach((p, i) => {
          const arg = n.arguments[i];
          if (!arg) return;
          const s = str(arg, env);
          if (s !== null) vars[p] = s;
          const t = resolveDm(dm, arg, sf, env);
          if (t) tableEnv[p] = t;
        });
        const henv = { ...tableEnv, __vars: vars };
        if (h.call.expression.text === "customDmg") recordCustom(h.call, henv); else record(h.call, henv);
        return;
      }
      // dm.x.map((arr, i) => ...) / flatMap
      if (ts.isPropertyAccessExpression(callee) && ["map", "flatMap"].includes(callee.name.text)) {
        const target = callee.expression;
        const fn = n.arguments[0];
        const arr = resolveDm(dm, target, sf, env);
        if (arr?.arr && fn && (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn))) {
          const [pv, pi] = fn.parameters.map((p) => p.name.getText(sf));
          arr.arr.forEach((item, i) => walk(fn.body, { ...env, [pv]: item, __vars: { ...env.__vars, ...(pi ? { [pi]: i } : {}) } }));
          return;
        }
        // Object.entries(dm.x).map(([k, v]) => ...)
        if (ts.isCallExpression(target) && target.expression.getText(sf) === "Object.entries" && fn && (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn))) {
          const obj = resolveDm(dm, target.arguments[0], sf, env);
          const p = fn.parameters[0]?.name;
          if (obj?.obj && p && ts.isArrayBindingPattern(p)) {
            const [kn, vn] = p.elements.map((e) => e.getText(sf));
            for (const [k, v] of Object.entries(obj.obj)) walk(fn.body, { ...env, [vn]: v, __vars: { ...env.__vars, [kn]: k } });
            return;
          }
        }
      }
    }
    // Do not descend into helper bodies: they are expanded at call sites.
    if ((ts.isFunctionDeclaration(n) && helpers[n.name?.text])
      || (ts.isVariableDeclaration(n) && helpers[n.name.getText(sf)])) return;
    ts.forEachChild(n, (c) => walk(c, env));
  };
  walk(sf, { __vars: {} });

  const boosts = {};
  for (const m of src.matchAll(/ownBuff\.char\.(auto|skill|burst)\.add\(\s*cmpGE\(\s*constellation,\s*(\d),\s*3\s*\)\s*\)/g)) boosts[m[2]] = m[1];
  return { hits, unresolved, constellationTalentBoosts: boosts };
}

const out = {
  note: "Base kits: which talent row each hit uses, scaling stat, attack type, element. Statically derived from Genshin Optimizer formula files (MIT), never executed. Conditional buffs and custom formulas are not included yet (listed in `unresolved`).",
  source: { name: "Genshin Optimizer libs/gi/formula/src/data/char", commit: COMMIT, license: "MIT" },
  characters: {},
};
let total = 0, unres = 0, errors = 0;
for (const f of fs.readdirSync(dir).filter((x) => x.endsWith(".ts")).sort()) {
  const key = path.basename(f, ".ts");
  const r = extract(path.join(dir, f));
  if (r.error) errors++;
  total += r.hits.length;
  unres += r.unresolved.length;
  for (const h of r.hits) if (/lunar|stellar|moonsign/i.test(h.id)) h.unverifiedMechanic = true;
  out.characters[key] = { hits: r.hits, unresolved: r.unresolved, constellationTalentBoosts: r.constellationTalentBoosts ?? {}, ...(r.error ? { error: r.error } : {}) };
}
fs.writeFileSync("gamedata/kits.json", JSON.stringify(out, null, 1) + "\n");
console.log(`characters ${Object.keys(out.characters).length}, hits ${total}, unresolved ${unres}, files with errors ${errors}`);
