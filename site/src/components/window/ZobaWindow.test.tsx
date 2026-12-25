//
//  Zoba
//  ZobaWindow.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { ANSWERED, ASKED, LAST, REMARK, STEPS, focus, sentence, shown } from "../../lib/replay";
import { prefers, putAt, watchSize, watchView } from "../../test/browser";
import { ZobaWindow } from "./ZobaWindow";
import { GROWING, wayOf } from "./useHistory";

const list = () => screen.getByRole("radiogroup", { name: /^Last changes/ });
const changes = () => within(list()).getAllByRole("radio") as HTMLInputElement[];
/** The row of a change, and the change that is picked. */
const change = (n: number) => changes().find((own) => own.value === String(n)) as HTMLInputElement;
const row = (n: number) => change(n).closest("label") as HTMLElement;
const picked = () => Number(changes().find((own) => own.checked)?.value);
const goTo = (n: number) => fireEvent.click(change(n));
const canvas = () => document.querySelector(".w-canvas") as HTMLElement;
const names = () => [...document.querySelectorAll(".w-name")].map((own) => own.textContent);
const isOn = () => Number(list().querySelector<HTMLElement>('[data-is-shown="true"] input')?.getAttribute("value"));
const count = () => list().parentElement?.querySelector(".w-title span")?.textContent;
/** A layer in the list, and the way back from what is said about it. */
const layer = (name: string) => within(document.querySelector(".w-side") as HTMLElement).getByRole("button", { name });
const back = () => screen.getByRole("button", { name: "Back to the last changes" });
const pass = (time: number) => act(() => vi.advanceTimersByTime(time));

/** Lays the page out so that a unit of the design is a pixel, with its corner at 100, 50. */
function layOut() {
  putAt(document.querySelector(".w-page") as Element, { x: 100, y: 50, w: 1, h: 1 });
}

/** The mouse at a place of the design. */
const mouse = (x: number, y: number) => ({ clientX: 100 + x, clientY: 50 + y, button: 0, pointerType: "mouse" });

beforeEach(() => {
  prefers({});
});

describe("the last changes", () => {
  it("are all there, the newest first, with who made each", () => {
    render(<ZobaWindow />);
    expect(changes().map((own) => Number(own.value))).toEqual(STEPS.map((own) => own.n).toReversed());
    expect(row(12)).toHaveTextContent(`You ${sentence(STEPS[11] as (typeof STEPS)[number])}`);
    expect(row(14).dataset.who).toBe("Codex");
    expect([picked(), count()]).toEqual([LAST, "28"]);
    expect(names()).toEqual(["Bird row", "Button", "Status bar", "Tab bar", "Today", "Roller", "Poster"]);
  });

  it("show the design as it was after the one that is picked", () => {
    render(<ZobaWindow />);
    goTo(12);
    expect(count()).toBe("12 of 28");
    expect(names()).not.toContain("Poster");
    // What a person changes is held by handles, what an agent changes glows.
    expect(document.querySelector('.w-pick[data-who="You"]')).toBeInTheDocument();
    goTo(13);
    expect(document.querySelectorAll('.w-touch[data-who="Claude"]').length).toBeGreaterThan(0);
    goTo(1);
    expect(names()).toEqual([]);
    goTo(LAST);
    expect(names()).toContain("Poster");
  });

  it("show it beforehand while the mouse goes over them, and go back afterwards", () => {
    render(<ZobaWindow />);
    goTo(20);
    fireEvent.pointerEnter(row(6), { pointerType: "mouse" });
    expect([count(), picked()]).toEqual(["6 of 28", 20]);
    // The list marks what is on the canvas, and not what was picked before.
    expect(isOn()).toBe(6);
    expect(names()).not.toContain("Roller");
    // What came after it is still to come.
    expect([row(6), row(7), row(28)].map((own) => own.dataset.isLater)).toEqual(["false", "true", "true"]);
    fireEvent.pointerEnter(row(5), { pointerType: "mouse" });
    expect(count()).toBe("5 of 28");
    fireEvent.pointerLeave(list());
    expect([count(), isOn()]).toEqual(["20 of 28", 20]);
  });

  it("wait for a finger to pick one", () => {
    render(<ZobaWindow />);
    fireEvent.pointerEnter(row(6), { pointerType: "touch" });
    expect(count()).toBe("28");
  });

  it("have the comment until it is answered, and then the answer", () => {
    render(<ZobaWindow />);
    const talk = () => document.querySelector(".w-talk")?.textContent;
    const boxes = () => document.querySelectorAll(".w-pick").length;
    goTo(ASKED);
    expect(talk()).toBe(`You ${REMARK.words}`);
    // It was written about the poster, which didn't change.
    expect(boxes()).toBe(0);
    goTo(ANSWERED);
    expect(talk()).toBe(`Claude ${REMARK.answer}`);
    goTo(LAST);
    expect(talk()).toBeUndefined();
    expect(boxes()).toBe(1);
  });

  it("have what is said about the poster under it", () => {
    render(<ZobaWindow />);
    goTo(ANSWERED);
    const talk = document.querySelector<HTMLElement>(".w-talk");
    const poster = shown(ANSWERED).find((piece) => piece.id === REMARK.on);
    expect(poster).toBeDefined();
    expect(Number(talk?.style.getPropertyValue("--end"))).toBe((poster?.y ?? 0) + (poster?.h ?? 0));
  });
});

