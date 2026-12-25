//
//  Zoba
//  Shortcuts.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { setVisit } from "../test/router";
import { fireEvent, render, screen, within } from "@testing-library/react";
import fc from "fast-check";
import { SYSTEMS, keyOn } from "../lib/system";
import { Shortcuts, called, matching, wordsOf } from "./Shortcuts";

const all = matching("");
const words = all.flatMap((group) => [group.title, ...group.keys.flatMap(([does, keys]) => [...does.split(" "), ...keys])]);
const count = (groups: ReturnType<typeof matching>) => groups.flatMap((group) => group.keys).length;

beforeEach(() => setVisit({ newest: { is: "none" }, system: "mac" }));

describe("finding a shortcut", () => {
  it("finds those that have all of the words, and no others", () => {
    fc.assert(
      fc.property(fc.array(fc.constantFrom(...words), { maxLength: 3 }), (some) => {
        const found = matching(some.join(" "));
        const hits = found.flatMap((group) => group.keys.map((key) => [group.title, key] as const));
        for (const [title, [does, keys]] of hits) {
          const says = `${title} ${does} ${keys.flatMap(called).join(" ")}`.toLowerCase();
          for (const word of wordsOf(some.join(" "))) expect(says).toContain(word);
        }
        // One more word never finds more.
        expect(hits.length).toBeLessThanOrEqual(count(matching(some.slice(1).join(" "))));
      }),
    );
  });

  it("finds every shortcut by its name and by its keys, however somebody writes them", () => {
    const names: Readonly<Record<string, string>> = {
      "⌘": "cmd",
      "⇧": "shift",
      "⌥": "option",
      "⌃": "ctrl",
      "⏎": "return",
      "⇥": "tab",
      "⌫": "delete",
      "⌦": "delete",
    };
    for (const group of all) {
      for (const [does, keys] of group.keys) {
        const isFound = (search: string) => matching(search).some((own) => own.title === group.title && own.keys.some(([own]) => own === does));
        expect(isFound(does)).toBe(true);
        for (const key of keys) {
          const written = [...key].map((own) => names[own] ?? own);
          for (const search of [key, written.join(" "), written.join("+")]) expect([search, isFound(search)]).toEqual([search, true]);
        }
      }
    }
  });

  it("takes a single letter for a key, and all that aren't in the name for one key together", () => {
    const does = (search: string) => matching(search).flatMap((group) => group.keys.map(([own]) => own));
    expect(does("k")).toEqual(["Place pictures", "Make a component", "Go to the component", "Find anything"]);
    expect(does("alt k")).toEqual(["Make a component", "Go to the component"]);
    expect(does("find cmd /")).toEqual(["Find anything"]);
    // Ungroup has ⇧⌘G and ⌘⌫, and no key with both of these.
    expect(does("shift delete")).toEqual([]);
    expect(does("ctrl tab")).toEqual(["Next design", "Design before"]);
    // Zooming in is ⌘= and ⇧⌘=, where the second one is what people call ⌘+.
    expect(does("cmd +")).toEqual(["Zoom in"]);
    expect(does("cmd++")).toEqual(["Zoom in"]);
    expect(does("make a component")).toEqual(["Make a component"]);
    expect(does("find a")).toEqual(["Find a layer"]);
  });

  it("doesn't take the letter of a key for the word a", () => {
    const keys = (search: string) => matching(search).flatMap((group) => group.keys.flatMap(([, own]) => own));
    for (const [search, sign] of [
      ["cmd a", "⌘"],
      ["cmd+a", "⌘"],
      ["shift a", "⇧"],
      ["opt a", "⌥"],
    ] as const) {
      expect(keys(search).length).toBeGreaterThan(0);
      expect(keys(search).filter((key) => !(key.includes(sign) && key.endsWith("A")))).toEqual([]);
    }
    expect(keys("ctrl a")).toEqual([]);
  });

  it("finds them by the keys of Windows and Linux there, and not by a Mac's", () => {
    const does = (search: string) => matching(search, "windows").flatMap((group) => group.keys.map(([own]) => own));
    for (const group of all) {
      for (const [name, keys] of group.keys) {
        for (const key of keys.map((own) => keyOn("windows", own))) {
          for (const search of [key, key.toLowerCase(), key.replaceAll(/(?<=\w)\+/g, " ")]) expect([search, does(search)]).toEqual([search, expect.arrayContaining([name])]);
        }
      }
    }
    expect(does("ctrl k")).toEqual(does("control k"));
    expect(does("ctrl k")).toContain("Find anything");
    expect(does("ctrl k")).not.toContain("Find a layer");
    for (const sign of ["⌘", "⌥", "cmd k"]) expect(does(sign)).toEqual([]);
    expect(matching("comment", "linux")).toEqual(matching("comment", "windows"));
  });

  it("says each part of a key as people do", () => {
    expect(called("⇧⌘K")).toEqual(["⇧⌘k", "shift", "cmd", "command", "k"]);
    expect(called("Ctrl+Shift+K")).toEqual(["ctrl+shift+k", "ctrl", "control", "shift", "shift", "k", "k"]);
    expect(called("Del")).toEqual(["del", "del", "delete"]);
    expect(called("Ctrl+=")).toEqual(expect.arrayContaining(["ctrl", "+", "plus"]));
  });

  it("doesn't mind the case, or spaces", () => {
    expect(matching("  PEN  ")).toEqual(matching("pen"));
    expect(matching("⇧⌘E")[0]?.keys[0]?.[0]).toBe("Export");
  });

  it("has every shortcut once, and each key for one thing within the tools", () => {
    expect(count(all)).toBeGreaterThan(60);
    const keys = all.find((group) => group.title === "Tools")?.keys.flatMap(([, own]) => own) ?? [];
    expect(new Set(keys).size).toBe(keys.length);
  });

  it.each([...SYSTEMS, null])("prints them as %s has them", (system) => {
    setVisit({ newest: { is: "none" }, system });
    render(<Shortcuts />);
    const row = screen.getByText("Export").parentElement as HTMLElement;
    const isMac = system === "mac" || system === null;
    expect(within(row).getByText(isMac ? "⇧⌘E" : "Ctrl+Shift+E")).toBeInTheDocument();
    const field = screen.getByRole("searchbox", { name: "Find a shortcut" });
    expect(field).toHaveAttribute("placeholder", `align, zoom, ${isMac ? "cmd" : "ctrl"} k`);
    fireEvent.change(field, { target: { value: isMac ? "cmd shift e" : "ctrl shift e" } });
    expect(screen.getByText("Export")).toBeInTheDocument();
    expect(screen.queryByText("Rectangle")).toBeNull();
    fireEvent.change(field, { target: { value: "teapot" } });
    expect(screen.getByRole("status")).toHaveTextContent(`the list that opens with ${isMac ? "⌘K" : "Ctrl+K"},`);
  });

  it("shows what it finds while somebody writes", () => {
    render(<Shortcuts />);
    const field = screen.getByRole("searchbox", { name: "Find a shortcut" });
    fireEvent.change(field, { target: { value: "comment" } });
    expect(screen.getByText("Comment")).toBeInTheDocument();
    expect(screen.queryByText("Rectangle")).toBeNull();
    fireEvent.change(field, { target: { value: "teapot" } });
    expect(screen.getByRole("status")).toHaveTextContent("No shortcut is called that.");
  });
});
