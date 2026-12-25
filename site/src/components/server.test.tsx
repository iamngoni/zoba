//
//  Zoba
//  server.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What the server sends has to be what the browser makes of it, whatever the
// visitor's computer is set to. Otherwise React throws the page away and draws
// it a second time.
import { setVisit } from "../test/router";
import { act } from "@testing-library/react";
import type { ReactElement } from "react";
import { hydrateRoot } from "react-dom/client";
import { renderToString } from "react-dom/server";
import { USUAL, loadLook } from "../lib/looks";
import { prefers } from "../test/browser";
import { Agents } from "./Agents";
import { Hero } from "./Hero";
import { InFile } from "./InFile";
import { Looks } from "./Looks";
import { Help } from "./pages/Help";

const look = await loadLook(USUAL);

/** Draws something where there is no window, as the Worker does. */
function onServer(part: ReactElement): string {
  for (const own of ["window", "document", "navigator"]) vi.stubGlobal(own, undefined);
  try {
    return renderToString(part);
  } finally {
    vi.unstubAllGlobals();
  }
}

describe("a page from the server", () => {
  it.each<[string, ReactElement]>([
    ["the headline and the window", <Hero key="hero" newest={{ is: "none" }} system="windows" />],
    ["the agents", <Agents key="agents" />],
    ["the looks", <Looks key="looks" look={look} wanted={USUAL} hasFailed={false} onPick={() => {}} />],
    ["the file", <InFile key="file" />],
    ["the help page", <Help key="help" />],
  ])("becomes %s without a second drawing", async (_, part) => {
    setVisit({ newest: { is: "none" }, system: "windows" });
    const sent = onServer(part);
    prefers({ dark: true });
    const complain = vi.spyOn(console, "error").mockImplementation(() => {});
    const page = document.body.appendChild(document.createElement("div"));
    page.innerHTML = sent;
    const first = page.querySelector("section, main, .ember");
    const again = vi.fn();
    const root = await act(async () => hydrateRoot(page, part, { onRecoverableError: again }));
    expect(again).not.toHaveBeenCalled();
    expect(complain).not.toHaveBeenCalled();
    expect(page.querySelector("section, main, .ember")).toBe(first);
    await act(async () => root.unmount());
    page.remove();
    complain.mockRestore();
  });
});
