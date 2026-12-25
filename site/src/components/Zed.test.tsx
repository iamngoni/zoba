//
//  Zoba
//  Zed.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { act, fireEvent, render, screen } from "@testing-library/react";
import { MENDING, TALL, TUGGING, WIDE } from "../lib/zed";
import { prefers, putAt } from "../test/browser";
import { Zed } from "./Zed";

const corner = (name: string) => screen.getByRole("button", { name: new RegExp(`the ${name} corner`) });
/** Where something is, in parts of a hundred of the drawing. */
const at = (element: Element | null) => {
  const { left, top } = (element as HTMLElement).style;
  return [Number.parseFloat(left), Number.parseFloat(top)] as const;
};
const pointer = (who: string) => document.querySelector(`.pointer[data-who="${who}"]`);
const pass = (time: number) => act(() => vi.advanceTimersByTime(time));

/** Takes a corner with the mouse, as wide as the drawing is on the screen. */
function hold(button: HTMLElement) {
  button.setPointerCapture = vi.fn();
  putAt(button.parentElement as HTMLElement, { x: 0, y: 0, w: WIDE.w + WIDE.pen, h: WIDE.h + WIDE.pen });
  fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientX: 500, clientY: 500 });
}

beforeEach(() => {
  vi.useFakeTimers();
  prefers({});
  render(<Zed shape={WIDE} />);
});

describe("the headline's Z", () => {
  it("draws itself once, and says what its corners do", () => {
    const drawing = document.querySelector(".zed");
    expect(drawing).toHaveAttribute("data-new", "true");
    pass(3_000);
    expect(drawing).toHaveAttribute("data-new", "false");
    expect(screen.getAllByRole("button")).toHaveLength(4);
    expect(corner("lower right")).toHaveAccessibleName(
      "Move the lower right corner of the Z with the arrow keys. Codex brings it back.",
    );
  });

  it("has Claude pull its corner once, so that everybody sees that they can be pulled", () => {
    const button = corner("upper right");
    const [home, others] = [at(button), () => ["upper left", "lower left", "lower right"].map((name) => at(corner(name)))];
    const rest = others();
    pass(2_290);
    expect(at(button)).toEqual(home);
    pass(TUGGING / 2);
    expect(at(button)[0]).toBeLessThan(home[0]);
    expect(at(button)[1]).toBeGreaterThan(home[1]);
    expect(at(pointer("Claude"))).toEqual(at(button));
    expect(others()).toEqual(rest);
    pass(TUGGING / 2 + 50);
    expect([at(button), at(pointer("Claude"))]).toEqual([home, home]);
    // Everything that moves by itself is over before five seconds are, and doesn't come again.
    pass(60_000);
    expect(at(button)).toEqual(home);
  });

  it("doesn't pull a corner by itself once somebody has done it, or wants less motion", () => {
    fireEvent.keyDown(corner("lower left"), { key: "ArrowRight" });
    const home = at(corner("upper right"));
    pass(2_300 + TUGGING / 2);
    expect(at(corner("upper right"))).toEqual(home);
    prefers({ still: true });
    render(<Zed shape={TALL} className="own" />);
    const own = document.querySelectorAll(".zed.own .corner")[1] as Element;
    const before = at(own);
    pass(2_300 + TUGGING / 2);
    expect(at(own)).toEqual(before);
  });

  it("lets go when somebody takes one of its corners, and brings both back", () => {
    const [left, right] = [corner("upper left"), corner("upper right")];
    const home = [at(left), at(right)];
    pass(2_300 + TUGGING / 2);
    const half = at(right);
    expect(half).not.toEqual(home[1]);
    fireEvent.keyDown(left, { key: "ArrowDown" });
    pass(300);
    expect(at(right)).toEqual(half);
    pass(900 + 2 * MENDING + 200);
    expect([at(left), at(right)]).toEqual(home);
  });

  it("lets a corner be pulled, and has the agent whose corner it is bring it back", () => {
    const button = corner("upper left");
    const home = at(button);
    hold(button);
    fireEvent.pointerMove(button, { clientX: 560, clientY: 540 });
    const away = at(button);
    expect(away[0]).toBeGreaterThan(home[0]);
    expect(away[1]).toBeGreaterThan(home[1]);
    expect(at(pointer("You"))).toEqual(away);

    fireEvent.pointerUp(button);
    expect(pointer("You")).toBeNull();
    const rest = at(pointer("Claude"));
    pass(700);
    expect(at(pointer("Claude"))).not.toEqual(rest);
    pass(MENDING);
    expect(at(button)).toEqual(home);
    expect(at(pointer("Claude"))).toEqual(rest);
  });

  it("follows no other button of the mouse, and no pointer that only passes", () => {
    const button = corner("upper right");
    const home = at(button);
    button.setPointerCapture = vi.fn();
    fireEvent.pointerDown(button, { button: 2, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(button, { clientX: 90, clientY: 90 });
    fireEvent.pointerUp(button);
    expect(at(button)).toEqual(home);
    expect(pointer("You")).toBeNull();
  });

  it("moves a corner with the arrow keys, and leaves other keys to the browser", () => {
    const button = corner("lower left");
    const home = at(button);
    expect(fireEvent.keyDown(button, { key: "ArrowRight" })).toBe(false);
    const once = at(button);
    fireEvent.keyDown(button, { key: "ArrowRight" });
    fireEvent.keyDown(button, { key: "ArrowUp" });
    expect(once[0]).toBeGreaterThan(home[0]);
    expect(at(button)[0]).toBeGreaterThan(once[0]);
    expect(at(button)[1]).toBeLessThan(home[1]);
    expect(fireEvent.keyDown(button, { key: "Tab" })).toBe(true);
    pass(900 + MENDING + 100);
    expect(at(button)).toEqual(home);
  });

  it("has both of an agent's corners brought back, one after the other", () => {
    const [left, right] = [corner("upper left"), corner("upper right")];
    const home = [at(left), at(right)];
    fireEvent.keyDown(left, { key: "ArrowDown" });
    fireEvent.keyDown(right, { key: "ArrowDown" });
    pass(900 + MENDING + 50);
    expect(at(left)).toEqual(home[0]);
    expect(at(right)).not.toEqual(home[1]);
    pass(MENDING + 100);
    expect([at(left), at(right)]).toEqual(home);
  });

  it("can be taken again while it is on its way home", () => {
    const button = corner("lower right");
    hold(button);
    fireEvent.pointerMove(button, { clientX: 440, clientY: 470 });
    fireEvent.pointerUp(button);
    pass(260 + 600);
    const half = at(button);
    hold(button);
    pass(MENDING * 2);
    expect(at(button)).toEqual(half);
  });

  it("goes home without a journey for whoever wants less motion", () => {
    prefers({ still: true });
    const button = corner("upper right");
    const [home, rest] = [at(button), at(pointer("Claude"))];
    fireEvent.keyDown(button, { key: "ArrowLeft" });
    pass(899);
    expect(at(button)).not.toEqual(home);
    pass(1);
    expect(at(button)).toEqual(home);
    expect(at(pointer("Claude"))).toEqual(rest);
  });

  it("leaves nothing running when the page is left", () => {
    const { unmount } = render(<Zed shape={TALL} className="own" />);
    const button = document.querySelector<HTMLElement>(".zed.own .corner");
    if (button) fireEvent.keyDown(button, { key: "ArrowRight" });
    pass(1_000);
    const before = vi.getTimerCount();
    unmount();
    expect(vi.getTimerCount()).toBeLessThan(before);
    expect(() => pass(MENDING)).not.toThrow();
  });
});
