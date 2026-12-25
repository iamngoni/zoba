//
//  Zoba
//  newest.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The newest build, with GitHub to ask and Cloudflare's cache to keep it in.
import { waitUntil } from "cloudflare:workers";
import { remembering } from "./downloads";

/** An address of our own that no page has. */
const KEY = "https://zoba.dev/.kept/newest-files";

/** Cloudflare's cache for the place a visitor is near to. */
const near = () => (caches as unknown as { readonly default: Cache }).default;

export const newest = remembering({
  ask: (address, how) => fetch(address, how),
  shelf: {
    get: async () => (await near().match(KEY))?.text() ?? null,
    put: (text) => near().put(KEY, new Response(text, { headers: { "cache-control": "max-age=604800" } })),
  },
  later: waitUntil,
});
