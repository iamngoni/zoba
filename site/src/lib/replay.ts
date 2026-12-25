//
//  Zoba
//  replay.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// A real design with its real history, step by step: "shiri.zob", a bird book
// that Claude and Codex drew in Zoba on 25 December 2026. src/data/shiri.json
// has what Zoba's `history`, `read` and `export` say about each version. The
// screens are the HTML that Zoba writes, with class names of
// src/styles/shiri.css, so nothing here is a picture of the app. Two parts lie
// a little lower on the page than in the file, "Status bar" by 38 and "Tab bar"
// by 42, because their names would touch what is above them here.
import data from "../data/shiri.json";

/** Anything a design file can say about a layer. */
export type Value = string | number | boolean | null | readonly Value[] | { readonly [key: string]: Value };
export type Keys = { readonly [key: string]: Value };

/** A layer of a piece, and where it is in it. */
export interface Layer {
  readonly id: string;
  readonly depth: number;
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
  /** The component a use shows. */
  readonly shows?: string;
  /** What the file says about it. */
  readonly keys: Keys;
}

/** Something that lies directly on the page, as it was for one or more steps. */
export interface Piece {
  readonly id: string;
  readonly name: string;
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
  readonly html: string;
  /** Itself first, then all that is in it. */
  readonly layers: readonly Layer[];
}

export type Author = "Claude" | "Codex" | "You";

/** One change of the design, and what was on the page after it. */
export interface Step {
  readonly n: number;
  readonly at: string;
  readonly who: Author;
  readonly what: string;
  readonly pieces: readonly number[];
  /** The layers it made or changed. */
  readonly touched: readonly string[];
}

export interface Box {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

/** A layer and the box it has on the page. */
export interface Found {
  readonly piece: Piece;
  readonly layer: Layer;
  readonly box: Box;
}

const { steps, pieces } = data as unknown as { readonly steps: readonly Step[]; readonly pieces: readonly Piece[] };

/** All steps. Step 1 is the first of them. */
export const STEPS = steps;
export const LAST = steps.length;

/** The step with a number. A number outside of the history gives the nearest one. */
export function step(n: number): Step {
  const at = Math.min(LAST, Math.max(1, Math.round(n)));
  return steps[at - 1] as Step;
}

/** What a step did, to go after a name: "added the button and the tabs". */
export function sentence({ what }: Step): string {
  return what.charAt(0).toLowerCase() + what.slice(1);
}

/** What was on the page after a step. */
export function shown(n: number): readonly Piece[] {
  return step(n).pieces.map((at) => pieces[at] as Piece);
}

/** What people call a layer. */
export function nameOf(layer: Layer): string {
  const { name, type, text, icon } = layer.keys;
  if (typeof name === "string") return name;
  if (layer.shows) return layer.shows;
  if (typeof text === "string") return text;
  if (typeof icon === "string") return icon;
  return typeof type === "string" ? type : "Layer";
}

/** Finds a layer on the page as it was after a step. */
export function find(n: number, id: string): Found | null {
  for (const piece of shown(n)) {
    const layer = piece.layers.find((own) => own.id === id);
    if (layer) return { piece, layer, box: boxOf(piece, layer) };
  }
  return null;
}

function boxOf(piece: Piece, layer: Layer): Box {
  return { x: piece.x + layer.x, y: piece.y + layer.y, w: layer.w, h: layer.h };
}

/** The innermost layer under a point of the page: the one that lies on top. */
export function under(n: number, x: number, y: number): Found | null {
  for (const piece of shown(n).toReversed()) {
    for (const layer of piece.layers.toReversed()) {
      const box = boxOf(piece, layer);
      if (x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h) return { piece, layer, box };
    }
  }
  return null;
}

/** Where a step was at work: on one of the screens or components, or nowhere on the page. */
export function place(n: number): Piece | null {
  const { touched } = step(n);
  for (const piece of shown(n)) if (piece.layers.some((layer) => touched.includes(layer.id))) return piece;
  return n >= ASKED && n <= ANSWERED ? (shown(n).find((piece) => piece.id === REMARK.on) ?? null) : null;
}

/** The part of the page a phone shows for a step: the place it was at, or that of the step before. */
export function focus(n: number): Piece | null {
  for (let at = step(n).n; at >= 1; at -= 1) {
    const own = place(at);
    if (own) return shown(n).find((piece) => piece.id === own.id) ?? own;
  }
  return null;
}

/** What a phone can go to: the screens, and the row that has the other components around it. */
export function places(n: number): readonly Piece[] {
  return shown(n).filter((piece) => piece.h > 400 || piece.name === "Bird row");
}

/** An agent that is at work in the file. */
export interface Worker {
  readonly name: Exclude<Author, "You">;
  readonly what: string;
  /** The piece it is at. */
  readonly at: string | null;
  /** Whether it did something just now. */
  readonly isBusy: boolean;
}

/** How many steps an agent may rest before it counts as waiting. */
const RESTS = 3;

/** Who is at work after a step. Somebody who has begun stays on the list. */
export function workers(n: number): readonly Worker[] {
  return (["Claude", "Codex"] as const).flatMap((name) => {
    const own = steps.filter((one) => one.who === name && one.n <= n);
    const last = own.at(-1);
    if (!last) return [];
    const at = own.map((one) => place(one.n)).findLast((piece) => piece !== null) ?? null;
    const what = at ? `Drawing ${at.name} in this file` : "At work in this file";
    return [{ name, what, at: at?.id ?? null, isBusy: n - last.n < RESTS }];
  });
}

/** The comment that was left on the poster, and its answer. Places are on the page. */
export const REMARK = {
  on: "nqdvyplr",
  x: 964 + 330,
  y: 520,
  words: "Can the bird fly off the paper?",
  answer: "Done. It is a third bigger, and its tail leaves the paper on the right.",
} as const;
/** The step that left the comment, and the one that answered it. */
export const ASKED = 24;
export const ANSWERED = 27;

/** Who took the photos, which their licences ask to be said. */
export const CREDITS = [
  {
    title: "Lilac-breasted roller in Moremi",
    by: "Jantdm",
    licence: "CC BY-SA 4.0",
    terms: "https://creativecommons.org/licenses/by-sa/4.0",
    page: "https://commons.wikimedia.org/wiki/File:Lilac-breasted_roller_in_Moremi.jpg",
  },
  {
    title: "Merops nubicoides, crop",
    by: "Uncovery",
    licence: "CC BY-SA 3.0",
    terms: "https://creativecommons.org/licenses/by-sa/3.0",
    page: "https://commons.wikimedia.org/wiki/File:Merops_nubicoides,_crop.jpg",
  },
  {
    title: "African Fish Eagle",
    by: "Trevor Harris",
    licence: "CC BY-SA 2.0",
    terms: "https://creativecommons.org/licenses/by-sa/2.0",
    page: "https://commons.wikimedia.org/wiki/File:African_Fish_Eagle_-_geograph.org.uk_-_8145075.jpg",
  },
  {
    title: "The Malachite Kingfisher",
    by: "Gofei6629",
    licence: "CC BY-SA 4.0",
    terms: "https://creativecommons.org/licenses/by-sa/4.0",
    page: "https://commons.wikimedia.org/wiki/File:The_Malachite_Kingfisher.jpg",
  },
  {
    title: "Hoopoe2",
    by: "DickDaniels",
    licence: "CC BY-SA 3.0",
    terms: "https://creativecommons.org/licenses/by-sa/3.0",
    page: "https://commons.wikimedia.org/wiki/File:Hoopoe2.jpg",
  },
] as const;
