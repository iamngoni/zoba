//
//  Zoba
//  DownloadButton.test.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { render, screen } from "@testing-library/react";
import { type Newest, type Release, SOURCE, parseSums } from "../lib/release";
import { DownloadButton, DownloadFacts } from "./DownloadButton";

const release = parseSums(`${"0f".repeat(32)}  Zoba-0.1.0-macos-arm64.dmg`) as Release;
const all = (newest: Newest) =>
  render(
    <>
      <DownloadButton newest={newest} on="ember" />
      <DownloadFacts newest={newest} />
    </>,
  );

describe("the way to the newest build", () => {
  it("is a link to the file, with its version and size", () => {
    all({ is: "out", release: { ...release, size: 48_213_004 } });
    expect(screen.getByRole("link", { name: "Download for Mac" })).toHaveAttribute("href", release.url);
    expect(document.body).toHaveTextContent("Version 0.1.0, 48 MB. Free and open source");
  });

  it("does without the size when it isn't known", () => {
    all({ is: "out", release });
    expect(document.body).toHaveTextContent("Version 0.1.0. Free and open source");
  });

  it("offers nothing to press before the first release", () => {
    all({ is: "none" });
    expect(screen.getByText("The first download is nearly ready")).toBeInTheDocument();
    expect(screen.getAllByRole("link").map((own) => own.getAttribute("href"))).toEqual([SOURCE]);
    expect(document.body).not.toHaveTextContent("Version");
  });

  it("leads to GitHub's list when it isn't known which is the newest", () => {
    all({ is: "unknown" });
    expect(screen.getByRole("link", { name: "Download from GitHub" })).toHaveAttribute("href", `${SOURCE}/releases`);
  });

  it("looks right on a plain ground too", () => {
    const { container } = render(<DownloadButton newest={{ is: "none" }} on="page" />);
    expect(container.firstElementChild).toHaveClass("text-soft");
    render(<DownloadButton newest={{ is: "unknown" }} on="page" />);
    expect(screen.getByRole("link", { name: "Download from GitHub" })).toHaveClass("bg-pick");
  });
});
