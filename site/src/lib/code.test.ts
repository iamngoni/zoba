//
//  Zoba
//  code.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { parts } from "./code";
import { LANGUAGES, LOOKS, loadLook } from "./looks";

const colors = (code: string) => parts(code).flatMap(({ sort, text, color }) => (sort === "color" ? [[text, color]] : []));
const sorts = (code: string) => parts(code).flatMap(({ sort, text }) => (sort === "plain" ? [] : [[sort, text]]));

describe("code in colours", () => {
  it("never loses or adds a letter", () => {
    const bit = fc.oneof(
      fc.string(),
      fc.constantFrom(
        ..."\"'#/*-@(){}\n\\ ",
        "/*",
        "*/",
        "//",
        "#F2F5F3",
        "0xFF00694B",
        "Color(",
        "Color(.sRGB, red: 1 / 255, green: 2 / 255, blue: 3 / 255)",
        "let ",
        "--ink",
        "12.5px",
      ),
    );
    const code = fc.array(bit, { maxLength: 24 }).map((all) => all.join(""));
    fc.assert(
      fc.property(code, (code) => {
        const all = parts(code);
        expect(all.map((part) => part.text).join("")).toBe(code);
        for (const part of all) expect(part.text).not.toBe("");
      }),
      { numRuns: 1_000 },
    );
  });

  it("knows a colour in every language that Zoba writes", () => {
    expect(colors("--ink: #0B1512; --shade: #00000080;")).toEqual([
      ["#0B1512", "#0B1512"],
      ["#00000080", "#00000080"],
    ]);
    expect(colors('{"fill":"#3C2F5C"}')).toEqual([['"#3C2F5C"', "#3C2F5C"]]);
    expect(colors("Color(.sRGB, red: 255 / 255, green: 209 / 255, blue: 92 / 255)")[0]?.[1]).toBe("rgb(255 209 92 / 1)");
    expect(colors("Color(.sRGB, red: 0 / 255, green: 0 / 255, blue: 0 / 255, opacity: 51 / 255)")[0]?.[1]).toBe("rgb(0 0 0 / 0.2)");
    expect(colors("Color(0x80FFD15C)")).toEqual([["Color(0x80FFD15C)", "#FFD15C80"]]);
    expect(colors("ground: 0xFFFFFFFF,")).toEqual([["0xFFFFFFFF", "#FFFFFFFF"]]);
  });

  it("takes no other number sign for a colour", () => {
    expect(colors("#fff #main #1234567 // #0B1512")).toEqual([]);
  });

  it("sorts JavaScript, comments and words in quotes", () => {
    expect(sorts('const poster = find({ name: "Poster" }); // the last one')).toEqual([
      ["word", "const"],
      ["name", "find"],
      ["text", '"Poster"'],
      ["comment", "// the last one"],
    ]);
    expect(sorts("rotate: -7, x-1, v2 'it\\'s'")).toEqual([
      ["number", "-7"],
      ["text", "'it\\'s'"],
    ]);
    expect(sorts("/* never closed\n--ink")).toEqual([["comment", "/* never closed\n--ink"]]);
  });

  it("finds the same colours in all five files of a look", async () => {
    const solid = (color: string | undefined) => {
      const rgb = /^rgb\((\d+) (\d+) (\d+) \/ ([\d.]+)\)$/.exec(color ?? "");
      if (!rgb) return (color ?? "").slice(1).padEnd(8, "F").toUpperCase();
      const [r, g, b, a] = rgb.slice(1).map(Number) as [number, number, number, number];
      return [r, g, b, Math.round(a * 255)].map((own) => own.toString(16).padStart(2, "0").toUpperCase()).join("");
    };
    for (const { name } of LOOKS) {
      const { code } = await loadLook(name);
      const [css, ...others] = LANGUAGES.map(({ id }) => [...new Set(colors(code[id]).map(([, color]) => solid(color)))].toSorted());
      expect(css?.length).toBeGreaterThan(20);
      for (const own of others) expect(own).toEqual(css);
    }
  });
});
