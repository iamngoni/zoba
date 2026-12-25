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

/** The same answer with the safe headers. Pages are asked for again each time, because the newest build is on them. */
export function secure(answer: Response): Response {
  const headers = new Headers(answer.headers);
  for (const [name, value] of Object.entries(SAFE)) headers.set(name, value);
  if ((headers.get("content-type") ?? "").startsWith("text/html")) headers.set("cache-control", "private, no-cache");
  return new Response(answer.body, { status: answer.status, statusText: answer.statusText, headers });
}
