//
//  Zoba
//  lines.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { layerAt } from "./lines";
import { LAST, shown } from "./replay";

const row = shown(LAST).find((piece) => piece.name === "Bird row") as NonNullable<ReturnType<typeof shown>[number]>;

describe("the layer under a point of the row", () => {
  it("is the innermost one there, or none", () => {
    fc.assert(
      fc.property(fc.integer({ min: -30, max: 400 }), fc.integer({ min: -30, max: 100 }), (x, y) => {
        const own = layerAt(row.layers, x, y);
        const around = row.layers.filter((one) => x >= one.x && x <= one.x + one.w && y >= one.y && y <= one.y + one.h);
        if (!own) expect(around).toEqual([]);
        else for (const one of around) expect(one.depth).toBeLessThanOrEqual(own.depth);
      }),
    );
  });

  it("is the name on the name", () => {
    expect(layerAt(row.layers, 100, 20)?.keys.name).toBe("Name");
    expect(layerAt(row.layers, 300, 5)?.keys.name).toBe("Bird row");
  });
});
