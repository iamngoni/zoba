//
//  Zoba
//  inspect.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { inspect } from "./inspect";
import { LAST, type Layer, STEPS, find, shown } from "./replay";
import { VARIABLES } from "./variables";

const pieces = [...new Set(STEPS.flatMap((own) => shown(own.n)))];
const layers = pieces.flatMap((piece) => piece.layers);

/** What the panel says, as "Section: label value". */
const says = (layer: Layer): readonly string[] =>
  inspect(layer).flatMap(({ title, cells }) => cells.map(({ label, value }) => `${title}: ${label ? `${label} ` : ""}${value}`));
const own = (id: string): Layer => (find(LAST, id) as NonNullable<ReturnType<typeof find>>).layer;

describe("what the panel says about a layer", () => {
  it("has size, place and layout of a row", () => {
    expect(says(own("gpdqr3s1"))).toEqual([
      "Size and place: X 0",
      "Size and place: Y 1010",
      "Size and place: W 362",
      "Size and place: H 68",
      "Layout: Row",
      "Layout: Gap 14",
      "Layout: Align Centre",
    ]);
  });

  it("gives the values that variables stand for", () => {
    expect(says(own("9rvkdels"))).toEqual([
      "Size and place: X 70",
      "Size and place: Y 13",
      "Size and place: W Hug 125",
      "Size and place: H Hug 22",
      "Text: Wix Madefor Text",
      "Text: Semibold",
      "Text: Size 17",
      "Text: Line 1.3",
      "Fill: ink",
    ]);
    expect(says(own("yna7722e"))).toContain("Size and place: Corner 14");
    expect(inspect(own("yna7722e")).at(-1)?.cells[0]?.swatch).toBe("var(--sand)");
  });

  it("names the picture in a layer without the end of its ID", () => {
    expect(says(own("nc9xjt7e"))).toContain("Fill: Picture african-hoopoe-bird");
  });

  it("says what a use changes, and that it fills its row", () => {
    expect(says(own("hdg9nrmr")).slice(0, 6)).toEqual([
      "This use: Name African hoopoe",
      "This use: Note Two, digging in the lawn",
      "This use: Time 06:31",
      "Size and place: X 20",
      "Size and place: Y 453",
      "Size and place: W Fill 362",
    ]);
  });

  it("has turned and bordered layers, plain colours, and what it has no words for", () => {
    const layer: Layer = {
      id: "a",
      depth: 1,
      x: 1.04,
      y: 2,
      w: 3,
      h: 4,
      keys: {
        type: "text",
        font: "Lora",
        weight: 350,
        size: "$large",
        tracking: -0.4,
        rotate: -7,
        radius: [4, 4, 0, 9],
        layout: "spiral",
        padding: [1, 2],
        align: "baseline",
        fill: "#FF8F78",
        stroke: { paint: "$nowhere", w: 1 },
      },
    };
    expect(says(layer)).toEqual([
      "Size and place: X 1",
      "Size and place: Y 2",
      "Size and place: W Hug 3",
      "Size and place: H Hug 4",
      "Size and place: R -7°",
      "Size and place: Corner 9",
      "Text: Lora",
      "Text: 350",
      "Text: Size 0",
      "Text: Letters -0.4",
      "Layout: spiral",
      "Layout: Padding 1, 2",
      "Layout: Align baseline",
      "Fill: #FF8F78",
      "Border: nowhere",
    ]);
  });

  it("is made of whole words for every layer there is", () => {
    fc.assert(
      fc.property(fc.constantFrom(...layers), (layer) => {
        const sections = inspect(layer);
        expect(new Set(sections.map((section) => section.title)).size).toBe(sections.length);
        for (const { cells } of sections) {
          const keys = cells.map((cell) => `${cell.label ?? ""} ${cell.value}`);
          expect(new Set(keys).size).toBe(keys.length);
          for (const { value } of cells) {
            expect(value).not.toBe("");
            expect(value).not.toMatch(/undefined|null|NaN|\[object|\$/);
          }
        }
      }),
      { numRuns: layers.length },
    );
  });

  it("shows only colours that the design has", () => {
    const known = new Set(VARIABLES.map((one) => `var(--${one.name})`));
    for (const layer of layers) {
      for (const { swatch } of inspect(layer).flatMap((section) => section.cells)) {
        if (swatch) expect(swatch.startsWith("#") || known.has(swatch)).toBe(true);
      }
    }
  });
});
