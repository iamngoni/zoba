//
//  Zoba
//  DownloadButton.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import "../test/router";
import { render, screen } from "@testing-library/react";
import { FILES, type Newest, type Release, SOURCE, parseSums } from "../lib/release";
import { SYSTEMS, type System } from "../lib/system";
import { DownloadButton, DownloadFacts } from "./DownloadButton";

const known = parseSums(FILES.map(([, , end]) => `${"0f".repeat(32)}  Zoba-0.2.0-${end}`).join("\n")) as Release;
const release: Release = { ...known, downloads: known.downloads.map((own, at) => ({ ...own, size: 48_213_004 + at * 1_000_000 })) };

const all = (newest: Newest, system: System | null = "mac", isAmongAll = false) =>
  render(
    <>
      <DownloadButton newest={newest} system={system} on="ember" />
      <p data-testid="facts">
        <DownloadFacts newest={newest} system={system} isAmongAll={isAmongAll} />
      </p>
    </>,
  );
const facts = () => screen.getByTestId("facts").textContent;

describe("the way to the newest build", () => {
  it.each([
    [
      "mac",
      "Mac",
      "macos-arm64.dmg",
      "Version 0.2.0, 48 MB. Free and open source, with no account. For Macs with Apple silicon and macOS 13 or later. Also for Intel Macs, Windows and Linux.",
    ],
    [
      "windows",
      "Windows",
      "windows-x64-setup.exe",
      "Version 0.2.0, 50 MB. Free and open source, with no account. An installer for Windows 10 and 11 on x64. It isn’t signed yet: if Windows says that it protected your PC, press More info, and then Run anyway. Also for Windows on ARM, Mac and Linux.",
    ],
    [
      "linux",
      "Linux",
      "linux-x64.AppImage",
      "Version 0.2.0, 54 MB. Free and open source, with no account. An AppImage for x64, and for Ubuntu 22.04 or anything as new as that. Also as a tarball, and for ARM, Mac and Windows.",
    ],
  ] as const)("is a link to the usual file on %s, with its version, its size and what it needs", (system, name, end, said) => {
    all({ is: "out", release }, system);
    expect(screen.getByRole("link", { name: `Download for ${name}` })).toHaveAttribute(
      "href",
      `${SOURCE}/releases/download/v0.2.0/Zoba-0.2.0-${end}`,
    );
    expect(facts()).toBe(said);
    // The others are one click away.
    expect(screen.getAllByRole("link").at(-1)).toHaveAttribute("href", "/download");
  });

  it("points at the others where they are on the same page, and leaves out what the steps there say", () => {
    all({ is: "out", release }, "windows", true);
    expect(facts()).not.toContain("signed");
    expect(screen.getByRole("link", { name: "Windows on ARM, Mac and Linux" })).toHaveAttribute("href", "#all");
  });

  it("does without the size when it isn't known", () => {
    all({ is: "out", release: known });
    expect(facts()).toMatch(/^Version 0\.2\.0\. Free and open source/);
  });

  it("leads to all of them from a phone, and from a system that has none", () => {
    const none = { ...release, downloads: release.downloads.filter((own) => own.system !== "windows") };
    for (const [own, system] of [
      [release, null],
      [none, "windows"],
    ] as const) {
      const { unmount } = all({ is: "out", release: own }, system);
      expect(screen.getByRole("link", { name: "See the downloads" })).toHaveAttribute("href", "/download");
      expect(facts()).toBe("Version 0.2.0. Free and open source, with no account. For Mac, Windows and Linux.");
      unmount();
    }
  });

  it("offers nothing to press before the first release", () => {
    for (const system of [...SYSTEMS, null]) {
      const { unmount } = all({ is: "none" }, system);
      expect(screen.getByText("The first download is nearly ready")).toBeInTheDocument();
      expect(screen.getAllByRole("link").map((own) => own.getAttribute("href"))).toEqual([SOURCE]);
      expect(facts()).toBe("Free and open source, with no account. For Mac, Windows and Linux.");
      unmount();
    }
  });

  it("leads to GitHub's list when it isn't known which is the newest", () => {
    all({ is: "unknown" }, "linux");
    expect(screen.getByRole("link", { name: "Download from GitHub" })).toHaveAttribute("href", `${SOURCE}/releases`);
  });

  it("looks right on a plain ground too", () => {
    const { container } = render(<DownloadButton newest={{ is: "none" }} system="mac" on="page" />);
    expect(container.firstElementChild).toHaveClass("text-soft");
    render(<DownloadButton newest={{ is: "unknown" }} system="mac" on="page" />);
    expect(screen.getByRole("link", { name: "Download from GitHub" })).toHaveClass("bg-pick");
  });
});
