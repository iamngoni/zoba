//
//  Zoba
//  downloads.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { FILES, type Newest, SOURCE, parseSums } from "../lib/release";
import { type Ask, type Shelf, handOut, look, remembering, wayTo } from "./downloads";

const SUM = "ab12".repeat(16);
const sums = (version: string) => FILES.map(([, , end]) => `${SUM}  Zoba-${version}-${end}\n`).join("");
const LIST = `${SOURCE}/releases/latest/download/SHA256SUMS`;
const HEAD = { "content-length": "48213004", "last-modified": "Sun, 27 Dec 2026 10:00:00 GMT" };

/** GitHub, with a release or without one. */
function gitHub(version: string | null): Ask {
  return async (address) => {
    if (!version) return new Response("Not Found", { status: 404 });
    return address === LIST ? new Response(sums(version)) : new Response(null, { headers: HEAD });
  };
}

function out(version: string): Extract<Newest, { is: "out" }> {
  const release = parseSums(sums(version));
  if (!release) throw new Error(`${version} has no files`);
  const downloads = release.downloads.map((own) => ({ ...own, size: 48_213_004 }));
  return { is: "out", release: { ...release, published: "2026-12-27", downloads } };
}

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => {});
});

describe("asking GitHub", () => {
  it("finds the newest build, how large its files are and since when they are there", async () => {
    const ask = vi.fn(gitHub("0.1.0"));
    expect(await look(ask)).toEqual(out("0.1.0"));
    const heads = FILES.map(([, , end]) => ["HEAD", `${SOURCE}/releases/download/v0.1.0/Zoba-0.1.0-${end}`]);
    expect(ask.mock.calls.map(([address, { method }]) => [method, address])).toEqual([["GET", LIST], ...heads]);
    // A Worker may ask fifty times, and GitHub sends it on up to twice each time.
    expect(ask.mock.calls.length * 3).toBeLessThan(50);
  });

  it("says that there is none before the first release", async () => {
    expect(await look(gitHub(null))).toEqual({ is: "none" });
    expect(console.error).not.toHaveBeenCalled();
  });

  it.each<[string, Ask]>([
    ["is down", async () => new Response("", { status: 503 })],
    ["can't be reached", () => Promise.reject(new Error("no way there"))],
    ["sends something else", async () => new Response("<html>Sign in</html>")],
  ])("doesn't know when GitHub %s, and says so in the log", async (_, ask) => {
    expect(await look(ask)).toEqual({ is: "unknown" });
    expect(console.error).toHaveBeenCalledOnce();
  });

  it.each<[string, () => Promise<Response>]>([
    ["fails", () => Promise.reject(new Error("no way there"))],
    ["is refused", async () => new Response(null, { status: 403, headers: HEAD })],
  ])("still offers the build when asking for its size %s", async (_, head) => {
    const found = await look((address) => (address === LIST ? Promise.resolve(new Response(sums("0.2.0"))) : head()));
    expect(found).toEqual({ is: "out", release: parseSums(sums("0.2.0")) });
  });

  it("gives up on an answer that doesn't come", async () => {
    const waits: Ask = (_, { signal }) =>
      new Promise((_done, fail) => {
        signal.addEventListener("abort", () => fail(signal.reason as Error));
      });
    const timeout = vi.spyOn(AbortSignal, "timeout").mockImplementation(() => AbortSignal.abort(new Error("too late")));
    const answer = look((address, how) => (how.signal.aborted ? Promise.reject(how.signal.reason as Error) : waits(address, how)));
    expect(await answer).toEqual({ is: "unknown" });
    expect(timeout).toHaveBeenCalledWith(3_000);
    timeout.mockRestore();
  });
});

const MINUTE = 60_000;

/** A site with its own clock, whose GitHub can change. */
function site(start: Ask, shelf = memory()) {
  let [ask, time, asked] = [start, 0, 0];
  const work: Promise<unknown>[] = [];
  const newest = remembering({
    ask: (address, how) => {
      if (address === LIST) asked += 1;
      return ask(address, how);
    },
    shelf,
    later: (own) => work.push(own),
    now: () => time,
  });
  return {
    newest,
    shelf,
    asked: () => asked,
    become: (next: Ask) => {
      ask = next;
    },
    wait: (minutes: number) => {
      time += minutes * MINUTE;
    },
    /** Finishes everything that goes on after a page was sent. */
    settle: async () => {
      while (work.length > 0) await work.shift();
    },
  };
}

function memory(text: string | null = null): Shelf & { text: string | null } {
  return {
    text,
    async get() {
      return this.text;
    },
    async put(next) {
      this.text = next;
    },
  };
}

const down: Ask = async () => new Response("", { status: 503 });

