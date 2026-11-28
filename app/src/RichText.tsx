import type { ReactNode } from "react";

// Renders game text safely: only whitelisted tags become elements, everything else is
// plain text (React escapes it). Unknown tags are dropped, their content kept.
const ELEMENT_TAGS = new Set(["anemo", "geo", "electro", "dendro", "hydro", "pyro", "cryo", "physical"]);
const TAG = /<(\/?)([a-zA-Z]+)[^>]*>/g;

export function RichText({ text }: { text: string }) {
  return <>{text.split("\n").map((line, i) => <p key={i}>{parse(line)}</p>)}</>;
}

function parse(line: string): ReactNode[] {
  const root: ReactNode[] = [];
  const stack: { tag: string; children: ReactNode[] }[] = [];
  const top = () => (stack.length ? stack[stack.length - 1].children : root);
  let last = 0;
  let key = 0;
  for (const m of line.matchAll(TAG)) {
    if (m.index! > last) top().push(line.slice(last, m.index));
    last = m.index! + m[0].length;
    const [, closing, tag] = m;
    if (!closing) {
      stack.push({ tag, children: [] });
    } else if (stack.length && stack[stack.length - 1].tag === tag) {
      const { children } = stack.pop()!;
      top().push(wrap(tag, children, key++));
    }
  }
  if (last < line.length) top().push(line.slice(last));
  // Unclosed tags: keep their content.
  while (stack.length) {
    const { children } = stack.pop()!;
    top().push(...children);
  }
  return root;
}

function wrap(tag: string, children: ReactNode[], key: number): ReactNode {
  if (tag === "strong") return <strong key={key}>{children}</strong>;
  if (tag === "i") return <em key={key}>{children}</em>;
  if (tag === "tooltip") return <span key={key} className="term">{children}</span>;
  if (ELEMENT_TAGS.has(tag)) return <span key={key} className={`txt-${tag}`}>{children}</span>;
  return <span key={key}>{children}</span>;
}