describe("the design drawing itself", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  const isGrowing = () => list().parentElement?.dataset.isGrowing === "true";
  /** Lets it draw itself, and says which changes were shown and how long it took. */
  const watch = () => {
    const seen = [Number(changes()[0]?.value)];
    let time = 0;
    for (; isGrowing() && time < 20_000; time += 20) {
      pass(20);
      const newest = Number(changes()[0]?.value);
      if (newest !== seen.at(-1)) seen.push(newest);
    }
    return { seen, time };
  };

  it("begins once enough of the canvas is in view, and shows every change", () => {
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(0.1));
    expect([picked(), isGrowing(), view.isWatched()]).toEqual([LAST, false, true]);
    act(() => view.see(0.6));
    expect([picked(), isGrowing(), view.isWatched()]).toEqual([1, true, false]);
    // Each change comes in at the top of the list.
    expect(changes()).toHaveLength(1);
    const { seen, time } = watch();
    expect(seen).toEqual(STEPS.map((own) => own.n));
    expect([picked(), changes().length]).toEqual([LAST, LAST]);
    // Anything longer would need a way to stop it.
    expect(time).toBeLessThan(5_000);
    expect(time).toBeGreaterThan(GROWING - 100);
  });

  it("goes through the three screens on a phone, which has no room for all of them", () => {
    prefers({ narrow: true });
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(1));
    expect(changes()).toHaveLength(1);
    const { seen, time } = watch();
    expect(seen).toEqual([13, 20, 21, 23, 24, 25, 26, 27, 28]);
    expect([...new Set(seen.map((n) => focus(n)?.name))]).toEqual(["Today", "Roller", "Poster"]);
    expect(time).toBeLessThan(5_000);
    expect(changes()).toHaveLength(LAST);
  });

  it("has one more row for each change that comes in, also on a phone", () => {
    prefers({ narrow: true });
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(1));
    for (let length = 1; isGrowing(); pass(20)) {
      expect(changes().length - length).toBeLessThanOrEqual(1);
      length = changes().length;
    }
  });

  it.each([true, false])("takes its time in all, whatever the screen is like (a phone: %s)", (isNarrow) => {
    const way = wayOf(isNarrow);
    expect(way.at(-1)?.n).toBe(LAST);
    expect(way.map((own) => own.n)).toEqual(way.map((own) => own.n).toSorted((a, b) => a - b));
    const time = way.slice(0, -1).reduce((sum, own) => sum + own.time, 0);
    expect(time).toBeCloseTo(GROWING, 6);
  });

  it("begins on a low screen too, where half of the canvas is never in view", () => {
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(1_000);
    vi.stubGlobal("innerHeight", 375);
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(0.2));
    expect(isGrowing()).toBe(false);
    act(() => view.see(0.3));
    expect(isGrowing()).toBe(true);
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("leaves it to whoever has picked a change or a layer already", () => {
    const view = watchView();
    render(<ZobaWindow />);
    goTo(5);
    act(() => view.see(1));
    pass(10_000);
    expect(picked()).toBe(5);
  });

  it.each<[string, () => void, number]>([
    ["picks a change", () => goTo(1), 1],
    ["goes over the changes", () => fireEvent.pointerEnter(row(2), { pointerType: "mouse" }), 5],
  ])("ends where it is when somebody %s", (_, use, n) => {
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(1));
    for (let n = 1; n < 5; n += 1) pass(GROWING / (LAST - 1) + 1);
    use();
    expect(isGrowing()).toBe(false);
    pass(10_000);
    expect(picked()).toBe(n);
    expect(changes()).toHaveLength(LAST);
  });

  it("ends where it is when somebody selects a layer", () => {
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(1));
    pass(GROWING / (LAST - 1) + 1);
    fireEvent.click(layer("Bird row"));
    pass(10_000);
    fireEvent.click(back());
    expect(picked()).toBe(2);
  });

  it("doesn't happen for whoever wants less motion", () => {
    prefers({ still: true });
    const view = watchView();
    render(<ZobaWindow />);
    expect(view.isWatched()).toBe(false);
  });
});