describe("remembering the newest build", () => {
  it("asks once for many visits", async () => {
    const own = site(gitHub("0.1.0"));
    for (let visit = 0; visit < 5; visit += 1) expect(await own.newest()).toEqual(out("0.1.0"));
    expect(own.asked()).toBe(1);
  });

  it("shows the build it knows, and asks for a newer one afterwards", async () => {
    const own = site(gitHub("0.1.0"));
    await own.newest();
    own.become(gitHub("0.2.0"));
    own.wait(6);
    expect(await own.newest()).toEqual(out("0.1.0"));
    // Another visitor meanwhile doesn't make it ask twice.
    await own.newest();
    await own.settle();
    expect(own.asked()).toBe(2);
    expect(await own.newest()).toEqual(out("0.2.0"));
  });

  it("sees the first release within a minute", async () => {
    const own = site(gitHub(null));
    expect(await own.newest()).toEqual({ is: "none" });
    own.become(gitHub("0.1.0"));
    own.wait(0.9);
    expect(await own.newest()).toEqual({ is: "none" });
    own.wait(0.2);
    expect(await own.newest()).toEqual(out("0.1.0"));
  });

  it("keeps a build on offer while GitHub is down, and asks again as soon as it can", async () => {
    const own = site(gitHub("0.1.0"));
    await own.newest();
    own.become(down);
    own.wait(6);
    await own.newest();
    await own.settle();
    expect(await own.newest()).toEqual(out("0.1.0"));
    own.wait(26 * 60);
    expect(await own.newest()).toEqual(out("0.1.0"));
    own.become(gitHub("0.3.0"));
    expect(await own.newest()).toEqual(out("0.3.0"));
  });

  it("never keeps that it doesn't know", async () => {
    const own = site(down);
    expect(await own.newest()).toEqual({ is: "unknown" });
    await own.settle();
    expect(own.shelf.text).toBeNull();
    own.become(gitHub("0.1.0"));
    expect(await own.newest()).toEqual(out("0.1.0"));
  });

  it("takes what another part of the site has put on the shelf", async () => {
    const first = site(gitHub("0.1.0"));
    await first.newest();
    await first.settle();
    const second = site(down, first.shelf);
    expect(await second.newest()).toEqual(out("0.1.0"));
    expect(second.asked()).toBe(0);
  });

  it("asks GitHub when the shelf is broken or has nonsense on it", async () => {
    const broken: Shelf = { get: () => Promise.reject(new Error("no shelf")), put: async () => {} };
    expect(await remembering({ ask: gitHub("0.1.0"), shelf: broken, later: () => {} })()).toEqual(out("0.1.0"));
    expect(await site(gitHub("0.1.0"), memory("{not json")).newest()).toEqual(out("0.1.0"));
  });

  it("always offers the newest build within minutes, whatever happens before", async () => {
    const event = fc.oneof(
      fc.record({ is: fc.constant("release" as const) }),
      fc.record({ is: fc.constant("down" as const) }),
      fc.record({ is: fc.constant("up" as const) }),
      fc.record({ is: fc.constant("visit" as const) }),
      fc.record({ is: fc.constant("wait" as const), minutes: fc.integer({ min: 0, max: 3_000 }) }),
    );
    await fc.assert(
      fc.asyncProperty(fc.array(event, { maxLength: 30 }), async (events) => {
        const own = site(gitHub(null));
        let patch = 0;
        const now = () => gitHub(patch ? `0.1.${patch}` : null);
        for (const one of events) {
          if (one.is === "release") patch += 1;
          if (one.is === "wait") own.wait(one.minutes);
          if (one.is === "visit") await own.newest();
          else if (one.is === "down") own.become(down);
          else if (one.is !== "wait") own.become(now());
          await own.settle();
        }
        own.become(now());
        own.wait(6);
        await own.newest();
        await own.settle();
        expect(await own.newest()).toEqual(patch ? out(`0.1.${patch}`) : { is: "none" });
      }),
    );
  });
});

describe("the way to the file", () => {
  const ask = (path: string, method = "GET") => new Request(`https://zoba.dev${path}`, { method });

  it.each([
    ["mac", "macos-arm64.dmg"],
    ["mac-intel", "macos-x64.dmg"],
    ["windows", "windows-x64-setup.exe"],
    ["windows-arm", "windows-arm64-setup.exe"],
    ["linux", "linux-x64.AppImage"],
    ["linux-arm", "linux-arm64.AppImage"],
  ])("goes from /download/%s to the newest %s", async (word, end) => {
    const answer = await handOut(ask(`/download/${word}`), async () => out("0.1.0"));
    expect(answer?.status).toBe(302);
    expect(answer?.headers.get("location")).toBe(`${SOURCE}/releases/download/v0.1.0/Zoba-0.1.0-${end}`);
    expect(answer?.headers.get("cache-control")).toBe("no-store");
    expect(FILES.some((own) => own[2] === end)).toBe(true);
  });

  it("goes to the page about downloads when there is no such file, and to GitHub when nobody knows", () => {
    const { release } = out("0.1.0");
    const without = { ...release, downloads: release.downloads.slice(1) };
    expect(wayTo({ is: "out", release: without }, "macos-arm64.dmg")).toBe("/download");
    expect(wayTo({ is: "none" }, "macos-arm64.dmg")).toBe("/download");
    expect(wayTo({ is: "unknown" }, "macos-arm64.dmg")).toBe(`${SOURCE}/releases`);
  });

  it("leaves other addresses alone, without asking anybody", async () => {
    const newest = vi.fn(async () => out("0.1.0"));
    for (const path of ["/", "/download", "/download/mac/", "/download/macos", "/?to=/download/mac"]) {
      expect(await handOut(ask(path), newest)).toBeNull();
    }
    expect(newest).not.toHaveBeenCalled();
  });

  it("only hands something out", async () => {
    expect((await handOut(ask("/download/mac", "HEAD"), async () => ({ is: "none" })))?.status).toBe(302);
    const refused = await handOut(ask("/download/mac", "POST"), async () => ({ is: "none" }));
    expect([refused?.status, refused?.headers.get("allow")]).toEqual([405, "GET, HEAD"]);
  });
});
