//
//  Zoba
//  DownloadButton.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The way to the newest build. As long as there is none, it says so and offers
// nothing to press.
import { type Newest, SOURCE, sizeInWords } from "../lib/release";
import { Icon } from "./icons";

interface DownloadButtonProps {
  readonly newest: Newest;
  /** On the orange ground or on a plain one. */
  readonly on: "ember" | "page";
}

export function DownloadButton({ newest, on }: DownloadButtonProps) {
  if (newest.is === "none") {
    return (
      <p
        className={`inline-flex min-h-14 items-center rounded-[14px] border-2 border-current px-6 text-[1.125rem] font-semibold ${on === "ember" ? "" : "text-soft"}`}
      >
        The first download is nearly ready
      </p>
    );
  }
  const look = on === "ember" ? "bg-cream text-rust hover:bg-white" : "bg-pick text-on-pick hover:brightness-110";
  return (
    <a
      href={newest.is === "out" ? newest.release.url : `${SOURCE}/releases`}
      className={`inline-flex min-h-14 items-center gap-3 rounded-[14px] px-6 text-[1.1875rem] font-semibold transition-colors ${look}`}
    >
      <Icon name="download" size={20} />
      {newest.is === "out" ? "Download for Mac" : "Download from GitHub"}
    </a>
  );
}

/** What there is to know before pressing it. */
export function DownloadFacts({ newest }: { readonly newest: Newest }) {
  return (
    <>
      {newest.is === "out" ? `Version ${newest.release.version}${newest.release.size ? `, ${sizeInWords(newest.release.size)}` : ""}. ` : null}
      Free and{" "}
      <a href={SOURCE} className="underline underline-offset-[0.18em]">
        open source
      </a>
      , with no account. For Macs with Apple silicon and macOS 13 or later.
    </>
  );
}