describe("looking at layers", () => {
  it("selects one from the list, says what it is made of, and lets go of it again", () => {
    render(<ZobaWindow />);
    fireEvent.click(layer("Today"));
    const own = layer("Today");
    expect(own).toHaveAttribute("aria-pressed", "true");
    // It opens, so the way goes on down.
    expect(screen.queryByText("Size and place")).toBeInTheDocument();
    expect(document.querySelector(".w-pick span")).toHaveTextContent("402 × 874");
    fireEvent.click(own);
    expect(own).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByText("Size and place")).toBeNull();
  });

  it("goes back to the changes with a button or with Escape", () => {
    render(<ZobaWindow />);
    for (const leave of [
      () => fireEvent.click(back()),
      () => fireEvent.keyDown(layer("Poster"), { key: "Escape" }),
    ]) {
      fireEvent.click(layer("Poster"));
      expect(screen.queryByRole("radiogroup")).toBeNull();
      leave();
      expect(list()).toBeInTheDocument();
    }
  });

  it("selects what is under the mouse, and shows it beforehand", () => {
    render(<ZobaWindow />);
    layOut();
    // The large title of the first screen.
    const title = mouse(100, 140);
    fireEvent.pointerMove(canvas(), title);
    expect(document.querySelector(".w-over")).toHaveStyle({ left: "20px", top: "97px" });
    fireEvent.click(canvas(), title);
    expect(document.querySelector(".w-over")).toBeNull();
    const right = document.querySelectorAll<HTMLElement>(".w-side")[1] as HTMLElement;
    expect(within(right).getByText("Title")).toBeInTheDocument();
    expect(within(right).getByText("Wix Madefor Display")).toBeInTheDocument();
    // The free page around the screens lets go of it.
    fireEvent.click(canvas(), mouse(440, 300));
    expect(within(right).queryByText("Title")).toBeNull();
  });

  it("shows nothing beforehand for a finger, and forgets it when the mouse leaves", () => {
    render(<ZobaWindow />);
    layOut();
    fireEvent.pointerMove(canvas(), { ...mouse(100, 140), pointerType: "touch" });
    expect(document.querySelector(".w-over")).toBeNull();
    fireEvent.pointerMove(canvas(), mouse(100, 140));
    fireEvent.pointerLeave(canvas());
    expect(document.querySelector(".w-over")).toBeNull();
    // Something that was dragged to it from elsewhere, or the other button of the mouse.
    fireEvent.pointerUp(canvas(), mouse(100, 140));
    fireEvent.contextMenu(canvas(), { ...mouse(100, 140), button: 2 });
    expect(screen.queryByText("Size and place")).toBeNull();
  });

  it("turns the frame around a layer that is turned", () => {
    render(<ZobaWindow />);
    fireEvent.click(layer("Poster"));
    layOut();
    fireEvent.click(canvas(), mouse(964 + 300, 480));
    expect(document.querySelector<HTMLElement>(".w-pick")?.style.rotate).toBe("-7deg");
  });
});

