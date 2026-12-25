//
//  Zoba
//  letters.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The letters of the headline and of the name, drawn the way the Z of the icon
// is: strokes of a pen with round ends, no font. The baseline is at 0, y goes
// down, and small letters are 90 high.

/** One letter: how wide it is, how it sits beside others, and its strokes. */
interface Glyph {
  readonly w: number;
  /** Added to the gap before it, and to the gap after it. */
  readonly l: number;
  readonly r: number;
  readonly d: readonly string[];
}

const BOWL = "M90 -45 A45 45 0 1 0 90 -44.9";
const ARCH = "M0 -46 C0 -74 17 -90 42 -90 S82 -74 82 -48 V0";

const GLYPHS: Readonly<Record<string, Glyph>> = {
  D: { w: 106, l: 0, r: 0, d: ["M0 -132 V0", "M0 -132 H34 C80 -132 106 -106 106 -66 S80 0 34 0 H0"] },
  Y: { w: 104, l: -4, r: -16, d: ["M0 -132 L52 -60 L104 -132", "M52 -60 V0"] },
  Z: { w: 100, l: 0, r: 0, d: ["M0 -132 H98 C86 -52 12 -80 0 0 H98"] },
  a: { w: 90, l: -6, r: 0, d: [BOWL, "M90 -90 V0"] },
  b: { w: 90, l: 0, r: -6, d: ["M0 -138 V0", "M0 -45 A45 45 0 1 1 0 -44.9"] },
  e: { w: 88, l: -6, r: -10, d: ["M4 -47 H88 C88 -73 70 -90 45 -90 C19 -90 0 -71 0 -45 S19 0 46 0 C61 0 73 -6 81 -16"] },
  g: { w: 90, l: -6, r: 0, d: [BOWL, "M90 -90 V2 C90 33 72 48 44 48 C28 48 15 43 6 33"] },
  h: { w: 82, l: 0, r: 0, d: ["M0 -138 V0", ARCH] },
  i: { w: 0, l: 0, r: 0, d: ["M0 -90 V0", "M0 -130 V-129.9"] },
  n: { w: 82, l: 0, r: 0, d: ["M0 -90 V0", ARCH] },
  o: { w: 90, l: -6, r: -6, d: ["M45 -90 A45 45 0 1 0 45.1 -90"] },
  r: { w: 46, l: 0, r: -12, d: ["M0 -90 V0", "M0 -44 C0 -74 16 -91 46 -90"] },
  s: {
    w: 68,
    l: -8,
    r: -6,
    d: [
      "M65 -73 C59 -85 48 -90 35 -90 C16 -90 4 -81 4 -67 C4 -52 17 -48 36 -45 C56 -41 69 -37 69 -23 C69 -8 55 0 36 0 C20 0 7 -6 0 -18",
    ],
  },
  t: { w: 52, l: -10, r: -8, d: ["M20 -124 V-28 C20 -9 31 0 52 0", "M-4 -90 H50"] },
  u: { w: 82, l: 0, r: 0, d: ["M0 -90 V-44 C0 -16 15 0 40 0 S82 -16 82 -44", "M82 -90 V0"] },
  w: { w: 120, l: -3, r: -4, d: ["M0 -90 L30 0 L60 -84 L90 0 L120 -90"] },
  y: { w: 82, l: -2, r: 0, d: ["M0 -90 V-44 C0 -16 15 0 40 0 S82 -16 82 -44", "M82 -90 V2 C82 32 65 48 38 48 C23 48 11 43 3 33"] },
};

/** Between the middle of two strokes that stand beside each other. */
const GAP = 41;
/** Between two words. */
const SPACE = 74;

/** One stroke, and how far right its letter starts. */
export interface Stroke {
  readonly x: number;
  readonly d: string;
}

/** Words as strokes, and how wide they are. */
export interface Drawn {
  readonly strokes: readonly Stroke[];
  readonly width: number;
}

/** Draws words. A letter that nobody has drawn yet is an error. */
export function draw(words: string): Drawn {
  const strokes: Stroke[] = [];
  let x = 0;
  let before: Glyph | null = null;
  for (const letter of words) {
    if (letter === " ") {
      x += SPACE;
      before = null;
      continue;
    }
    const glyph = GLYPHS[letter];
    if (!glyph) throw new Error(`No stroke is drawn for “${letter}”`);
    if (before) x += GAP + before.r + glyph.l;
    for (const d of glyph.d) strokes.push({ x, d });
    x += glyph.w;
    before = glyph;
  }
  return { strokes, width: x };
}
