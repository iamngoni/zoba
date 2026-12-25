//
//  Zoba
//  downloads.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Finds the newest build on GitHub, and goes to its files from addresses such as
// /download/mac.
//
// The list of checksums has the same address for every release, and says which
// files are the newest. That needs none of GitHub's API, which hardly answers
// Workers without a key. An answer is kept, here and at Cloudflare, so pages
// don't wait for GitHub, and a build stays on offer while GitHub is down.
import { type Newest, SOURCE, parseSums, withAnswers } from "../lib/release";

const SUMS = `${SOURCE}/releases/latest/download/SHA256SUMS`;
/** How long GitHub may take, in milliseconds. */
const PATIENCE = 3_000;

export type Ask = (address: string, how: { readonly method: "GET" | "HEAD"; readonly signal: AbortSignal }) => Promise<Response>;

/** Asks GitHub which build is the newest. */
export async function look(ask: Ask): Promise<Newest> {
  const signal = AbortSignal.timeout(PATIENCE);
  try {
    const list = await ask(SUMS, { method: "GET", signal });
    if (list.status === 404) return { is: "none" };
    if (!list.ok) throw new Error(`GitHub says ${list.status}`);
    const release = parseSums(await list.text());
    if (!release) throw new Error("SHA256SUMS has no build of Zoba in it");
    // How large they are and since when they are there is good to know, no more.
    const answers = await Promise.all(release.downloads.map(({ url }) => ask(url, { method: "HEAD", signal }).catch(() => null)));
    return { is: "out", release: withAnswers(release, answers.map((own) => (own?.ok ? own.headers : null))) };
  } catch (error) {
    console.error("The newest build can't be found", error);
    return { is: "unknown" };
  }
}

/** An answer, and when it was given. */
interface Kept {
  readonly at: number;
  readonly newest: Newest;
}

/** Where answers are kept between visits. */
export interface Shelf {
  get(): Promise<string | null>;
  put(text: string): Promise<void>;
}

interface Remembering {
  readonly ask: Ask;
  readonly shelf: Shelf;
  /** Finishes something after the page is sent. */
  readonly later: (work: Promise<unknown>) => void;
  readonly now?: () => number;
}

const MINUTE = 60_000;
/** How long an answer is good. The first release should be seen soon after it is out. */
const GOOD_FOR = { out: 5 * MINUTE, none: MINUTE } as const;
/** How long a known build is shown first and asked about afterwards. */
const SHOWN_FOR = 24 * 60 * MINUTE;

/** Says which build is the newest, and asks GitHub only now and then. */
export function remembering({ ask, shelf, later, now = Date.now }: Remembering): () => Promise<Newest> {
  let kept: Kept | null = null;

  const renew = async (): Promise<Newest> => {
    const newest = await look(ask);
    if (newest.is === "unknown") return kept?.newest ?? newest;
    kept = { at: now(), newest };
    later(shelf.put(JSON.stringify(kept)));
    return newest;
  };

  return async () => {
    kept ??= await take(shelf);
    if (!kept || kept.newest.is === "unknown") return renew();
    const age = now() - kept.at;
    if (age < GOOD_FOR[kept.newest.is]) return kept.newest;
    if (kept.newest.is === "none" || age > SHOWN_FOR) return renew();
    const { newest } = kept;
    // Whoever comes next needn't ask as well.
    kept = { at: now(), newest };
    later(renew());
    return newest;
  };
}

/** What is on the shelf. Only this file puts something there. */
async function take(shelf: Shelf): Promise<Kept | null> {
  try {
    const text = await shelf.get();
    return text ? (JSON.parse(text) as Kept) : null;
  } catch {
    return null;
  }
}

/** The addresses of single files, and what the names of these end with. */
const WAYS: ReadonlyMap<string, string> = new Map([
  ["/download/mac", "macos-arm64.dmg"],
  ["/download/mac-intel", "macos-x64.dmg"],
  ["/download/windows", "windows-x64-setup.exe"],
  ["/download/windows-arm", "windows-arm64-setup.exe"],
  ["/download/linux", "linux-x64.AppImage"],
  ["/download/linux-arm", "linux-arm64.AppImage"],
]);

/** Goes to a file of the newest build. Any other address is somebody else's. */
export async function handOut(request: Request, newest: () => Promise<Newest>): Promise<Response | null> {
  const end = WAYS.get(new URL(request.url).pathname);
  if (!end) return null;
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("Only GET and HEAD work here.\n", { status: 405, headers: { allow: "GET, HEAD" } });
  }
  return new Response(null, { status: 302, headers: { location: wayTo(await newest(), end), "cache-control": "no-store" } });
}

/** Where the file is whose name ends like this. Without one, the page about downloads or GitHub's own. */
export function wayTo(newest: Newest, end: string): string {
  if (newest.is === "unknown") return `${SOURCE}/releases`;
  const file = newest.is === "out" ? newest.release.downloads.find((own) => own.file.endsWith(`-${end}`)) : undefined;
  return file?.url ?? "/download";
}
