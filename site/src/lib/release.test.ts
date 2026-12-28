//
//  Zoba
//  release.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { FILES, SOURCE, dayInWords, parseSums, sizeInWords, usualOf, withAnswers } from "./release";
import { SYSTEMS } from "./system";

const [pipeline] = Object.values(
  import.meta.glob<string>("../../../.github/workflows/release.yml", { query: "?raw", import: "default", eager: true }),
);

const SUM = "3f1c".repeat(16);
const LINE = `${SUM}  Zoba-0.2.0-macos-arm64.dmg`;
const hex = fc.string({ unit: fc.constantFrom(..."0123456789abcdef"), minLength: 64, maxLength: 64 });
const part = fc.integer({ min: 0, max: 9999 });
const ends = FILES.map(([, , end]) => end);

describe("reading SHA256SUMS", () => {
  it("knows the version, and each file with its checksum and where it is", () => {
    expect(parseSums(`${LINE}\n${"0a".repeat(32)}  Zoba-0.2.0-windows-x64-setup.exe\n`)).toEqual({
      version: "0.2.0",
      page: `${SOURCE}/releases/tag/v0.2.0`,
      published: null,
      downloads: [
        {
          system: "mac",
          title: "For Apple silicon",
          file: "Zoba-0.2.0-macos-arm64.dmg",
          url: `${SOURCE}/releases/download/v0.2.0/Zoba-0.2.0-macos-arm64.dmg`,
          sha256: SUM,
          size: null,
        },
        {
          system: "windows",
          title: "Installer for x64",
          file: "Zoba-0.2.0-windows-x64-setup.exe",
          url: `${SOURCE}/releases/download/v0.2.0/Zoba-0.2.0-windows-x64-setup.exe`,
          sha256: "0a".repeat(32),
          size: null,
        },
      ],
    });
  });

  it("reads any files of any version, in any order, among others and with any line end", () => {
    const files = fc.subarray([...ends], { minLength: 1 }).chain((own) => fc.shuffledSubarray(own, { minLength: own.length }));
    const some = fc.record({ files, sum: hex, a: part, b: part, c: part });
    fc.assert(
      fc.property(some, fc.constantFrom("  ", " *"), fc.constantFrom("\n", "\r\n"), ({ files: names, sum, a, b, c }, mark, end) => {
        const version = `${a}.${b}.${c}`;
        const lines = names.map((own) => `${sum}${mark}Zoba-${version}-${own}`);
        const found = parseSums([`${sum}  notes.txt`, `${sum}  Zoba-${version}-amiga.lha`, ...lines, ""].join(end));
        expect(found?.version).toBe(version);
        // They are listed in our order, whatever theirs is.
        expect(found?.downloads.map((own) => own.file)).toEqual(ends.filter((own) => names.includes(own)).map((own) => `Zoba-${version}-${own}`));
        for (const own of found?.downloads ?? []) {
          expect(own.sha256).toBe(sum);
          expect(own.url).toBe(`${SOURCE}/releases/download/v${version}/${own.file}`);
        }
      }),
    );
  });

  it("keeps to one version", () => {
    const found = parseSums(`${LINE}\n${LINE.replace("0.2.0-macos-arm64", "0.1.0-macos-x64")}`);
    expect(found?.version).toBe("0.2.0");
    expect(found?.downloads).toHaveLength(1);
  });

  it("takes nothing else for a build", () => {
    fc.assert(
      fc.property(fc.string(), (text) => {
        expect(parseSums(text)).toBeNull();
      }),
    );
    for (const text of [
      "",
      "Not Found",
      LINE.slice(1),
      LINE.replace("  ", " "),
      LINE.replace("arm64", "x86_64"),
      LINE.replace("0.2.0", "0.2.0/../../../elsewhere"),
      LINE.replace("0.2.0", "0.2.0-beta"),
      `${LINE}.zip`,
      `x${LINE}`,
      LINE.toUpperCase(),
    ]) {
      expect(parseSums(text)).toBeNull();
    }
  });

  it("knows every file that the pipeline publishes, but for those that only a Zoba fetches to update itself", () => {
    const [, wanted = ""] = /for file in (.*); do\n\s+\[ -f "Zoba-\$NAME-\$file"/.exec(pipeline ?? "") ?? [];
    const spread = (word: string): string[] => {
      const [whole, inside] = /\{([^}]*)\}/.exec(word) ?? [];
      return whole && inside ? inside.split(",").flatMap((own) => spread(word.replace(whole, own))) : [word];
    };
    const updates = ["macos-arm64.tar.xz", "macos-x64.tar.xz", "news.json"];
    expect(wanted.split(" ").flatMap(spread).toSorted()).toEqual([...ends, ...updates].toSorted());
    for (const own of updates) expect(parseSums(`${SUM}  Zoba-0.2.0-${own}`)).toBeNull();
  });
});

describe("the usual file of a system", () => {
  const release = parseSums(ends.map((end) => `${SUM}  Zoba-0.2.0-${end}`).join("\n"));
  if (!release) throw new Error("these are all of its files");

  it("is the one most people there need", () => {
    expect(SYSTEMS.map((system) => usualOf(release, system)?.title)).toEqual(["For Apple silicon", "Installer for x64", "AppImage for x64"]);
    expect(usualOf(release, null)).toBeUndefined();
  });

  it("is its only one when it has no other", () => {
    const some = { ...release, downloads: release.downloads.filter((own) => own.title === "Zip for ARM") };
    expect(usualOf(some, "windows")?.title).toBe("Zip for ARM");
    expect(usualOf(some, "mac")).toBeUndefined();
  });
});

describe("what the server says about the files", () => {
  const release = parseSums(`${LINE}\n${LINE.replace("arm64", "x64")}`);
  if (!release) throw new Error("this is a build");

  it("adds their sizes, and the day", () => {
    const first = new Headers({ "content-length": "48213004", "last-modified": "Sun, 27 Dec 2026 23:59:59 GMT" });
    const found = withAnswers(release, [first, new Headers({ "content-length": "50000000" })]);
    expect(found.published).toBe("2026-12-27");
    expect(found.downloads.map((own) => own.size)).toEqual([48_213_004, 50_000_000]);
  });

  it("leaves out what isn't said, or makes no sense", () => {
    for (const headers of [{}, { "content-length": "0", "last-modified": "yesterday" }, { "content-length": "many" }]) {
      expect(withAnswers(release, [new Headers(headers as Record<string, string>), null])).toEqual(release);
    }
    expect(withAnswers(release, [])).toEqual(release);
  });
});

describe("numbers in words", () => {
  it("rounds sizes the way Finder does", () => {
    expect([48_213_004, 9_960_000, 9_940_000, 512_000].map(sizeInWords)).toEqual(["48 MB", "10.0 MB", "9.9 MB", "0.5 MB"]);
  });

  it("writes every day as a British calendar does, wherever one is", () => {
    const words = new Intl.DateTimeFormat("en-GB", { dateStyle: "long", timeZone: "UTC" });
    fc.assert(
      fc.property(fc.date({ min: new Date("2026-01-01"), max: new Date("2099-12-31"), noInvalidDate: true }), (day) => {
        expect(dayInWords(day.toISOString().slice(0, 10))).toBe(words.format(day));
      }),
    );
  });
});
