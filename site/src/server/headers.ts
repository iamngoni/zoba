//
//  Zoba
//  headers.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What every answer of the site carries, and the one name the site has.

const SAFE: Readonly<Record<string, string>> = {
  "strict-transport-security": "max-age=63072000; includeSubDomains",
  "x-content-type-options": "nosniff",
  "referrer-policy": "strict-origin-when-cross-origin",
  "permissions-policy": "camera=(), microphone=(), geolocation=()",
  "x-frame-options": "DENY",
  "cross-origin-opener-policy": "same-origin",
};

/** Sends www.zoba.dev to zoba.dev, with the rest of the address as it was. */
export function redirect(url: URL): Response | null {
  if (url.hostname !== "www.zoba.dev") return null;
  const to = new URL(url);
  to.hostname = "zoba.dev";
  return Response.redirect(to.toString(), 301);
}

/**
 * Pages are asked for again each time, because the newest build is on them.
 * `no-transform` keeps Cloudflare from putting its counting script into them,
 * which it does by itself on new sites. The privacy page says there is none.
 */
const PAGE = "private, no-cache, no-transform";

function isPage(headers: Headers): boolean {
  return (headers.get("content-type") ?? "").startsWith("text/html");
}

/** The same answer with the safe headers. */
export function secure(answer: Response): Response {
  const headers = new Headers(answer.headers);
  for (const [name, value] of Object.entries(SAFE)) headers.set(name, value);
  if (isPage(headers)) headers.set("cache-control", PAGE);
  return new Response(answer.body, { status: answer.status, statusText: answer.statusText, headers });
}

/** Packs a page for the way, which Cloudflare leaves to us when it may not change it. */
export function pack(request: Request, answer: Response): Response {
  if (!answer.body || !isPage(answer.headers) || answer.headers.has("content-encoding") || !takesGzip(request)) return answer;
  const headers = new Headers(answer.headers);
  headers.set("content-encoding", "gzip");
  headers.append("vary", "accept-encoding");
  headers.delete("content-length");
  // "manual" says that the body is packed already.
  const how: ResponseInit & { readonly encodeBody: "manual" } = { status: answer.status, statusText: answer.statusText, headers, encodeBody: "manual" };
  return new Response(answer.body.pipeThrough(new CompressionStream("gzip")), how);
}

/** Whether a browser can unpack gzip. Cloudflare may put its own words into the header, and then keeps the browser's here. */
function takesGzip(request: Request): boolean {
  const { cf } = request as Request & { readonly cf?: { readonly clientAcceptEncoding?: string } };
  return /\bgzip\b/.test(cf?.clientAcceptEncoding ?? request.headers.get("accept-encoding") ?? "");
}
