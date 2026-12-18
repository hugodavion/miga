// The screens call Rust commands by name, with named arguments. A renamed command or
// a changed parameter list only fails at run time, in the installed app. This reads
// both sides as text and checks that every call in api.ts still matches a registered
// command and its parameters.
import { describe, expect, it } from "vitest";
import apiSource from "../api.ts?raw";

// Vite reads the Rust sources as text (no Node typings needed in this project).
const RUST = import.meta.glob("../../src-tauri/src/**/*.rs", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const API = apiSource as string;

/** Splits a parameter list on the commas outside <>, () and []. */
function splitTop(s: string): string[] {
  const out: string[] = [];
  let depth = 0, cur = "";
  for (const ch of s) {
    if ("<([".includes(ch)) depth++;
    if (">)]".includes(ch)) depth--;
    if (ch === "," && depth === 0) { out.push(cur); cur = ""; } else cur += ch;
  }
  if (cur.trim()) out.push(cur);
  return out.map((x) => x.trim()).filter(Boolean);
}

const camel = (s: string) => s.replace(/_([a-z0-9])/g, (_, c: string) => c.toUpperCase());

interface Param { name: string; optional: boolean }

/** Every `#[tauri::command]` function: its name and the arguments the page must send. */
function commands(): Map<string, Param[]> {
  const found = new Map<string, Param[]>();
  for (const src of Object.values(RUST)) {
    const re = /#\[tauri::command\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?(?:async\s+)?fn\s+(\w+)\s*(?:<[^>]*>)?\(([\s\S]*?)\)\s*(?:->|\{)/g;
    for (const m of src.matchAll(re)) {
      const params = splitTop(m[2])
        // Injected by Tauri, never sent by the page.
        .filter((p) => !/AppHandle|State<|Window|Webview/.test(p))
        .map((p) => {
          const [name, type] = [p.slice(0, p.indexOf(":")).trim(), p.slice(p.indexOf(":") + 1).trim()];
          return { name: camel(name), optional: type.startsWith("Option<") };
        });
      found.set(m[1], params);
    }
  }
  return found;
}

/** The command names listed in `generate_handler![…]`. */
function registered(): string[] {
  const src = Object.entries(RUST).find(([path]) => path.endsWith("/src/lib.rs"))?.[1] ?? "";
  const body = src.match(/generate_handler!\[([\s\S]*?)\]/)?.[1] ?? "";
  return body.split(",").map((x) => x.trim().split("::").pop()!).filter(Boolean);
}

/** Every `invoke<…>("cmd", { a, b: c })` in api.ts. */
function calls(): { cmd: string; keys: string[] }[] {
  const re = /invoke(?:<[^()]*>)?\("(\w+)"(?:,\s*\{([^}]*)\})?\)/g;
  return [...API.matchAll(re)].map((m) => ({
    cmd: m[1],
    keys: splitTop(m[2] ?? "").map((k) => k.split(":")[0].trim()),
  }));
}

describe("IPC contract between api.ts and the Rust commands", () => {
  const defined = commands();
  const calls_ = calls();

  it("finds the commands and the calls (the parsing itself works)", () => {
    expect(defined.size).toBeGreaterThan(40);
    expect(calls_.length).toBeGreaterThan(40);
    expect(defined.get("gcsim_analyze")?.map((p) => p.name)).toEqual(["potential", "ownedWeaponsOnly"]);
  });

  it("every registered command is a tauri command, and every command is registered", () => {
    const reg = registered();
    expect(reg.filter((c) => !defined.has(c))).toEqual([]);
    expect([...defined.keys()].filter((c) => !reg.includes(c))).toEqual([]);
  });

  it("every call names a registered command", () => {
    const reg = new Set(registered());
    expect(calls_.filter((c) => !reg.has(c.cmd)).map((c) => c.cmd)).toEqual([]);
  });

  it("every call sends known arguments and all the required ones", () => {
    const problems: string[] = [];
    for (const c of calls_) {
      const params = defined.get(c.cmd);
      if (!params) continue;
      const names = params.map((p) => p.name);
      for (const k of c.keys) if (!names.includes(k)) problems.push(`${c.cmd}: unknown argument "${k}"`);
      for (const p of params) if (!p.optional && !c.keys.includes(p.name)) problems.push(`${c.cmd}: missing "${p.name}"`);
    }
    expect(problems).toEqual([]);
  });
});
