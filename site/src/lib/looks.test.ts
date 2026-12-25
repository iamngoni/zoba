//
//  Zoba
//  looks.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { LANGUAGES, LOOKS, type Look, USUAL, lettersOf, loadLook, lookNamed, rulesOf } from "./looks";
import { VARIABLES } from "./variables";

const look: Look = {
  name: "test",
  title: "Test",
  what: "",
  feels: "",
  idea: "",
  not: "",
  fonts: [
    ["Lora", 700],
    ["Red Hat Mono", 400],
  ],
  light: { ground: "#FFFFFF", "font-text": '"Lora", serif' },
  dark: { ground: "#0B1210" },
  code: { css: "", tailwind: "", swift: "", dart: "", rust: "" },
};

/** Gives the page typefaces that load the way a test wants. */
function withFonts(load: (font: string) => Promise<unknown>) {
  const own = vi.fn(load);
  Object.defineProperty(document, "fonts", { configurable: true, value: { load: own } });
  return own;
}

describe("the looks", () => {
  afterEach(() => {
    Reflect.deleteProperty(document, "fonts");
  });

  it("are thirty, each with everything the page says about it", async () => {
    expect(LOOKS).toHaveLength(30);
    const usual = (await loadLook(USUAL)).light;
    for (const { name, title } of LOOKS) {
      const own = await loadLook(name);
      expect([own.name, own.title]).toEqual([name, title]);
      for (const words of [own.what, own.idea, own.not]) expect(words.length).toBeGreaterThan(20);
      for (const { id } of LANGUAGES) expect(own.code[id].length).toBeGreaterThan(200);
      expect(own.fonts.length).toBeGreaterThan(0);
      // Every look sets the same variables, so that nothing of the last one stays.
      expect(Object.keys(own.light)).toEqual(Object.keys(usual));
      for (const dark of Object.keys(own.dark)) expect(own.light).toHaveProperty([dark]);
    }
  });

  it("start with the one the window shows", async () => {
    const { light, dark } = await loadLook(USUAL);
    for (const own of VARIABLES.filter((own) => own.light.startsWith("#"))) {
      expect(light[own.name]).toBe(own.light);
      expect(dark[own.name]).toBe(own.dark);
    }
  });

  it("take anything unknown in an address for the usual one", () => {
    expect(lookNamed("velvet")).toBe("velvet");
    fc.assert(
      fc.property(fc.anything(), (name) => {
        expect(LOOKS.some((own) => own.name === lookNamed(name))).toBe(true);
      }),
    );
    for (const name of [undefined, null, "", "Velvet", "__proto__", "../secrets", ["velvet"]]) expect(lookNamed(name)).toBe(USUAL);
  });
});

describe("a look as rules for one place", () => {
  it("has light ones, dark ones, and those for whoever hasn't chosen", () => {
    const style = document.head.appendChild(document.createElement("style"));
    style.textContent = rulesOf(look, ".looks");
    const [light, dark, auto] = [...(style.sheet?.cssRules ?? [])] as [CSSStyleRule, CSSStyleRule, CSSMediaRule];
    expect([light.selectorText, dark.selectorText]).toEqual([".looks", '.looks[data-mode="dark"]']);
    expect(light.style.getPropertyValue("--font-text")).toMatch(/^"Lora", ?serif$/);
    expect(light.style.getPropertyValue("--ground")).toBe("#FFFFFF");
    expect(dark.style.getPropertyValue("--ground")).toBe("#0B1210");
    expect(auto.media.mediaText).toMatch(/prefers-color-scheme: ?dark/);
    expect((auto.cssRules[0] as CSSStyleRule).selectorText).toBe('.looks[data-mode="auto"]');
    style.remove();
  });

  it("can't end its rule or its element early", async () => {
    for (const { name } of LOOKS) {
      const { light, dark } = await loadLook(name);
      for (const [own, value] of [...Object.entries(light), ...Object.entries(dark)]) {
        expect(own).toMatch(/^[a-z][a-z-]*$/);
        expect(value).not.toMatch(/[{};<>]/);
      }
    }
  });
});

describe("waiting for a look's letters", () => {
  afterEach(() => {
    Reflect.deleteProperty(document, "fonts");
  });

  it("asks for each of its typefaces", async () => {
    const load = withFonts(() => Promise.resolve([]));
    await lettersOf(look);
    expect(load.mock.calls).toEqual([['700 16px "Lora"'], ['400 16px "Red Hat Mono"']]);
  });

  it("doesn't mind one that can't be loaded, or a browser that can't say", async () => {
    withFonts(() => Promise.reject(new Error("offline")));
    await expect(lettersOf(look)).resolves.toBeUndefined();
    Reflect.deleteProperty(document, "fonts");
    await expect(lettersOf(look)).resolves.toBeUndefined();
  });

  it("goes on without them after a while", async () => {
    vi.useFakeTimers();
    withFonts(() => new Promise(() => {}));
    const done = vi.fn();
    void lettersOf(look).then(done);
    await vi.advanceTimersByTimeAsync(1_100);
    expect(done).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(200);
    expect(done).toHaveBeenCalledOnce();
  });
});
