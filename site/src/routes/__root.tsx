//
//  Zoba
//  __root.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The document all pages are in, and the page for addresses that don't exist.
import latin from "@fontsource-variable/sn-pro/files/sn-pro-latin-wght-normal.woff2?url";
import { HeadContent, Link, Outlet, Scripts, createRootRoute, useRouter } from "@tanstack/react-router";
import { type ReactNode, useEffect } from "react";
import { SiteFooter, SiteHeader } from "../components/SiteChrome";
import { ABOUT, SITE } from "../lib/site";
import { toStart } from "../lib/start";
import { getVisit } from "../server/fns";
import css from "../styles/app.css?url";

export const Route = createRootRoute({
  // Every page may need to know which build is the newest, and for which system. It is asked for once a visit.
  loader: () => getVisit(),
  staleTime: Number.POSITIVE_INFINITY,
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1, viewport-fit=cover" },
      { name: "theme-color", content: "#e8693d", media: "(prefers-color-scheme: light)" },
      { name: "theme-color", content: "#cf5a33", media: "(prefers-color-scheme: dark)" },
      { property: "og:type", content: "website" },
      { property: "og:site_name", content: "Zoba" },
      { property: "og:title", content: "Zoba, a design app you share with your agents" },
      { property: "og:description", content: ABOUT },
      { property: "og:image", content: `${SITE}/og.png` },
      { property: "og:image:width", content: "1200" },
      { property: "og:image:height", content: "630" },
      { property: "og:image:alt", content: "A large Z with the words: Draw with your agents" },
      { name: "twitter:card", content: "summary_large_image" },
    ],
    links: [
      { rel: "preload", href: latin, as: "font", type: "font/woff2", crossOrigin: "anonymous" },
      { rel: "stylesheet", href: css },
      { rel: "icon", type: "image/svg+xml", href: "/icon.svg" },
      { rel: "icon", type: "image/png", sizes: "96x96", href: "/icon-96.png" },
      { rel: "apple-touch-icon", href: "/apple-touch-icon.png" },
    ],
  }),
  shellComponent: Shell,
  component: Page,
  notFoundComponent: Missing,
});

function Page() {
  const router = useRouter();
  useEffect(
    () =>
      router.subscribe("onRendered", ({ fromLocation, toLocation, pathChanged }) => {
        if (fromLocation && pathChanged && !toLocation.hash) toStart();
      }),
    [router],
  );
  return <Outlet />;
}

function Shell({ children }: { readonly children: ReactNode }) {
  return (
    <html lang="en">
      <head>
        <HeadContent />
      </head>
      <body>
        <a
          href="#main"
          className="sr-only z-50 rounded-lg bg-ink px-4 py-2 text-page focus:not-sr-only focus:fixed focus:top-3 focus:left-3"
        >
          Skip to the page
        </a>
        {children}
        <Scripts />
      </body>
    </html>
  );
}

function Missing() {
  return (
    <>
      <SiteHeader />
      <main id="main" className="column min-h-[60vh] py-16 sm:py-24">
        <h1 className="title-1 max-w-[14ch]">There is nothing on this page yet</h1>
        <p className="lead mt-6 max-w-[34rem] text-soft">
          The address may have a typing error in it, or the page is gone. Everything there is starts at{" "}
          <Link to="/" className="link">
            zoba.dev
          </Link>
          .
        </p>
      </main>
      <SiteFooter />
    </>
  );
}
