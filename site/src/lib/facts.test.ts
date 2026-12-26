//
//  Zoba
//  facts.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What the site says about Zoba, held against Zoba's own files. A test that
// fails here means that the app has changed and the site has to say so.
import { STOPS, TOOLS } from "./calls";
import { INSIDE, agentsOn, byHandOn, connectOn } from "./connect";
import { DIFF, LINES, idOf } from "./lines";
import { LOOKS } from "./looks";
import { LAST, REMARK, find, shown, step } from "./replay";
import { BROWSERS, SITE, about } from "./site";

const namesOf = (files: Readonly<Record<string, unknown>>) =>
  Object.keys(files)
    .map((path) => path.replace(/^.*\//, "").replace(/\.\w+$/, ""))
    .toSorted();

const guides = namesOf(import.meta.glob("../../../crates/zoba-library/guides/*.txt"));
const looks = namesOf(import.meta.glob("../../../crates/zoba-library/looks/*.txt"));
const tools = Object.values(
  import.meta.glob<string>(["../../../crates/zoba-mcp/src/tools/*.rs", "!**/*_tests.rs"], { query: "?raw", import: "default", eager: true }),
).flatMap((code) => /^ {4}name: "(\w+)",$/m.exec(code)?.[1] ?? []);
const browsers = import.meta.glob<string>("../../../crates/zoba-web/src/find/*.rs", { query: "?raw", import: "default", eager: true });
const [connect] = Object.values(
  import.meta.glob<string>("../../../crates/zoba-mcp/src/connect.rs", { query: "?raw", import: "default", eager: true }),
);

describe("what the site says about Zoba", () => {
  it("names all of its looks and the number of its guides", () => {
    expect(LOOKS.map((own) => own.name).toSorted()).toEqual(looks);
    const [, does] = TOOLS.find(([name]) => name === "guide") ?? [];
    expect(does).toContain(`There are ${guides.length} guides`);
    expect(TOOLS.find(([name]) => name === "style")?.[1]).toContain(`The ${looks.length} looks`);
  });

  it("names all of its tools", () => {
    expect(TOOLS.map(([name]) => name).toSorted()).toEqual(tools.toSorted());
    // The page says "fourteen" in words.
    expect(tools).toHaveLength(14);
  });

  it("names the browsers that Zoba reads pages with, on every system", () => {
    expect(Object.keys(browsers)).toHaveLength(3);
    for (const [path, code] of Object.entries(browsers)) {
      const known = [...code.matchAll(/^ {4}\(?\s*"([A-Z]\w+)",/gm)].map(([, name]) => name);
      expect(known, path).toEqual(expect.arrayContaining(BROWSERS.split(/, | or /)));
    }
  });

  it("connects agents with the commands that Zoba uses", () => {
    expect(INSIDE).toMatch(/Zoba\.app\/Contents\/Resources\/bin\/zoba$/);
    for (const [system, zoba] of [["mac", INSIDE], [null, INSIDE], ["windows", "zoba"], ["linux", "zoba"]] as const) {
      expect(connectOn(system)).toBe(`${zoba} connect`);
      for (const [, command] of agentsOn(system)) {
        expect(command.endsWith(` ${zoba} mcp`)).toBe(true);
        const before = command.slice(0, -` ${zoba} mcp`.length);
        const words = before.split(" ").map((word) => `"${word}"`);
        expect(connect).toContain(`&[${words.join(", ")}]`);
      }
      expect(JSON.parse(byHandOn(system))).toEqual({ mcpServers: { zoba: { command: zoba, args: ["mcp"] } } });
    }
  });
});

describe("the story of the comment", () => {
  it("has the calls that the history has", () => {
    for (const { version, calls } of STOPS) {
      const drawn = calls.find((call) => call.tool === "edit");
      if (!drawn) continue;
      expect(drawn.what).toBe(step(version).what);
      expect(drawn.answer).toContain(`This is version ${version}.`);
    }
    expect(STOPS[0]?.calls[0]?.answer).toContain(REMARK.words);
    expect(JSON.parse(STOPS.at(-1)?.calls.at(-1)?.sent ?? "")).toMatchObject({ action: "resolve", text: REMARK.answer });
  });

  it("moves the bird as far as the file says", () => {
    const [before, after] = [25, 26].map((n) => find(n, "y1rn15do")?.layer.keys.y);
    expect([DIFF.before, DIFF.after]).toEqual([`"y":${before}`, `"y":${after}`]);
    const keys = find(26, "y1rn15do")?.layer.keys;
    const { layer, in: poster, ...rest } = JSON.parse(DIFF.start + DIFF.after + DIFF.end) as Record<string, unknown>;
    expect({ id: layer, ...rest }).toEqual(keys);
    expect(poster).toBe(REMARK.on);
  });
});

describe("the lines of the file", () => {
  it("are those of the row next to them, in the same order", () => {
    const row = shown(LAST).find((piece) => piece.name === "Bird row");
    expect(LINES.map(idOf)).toEqual(row?.layers.map((layer) => layer.id));
    LINES.forEach((line, at) => {
      const { layer, in: _, ...rest } = JSON.parse(line) as Record<string, unknown>;
      expect({ id: layer, ...rest }).toEqual(row?.layers[at]?.keys);
    });
  });
});

describe("a page's own words", () => {
  it("has one address, for browsers and for search", () => {
    const { meta, links } = about("Help", "How to.", "/help");
    expect(links).toEqual([{ rel: "canonical", href: `${SITE}/help` }]);
    expect(meta).toEqual([
      { title: "Help" },
      { name: "description", content: "How to." },
      { property: "og:url", content: "https://zoba.dev/help" },
    ]);
  });
});
