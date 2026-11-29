// Shared static reader for Genshin Optimizer formula files: the `dm` table of a
// character file (path → talent row). Parsing only, never execution.
const TALENTS = new Set(["auto", "skill", "burst", "passive1", "passive2", "passive3", "passive",
  "constellation1", "constellation2", "constellation3", "constellation4", "constellation5", "constellation6"]);

/** Static model of the `dm` object: path → {talent, index} | nested object | array. */
export function readDm(ts, sf) {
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
  // Upstream annotates multi-instance hits with a trailing comment such as
  // "// 3x2" or "// x3" (the hit lands that many times). Kept as `multi`.
  const withMulti = (v, node) => {
    if (!v || v.talent === undefined || v.scalar) return v;
    const after = sf.text.slice(node.end, node.end + 80);
    const m = /^\s*,?\s*\/\/[^\n]*?(?:^|[^\w])\d*x(\d+)\b/.exec(after);
    return m ? { ...v, multi: Number(m[1]) } : v;
  };
  const value = (e) => {
    while (ts.isAsExpression(e) || ts.isParenthesizedExpression(e)) e = e.expression;
    // -skillParam_gen.x[i][0]: negated constant
    if (ts.isPrefixUnaryExpression(e) && e.operator === ts.SyntaxKind.MinusToken && ts.isElementAccessExpression(e.operand)) {
      const v = value(e.operand);
      return v && v.talent !== undefined ? { ...v, neg: true } : { unknown: true };
    }
    if (ts.isNumericLiteral(e)) return { num: Number(e.text) };
    // skillParam_gen.<talent>[i]  or  skillParam_gen.<talent>[i][j] (scalar)
    if (ts.isElementAccessExpression(e)) {
      const inner = e.expression;
      if (ts.isElementAccessExpression(inner)) {
        const row = value(inner); // also applies side effects of the row index
        return row && row.talent !== undefined ? { scalar: true, talent: row.talent, index: row.index } : { scalar: true };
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
        if (ts.isPropertyAssignment(p)) o[p.name.getText(sf).replace(/['"]/g, "")] = withMulti(value(p.initializer), p);
      }
      return { obj: o };
    }
    if (ts.isArrayLiteralExpression(e)) return { arr: e.elements.map((el) => withMulti(value(el), el)) };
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
export function resolveDm(ts, dm, e, sf, env = {}) {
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

