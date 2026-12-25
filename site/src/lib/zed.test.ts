//
//  Zoba
//  zed.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { draw } from "./letters";
import {
  BRINGING,
  COMING,
  CORNERS,
  MENDERS,
  MENDING,
  type Point,
  TALL,
  TUGGING,
  WIDE,
  type Words,
  ease,
  home,
  line,
  mend,
  menderOf,
  pull,
  pulled,
  restOf,
  tilt,
  tug,
} from "./zed";

const shape = fc.constantFrom(WIDE, TALL);
const corner = fc.constantFrom(...CORNERS);
const within = (most: number) => fc.double({ min: -most, max: most, noNaN: true });
const point: fc.Arbitrary<Point> = fc.record({ x: within(2_000), y: within(2_000) });

const apart = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

describe("pulling a corner", () => {
  it("leaves a corner at home that nobody pulls", () => {
    for (const own of CORNERS) expect(pull(WIDE, own, { x: 0, y: 0 })).toEqual(home(WIDE)[own]);
  });

  it("never takes a corner further than there is room for", () => {
    fc.assert(
      fc.property(shape, corner, within(1e6), within(1e6), (shape, corner, x, y) => {
        const [from, to] = [home(shape)[corner], pull(shape, corner, { x, y })];
        expect(Math.abs(to.x - from.x)).toBeLessThanOrEqual(shape.w * 0.3 + 1e-9);
        expect(Math.abs(to.y - from.y)).toBeLessThanOrEqual(shape.pen * 1.1 + 1e-9);
      }),
    );
  });

  it("goes further the further somebody pulls", () => {
    fc.assert(
      fc.property(shape, corner, within(3_000), within(3_000), (shape, corner, a, b) => {
        const [less, more] = [Math.min(a, b), Math.max(a, b)];
        const [near, far] = [less, more].map((by) => pull(shape, corner, { x: by, y: by })) as [Point, Point];
        expect(near.x).toBeLessThanOrEqual(far.x);
        expect(near.y).toBeLessThanOrEqual(far.y);
      }),
    );
  });

  it("knows how far a corner has been pulled, so that a second pull goes on from there", () => {
    fc.assert(
      fc.property(shape, corner, within(2), within(2), (shape, corner, x, y) => {
        const by = { x: x * shape.w * 0.3, y: y * shape.pen * 1.1 };
        const back = pulled(shape, corner, pull(shape, corner, by));
        expect(back.x).toBeCloseTo(by.x, 3);
        expect(back.y).toBeCloseTo(by.y, 3);
      }),
    );
  });
});

describe("bringing a corner back", () => {
  it("starts where the agent waits, and ends there with the corner at home", () => {
    fc.assert(
      fc.property(point, point, point, (rest, from, target) => {
        const start = mend(rest, from, target, 0);
        expect(start.corner).toBe(from);
        expect(apart(start.hand, rest)).toBeLessThan(1e-6);
        const end = mend(rest, from, target, MENDING);
        expect(end.corner).toEqual(target);
        expect(apart(end.hand, rest)).toBeLessThan(1e-6);
      }),
    );
  });

  it("holds the corner all the way home, and only then", () => {
    const [rest, from, target] = [
      { x: 0, y: 0 },
      { x: 100, y: 50 },
      { x: 40, y: 80 },
    ];
    expect(mend(rest, from, target, COMING / 2).corner).toEqual(from);
    const carrying = mend(rest, from, target, COMING + BRINGING / 2);
    expect(carrying.corner).toEqual(carrying.hand);
    expect(mend(rest, from, target, COMING + BRINGING + 1).corner).toEqual(target);
  });

  it("never jumps", () => {
    fc.assert(
      fc.property(point, point, point, fc.double({ min: 0, max: MENDING, noNaN: true }), (rest, from, target, time) => {
        const longest = Math.max(apart(rest, from), apart(from, target), apart(target, rest));
        const [now, next] = [mend(rest, from, target, time), mend(rest, from, target, time + 1)];
        // The easing is three times as fast in its middle as on average.
        const most = (3 * longest) / COMING + 1e-6;
        expect(apart(now.hand, next.hand)).toBeLessThanOrEqual(most);
        expect(apart(now.corner, next.corner)).toBeLessThanOrEqual(most);
      }),
    );
  });

  it("eases from 0 to 1, always forward and the same from both ends", () => {
    expect([ease(-1), ease(0), ease(0.5), ease(1), ease(2)]).toEqual([0, 0, 0.5, 1, 1]);
    fc.assert(
      fc.property(fc.double({ min: 0, max: 1, noNaN: true }), fc.double({ min: 0, max: 1, noNaN: true }), (a, b) => {
        expect(ease(Math.min(a, b))).toBeLessThanOrEqual(ease(Math.max(a, b)));
        expect(ease(a) + ease(1 - a)).toBeCloseTo(1, 9);
      }),
    );
  });

  it("is done by whoever's corner it is", () => {
    for (const who of MENDERS) expect(menderOf(restOf(who))).toBe(who);
    expect(CORNERS.map(menderOf)).toEqual(["Claude", "Claude", "Codex", "Codex"]);
  });
});

