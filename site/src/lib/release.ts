//
//  Zoba
//  release.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The newest build of Zoba, as the release pipeline publishes it on GitHub
// (.github/workflows/release.yml): a file for each system and processor, and
// SHA256SUMS, a list with a line for each. What isn't exactly like that counts
// as no build, so that the site never offers a file that isn't there.
import type { System } from "./system";

/** Zoba's code, and where its builds are published. */
export const SOURCE = "https://github.com/iamngoni/zoba";

/** One file people can download. */
export interface Download {
  readonly system: System;
  /** What it is, for a list of its system's: "Installer for ARM". */
  readonly title: string;
  /** Its name, such as "Zoba-0.2.0-macos-arm64.dmg". */
  readonly file: string;
  /** Where it is. */
  readonly url: string;
  /** Its checksum, for those who want to compare. */
  readonly sha256: string;
  /** How large it is, in bytes, if that is known. */
  readonly size: number | null;
}

/** A build people can download. */
export interface Release {
  /** Such as "0.2.0". */
  readonly version: string;
  /** The page that says what is new. */
  readonly page: string;
  /** The day it came out, such as "2026-12-27", if that is known. */
  readonly published: string | null;
  /** At least one. The usual one of a system comes before its others. */
  readonly downloads: readonly Download[];
}

/** What there is to know about the newest build. */
export type Newest =
  | { readonly is: "out"; readonly release: Release }
  /** There has been no release yet. */
  | { readonly is: "none" }
  /** GitHub doesn't answer, so there may well be one. */
  | { readonly is: "unknown" };

/** Every file a build can have, in the order they are listed: its system, what it is, and what its name ends with. */
export const FILES: readonly (readonly [system: System, title: string, end: string])[] = [
  ["mac", "For Apple silicon", "macos-arm64.dmg"],
  ["mac", "For Intel", "macos-x64.dmg"],
  ["windows", "Installer for x64", "windows-x64-setup.exe"],
  ["windows", "Installer for ARM", "windows-arm64-setup.exe"],
  ["windows", "Zip for x64", "windows-x64.zip"],
  ["windows", "Zip for ARM", "windows-arm64.zip"],
  ["linux", "AppImage for x64", "linux-x64.AppImage"],
  ["linux", "AppImage for ARM", "linux-arm64.AppImage"],
  ["linux", "Tarball for x64", "linux-x64.tar.gz"],
  ["linux", "Tarball for ARM", "linux-arm64.tar.gz"],
];

const LINE = /^([0-9a-f]{64}) [ *]Zoba-(\d{1,4}\.\d{1,4}\.\d{1,4})-([\w.-]+)$/;

/** Reads SHA256SUMS: which build it is about, or nothing when it has none of Zoba's files. */
export function parseSums(text: string): Release | null {
  const lines = text.split("\n").flatMap((line) => {
    const [, sha256, version, end] = LINE.exec(line.trimEnd()) ?? [];
    return sha256 && version && FILES.some((own) => own[2] === end) ? [{ sha256, version, end }] : [];
  });
  const version = lines[0]?.version;
  if (!version) return null;
  const downloads = FILES.flatMap(([system, title, end]): readonly Download[] => {
    const line = lines.find((own) => own.end === end && own.version === version);
    const file = `Zoba-${version}-${end}`;
    return line ? [{ system, title, file, url: `${SOURCE}/releases/download/v${version}/${file}`, sha256: line.sha256, size: null }] : [];
  });
  return { version, page: `${SOURCE}/releases/tag/v${version}`, published: null, downloads };
}

/** The same build, with what the server says about each of its files, as far as it does. */
export function withAnswers(release: Release, answers: readonly (Headers | null)[]): Release {
  const day = new Date(answers.find(Boolean)?.get("last-modified") ?? "");
  return {
    ...release,
    published: Number.isNaN(day.getTime()) ? null : day.toISOString().slice(0, 10),
    downloads: release.downloads.map((own, at) => {
      const size = Number(answers[at]?.get("content-length"));
      return { ...own, size: Number.isSafeInteger(size) && size > 0 ? size : null };
    }),
  };
}

/** The file most people with this system want. */
export function usualOf(release: Release, system: System | null): Download | undefined {
  return release.downloads.find((own) => own.system === system);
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
