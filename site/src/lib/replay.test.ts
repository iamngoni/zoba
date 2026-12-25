//
//  Zoba
//  replay.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import {
  ANSWERED,
  ASKED,
  CREDITS,
  LAST,
  type Layer,
  REMARK,
  STEPS,
  find,
  focus,
  nameOf,
  place,
  places,
  sentence,
  shown,
  step,
  under,
  workers,
} from "./replay";

const at = fc.integer({ min: 1, max: LAST });
const layerWith = (keys: Layer["keys"], shows?: string): Layer => ({
  id: "a",
  depth: 0,
  x: 0,
  y: 0,
  w: 1,
  h: 1,
  keys,
  ...(shows ? { shows } : {}),
});

describe("the recording", () => {
  it("numbers its steps from 1, in the order of time", () => {
    expect(STEPS.map((own) => own.n)).toEqual(Array.from({ length: LAST }, (_, own) => own + 1));
    expect(STEPS.map((own) => own.at)).toEqual(STEPS.map((own) => own.at).toSorted());
  });

  it("gives the nearest step for a number outside of the history", () => {
    fc.assert(
      fc.property(fc.double({ min: -1e6, max: 1e6, noNaN: true }), (n) => {
        const { n: own } = step(n);
        expect(own).toBeGreaterThanOrEqual(1);
        expect(own).toBeLessThanOrEqual(LAST);
        if (n >= 1 && n <= LAST) expect(Math.abs(own - n)).toBeLessThanOrEqual(0.5);
      }),
    );
    expect([step(0).n, step(LAST + 1).n]).toEqual([1, LAST]);
  });

  it("says what each step did in a sentence that goes on after a name", () => {
    expect(sentence(step(12))).toBe("changed the words of Title");
    for (const own of STEPS) expect(sentence(own).slice(1)).toBe(own.what.slice(1));
  });

  it("has no program in the web pages it shows, and loads nothing from elsewhere", () => {
    const parser = new DOMParser();
    for (const piece of new Set(STEPS.flatMap((own) => shown(own.n)))) {
      const page = parser.parseFromString(piece.html, "text/html");
      expect(page.querySelectorAll("script, iframe, object, embed, link, form")).toHaveLength(0);
      for (const own of page.querySelectorAll("*")) {
        for (const { name, value } of own.attributes) {
          expect(name).not.toMatch(/^on/);
          if (["src", "href", "srcset"].includes(name)) expect(value).toMatch(/^\/shiri\//);
          expect(value).not.toMatch(/url\((?!["']?\/shiri\/)|javascript:/);
        }
      }
    }
  });

  it("names whoever took each photo that is in it", () => {
    const layers = STEPS.flatMap((own) => shown(own.n)).flatMap((piece) => piece.layers);
    const assets = layers.flatMap(({ keys }) => [...JSON.stringify(keys).matchAll(/"paint":"image","asset":"([^"]+)"/g)].map(([, asset]) => asset));
    // Until a photo is there, its place is held by one that starts with "wait".
    const photos = new Set(assets.filter((asset) => !asset?.startsWith("wait-")));
    expect(photos.size).toBe(CREDITS.length);
    expect(new Set(CREDITS.map((own) => own.page)).size).toBe(CREDITS.length);
  });
});

describe("finding layers", () => {
  it("finds what is under a point, and nothing where nothing is", () => {
    const span = fc.integer({ min: -200, max: 1_800 });
    fc.assert(
      fc.property(at, span, span, (n, x, y) => {
        const isIn = (box: { x: number; y: number; w: number; h: number }) =>
          x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h;
        const found = under(n, x, y);
        if (!found) {
          expect(shown(n).some(isIn)).toBe(false);
          return;
        }
        expect(isIn(found.box)).toBe(true);
        expect(find(n, found.layer.id)).toEqual(found);
        // Nothing in the same piece lies on top of it there.
        const { piece, layer } = found;
        const above = piece.layers.slice(piece.layers.indexOf(layer) + 1);
        expect(above.some((own) => isIn({ ...own, x: piece.x + own.x, y: piece.y + own.y }))).toBe(false);
      }),
    );
  });

  it("finds no layer that isn't there yet, or isn't one at all", () => {
    expect(find(1, "nqdvyplr")).toBeNull();
    expect(find(LAST, "nqdvyplr")?.piece.name).toBe("Poster");
    expect(find(LAST, "nothing")).toBeNull();
  });

  it("calls a layer by its name, or by what it shows or says", () => {
    expect(nameOf(layerWith({ name: "Card", text: "x" }))).toBe("Card");
    expect(nameOf(layerWith({ type: "use" }, "Tab bar"))).toBe("Tab bar");
    expect(nameOf(layerWith({ type: "text", text: "06:31" }))).toBe("06:31");
    expect(nameOf(layerWith({ type: "icon", icon: "lucide:bird" }))).toBe("lucide:bird");
    expect(nameOf(layerWith({ type: "rect" }))).toBe("rect");
    expect(nameOf(layerWith({}))).toBe("Layer");
  });
});

describe("who is where", () => {
  it("shows a phone the piece a step worked on, or the one before it", () => {
    expect(focus(1)).toBeNull();
    fc.assert(
      fc.property(fc.integer({ min: 2, max: LAST }), (n) => {
        const own = focus(n);
        expect(shown(n)).toContain(own);
        const here = place(n);
        if (here) expect(own?.id).toBe(here.id);
      }),
    );
  });

  it("lets a phone go to the screens that are there, and to one row for all components", () => {
    expect(places(LAST).map((own) => own.name)).toEqual(["Bird row", "Today", "Roller", "Poster"]);
    fc.assert(
      fc.property(fc.integer({ min: 2, max: LAST }), (n) => {
        for (const own of places(n)) expect(shown(n)).toContain(own);
        const at = focus(n);
        if (at && at.h > 400) expect(places(n)).toContain(at);
      }),
    );
  });

  it("stays at the poster while the comment is open", () => {
    for (let n = ASKED; n <= ANSWERED; n += 1) expect(place(n)?.id).toBe(REMARK.on);
    const poster = find(ASKED, REMARK.on);
    expect(poster && REMARK.x > poster.box.x && REMARK.x < poster.box.x + poster.box.w).toBe(true);
    expect([step(ASKED).who, step(ANSWERED).who]).toEqual(["You", "Claude"]);
  });

  it("keeps an agent on the list once it has begun", () => {
    fc.assert(
      fc.property(at, at, (a, b) => {
        const [early, late] = [workers(Math.min(a, b)), workers(Math.max(a, b))].map((all) => all.map((own) => own.name));
        for (const name of early ?? []) expect(late).toContain(name);
      }),
    );
    expect(workers(1)).toEqual([{ name: "Claude", what: "At work in this file", at: null, isBusy: true }]);
    expect(workers(20).map((own) => own.what)).toEqual(["Drawing Poster in this file", "Drawing Roller in this file"]);
    // Codex did the steps 20 and 22, and nothing after them.
    const isBusy = (n: number) => workers(n).find((own) => own.name === "Codex")?.isBusy;
    expect([22, 24, 25, LAST].map(isBusy)).toEqual([true, true, false, false]);
  });
});
