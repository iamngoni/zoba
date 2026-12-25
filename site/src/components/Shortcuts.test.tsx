//
//  Zoba
//  Shortcuts.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { fireEvent, render, screen } from "@testing-library/react";
import fc from "fast-check";
import { Shortcuts, matching } from "./Shortcuts";

const all = matching("");
const words = all.flatMap((group) => [group.title, ...group.keys.flatMap(([does, keys]) => [...does.split(" "), ...keys])]);
const count = (groups: ReturnType<typeof matching>) => groups.flatMap((group) => group.keys).length;

describe("finding a shortcut", () => {
  it("finds those that have all of the words, and no others", () => {
    fc.assert(
      fc.property(fc.array(fc.constantFrom(...words), { maxLength: 3 }), (some) => {
        const found = matching(some.join(" "));
        const hits = found.flatMap((group) => group.keys.map((key) => [group.title, key] as const));
        for (const [title, [does, keys]] of hits) {
          const says = `${title} ${does} ${keys.join(" ")}`.toLowerCase();
          for (const word of some.join(" ").toLowerCase().split(" ")) expect(says).toContain(word);
        }
        // One more word never finds more.
        expect(hits.length).toBeLessThanOrEqual(count(matching(some.slice(1).join(" "))));
      }),
    );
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
