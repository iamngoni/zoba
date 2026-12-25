//
//  Zoba
//  site.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What the site says about itself to browsers and other sites.

export const SITE = "https://zoba.dev";
export const ABOUT =
  "Zoba is a free design app for the Mac. You, Claude and Codex draw in the same file at the same time, and every change keeps the name of who made it.";

/** The title, description and address of one page. */
export function about(title: string, description: string, path: string) {
  return {
    meta: [
      { title },
      { name: "description", content: description },
      { property: "og:url", content: `${SITE}${path}` },
    ],
    links: [{ rel: "canonical", href: `${SITE}${path}` }],
  };
}
