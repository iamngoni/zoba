//
//  Zoba
//  pages.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { setNewest } from "../../test/router";
import { render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { AGENTS, ASKS, BY_HAND, CONNECT } from "../../lib/connect";
import { type Newest, type Release, SOURCE, parseSums } from "../../lib/release";
import { prefers } from "../../test/browser";
import { Agents } from "../Agents";
import { Closing } from "../Closing";
import { Connect } from "../Connect";
import { Hero } from "../Hero";
import { Questions } from "../Questions";
import { Safe } from "../Safe";
import { SiteFooter, SiteHeader } from "../SiteChrome";
import { Download } from "./Download";
import { Help } from "./Help";
import { Privacy } from "./Privacy";

const release: Release = {
  ...(parseSums(`${"0f".repeat(32)}  Zoba-0.1.0-macos-arm64.dmg`) as Release),
  size: 48_213_004,
  published: "2026-12-27",
};
const OUT: Newest = { is: "out", release };
const NONE: Newest = { is: "none" };

beforeEach(() => {
  prefers({});
  setNewest(NONE);
});

const hrefs = () => screen.getAllByRole("link").map((own) => own.getAttribute("href") ?? "");

describe("the first page", () => {
  const parts: readonly (readonly [string, ReactElement])[] = [
    ["hero", <Hero key="hero" newest={NONE} />],
    ["agents", <Agents key="agents" />],
    ["safe", <Safe key="safe" />],
    ["connect", <Connect key="connect" />],
    ["questions", <Questions key="questions" />],
    ["closing", <Closing key="closing" newest={OUT} />],
  ];

  it("says its headline once, to everybody", () => {
    render(<Hero newest={NONE} />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Draw with your agents");
  });

  it("has the same links over and under it as every other page, whether they lie on the orange or not", () => {
    for (const isOnEmber of [true, false]) {
      const { unmount } = render(
        <>
          <SiteHeader isOnEmber={isOnEmber} />
          <SiteFooter isOnEmber={isOnEmber} />
        </>,
      );
      expect(screen.getByRole("link", { name: "Zoba" })).toHaveAttribute("href", "/");
      const [over, under] = [screen.getByRole("banner"), screen.getByRole("contentinfo")];
      const linksOf = (own: HTMLElement) =>
        within(own)
          .getAllByRole("link")
          .map((link) => link.textContent || link.getAttribute("aria-label"));
      expect(linksOf(over)).toEqual(["Zoba", "Download", "Help", "GitHub"]);
      expect(linksOf(under)).toEqual(["Download", "Help", "Privacy", "GitHub"]);
      for (const own of [over, under]) expect(own.classList.contains("on-ember")).toBe(isOnEmber);
      unmount();
    }
  });

  it("names whoever took the photos, each with the licence", () => {
    render(<Hero newest={NONE} />);
    const credits = screen.getByText(/The agents found the photos/);
    expect(within(credits).getAllByRole("link")).toHaveLength(10);
    expect(credits).toHaveTextContent("by DickDaniels, CC BY-SA 3.0. The cut-outs have the same licences.");
  });

  it("tells the story of the comment with the poster of each version", () => {
    render(<Agents />);
    expect(screen.getAllByRole("img").map((own) => own.getAttribute("aria-label"))).toEqual(
      [24, 25, 26].map((n) => `The poster as it was in version ${n}`),
    );
    // What was said is placed by the styles, which know how large the poster is.
    const said = [...document.querySelectorAll<HTMLElement>(".w-talk")];
    expect(said.map((own) => [own.dataset.isAsked, own.getAttribute("style")])).toEqual([
      ["true", null],
      ["false", null],
    ]);
    expect(screen.getAllByText("Zoba answers, with a picture of the poster")).toHaveLength(2);
    expect(document.querySelectorAll(".tools dt")).toHaveLength(14);
  });

  it("offers the build at its end too", () => {
    render(<Closing newest={OUT} />);
    expect(screen.getByRole("link", { name: "Download for Mac" })).toHaveAttribute("href", release.url);
  });

  it("has a command for each agent, and one for all", () => {
    render(<Connect />);
    for (const [name, command] of [...AGENTS, ["all agents", CONNECT]]) {
      const copy = screen.getByRole("button", { name: `Copy the command for ${name}` });
      expect(copy.closest("li")?.querySelector("pre")?.textContent).toBe(command);
    }
    const byHand = screen.getByRole("button", { name: "Copy the settings for any other agent" });
    expect(byHand.closest("li")?.querySelector("pre")?.textContent).toBe(BY_HAND);
    expect(screen.getByText(/An agent that is already running/)).toBeInTheDocument();
  });

  it("has a name of its own for every button that copies something", () => {
    render(<Connect />);
    const names = screen.getAllByRole("button").map((own) => own.getAttribute("aria-label"));
    expect(new Set(names).size).toBe(names.length);
    for (const ask of ASKS) expect(names).toContain(`Copy “${ask}”`);
  });

  it("asks a question in each of its questions", () => {
    render(<Questions />);
    for (const own of document.querySelectorAll("dt")) expect(own.textContent).toMatch(/\?$/);
  });

  it.each(parts)("names every part, link and button of “%s”", (_, part) => {
    render(part);
    for (const own of [...screen.queryAllByRole("link"), ...screen.queryAllByRole("button")]) expect(own).toHaveAccessibleName();
    for (const own of document.querySelectorAll("section[aria-labelledby]")) {
      expect(document.getElementById(own.getAttribute("aria-labelledby") ?? "")?.textContent).toBeTruthy();
    }
  });
});

describe("the download page", () => {
  it("has the button and all about the file once there is a build", () => {
    setNewest(OUT);
    render(<Download />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Download Zoba");
    expect(screen.getByRole("link", { name: "Download for Mac" })).toHaveAttribute("href", release.url);
    const about = screen.getByRole("region", { name: "Version 0.1.0" });
    expect(about).toHaveTextContent("It came out on 27 December 2026.");
    expect(about).toHaveTextContent("Zoba-0.1.0-macos-arm64.dmg, 48 MB");
    expect(within(about).getByText(release.sha256)).toBeInTheDocument();
    expect(within(about).getByRole("link", { name: "What is new in it" })).toHaveAttribute("href", release.page);
  });

  it("says less about a file it knows less about", () => {
    setNewest({ is: "out", release: { ...release, size: null, published: null } });
    render(<Download />);
    const about = screen.getByRole("region", { name: "Version 0.1.0" });
    expect(about).not.toHaveTextContent("It came out");
    expect(about).toHaveTextContent("The file is Zoba-0.1.0-macos-arm64.dmg. To make sure");
  });

  it("says that there is none yet, and how to have Zoba anyway", () => {
    render(<Download />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Almost there");
    expect(screen.queryByRole("link", { name: /^Download (for|from)/ })).toBeNull();
    expect(screen.queryByRole("region", { name: /Version/ })).toBeNull();
    expect(screen.getByRole("region", { name: "Build it yourself" })).toHaveTextContent("tools/bundle.sh --install");
  });

  it("leads to GitHub when it can't be reached from here", () => {
    setNewest({ is: "unknown" });
    render(<Download />);
    expect(screen.getByRole("link", { name: "Download from GitHub" })).toHaveAttribute("href", `${SOURCE}/releases`);
    expect(screen.getByText(/can’t reach GitHub at the moment/)).toBeInTheDocument();
  });
});

describe("the pages to read", () => {
  it.each([
    ["help", <Help key="help" />, 8],
    ["privacy", <Privacy key="privacy" />, 4],
  ])("lists the parts of the %s page, and each link leads to one", (_, page, count) => {
    render(page);
    const links = within(screen.getByRole("navigation", { name: "On this page" })).getAllByRole("link");
    expect(links).toHaveLength(count);
    for (const link of links) {
      const part = document.getElementById(link.getAttribute("href")?.slice(1) ?? "");
      expect(part?.querySelector("h2")?.textContent).toBe(link.textContent);
    }
  });

  it("links the privacy page's own history to the file it is in", () => {
    render(<Privacy />);
    const [path] = hrefs().flatMap((own) => /\/commits\/main\/site\/(.*)$/.exec(own)?.[1] ?? []);
    const files = Object.keys(import.meta.glob("/src/components/pages/*.tsx"));
    expect(files).toContain(`/${path}`);
  });

  it("only leads to places it means to", () => {
    render(
      <>
        <Help />
        <Privacy />
        <Download />
        <Questions />
      </>,
    );
    for (const href of hrefs()) expect(href).toMatch(/^(#[a-z-]+|\/(help|privacy|download)?|https:\/\/(github\.com\/iamngoni\/zoba|rustup\.rs)(\/.*)?)$/);
  });
});
