//
//  Zoba
//  code.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Colours code for reading. It knows as much about CSS, Swift, Dart, Rust,
// JavaScript and design files as the examples on this site need, and never
// loses a letter: the parts put together are always the code.

export type Sort = "plain" | "comment" | "text" | "number" | "word" | "name" | "color";

export interface Part {
  readonly sort: Sort;
  readonly text: string;
  /** The colour that a part names, as CSS writes it. */
  readonly color?: string;
}

const WORDS =
  "as|bool|case|class|const|double|enum|extension|final|fn|for|func|if|impl|import|in|let|new|null|of|pub|required|return|Self|self|show|static|struct|super|this|true|false|type|use|var|void";

/** What there may be, in this order. Everything between two of them is plain. */
const ANY = new RegExp(
  [
    String.raw`(?<comment>\/\*[\s\S]*?(?:\*\/|$)|\/\/[^\n]*)`,
    String.raw`(?<swift>Color\(\.sRGB, red: (?<r>\d{1,3}) \/ 255, green: (?<g>\d{1,3}) \/ 255, blue: (?<b>\d{1,3}) \/ 255(?:, opacity: (?<a>\d{1,3}) \/ 255)?\))`,
    String.raw`(?<argb>Color\(0x(?<argbhex>[0-9A-Fa-f]{8})\))`,
    String.raw`(?<rgba>\b0x(?<rgbahex>[0-9A-Fa-f]{8})\b)`,
    String.raw`(?<hex>#(?:[0-9A-Fa-f]{8}|[0-9A-Fa-f]{6})\b)`,
    String.raw`(?<text>"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*')`,
    String.raw`(?<name>--[\w-]+|@[A-Za-z][\w-]*|\b[a-zA-Z_]\w*(?=\())`,
    String.raw`(?<number>(?<![\w-])-?\d[\d.]*(?:px)?\b)`,
    String.raw`(?<word>\b(?:${WORDS})\b)`,
  ].join("|"),
  "g",
);

const SORTS = ["comment", "text", "name", "number", "word"] as const;

/** Splits code into parts. */
export function parts(code: string): readonly Part[] {
  const all: Part[] = [];
  let end = 0;
  for (const found of code.matchAll(ANY)) {
    if (found.index > end) all.push({ sort: "plain", text: code.slice(end, found.index) });
    all.push(partOf(found[0], found.groups ?? {}));
    end = found.index + found[0].length;
  }
  if (end < code.length) all.push({ sort: "plain", text: code.slice(end) });
  return all;
}

function partOf(text: string, groups: Readonly<Record<string, string | undefined>>): Part {
  const { swift, r, g, b, a, argbhex, rgbahex, hex } = groups;
  if (swift) return { sort: "color", text, color: `rgb(${r} ${g} ${b} / ${Number(a ?? 255) / 255})` };
  if (argbhex) return { sort: "color", text, color: `#${argbhex.slice(2)}${argbhex.slice(0, 2)}` };
  if (rgbahex) return { sort: "color", text, color: `#${rgbahex}` };
  if (hex) return { sort: "color", text, color: hex };
  // A colour in quotes, as design files have them.
  const quoted = groups.text && /^["'](#(?:[0-9A-Fa-f]{8}|[0-9A-Fa-f]{6}))["']$/.exec(groups.text)?.[1];
  if (quoted) return { sort: "color", text, color: quoted };
  return { sort: SORTS.find((sort) => groups[sort] !== undefined) ?? "plain", text };
}
