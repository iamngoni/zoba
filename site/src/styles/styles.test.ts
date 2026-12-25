//
//  Zoba
//  styles.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// All styles end up in one file. A name that two of them give to something
// else means what the last one says, everywhere and without a word about it.
const files = import.meta.glob<string>("./*.css", { query: "?raw", import: "default", eager: true });
const all = Object.values(files).join("\n").replace(/\/\*[\s\S]*?\*\//g, "");
const found = (what: RegExp) => [...all.matchAll(what)].map(([, name]) => name as string);

describe("the styles", () => {
  it("give every movement a name of its own", () => {
    const names = found(/@keyframes\s+([\w-]+)/g);
    expect(names.length).toBeGreaterThan(3);
    expect(names.toSorted()).toEqual([...new Set(names)].toSorted());
  });

  it("have every movement they ask for, and ask for every one they have", () => {
    const wanted = found(/\banimation:\s*([\w-]+)/g).filter((name) => name !== "none");
    expect([...new Set(wanted)].toSorted()).toEqual(found(/@keyframes\s+([\w-]+)/g).toSorted());
  });

  it("know every colour of the site that is asked for", () => {
    const known = new Set(found(/(--c-[\w-]+)\s*:/g));
    expect(known.size).toBeGreaterThan(20);
    for (const name of found(/var\((--c-[\w-]+)/g)) expect(known).toContain(name);
  });
});
