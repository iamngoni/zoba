//
//  Zoba
//  DownloadButton.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The way to the newest build for whoever looks at the page, and to its others.
// As long as there is none, it says so and offers nothing to press.
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { SOURCE, sizeInWords, usualOf } from "../lib/release";
import type { System } from "../lib/system";
import type { Visit } from "../lib/useVisit";
import { Icon } from "./icons";

interface DownloadButtonProps extends Visit {
  /** On the orange ground or on a plain one. */
  readonly on: "ember" | "page";
}

const SHAPE = "inline-flex min-h-14 items-center gap-3 rounded-[14px] px-6 text-[1.1875rem] font-semibold transition-colors";

export function DownloadButton({ newest, system, on }: DownloadButtonProps) {
  if (newest.is === "none") {
    return (
      <p
        className={`inline-flex min-h-14 items-center rounded-[14px] border-2 border-current px-6 text-[1.125rem] font-semibold ${on === "ember" ? "" : "text-soft"}`}
      >
        The first download is nearly ready
      </p>
    );
  }
  const look = `${SHAPE} ${on === "ember" ? "bg-cream text-rust hover:bg-white" : "bg-pick text-on-pick hover:brightness-110"}`;
  if (newest.is === "unknown") {
    return (
      <a href={`${SOURCE}/releases`} className={look}>
        <Icon name="download" size={20} />
        Download from GitHub
      </a>
    );
  }
  const file = usualOf(newest.release, system);
  if (!file || !system) {
    // Somebody on a phone can still see what there is.
    return (
      <Link to="/download" className={look}>
        <Icon name="download" size={20} />
        See the downloads
      </Link>
    );
  }
  return (
    <a href={file.url} className={look}>
      <Icon name="download" size={20} />
      Download for {SAID[system].name}
    </a>
  );
}

interface Said {
  readonly name: string;
  /** What that download is, and what it needs. */
  readonly needs: string;
  /** What may be in the way of it. */
  readonly beware?: string;
  /** What else there is. */
  readonly others: string;
}

/** What to say about the usual download of each system. */
const SAID: Readonly<Record<System, Said>> = {
  mac: { name: "Mac", needs: "For Macs with Apple silicon and macOS 13 or later.", others: "Intel Macs, Windows and Linux" },
  windows: {
    name: "Windows",
    needs: "An installer for Windows 10 and 11 on x64.",
    beware: "It isn’t signed yet: if Windows says that it protected your PC, press More info, and then Run anyway.",
    others: "Windows on ARM, Mac and Linux",
  },
  linux: {
    name: "Linux",
    needs: "An AppImage for x64, and for Ubuntu 22.04 or anything as new as that.",
    others: "tarball, and for ARM, Mac and Windows",
  },
};

interface DownloadFactsProps extends Visit {
  /** Whether all of the files, and how to install them, are on the same page. */
  readonly isAmongAll?: boolean;
}

/** What there is to know before pressing it. */
export function DownloadFacts({ newest, system, isAmongAll = false }: DownloadFactsProps) {
  const file = newest.is === "out" ? usualOf(newest.release, system) : undefined;
  return (
    <>
      {newest.is === "out" ? `Version ${newest.release.version}${file?.size ? `, ${sizeInWords(file.size)}` : ""}. ` : null}
      Free and{" "}
      <a href={SOURCE} className="underline underline-offset-[0.18em]">
        open source
      </a>
      , with no account. {file && system ? <Needs system={system} isAmongAll={isAmongAll} /> : "For Mac, Windows and Linux."}
    </>
  );
}

function Needs({ system, isAmongAll }: { readonly system: System; readonly isAmongAll: boolean }): ReactNode {
  const { needs, beware, others } = SAID[system];
  const look = "underline underline-offset-[0.18em]";
  return (
    <>
      {needs} {beware && !isAmongAll ? `${beware} ` : null}Also {system === "linux" ? "as a" : "for"}{" "}
      {isAmongAll ? (
        <a href="#all" className={look}>
          {others}
        </a>
      ) : (
        <Link to="/download" className={look}>
          {others}
        </Link>
      )}
      .
    </>
  );
}
