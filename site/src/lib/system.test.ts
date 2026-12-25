//
//  Zoba
//  system.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import groups from "../data/keys.json";
import { INSTEAD, SYSTEMS, isLikeMac, keyOn, systemOf } from "./system";

const [others] = Object.values(
  import.meta.glob<string>("../../../crates/zoba-app/src/keys/others.rs", { query: "?raw", import: "default", eager: true }),
);

describe("which system somebody has", () => {
  it.each([
    ["mac", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Safari/605.1.15"],
    ["mac", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:145.0) Gecko/20100101 Firefox/145.0"],
    ["windows", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0"],
    ["linux", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36"],
    ["linux", "Mozilla/5.0 (Wayland; Linux aarch64; rv:145.0) Gecko/20100101 Firefox/145.0"],
    [null, "Mozilla/5.0 (iPhone; CPU iPhone OS 27_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Mobile/15E148 Safari/604.1"],
    [null, "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36"],
    [null, "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36"],
    [null, "curl/8.7.1"],
    [null, ""],
  ])("is %s for %s", (system, agent) => {
    expect(systemOf(agent)).toBe(system);
  });

  it("is one of ours or none, whatever a browser says", () => {
    fc.assert(
      fc.property(fc.string(), (agent) => {
        expect([...SYSTEMS, null]).toContain(systemOf(agent));
      }),
    );
  });
});

describe("the keys of a shortcut", () => {
  const printed = groups.flatMap((group) => group.keys.flatMap(([, keys]) => keys as string[]));

  it("are a Mac's on a Mac, and for whoever doesn't say", () => {
    for (const key of printed) for (const system of ["mac", null] as const) expect(keyOn(system, key)).toBe(key);
  });

  it("are Ctrl, Alt and Shift on the others, in that order", () => {
    expect(["⌘K", "⇧⌘E", "⌃⇧⇥", "⌥⌘C", "⌘⌫", "⌦", "⏎", "⌘=", "V", "⇧P"].map((key) => keyOn("windows", key))).toEqual([
      "Ctrl+K",
      "Ctrl+Shift+E",
      "Ctrl+Shift+Tab",
      "Ctrl+Alt+C",
      "Ctrl+Backspace",
      "Del",
      "Enter",
      "Ctrl+=",
      "V",
      "Shift+P",
    ]);
  });

  it("have none of a Mac's signs there, and never mean two things", () => {
    const all = printed.map((key) => keyOn("linux", key));
    for (const key of all) expect(key).not.toMatch(/[⌃⌥⇧⌘⌫⌦⏎⇥]/);
    expect(new Set(all).size).toBe(new Set(printed).size);
    expect(printed.map((key) => keyOn("windows", key))).toEqual(all);
  });

  it("don't depend on the order of what is held", () => {
    const held = fc.uniqueArray(fc.constantFrom("⌃", "⌥", "⇧", "⌘"));
    fc.assert(
      fc.property(held, fc.constantFrom(..."KMTVH1", "⌫", "⇥"), (signs, last) => {
        const own = keyOn("windows", signs.join("") + last);
        expect(keyOn("windows", signs.toReversed().join("") + last)).toBe(own);
        // What is typed is one key, with at most three held.
        expect(own.split("+").length).toBeLessThanOrEqual(4);
        expect(own.split("+").slice(0, -1).every((word) => ["Ctrl", "Alt", "Shift"].includes(word))).toBe(true);
      }),
    );
  });

  it("change where the app's do", () => {
    const SIGNS: Readonly<Record<string, string>> = { ctrl: "⌃", alt: "⌥", shift: "⇧", cmd: "⌘" };
    const signs = (key: string) => {
      const parts = key.split("-");
      const last = (parts.pop() ?? "").toUpperCase();
      const held = parts.map((part) => SIGNS[part] ?? part);
      return ["⌃", "⌥", "⇧", "⌘"].filter((sign) => held.includes(sign)).join("") + last;
    };
    const table = /const INSTEAD[^=]*= \[([^;]*)\];/.exec(others ?? "")?.[1] ?? "";
    const rows = [...table.matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map(([, own = "", instead = ""]) => [signs(own), signs(instead)]);
    expect(rows).toHaveLength(6);
    expect(Object.fromEntries(rows)).toEqual(INSTEAD);
  });

  it("are a Mac's for whoever has none of these systems", () => {
    expect([...SYSTEMS, null].filter(isLikeMac)).toEqual(["mac", null]);
  });
});