describe("the way around on a phone", () => {
  const places = () => within(screen.getByRole("group", { name: "Go to" })).queryAllByRole("button");
  const here = () => places().find((own) => own.getAttribute("aria-current") === "true")?.textContent;
  /** What is in the middle of a phone's canvas, across the page. */
  const middle = () => Number(canvas().style.getPropertyValue("--fx")) + 330;

  it("leads to each screen, and to the row with the other components", () => {
    render(<ZobaWindow />);
    expect(places().map((own) => own.textContent)).toEqual(["Bird row", "Today", "Roller", "Poster"]);
    expect([here(), middle()]).toEqual(["Poster", 964 + 310]);
    fireEvent.click(screen.getByText("Roller", { selector: ".w-places button" }));
    expect([here(), middle(), picked()]).toEqual(["Roller", 482 + 201, LAST]);
    fireEvent.click(screen.getByText("Bird row", { selector: ".w-places button" }));
    expect([here(), middle()]).toEqual(["Bird row", 181]);
  });

  it("goes back to where the work is as soon as another change is picked", () => {
    render(<ZobaWindow />);
    goTo(20);
    expect(here()).toBe("Roller");
    fireEvent.click(screen.getByText("Today", { selector: ".w-places button" }));
    expect(here()).toBe("Today");
    goTo(26);
    expect(here()).toBe("Poster");
    // What isn't there yet can't be gone to.
    goTo(12);
    expect(places().map((own) => own.textContent)).toEqual(["Bird row", "Today"]);
    goTo(1);
    expect(places()).toHaveLength(0);
  });

  it("ends the drawing, because somebody wants to look at something", () => {
    vi.useFakeTimers();
    prefers({ narrow: true });
    const view = watchView();
    render(<ZobaWindow />);
    act(() => view.see(1));
    expect(here()).toBe("Today");
    fireEvent.click(screen.getByText("Bird row", { selector: ".w-places button" }));
    pass(10_000);
    expect([here(), picked()]).toEqual(["Bird row", 13]);
  });
});

describe("the window itself", () => {
  it("changes the design to dark and back", () => {
    render(<ZobaWindow />);
    const button = screen.getByRole("button", { name: "Mode: light. Show the design in the dark." });
    const design = document.querySelector(".w-page .shiri");
    expect(design).toHaveAttribute("data-mode", "auto");
    fireEvent.click(button);
    expect(button).toHaveAccessibleName("Mode: dark. Show the design in the light.");
    expect(design).toHaveAttribute("data-mode", "dark");
    fireEvent.click(button);
    expect(design).toHaveAttribute("data-mode", "light");
  });

  it("follows the computer until somebody chooses", () => {
    const computer = prefers({});
    render(<ZobaWindow />);
    const button = screen.getByRole("button", { name: "Mode: light. Show the design in the dark." });
    act(() => computer.turnDark());
    expect(button).toHaveAccessibleName("Mode: dark. Show the design in the light.");
  });

  it("says how large the design is shown", () => {
    const size = watchSize();
    render(<ZobaWindow />);
    putAt(document.querySelector(".w-page") as Element, { x: 0, y: 0, w: 0.634, h: 1 });
    act(() => size.change());
    expect(document.querySelector(".w-foot")).toHaveTextContent("63%");
    putAt(document.querySelector(".w-page") as Element, { x: 0, y: 0, w: 0, h: 0 });
    act(() => size.change());
    expect(document.querySelector(".w-foot")).toHaveTextContent("63%");
  });
});
