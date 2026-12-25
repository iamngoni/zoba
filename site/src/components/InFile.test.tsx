//
//  Zoba
//  InFile.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { fireEvent, render, screen } from "@testing-library/react";
import { LINES } from "../lib/lines";
import { putAt } from "../test/browser";
import { InFile } from "./InFile";

const lines = () => screen.getAllByRole("button");
const picked = () => document.querySelector(".w-pick");

/** The row on the screen, half as large as it is in the design. */
function row(): Element {
  const own = document.querySelector(".lines-point") as Element;
  putAt(own, { x: 10, y: 20, w: 181, h: 34 });
  return own;
}

describe("a design as a file", () => {
  it("shows seven lines as they are in the file, and what each is about", () => {
    render(<InFile />);
    expect(lines().map((own) => own.textContent)).toEqual(LINES);
    expect(picked()).toHaveTextContent("Name");
    fireEvent.pointerEnter(lines()[1] as Element);
    expect(picked()).toHaveTextContent("Tile");
    expect(picked()).toHaveStyle({ width: "56px", height: "56px" });
    expect(lines()[1]).toHaveAttribute("aria-pressed", "true");
  });

  it("works with the keyboard and a finger as well", () => {
    render(<InFile />);
    fireEvent.focus(lines()[6] as Element);
    expect(picked()).toHaveTextContent("Time");
    fireEvent.click(lines()[3] as Element);
    expect(picked()).toHaveTextContent("Words");
  });

  it("finds the line of what is under the pointer", () => {
    render(<InFile />);
    fireEvent.pointerMove(row(), { clientX: 10 + 14, clientY: 20 + 17 });
    expect(lines().findIndex((own) => own.getAttribute("aria-pressed") === "true")).toBe(2);
    expect(picked()).toHaveTextContent("Bird");
    fireEvent.pointerDown(row(), { clientX: 10 + 175, clientY: 20 + 17 });
    expect(picked()).toHaveTextContent("Time");
    // Beside the row, the last one stays.
    fireEvent.pointerMove(row(), { clientX: 400, clientY: 400 });
    expect(picked()).toHaveTextContent("Time");
  });

  it("measures the row and not the space around it", () => {
    render(<InFile />);
    // The row fills what the pointer is watched in, so a place there is a place in the design.
    expect(row().children).toHaveLength(1);
    expect(row().firstElementChild).toHaveClass("shown");
    fireEvent.pointerMove(row().parentElement as Element, { clientX: 10 + 14, clientY: 20 + 17 });
    expect(picked()).toHaveTextContent("Name");
  });

  it("doesn't guess before the row has a size", () => {
    render(<InFile />);
    fireEvent.pointerMove(document.querySelector(".lines-point") as Element, { clientX: 1, clientY: 1 });
    expect(picked()).toHaveTextContent("Name");
  });

  it("shows the one line that changed", () => {
    render(<InFile />);
    expect(screen.getByRole("img", { name: /before and after: y was 196 and is 168/ })).toBeInTheDocument();
    expect([...document.querySelectorAll("mark")].map((own) => own.textContent)).toEqual(['"y":196', '"y":168']);
  });
});
