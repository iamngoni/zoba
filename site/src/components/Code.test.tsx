//
//  Zoba
//  Code.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { act, fireEvent, render, screen } from "@testing-library/react";
import fc from "fast-check";
import { clipboard } from "../test/browser";
import { Breaking, Code, CopyButton } from "./Code";

describe("code on the page", () => {
  it("reads as the code it is, with a swatch before each colour", () => {
    const code = '--ink: #0B1512; /* Words */ update("Bee-eater", { y: 168 });';
    const { container } = render(<Code code={code} />);
    expect(container.textContent).toBe(code);
    const swatch = container.querySelector<HTMLElement>(".code-swatch");
    expect(swatch?.style.background).toBe("rgb(11, 21, 18)");
    expect(container.querySelector('[data-sort="text"]')?.textContent).toBe('"Bee-eater"');
  });

  it("lets a long line go on below after any comma, and changes no letter", () => {
    fc.assert(
      fc.property(fc.array(fc.constantFrom(",", "a", '"', ":", "1", " "), { maxLength: 30 }), (letters) => {
        const text = letters.join("");
        const { container, unmount } = render(<Breaking text={text} />);
        expect(container.textContent).toBe(text);
        expect(container.querySelectorAll("wbr").length).toBeGreaterThanOrEqual(letters.filter((one) => one === ",").length);
        unmount();
      }),
    );
  });

  it("breaks only what is allowed to", () => {
    const { container } = render(<Code code='{"a":1,"b":2}' />);
    expect(container.querySelector("wbr")).toBeNull();
    const { container: broken } = render(<Code code='{"a":1,"b":2}' breaks />);
    expect(broken.querySelector("wbr")).not.toBeNull();
    expect(broken.textContent).toBe('{"a":1,"b":2}');
  });
});

describe("the button that copies", () => {
  afterEach(() => {
    Reflect.deleteProperty(navigator, "clipboard");
  });

  const press = async () => {
    await act(async () => {
      fireEvent.click(screen.getByRole("button"));
      await Promise.resolve();
    });
  };

  it("copies, says so, and can be pressed again", async () => {
    vi.useFakeTimers();
    const copied = clipboard(true);
    render(<CopyButton text="zoba connect" what="the command" />);
    expect(screen.getByRole("button")).toHaveAccessibleName("Copy the command");
    await press();
    expect(copied).toEqual(["zoba connect"]);
    expect(screen.getByRole("button")).toHaveAccessibleName("Copied");
    act(() => vi.advanceTimersByTime(2_000));
    expect(screen.getByRole("button")).toHaveTextContent("Copy");
    await press();
    expect(copied).toHaveLength(2);
  });

  it("says when it isn't allowed to, or can't", async () => {
    clipboard(false);
    render(<CopyButton text="x" what="it" />);
    await press();
    expect(screen.getByRole("button")).toHaveTextContent("It can’t be copied here");
    Reflect.deleteProperty(navigator, "clipboard");
    await press();
    expect(screen.getByRole("button")).toHaveTextContent("It can’t be copied here");
  });
});