describe("showing that a corner can be pulled", () => {
  const time = fc.double({ min: -100, max: TUGGING + 100, noNaN: true });

  it("begins and ends at home, and goes nowhere before and after", () => {
    fc.assert(
      fc.property(shape, fc.double({ min: 0, max: 5_000, noNaN: true }), (shape, more) => {
        for (const after of [-more, TUGGING + more]) expect(apart(tug(shape, after), home(shape).turn)).toBeLessThan(1e-9);
      }),
    );
  });

  it("moves into the drawing, far enough to be seen and never out of it", () => {
    fc.assert(
      fc.property(shape, time, (shape, after) => {
        const [from, at] = [home(shape).turn, tug(shape, after)];
        expect(at.x).toBeLessThanOrEqual(from.x);
        expect(at.y).toBeGreaterThanOrEqual(from.y);
        expect(apart(at, from)).toBeLessThan(shape.w * 0.09);
      }),
    );
    for (const own of [WIDE, TALL]) expect(apart(tug(own, TUGGING * 0.45), home(own).turn)).toBeGreaterThan(own.w * 0.08);
  });

  it("never jumps", () => {
    fc.assert(
      fc.property(shape, time, (shape, after) => {
        // Three times as fast in the middle as on average, and there in 0.38 of the time.
        const most = (3 * shape.w * 0.09) / (TUGGING * 0.38) + 1e-6;
        expect(apart(tug(shape, after), tug(shape, after + 1))).toBeLessThanOrEqual(most);
      }),
    );
  });
});

describe("the drawing", () => {
  it("takes the line through all four corners, in the order of a Z", () => {
    fc.assert(
      fc.property(shape, point, point, point, point, (shape, start, turn, back, end) => {
        const numbers = (line(shape, { start, turn, back, end }).match(/-?\d+(?:\.\d+)?/g) ?? []).map(Number);
        expect(numbers).toHaveLength(12);
        const at = (from: number) => ({ x: numbers[from] as number, y: numbers[from + 1] as number });
        for (const [own, from] of [
          [start, 0],
          [turn, 2],
          [back, 8],
          [end, 10],
        ] as const) {
          expect(apart(own, at(from))).toBeLessThan(0.1);
        }
      }),
    );
  });

  it("lays words along their bar", () => {
    expect(tilt({ x: 0, y: 380 }, { x: 1040, y: 380 })).toBe("translate(0 380) rotate(0)");
    expect(tilt({ x: 10, y: 20 }, { x: 10, y: 90 })).toBe("translate(10 20) rotate(90)");
    expect(tilt({ x: 0, y: 0 }, { x: -5, y: 0 })).toBe("translate(0 0) rotate(180)");
  });

  it.each([
    ["wide", WIDE],
    ["tall", TALL],
  ])("has room for the words on both bars of the %s one", (_, shape) => {
    const edge = shape.pen / 2;
    const fits = ({ text, x, y }: Words) => {
      const ink = (shape.ink / 2) * shape.size;
      expect(x - ink).toBeGreaterThan(-edge);
      expect(x + draw(text).width * shape.size + ink).toBeLessThan(shape.w + edge);
      expect(y - 138 * shape.size - ink).toBeGreaterThan(-edge);
      expect(y + (/[gy]/.test(text) ? 48 : 0) * shape.size + ink).toBeLessThan(edge);
    };
    fits(shape.top);
    fits(shape.bottom);
  });
});
