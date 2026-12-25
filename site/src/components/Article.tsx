//
//  Zoba
//  Article.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// A page to read: a title, a list of its parts, and the parts.
import type { ReactNode } from "react";
import { keyOn } from "../lib/system";
import { useVisit } from "../lib/useVisit";
import { CopyButton, Lines } from "./Code";
import { SiteFooter, SiteHeader } from "./SiteChrome";

export interface Part {
  /** What the address of the part ends with. */
  readonly id: string;
  readonly title: string;
  readonly body: ReactNode;
}

interface ArticleProps {
  readonly title: string;
  readonly lead: string;
  readonly parts: readonly Part[];
}

export function Article({ title, lead, parts }: ArticleProps) {
  return (
    <>
      <SiteHeader />
      <main id="main" className="column pt-10 pb-24 sm:pt-16">
        <h1 className="title-1">{title}</h1>
        <p className="lead mt-6 max-w-[42rem] text-soft">{lead}</p>
        <div className="mt-12 grid gap-x-16 gap-y-10 lg:mt-20 lg:grid-cols-[13rem_minmax(0,1fr)]">
          <nav aria-label="On this page" className="lg:sticky lg:top-8 lg:self-start">
            <ul className="flex flex-wrap gap-x-5 lg:grid lg:gap-x-0">
              {parts.map((part) => (
                <li key={part.id}>
                  <a
                    href={`#${part.id}`}
                    className="inline-flex min-h-11 items-center text-soft underline-offset-[0.25em] hover:text-ink hover:underline"
                  >
                    {part.title}
                  </a>
                </li>
              ))}
            </ul>
          </nav>
          <div className="grid min-w-0 gap-16">
            {parts.map((part) => (
              <section key={part.id} id={part.id} aria-labelledby={`${part.id}-title`} className="reading">
                <h2 id={`${part.id}-title`}>{part.title}</h2>
                {part.body}
              </section>
            ))}
          </div>
        </div>
      </main>
      <SiteFooter />
    </>
  );
}

interface TerminalProps {
  readonly code: string;
  /** What the button says it copies. */
  readonly what: string;
  /** For long lines. */
  readonly isWide?: boolean;
}

/** Lines for a terminal, with a button that copies them. */
export function Terminal({ code, what, isWide }: TerminalProps) {
  return (
    <div className="terminal" data-is-wide={isWide}>
      <Lines code={code} />
      <CopyButton text={code} what={what} />
    </div>
  );
}

/** A shortcut as the visitor's system prints it. It is given as a Mac does. */
export function Key({ children }: { readonly children: string }) {
  const { system } = useVisit();
  return <kbd className="key">{keyOn(system, children)}</kbd>;
}
