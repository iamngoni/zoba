//
//  Zoba
//  Panels.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { render, screen } from "@testing-library/react";
import fc from "fast-check";
import { ASKED, LAST, type Layer, REMARK, STEPS, find, shown } from "../../lib/replay";
import { VARIABLES } from "../../lib/variables";
import { Left, Right, iconOf, rows } from "./Panels";
import type { History } from "./useHistory";

const at = fc.integer({ min: 1, max: LAST });
const historyAt = (n: number): History => ({
  n,
  picked: n,
  isGrowing: false,
  listed: STEPS,
  pick: () => {},
  peek: () => {},
  stay: () => {},
});
const right = (n: number, isDark = false, at: ReturnType<typeof find> = null) => (
  <Right history={historyAt(n)} at={at} isDark={isDark} onDone={() => {}} />
);
const layerWith = (keys: Layer["keys"]): Layer => ({ id: "a", depth: 0, x: 0, y: 0, w: 1, h: 1, keys });

describe("the list of layers", () => {
  it("shows only what lies on the page as long as nothing is selected", () => {
    fc.assert(
      fc.property(at, (n) => {
        expect(rows(n, null).map((row) => row.layer.id)).toEqual(shown(n).map((piece) => piece.id));
        expect(rows(n, "nothing").map((row) => row.layer.id)).toEqual(shown(n).map((piece) => piece.id));
      }),
    );
  });

  it("opens the way down to the layer that is selected, and nothing else", () => {
    const place = at.chain((n) => {
      const all = shown(n).flatMap((piece) => piece.layers);
      return all.length > 0 ? fc.record({ n: fc.constant(n), layer: fc.constantFrom(...all) }) : fc.constant(null);
    });
    fc.assert(
      fc.property(place, (one) => {
        if (!one) return;
        const list = rows(one.n, one.layer.id);
        const ids = list.map((row) => row.layer.id);
        expect(new Set(ids).size).toBe(ids.length);
        expect(ids).toContain(one.layer.id);
        const { piece } = find(one.n, one.layer.id) as NonNullable<ReturnType<typeof find>>;
        const own = list.filter((row) => row.piece === piece).map((row) => row.layer);
        // No row is deeper than one below the row over it, and none is below the selected one.
        own.forEach((layer, index) => expect(layer.depth).toBeLessThanOrEqual((own[index - 1]?.depth ?? -1) + 1));
        for (const layer of own) expect(layer.depth).toBeLessThanOrEqual(one.layer.depth);
        // Every other piece stays closed.
        expect(list.length - own.length).toBe(shown(one.n).length - 1);
      }),
    );
  });

  it("gives each kind of layer its icon", () => {
    expect(iconOf(layerWith({ type: "frame", component: true }))).toBe("component");
    expect(iconOf(layerWith({ type: "frame", variants: {} }))).toBe("component");
    expect(iconOf(layerWith({ type: "use" }))).toBe("diamond");
    expect(iconOf(layerWith({ type: "text" }))).toBe("type");
    expect(iconOf(layerWith({ type: "icon" }))).toBe("star");
    expect(iconOf(layerWith({ type: "script" }))).toBe("braces");
    expect(iconOf(layerWith({ type: "rect", fill: { paint: "image" } }))).toBe("image");
    expect(iconOf(layerWith({ type: "rect", fill: "$ink" }))).toBe("square");
    expect(iconOf(layerWith({ type: "frame", layout: "row" }))).toBe("columns-2");
    expect(iconOf(layerWith({ type: "frame", layout: "column" }))).toBe("rows-2");
    expect(iconOf(layerWith({ type: "frame" }))).toBe("frame");
  });

  it("marks the piece an agent is at, and lists who is at work", () => {
    render(<Left n={18} selected={null} onSelect={() => {}} />);
    expect(screen.getByTitle("Codex is here").closest("button")).toHaveTextContent("Roller");
    expect(screen.getByText("Drawing Roller in this file")).toBeInTheDocument();
    expect(screen.getByText("Agents at work")).toHaveTextContent("2");
  });
});

describe("the right panel", () => {
  it("has the last changes and all variables", () => {
    render(right(15));
    expect(screen.getByRole("radiogroup", { name: "Last changes 15 of 28" })).toBeInTheDocument();
    const variables = screen.getByText("Variables").closest(".w-part") as HTMLElement;
    expect(variables.querySelectorAll(".w-row")).toHaveLength(VARIABLES.length);
    expect(screen.queryByText("Comments")).toBeNull();
  });

  it("has the comment as long as it is open", () => {
    render(right(ASKED));
    expect(screen.getByText(REMARK.words)).toBeInTheDocument();
  });

  it("gives the values of the dark theme in the dark", () => {
    const { rerender } = render(right(LAST));
    const ground = () => screen.getByText("ground").closest(".w-row");
    expect(ground()).toHaveTextContent("#FFFFFF");
    rerender(right(LAST, true));
    expect(ground()).toHaveTextContent("#0B1210");
    // What isn't said for the dark is the same there.
    expect(screen.getByText("lilac").closest(".w-row")).toHaveTextContent("#CDB9F6");
  });

  it("says what a selected layer is made of", () => {
    render(right(LAST, true, find(LAST, "9rvkdels")));
    expect(screen.getByText("Export this layer")).toBeInTheDocument();
    expect(screen.getByText("Semibold")).toBeInTheDocument();
    expect(document.querySelector(".w-swatch")).toHaveAttribute("data-mode", "dark");
  });
});
