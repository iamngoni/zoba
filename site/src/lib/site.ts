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
  "Zoba is a free design app for Mac, Windows and Linux. You, Claude and Codex draw in the same file at once, and every change keeps the name of who made it.";

/** What Zoba can read web pages with. */
export const BROWSERS = "Chrome, Edge, Brave, Vivaldi or Chromium";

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
