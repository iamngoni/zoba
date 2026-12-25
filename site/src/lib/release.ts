//
//  Zoba
//  release.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The newest build of Zoba, as the release pipeline publishes it on GitHub
// (.github/workflows/release.yml, tools/package.sh): a disk image, and
// SHA256SUMS, a list with one line for it. What isn't exactly like that counts
// as no build, so that the site never offers a file that isn't there.

/** Zoba's code, and where its builds are published. */
export const SOURCE = "https://github.com/iamngoni/zoba";

/** A build people can download. */
export interface Release {
  /** Such as "0.1.0". */
  readonly version: string;
  /** The disk image's name, such as "Zoba-0.1.0-macos-arm64.dmg". */
  readonly file: string;
  /** Where the file is. */
  readonly url: string;
  /** The page that says what is new. */
  readonly page: string;
  /** Its checksum, for those who want to compare. */
  readonly sha256: string;
  /** How large it is, in bytes, if that is known. */
  readonly size: number | null;
  /** The day it came out, such as "2026-12-27", if that is known. */
  readonly published: string | null;
}

/** What there is to know about the newest build. */
export type Newest =
  | { readonly is: "out"; readonly release: Release }
  /** There has been no release yet. */
  | { readonly is: "none" }
  /** GitHub doesn't answer, so there may well be one. */
  | { readonly is: "unknown" };

const LINE = /^([0-9a-f]{64}) [ *](Zoba-(\d{1,4}\.\d{1,4}\.\d{1,4})-macos-arm64\.dmg)$/;

/** Reads SHA256SUMS: which build it is about, or nothing when it isn't one of Zoba's. */
export function parseSums(text: string): Release | null {
  for (const line of text.split("\n")) {
    const [, sha256, file, version] = LINE.exec(line.trimEnd()) ?? [];
    if (!sha256 || !file || !version) continue;
    return {
      version,
      file,
      url: `${SOURCE}/releases/download/v${version}/${file}`,
      page: `${SOURCE}/releases/tag/v${version}`,
      sha256,
      size: null,
      published: null,
    };
  }
  return null;
}

/** The same build, with what the server says about its file. */
export function withFile(release: Release, headers: Headers): Release {
  const size = Number(headers.get("content-length"));
  const day = new Date(headers.get("last-modified") ?? "");
  return {
    ...release,
    size: Number.isSafeInteger(size) && size > 0 ? size : null,
    published: Number.isNaN(day.getTime()) ? null : day.toISOString().slice(0, 10),
  };
}

/** A file's size in words, such as "48 MB". */
export function sizeInWords(bytes: number): string {
  const megabytes = bytes / 1_000_000;
  return megabytes >= 10 ? `${Math.round(megabytes)} MB` : `${(Math.round(megabytes * 10) / 10).toFixed(1)} MB`;
}

const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
] as const;

/** A day in words, such as "27 December 2026". It is the same day everywhere. */
export function dayInWords(day: string): string {
  const [year, month, date] = day.split("-").map(Number);
  return `${date} ${MONTHS[(month ?? 1) - 1]} ${year}`;
}
