//
//  Zoba
//  SiteChrome.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What stands over and under every page. On the first page both lie on the
// orange of what is next to them (app.css).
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

interface ChromeProps {
  readonly isOnEmber?: boolean;
}

/** Links with room for a finger around them. */
const LINK = "inline-flex min-h-11 items-center underline-offset-[0.28em] hover:underline";

export function SiteHeader({ isOnEmber = false }: ChromeProps) {
  return (
    <header className={`site-header flex items-center justify-between ${isOnEmber ? "hero-in on-ember" : "column"}`}>
      <Name className="py-2" />
      <nav aria-label="Pages" className="-mx-2 flex text-base font-medium min-[360px]:gap-2 min-[360px]:text-[1.0625rem] sm:gap-3">
        {PAGES.slice(0, 2).map((page) => (
          <Link key={page.to} to={page.to} className={`${LINK} px-2 aria-[current=page]:underline`}>
            {page.title}
          </Link>
        ))}
        <a href={SOURCE} className={`${LINK} px-2`}>
          GitHub
        </a>
      </nav>
    </header>
  );
}

export function SiteFooter({ isOnEmber = false }: ChromeProps) {
  return (
    <footer
      className={`site-footer column flex flex-wrap content-end items-center justify-between gap-x-10 text-[0.9375rem] ${
        isOnEmber ? "on-ember" : ""
      }`}
    >
      <p>© 2026 Codecraft Solutions</p>
      <nav aria-label="All pages" className="-mx-2 flex flex-wrap gap-x-2">
        {PAGES.map((page) => (
          <Link key={page.to} to={page.to} className={`${LINK} px-2`}>
            {page.title}
          </Link>
        ))}
        <a href={SOURCE} className={`${LINK} px-2`}>
          GitHub
        </a>
      </nav>
    </footer>
  );
}
