//
//  Zoba
//  start.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { toStart } from "./start";

describe("the start of a page", () => {
  afterEach(() => {
    document.body.replaceChildren();
  });

  it("is where the keyboard goes on after a link", () => {
    document.body.innerHTML = '<a href="/">Zoba</a><main id="main"><a href="/help">Help</a></main>';
    document.querySelector<HTMLElement>("a")?.focus();
    toStart();
    expect(document.activeElement?.id).toBe("main");
    // Nobody comes past it with the Tab key.
    expect(document.activeElement).toHaveAttribute("tabindex", "-1");
  });

  it("stays where it is on a page without one", () => {
    document.body.innerHTML = '<a href="/">Zoba</a>';
    document.querySelector<HTMLElement>("a")?.focus();
    toStart();
    expect(document.activeElement?.tagName).toBe("A");
  });
});
