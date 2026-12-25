//
//  Zoba
//  headers.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import fc from "fast-check";
import { pack, redirect, secure } from "./headers";

describe("the site's one name", () => {
  it("sends www to it with the rest of the address as it was", () => {
    fc.assert(
      fc.property(fc.webPath(), fc.webQueryParameters(), (path, query) => {
        const from = new URL(`https://www.zoba.dev${path}?${query}`);
        const answer = redirect(from);
        expect(answer?.status).toBe(301);
        const to = new URL(answer?.headers.get("location") ?? "");
        expect(to.host).toBe("zoba.dev");
        expect([to.pathname, to.search]).toEqual([from.pathname, from.search]);
      }),
    );
  });

  it("leaves its own address alone", () => {
    expect(redirect(new URL("https://zoba.dev/help"))).toBeNull();
    expect(redirect(new URL("http://localhost:4318/"))).toBeNull();
  });
});

describe("what every answer carries", () => {
  it("has the safe headers, and all it had before", async () => {
    const answer = secure(new Response("body", { status: 404, headers: { "content-type": "text/plain", "x-own": "1" } }));
    expect(answer.status).toBe(404);
    expect(await answer.text()).toBe("body");
    expect(answer.headers.get("x-own")).toBe("1");
    expect(answer.headers.get("x-frame-options")).toBe("DENY");
    expect(answer.headers.get("x-content-type-options")).toBe("nosniff");
    expect(answer.headers.get("cache-control")).toBeNull();
  });

  it("has pages asked for again each time, and left as they are", () => {
    const page = secure(new Response("", { headers: { "content-type": "text/html; charset=utf-8" } }));
    // Without "no-transform", Cloudflare puts its counting script into them.
    expect(page.headers.get("cache-control")).toBe("private, no-cache, no-transform");
  });

  it("can be put on an answer that nobody may change", () => {
    expect(secure(Response.redirect("https://zoba.dev/", 301)).headers.get("x-frame-options")).toBe("DENY");
    expect(secure(new Response("")).headers.get("referrer-policy")).toBe("strict-origin-when-cross-origin");
  });
});

describe("packing a page", () => {
  const page = (body: string | null, headers: Record<string, string> = {}) =>
    new Response(body, { status: 203, headers: { "content-type": "text/html; charset=utf-8", ...headers } });
  const from = (accepts: string, cf?: { readonly clientAcceptEncoding?: string }) =>
    Object.assign(new Request("https://zoba.dev/", { headers: { "accept-encoding": accepts } }), cf ? { cf } : {});

  it("sends the same page in fewer bytes", async () => {
    await fc.assert(
      fc.asyncProperty(fc.string({ unit: "grapheme", minLength: 1 }), async (words) => {
        const packed = pack(from("gzip, br"), page(words));
        expect(packed.status).toBe(203);
        expect(packed.headers.get("content-encoding")).toBe("gzip");
        expect(packed.headers.get("vary")).toBe("accept-encoding");
        const open = packed.body?.pipeThrough(new DecompressionStream("gzip"));
        expect(await new Response(open).text()).toBe(await page(words).text());
      }),
      { numRuns: 50 },
    );
    const long = pack(from("gzip"), page("<p>the same again</p>".repeat(2_000)));
    expect((await long.arrayBuffer()).byteLength).toBeLessThan(1_000);
  });

  it("leaves alone what isn't a page, is empty, or is packed already", () => {
    const code = new Response("let a = 1", { headers: { "content-type": "text/javascript" } });
    for (const answer of [code, page(null), page("x", { "content-encoding": "br" })]) expect(pack(from("gzip"), answer)).toBe(answer);
  });

  it("asks the browser, not Cloudflare, whether it can unpack it", () => {
    const answer = page("x");
    expect(pack(from("br"), answer)).toBe(answer);
    expect(pack(from("gzip, br", { clientAcceptEncoding: "identity" }), answer)).toBe(answer);
    expect(pack(from("br", { clientAcceptEncoding: "deflate, gzip" }), answer)).not.toBe(answer);
  });
});
