//
//  Zoba
//  letters.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { draw } from "./letters";

const letter = fc.constantFrom(..."DYZabeghinorstuwy");
const word = fc.array(letter, { minLength: 1, maxLength: 12 }).map((all) => all.join(""));

describe("drawn words", () => {
  it.each(["Zoba", "Draw with", "your agents", "Your turn"])("has every letter of “%s”", (words) => {
    expect(draw(words).strokes.length).toBeGreaterThan(words.replace(" ", "").length - 1);
  });

  it("says which letter is missing", () => {
    expect(() => draw("Quite")).toThrow("No stroke is drawn for “Q”");
  });

  it("draws nothing for no words", () => {
    expect(draw("")).toEqual({ strokes: [], width: 0 });
  });

  it("lets round letters stand closer than straight ones, on either side", () => {
    const gap = (left: string, right: string) => {
      const [own, both] = [draw(left), draw(left + right)];
      return (both.strokes[own.strokes.length]?.x ?? 0) - own.width;
    };
    expect(gap("n", "o")).toBeLessThan(gap("n", "n"));
    expect(gap("o", "n")).toBeLessThan(gap("n", "n"));
    expect(gap("o", "o")).toBeLessThan(gap("n", "o"));
  });

  it("puts every letter to the right of the one before it", () => {
    fc.assert(
      fc.property(word, letter, (before, next) => {
        const [short, long] = [draw(before), draw(before + next)];
        expect(long.strokes.slice(0, short.strokes.length)).toEqual(short.strokes);
        const x = long.strokes[short.strokes.length]?.x ?? 0;
        expect(x).toBeGreaterThan(short.width);
        expect(long.width).toBeGreaterThanOrEqual(x);
      }),
    );
  });

  it("draws the letters of two words as it draws them alone, with a space between", () => {
    fc.assert(
      fc.property(word, word, (one, two) => {
        const [first, second, both] = [draw(one), draw(two), draw(`${one} ${two}`)];
        const shift = both.width - second.width;
        expect(shift).toBeGreaterThan(first.width);
        const moved = second.strokes.map(({ x, d }) => ({ x: x + shift, d }));
        expect(both.strokes.map(({ d }) => d)).toEqual([...first.strokes, ...moved].map(({ d }) => d));
        both.strokes.slice(first.strokes.length).forEach(({ x }, at) => expect(x).toBeCloseTo(moved[at]?.x ?? 0, 6));
      }),
    );
  });
});
