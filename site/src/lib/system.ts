//
//  Zoba
//  system.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Which system somebody's computer has, and which keys Zoba has there.

/** The systems Zoba runs on, in the order the site lists them. */
export const SYSTEMS = ["mac", "windows", "linux"] as const;

export type System = (typeof SYSTEMS)[number];

/** The system a browser says it runs on, or null when Zoba isn't made for that, such as on a phone. */
export function systemOf(agent: string): System | null {
  if (/Android|iPhone|iPad|Mobile|CrOS/.test(agent)) return null;
  if (agent.includes("Macintosh")) return "mac";
  if (agent.includes("Windows NT")) return "windows";
  return /Linux|X11/.test(agent) ? "linux" : null;
}

/** Whether it has a keyboard and folders like a Mac's. Whoever doesn't say is shown the Mac's. */
export const isLikeMac = (system: System | null): boolean => system === "mac" || system === null;

/** The signs of the keys that are held, in the order a Mac prints them. */
const HELD = ["⌃", "⌥", "⇧", "⌘"] as const;

/**
 * Shortcuts that would be the same as another one on Windows and Linux, or that belong to the system there, and what they are
 * instead (crates/zoba-app/src/keys/others.rs).
 */
export const INSTEAD: Readonly<Record<string, string>> = {
  "⌃⌘M": "⌃⌥M",
  "⌃⌥⌘K": "⌃⌥⇧K",
  "⌃⌥H": "⌥⇧H",
  "⌃⌥V": "⌥⇧V",
  "⌃⌥T": "⌥⇧T",
  "⌥⌘T": "⌃⌥E",
};

const NAMED: Readonly<Record<string, string>> = { "⌫": "Backspace", "⌦": "Del", "⏎": "Enter", "⇥": "Tab" };

/** A shortcut as a system prints it. A Mac's "⇧⌘E" is "Ctrl+Shift+E" on Windows and Linux. */
export function keyOn(system: System | null, key: string): string {
  if (isLikeMac(system)) return key;
  const inOrder = (own: string) => HELD.filter((sign) => own.includes(sign)).join("") + lastOf(own);
  const own = INSTEAD[inOrder(key)] ?? key;
  const last = lastOf(own);
  const held = [/[⌃⌘]/.test(own) && "Ctrl", own.includes("⌥") && "Alt", own.includes("⇧") && "Shift"];
  return [...held.filter(Boolean), NAMED[last] ?? last].join("+");
}

/** The key that is pressed while the others are held. */
const lastOf = (key: string): string => key.replace(/^[⌃⌥⇧⌘]+/, "");
