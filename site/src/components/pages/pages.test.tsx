//
//  Zoba
//  pages.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { setVisit } from "../../test/router";
import { render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { ASKS, agentsOn, byHandOn, connectOn } from "../../lib/connect";
import { FILES, type Newest, type Release, SOURCE, parseSums, sizeInWords, usualOf } from "../../lib/release";
import { SYSTEMS } from "../../lib/system";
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

const sumOf = (at: number) => `${at}f`.repeat(32);
const known = parseSums(FILES.map(([, , end], at) => `${sumOf(at)}  Zoba-0.2.0-${end}`).join("\n")) as Release;
const release: Release = {
  ...known,
  downloads: known.downloads.map((own, at) => ({ ...own, size: 48_213_004 + at * 1_000_000 })),
  published: "2026-12-27",
};
const OUT: Newest = { is: "out", release };
const NONE: Newest = { is: "none" };

beforeEach(() => {
  prefers({});
  setVisit({ newest: NONE, system: "mac" });
});

const hrefs = () => screen.getAllByRole("link").map((own) => own.getAttribute("href") ?? "");

describe("the first page", () => {
  const parts: readonly (readonly [string, ReactElement])[] = [
    ["hero", <Hero key="hero" newest={NONE} system="mac" />],
    ["agents", <Agents key="agents" />],
    ["safe", <Safe key="safe" />],
    ["connect", <Connect key="connect" />],
    ["questions", <Questions key="questions" />],
    ["closing", <Closing key="closing" newest={OUT} system="mac" />],
  ];

  it("says its headline once, to everybody", () => {
    render(<Hero newest={NONE} system="mac" />);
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
    render(<Hero newest={NONE} system="mac" />);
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
    render(<Closing newest={OUT} system="windows" />);
    expect(screen.getByRole("link", { name: "Download for Windows" })).toHaveAttribute("href", usualOf(release, "windows")?.url);
  });

  it.each([...SYSTEMS, null])("has a command for each agent, and one for all, as %s needs them", (system) => {
    setVisit({ newest: NONE, system });
    render(<Connect />);
    for (const [name, command] of [...agentsOn(system), ["all agents", connectOn(system)]]) {
      const copy = screen.getByRole("button", { name: `Copy the command for ${name}` });
      expect(copy.closest("li")?.querySelector("pre")?.textContent).toBe(command);
    }
    const byHand = screen.getByRole("button", { name: "Copy the settings for any other agent" });
    expect(byHand.closest("li")?.querySelector("pre")?.textContent).toBe(byHandOn(system));
    const isMac = system === "mac" || system === null;
    const other = isMac ? "On Windows and Linux the command is just zoba" : "On a Mac the command is inside the app: /Applications/";
    const about = screen.getByText(/An agent that is already running/);
    expect(about).toHaveTextContent(other);
    expect(/The AppImage is the command as well/.test(about.textContent)).toBe(system === "linux");
  });

  it("takes back a change with the keys that somebody has", () => {
    for (const [system, key] of [
      ["mac", "⌘Z"],
      ["linux", "Ctrl+Z"],
    ] as const) {
      setVisit({ newest: NONE, system });
      const { unmount } = render(<Safe />);
      expect(screen.getByText(/takes back your own last change/)).toHaveTextContent(new RegExp(`^${key.replace("+", "\\+")} takes`));
      unmount();
    }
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
  const NAMES = { mac: "Mac", windows: "Windows", linux: "Linux" } as const;

  it.each(SYSTEMS)("has the button for %s, and every file of every system", (system) => {
    setVisit({ newest: OUT, system });
    render(<Download />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Download Zoba");
    expect(screen.getByRole("link", { name: `Download for ${NAMES[system]}` })).toHaveAttribute("href", usualOf(release, system)?.url);
    for (const own of SYSTEMS) {
      const files = release.downloads.filter((file) => file.system === own);
      const [list, steps] = within(screen.getByRole("region", { name: NAMES[own] })).getAllByRole("list");
      const links = within(list as HTMLElement).getAllByRole("link");
      expect(links.map((link) => link.getAttribute("href"))).toEqual(files.map((file) => file.url));
      expect(links.map((link) => link.textContent)).toEqual(files.map(({ title, size }) => `${title} ${sizeInWords(size ?? 0)}`));
      // On Linux it is one or the other, elsewhere one after the other.
      expect(steps?.tagName).toBe(own === "linux" ? "UL" : "OL");
      expect(within(steps as HTMLElement).getAllByRole("heading", { level: 3 })).toHaveLength(2);
    }
  });

  it("tells all about the build", () => {
    setVisit({ newest: OUT, system: "mac" });
    render(<Download />);
    const about = screen.getByRole("region", { name: "Version 0.2.0" });
    expect(about).toHaveTextContent("It came out on 27 December 2026.");
    expect(within(about).getByRole("link", { name: "What is new in it" })).toHaveAttribute("href", release.page);
    const sums = FILES.map(([, , end], at) => `${sumOf(at)}  Zoba-0.2.0-${end}`).join("\n");
    expect(about.querySelector("pre")?.textContent).toBe(sums);
  });

  it("says less about files it knows less about, and leaves out a system without any", () => {
    setVisit({ newest: { is: "out", release: { ...known, downloads: known.downloads.filter((own) => own.system !== "linux") } }, system: "mac" });
    render(<Download />);
    expect(screen.getByRole("region", { name: "Version 0.2.0" })).not.toHaveTextContent("It came out");
    expect(screen.getByRole("link", { name: "For Intel" })).toHaveAttribute("href", known.downloads[1]?.url);
    expect(screen.queryByRole("region", { name: "Linux" })).toBeNull();
  });

  it("shows somebody on a phone what there is", () => {
    setVisit({ newest: OUT, system: null });
    render(<Download />);
    expect(screen.getByText(/Zoba runs on computers\. Pick yours below/)).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /^Download for/ })).toBeNull();
    expect(screen.getByRole("link", { name: /^Installer for ARM/ })).toBeInTheDocument();
  });

  it("says that there is none yet, and how to have Zoba anyway", () => {
    render(<Download />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Almost there");
    expect(screen.queryByRole("link", { name: /^Download (for|from)/ })).toBeNull();
    expect(screen.queryByRole("region", { name: /Version/ })).toBeNull();
    expect(screen.getByRole("region", { name: "Build it yourself" })).toHaveTextContent("tools/bundle.sh --install");
  });

  it("leads to GitHub when it can't be reached from here", () => {
    setVisit({ newest: { is: "unknown" }, system: "mac" });
    render(<Download />);
    expect(screen.getByRole("link", { name: "Download from GitHub" })).toHaveAttribute("href", `${SOURCE}/releases`);
    expect(screen.getByText(/can’t reach GitHub at the moment/)).toBeInTheDocument();
  });
});

describe("the pages to read", () => {
  it.each([
    ["help", <Help key="help" />, 10],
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
    setVisit({ newest: OUT, system: "mac" });
    render(
      <>
        <Help />
        <Privacy />
        <Download />
        <Questions />
      </>,
    );
    const meant = /^(#[a-z-]+|\/(help|privacy|download)?|https:\/\/(github\.com\/iamngoni\/zoba|rustup\.rs)([/#].*)?)$/;
    for (const href of hrefs()) expect(href).toMatch(meant);
  });

  it("leads to a part of the readme that is there", () => {
    render(<Download />);
    expect(hrefs()).toContain(`${SOURCE}#contributing`);
    const [readme] = Object.values(import.meta.glob<string>("../../../../README.md", { query: "?raw", import: "default", eager: true }));
    expect(readme).toMatch(/^## Contributing$/m);
  });
});
