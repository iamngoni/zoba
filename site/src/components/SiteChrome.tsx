//
//  Zoba
//  SiteChrome.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What stands over and under every page.
import { Link } from "@tanstack/react-router";
import { SOURCE } from "../lib/release";
import { DrawnWords } from "./Pen";

const PAGES = [
  { to: "/download", title: "Download" },
  { to: "/help", title: "Help" },
  { to: "/privacy", title: "Privacy" },
] as const;

/** The name as it is drawn, as a link to the first page. */
export function Name({ className }: { readonly className?: string }) {
  return (
    <Link to="/" aria-label="Zoba" className={`inline-block ${className ?? ""}`}>
      <DrawnWords words="Zoba" ink={25} className="h-[1.7rem] w-auto" />
    </Link>
  );
}

export function SiteHeader({ width = "column" }: { readonly width?: string }) {
  return (
    <header className={`${width} flex items-center justify-between py-6`}>
      <Name />
      <nav aria-label="Pages" className="flex gap-6 text-[1.0625rem] font-medium">
        {PAGES.slice(0, 2).map((page) => (
          <Link key={page.to} to={page.to} className="py-2 underline-offset-[0.28em] hover:underline aria-[current=page]:underline">
            {page.title}
          </Link>
        ))}
        <a href={SOURCE} className="py-2 underline-offset-[0.28em] hover:underline">
          GitHub
        </a>
      </nav>
    </header>
  );
}

export function SiteFooter() {
  return (
    <footer className="column flex flex-wrap items-baseline justify-between gap-x-10 gap-y-3 py-10 text-[0.9375rem]">
      <p>© 2026 Codecraft Solutions</p>
      <nav aria-label="All pages" className="flex flex-wrap gap-x-6 gap-y-2">
        {PAGES.map((page) => (
          <Link key={page.to} to={page.to} className="underline-offset-[0.28em] hover:underline">
            {page.title}
          </Link>
        ))}
        <a href={SOURCE} className="underline-offset-[0.28em] hover:underline">
          GitHub
        </a>
      </nav>
    </footer>
  );
}
