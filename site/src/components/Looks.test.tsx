//
//  Zoba
//  Looks.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { LOOKS, type Look, USUAL, loadLook } from "../lib/looks";
import { clipboard, prefers } from "../test/browser";
import { Looks } from "./Looks";

let look: Look;
beforeAll(async () => {
  look = await loadLook("velvet");
});
beforeEach(() => {
  prefers({});
});

const show = (more: Partial<Parameters<typeof Looks>[0]> = {}) => {
  const onPick = vi.fn();
  render(<Looks look={look} wanted={look.name} hasFailed={false} onPick={onPick} {...more} />);
  return onPick;
};
const tab = (name: string) => screen.getByRole("tab", { name });

describe("the thirty looks", () => {
  it("are all there to pick, with the one that is on", () => {
    const onPick = show();
    const names = within(screen.getByRole("group", { name: "Look" })).getAllByRole("radio");
    expect(names).toHaveLength(LOOKS.length);
    expect(screen.getByRole("radio", { name: "Velvet" })).toBeChecked();
    fireEvent.click(screen.getByRole("radio", { name: "Poster" }));
    expect(onPick).toHaveBeenCalledExactlyOnceWith("poster");
  });

  it("loads one as soon as the mouse is on its name", () => {
    show();
    expect(() => fireEvent.pointerEnter(screen.getByText("Poster"))).not.toThrow();
  });

  it("puts the look on this part of the page, and says what it is", () => {
    show();
    const section = document.querySelector("#looks");
    expect(section?.querySelector("style")?.textContent).toContain(`--ground:${look.light.ground}`);
    expect(screen.getByRole("heading", { name: "Velvet" })).toBeInTheDocument();
    expect(screen.getByText(look.what)).toBeInTheDocument();
    expect(screen.getAllByRole("img").map((own) => own.getAttribute("aria-label"))).toEqual([
      "The bird book’s first screen in the look Velvet",
      "Its page about the lilac-breasted roller in the look Velvet",
    ]);
  });

  it("can be seen in the dark", () => {
    show();
    const section = document.querySelector("#looks");
    fireEvent.click(screen.getByRole("button", { name: "Show it in the dark" }));
    expect(section).toHaveAttribute("data-mode", "dark");
    fireEvent.click(screen.getByRole("button", { name: "Show it in the light" }));
    expect(section).toHaveAttribute("data-mode", "light");
  });

  it("says which one is on to those who can't see it, and nothing more", () => {
    show();
    expect(screen.getByRole("status").textContent).toBe("The look Velvet is on.");
    // Its description and the button in it aren't read out again and again.
    expect(document.querySelector(".looks-about")?.closest("[aria-live]")).toBeNull();
    expect(document.querySelectorAll(".looks-about [aria-live]")).toHaveLength(0);
  });

  it("says when one didn't load, with a way to it that always works", () => {
    show({ wanted: "poster", hasFailed: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Poster didn’t load");
    expect(screen.getByRole("link", { name: "open the page with it" })).toHaveAttribute("href", "/?look=poster#looks");
    // The one that is on stays on.
    expect(screen.getByRole("heading", { name: "Velvet" })).toBeInTheDocument();
  });

  it("brings the picked name into view where the names are a row to swipe", () => {
    vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockReturnValue(900);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(function (this: HTMLElement) {
      return this.tagName === "FIELDSET" ? 300 : 100;
    });
    show();
    expect(screen.getByRole("group", { name: "Look" }).scrollLeft).toBe(800);
    vi.restoreAllMocks();
  });
});

describe("the code of a look", () => {
  afterEach(() => {
    Reflect.deleteProperty(navigator, "clipboard");
  });

  it("is there in five languages", () => {
    show();
    const code = () => screen.getByRole("tabpanel");
    expect(screen.getAllByRole("tab").map((own) => own.textContent)).toEqual(["CSS", "Tailwind", "Swift", "Dart", "Rust"]);
    expect(code().textContent).toBe(look.code.css);
    for (const [name, id] of [
      ["Tailwind", "tailwind"],
      ["Swift", "swift"],
      ["Dart", "dart"],
      ["Rust", "rust"],
    ] as const) {
      fireEvent.click(tab(name));
      expect(code().textContent).toBe(look.code[id]);
      expect(code()).toHaveAccessibleName(name);
    }
  });

  const values = () => document.querySelector("[data-from]")?.nextElementSibling?.textContent ?? "";

  it("opens where the values begin, also in the languages that start with something else", () => {
    show();
    for (const [name, starts] of [
      ["Swift", "    static let light"],
      ["Dart", "  static const light"],
      ["Rust", "    pub const LIGHT"],
    ] as const) {
      fireEvent.click(tab(name));
      expect(values().startsWith(starts)).toBe(true);
    }
  });

  it("opens at the values for the dark while the look is shown in the dark", () => {
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
      return this.dataset.from === undefined ? 40 : 640;
    });
    show();
    const code = () => screen.getByRole("tabpanel");
    const ground = (look.dark.ground as string).slice(1);
    const [red, green, blue] = [0, 2, 4].map((at) => Number.parseInt(ground.slice(at, at + 2), 16));
    expect(code().scrollTop).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Show it in the dark" }));
    for (const [name, starts, id] of [
      ["CSS", '[data-mode="dark"]', "css"],
      ["Tailwind", '[data-mode="dark"]', "tailwind"],
      ["Swift", "    static let dark", "swift"],
      ["Dart", "  static const dark", "dart"],
      ["Rust", "    pub const DARK", "rust"],
    ] as const) {
      fireEvent.click(tab(name));
      expect(values().startsWith(starts)).toBe(true);
      expect(values()).toContain(id === "swift" ? `red: ${red} / 255, green: ${green} / 255, blue: ${blue} / 255` : ground);
      expect(code().textContent).toBe(look.code[id]);
      expect(code().scrollTop).toBe(592);
    }
    fireEvent.click(tab("CSS"));
    fireEvent.click(screen.getByRole("button", { name: "Show it in the light" }));
    expect([values() === look.code.css, code().scrollTop]).toEqual([true, 0]);
    vi.restoreAllMocks();
  });

  it("changes its language with the arrow keys, around both ends", () => {
    show();
    const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });
    tab("CSS").focus();
    press("ArrowLeft");
    expect(tab("Rust")).toHaveFocus();
    expect(tab("Rust")).toHaveAttribute("aria-selected", "true");
    press("ArrowRight");
    expect(tab("CSS")).toHaveFocus();
    press("ArrowRight");
    expect(tab("Tailwind")).toHaveFocus();
    expect(screen.getAllByRole("tab").filter((own) => own.tabIndex === 0)).toEqual([tab("Tailwind")]);
    expect(press("Enter")).toBe(true);
  });

  it("copies the one that is shown", async () => {
    const copied = clipboard(true);
    show();
    fireEvent.click(tab("Dart"));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Copy the variables as Dart" })));
    expect(copied).toEqual([look.code.dart]);
  });

  it("starts with the usual look for an address without one", async () => {
    show({ look: await loadLook(USUAL), wanted: USUAL });
    expect(screen.getByRole("heading", { name: "Current" })).toBeInTheDocument();
  });
});
