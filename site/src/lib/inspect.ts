//
//  Zoba
//  inspect.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What Zoba's right panel says about a layer, in the app's own words and order
// (crates/zoba-panel/src/inspect). Only what the design file says is shown.
import type { Keys, Layer, Value } from "./replay";
import { VARIABLES } from "./variables";

/** One line of a section. */
export interface Cell {
  readonly label?: string;
  readonly value: string;
  /** A colour to show before it: any CSS colour, such as `var(--accent)`. */
  readonly swatch?: string;
  /** Whether it has a row to itself. */
  readonly isWide?: boolean;
}

export interface Section {
  readonly title: string;
  readonly cells: readonly Cell[];
}

const WEIGHTS: Readonly<Record<number, string>> = {
  400: "Regular",
  500: "Medium",
  600: "Semibold",
  700: "Bold",
  800: "Extra bold",
};

const KINDS: Readonly<Record<string, string>> = { free: "Free", row: "Row", column: "Column", grid: "Grid" };

const ALIGNS: Readonly<Record<string, string>> = {
  start: "At the start",
  center: "Centre",
  end: "At the end",
  between: "Spread out",
};

/** Everything the panel says about a layer. */
export function inspect(layer: Layer): readonly Section[] {
  const all = [given(layer.keys), size(layer), text(layer.keys), layout(layer.keys), fill(layer.keys), border(layer.keys)];
  return all.filter((section): section is Section => section !== null && section.cells.length > 0);
}

/** What a use of a component changes. */
function given(keys: Keys): Section | null {
  const set = keys.set;
  if (!isObject(set)) return null;
  const order = ["name", "label", "note", "time"];
  const cells = Object.entries(set)
    .filter((own): own is [string, string] => typeof own[1] === "string")
    .toSorted(([a], [b]) => order.indexOf(a) - order.indexOf(b))
    .map(([name, value]) => ({
      label: capital(name),
      isWide: true,
      ...(value.startsWith("$") ? { value: value.slice(1), swatch: `var(--${value.slice(1)})` } : { value }),
    }));
  return { title: "This use", cells };
}

function size({ x, y, w, h, keys, depth }: Layer): Section {
  const own = (key: string, now: number): string => {
    if (keys[key] === "fill") return `Fill ${number(now)}`;
    return typeof keys[key] === "number" ? number(now) : `Hug ${number(now)}`;
  };
  const cells: Cell[] = [
    { label: "X", value: depth === 0 ? number(asNumber(keys.x)) : number(x) },
    { label: "Y", value: depth === 0 ? number(asNumber(keys.y)) : number(y) },
    { label: "W", value: own("w", w) },
    { label: "H", value: own("h", h) },
  ];
  if (typeof keys.rotate === "number") cells.push({ label: "R", value: `${number(keys.rotate)}°` });
  const { radius } = keys;
  if (radius !== undefined) cells.push({ label: "Corner", value: worth(Array.isArray(radius) ? radius.at(-1) : radius) });
  return { title: "Size and place", cells };
}

function text(keys: Keys): Section | null {
  if (keys.type !== "text") return null;
  const cells: Cell[] = [{ value: worth(keys.font), isWide: true }];
  const weight = Number(worth(keys.weight ?? 400));
  cells.push({ value: WEIGHTS[weight] ?? String(weight) }, { label: "Size", value: number(asNumber(keys.size)) });
  if (typeof keys.lineHeight === "number") cells.push({ label: "Line", value: String(keys.lineHeight) });
  if (typeof keys.tracking === "number") cells.push({ label: "Letters", value: String(keys.tracking) });
  return { title: "Text", cells };
}

function layout(keys: Keys): Section | null {
  if (typeof keys.layout !== "string") return null;
  const cells: Cell[] = [{ value: KINDS[keys.layout] ?? keys.layout }];
  if (typeof keys.gap === "number") cells.push({ label: "Gap", value: number(keys.gap) });
  const padding = Array.isArray(keys.padding) ? keys.padding.join(", ") : keys.padding;
  if (padding !== undefined) cells.push({ label: "Padding", value: String(padding) });
  if (typeof keys.align === "string") cells.push({ label: "Align", value: ALIGNS[keys.align] ?? keys.align });
  return { title: "Layout", cells };
}

function fill(keys: Keys): Section | null {
  const own = keys.fill;
  if (typeof own === "string") return { title: "Fill", cells: [color(own)] };
  if (isObject(own) && typeof own.asset === "string") {
    return { title: "Fill", cells: [{ label: "Picture", value: own.asset.replace(/-[0-9a-f]{6}$/, ""), isWide: true }] };
  }
  return null;
}

function border(keys: Keys): Section | null {
  const own = keys.stroke;
  return isObject(own) && typeof own.paint === "string" ? { title: "Border", cells: [color(own.paint)] } : null;
}

function color(own: string): Cell {
  if (!own.startsWith("$")) return { value: own, swatch: own, isWide: true };
  return { value: own.slice(1), swatch: `var(--${own.slice(1)})`, isWide: true };
}

/** A value, or what the variable stands for that it follows. */
function worth(own: Value | undefined): string {
  if (typeof own === "number") return number(own);
  if (typeof own !== "string") return "";
  if (!own.startsWith("$")) return own;
  return VARIABLES.find((one) => one.name === own.slice(1))?.light ?? own.slice(1);
}

function isObject(own: Value | undefined): own is Keys {
  return typeof own === "object" && own !== null && !Array.isArray(own);
}

function asNumber(own: Value | undefined): number {
  return typeof own === "number" ? own : 0;
}

/** A number the way the app writes it, with at most one place after the point. */
function number(own: number): string {
  return String(Math.round(own * 10) / 10);
}

function capital(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1);
}
