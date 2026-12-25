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
import { Breaking, Code, CopyButton, Lines } from "./Code";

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
    const { container: broken } = render(<Code code='{"a":1,"b":2}' breaks="comma" />);
    expect(broken.querySelector("wbr")).not.toBeNull();
    expect(broken.textContent).toBe('{"a":1,"b":2}');
    // The words in a design may have commas too.
    const { container: words } = render(<Code code='"Two, digging"' breaks="comma" />);
    expect(words.querySelector("wbr")).toBeNull();
  });

  it("lets a path go on below after each folder, and never leaves a slash alone", () => {
    const pieces = (text: string) => {
      const { container, unmount } = render(<Breaking text={text} after="folder" />);
      const all = container.innerHTML.split("<wbr>");
      unmount();
      return all;
    };
    expect(pieces("zoba -- /Applications/Zoba.app/bin/zoba mcp")).toEqual(["zoba -- /Applications/", "Zoba.app/", "bin/", "zoba mcp"]);
    expect(pieces("git clone https://github.com/iamngoni/zoba.git")).toEqual(["git clone https://github.com/", "iamngoni/", "zoba.git"]);
    const { container } = render(<Code code='"command": "/Applications/Zoba.app"' breaks="folder" />);
    expect(container.querySelectorAll("wbr")).toHaveLength(1);
  });
});

describe("lines for a terminal or a file", () => {
  it("are the lines there are, each in a box of its own, so that a long one can go on further in", () => {
    fc.assert(
      fc.property(fc.array(fc.stringMatching(/^[a-z{}" :,/#0-9]{0,12}$/), { minLength: 1, maxLength: 6 }), fc.boolean(), (lines, isColoured) => {
        const { container, unmount } = render(<Lines code={lines.join("\n")} isColoured={isColoured} />);
        expect(container.textContent).toBe(lines.join("\n"));
        const boxes = [...container.querySelectorAll("pre > span")];
        expect(boxes.map((own) => own.textContent?.replace("\n", ""))).toEqual(lines);
        // It goes on further in than it begins.
        const spaces = lines.map((line) => line.length - line.trimStart().length);
        expect(boxes.map((own) => Number((own as HTMLElement).style.getPropertyValue("--in")))).toEqual(spaces);
        unmount();
      }),
    );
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
