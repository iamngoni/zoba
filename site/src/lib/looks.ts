//
//  Zoba
//  looks.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Zoba's 30 looks, worn by the bird book. For each of them Zoba dressed the
// design with `useStyle(name, { replace: true })`. src/data/looks has what it
// says about the look, the variables it set, and the files it exports.
import titles from "../data/looks.json";

/** One of the looks, as the list needs it. */
export interface LookTitle {
  readonly name: string;
  readonly title: string;
}

/** Variables by name, without the dashes: `ground`, `font-display`. */
export type Variables = Readonly<Record<string, string>>;

export interface Look extends LookTitle {
  /** What it is for, and how it looks. */
  readonly what: string;
  /** A few words, such as "calm, exact". */
  readonly feels: string;
  readonly idea: string;
  /** What it keeps away from. */
  readonly not: string;
  /** The typefaces it shows, each with a weight. */
  readonly fonts: readonly (readonly [family: string, weight: number])[];
  readonly light: Variables;
  /** Only those that are something else in the dark. */
  readonly dark: Variables;
  readonly code: Readonly<Record<Language, string>>;
}

/** What Zoba writes variables as. */
export const LANGUAGES = [
  { id: "css", title: "CSS" },
  { id: "tailwind", title: "Tailwind" },
  { id: "swift", title: "Swift" },
  { id: "dart", title: "Dart" },
  { id: "rust", title: "Rust" },
] as const;
export type Language = (typeof LANGUAGES)[number]["id"];

export const LOOKS: readonly LookTitle[] = titles;
/** The look the bird book was drawn in. */
export const USUAL = "current";

const files = import.meta.glob<Look>("../data/looks/*.json", { import: "default" });

/** The name of a look, or the usual one for anything else an address may say. */
export function lookNamed(name: unknown): string {
  return LOOKS.find((look) => look.name === name)?.name ?? USUAL;
}

/** Everything about one look. Each is a file of its own, which is loaded once. */
export async function loadLook(name: string): Promise<Look> {
  const load = files[`../data/looks/${lookNamed(name)}.json`];
  if (!load) throw new Error(`There is no file for the look ${name}`);
  return load();
}

/** How long to wait for a look's letters before it is shown without them. */
const PATIENCE = 1_200;

/** Waits until a look's typefaces are there, so that its words don't change twice. */
export async function lettersOf(look: Look): Promise<void> {
  const fonts = typeof document === "undefined" ? undefined : document.fonts;
  if (!fonts?.load) return;
  const all = look.fonts.map(([family, weight]) => fonts.load(`${weight} 16px "${family}"`));
  await Promise.race([Promise.allSettled(all), new Promise((done) => setTimeout(done, PATIENCE))]);
}

/** A look's variables as rules for one place on the page, in light, in dark and by the visitor's own setting. */
export function rulesOf(look: Look, place: string): string {
  const lines = (variables: Variables) =>
    Object.entries(variables)
      .map(([name, value]) => `--${name}:${value}`)
      .join(";");
  const dark = lines(look.dark);
  return [
    `${place}{${lines(look.light)}}`,
    `${place}[data-mode="dark"]{${dark}}`,
    `@media (prefers-color-scheme:dark){${place}[data-mode="auto"]{${dark}}}`,
  ].join("\n");
}
