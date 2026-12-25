//
//  Zoba
//  release.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { SOURCE, dayInWords, parseSums, sizeInWords, withFile } from "./release";

const SUM = "3f1c".repeat(16);
const LINE = `${SUM}  Zoba-0.1.0-macos-arm64.dmg`;
const hex = fc.string({ unit: fc.constantFrom(..."0123456789abcdef"), minLength: 64, maxLength: 64 });
const part = fc.integer({ min: 0, max: 9999 });

describe("reading SHA256SUMS", () => {
  it("knows the version, the file, its checksum and where it is", () => {
    expect(parseSums(`${LINE}\n`)).toEqual({
      version: "0.1.0",
      file: "Zoba-0.1.0-macos-arm64.dmg",
      url: `${SOURCE}/releases/download/v0.1.0/Zoba-0.1.0-macos-arm64.dmg`,
      page: `${SOURCE}/releases/tag/v0.1.0`,
      sha256: SUM,
      size: null,
      published: null,
    });
  });

  it("reads every version and checksum there may be, among other files and with any line end", () => {
    fc.assert(
      fc.property(hex, part, part, part, fc.constantFrom("  ", " *"), fc.constantFrom("\n", "\r\n"), (sum, a, b, c, mark, end) => {
        const version = `${a}.${b}.${c}`;
        const list = [`${sum}  notes.txt`, `${sum}${mark}Zoba-${version}-macos-arm64.dmg`, ""].join(end);
        const found = parseSums(list);
        expect(found?.version).toBe(version);
        expect(found?.sha256).toBe(sum);
        expect(found?.url).toContain(`/v${version}/Zoba-${version}-`);
      }),
    );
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
      LINE.replace("0.1.0", "0.1.0/../../../elsewhere"),
      LINE.replace("0.1.0", "0.1.0-beta"),
      `${LINE}.zip`,
      `x${LINE}`,
      LINE.toUpperCase(),
    ]) {
      expect(parseSums(text)).toBeNull();
    }
  });
});

describe("what the server says about the file", () => {
  const release = parseSums(LINE) as NonNullable<ReturnType<typeof parseSums>>;

  it("adds its size and day", () => {
    const headers = new Headers({ "content-length": "48213004", "last-modified": "Sun, 27 Dec 2026 23:59:59 GMT" });
    expect(withFile(release, headers)).toEqual({ ...release, size: 48_213_004, published: "2026-12-27" });
  });

  it("leaves out what isn't said, or makes no sense", () => {
    for (const headers of [{}, { "content-length": "0", "last-modified": "yesterday" }, { "content-length": "many" }]) {
      expect(withFile(release, new Headers(headers as Record<string, string>))).toEqual(release);
    }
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
