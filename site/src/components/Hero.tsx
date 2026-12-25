//
//  Zoba
//  Hero.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The start of the first page: the headline on its Z, what Zoba is, the
// download, and the window, whose upper part still lies on the orange. The
// header lies on it too, over the room this leaves at the top.
import { CREDITS } from "../lib/replay";
import type { Visit } from "../lib/useVisit";
import { TALL, WIDE } from "../lib/zed";
import { DownloadButton, DownloadFacts } from "./DownloadButton";
import { Zed } from "./Zed";
import { ZobaWindow } from "./window/ZobaWindow";

export function Hero({ newest, system }: Visit) {
  return (
    <>
      <div className="ember under-header pb-[clamp(9rem,17vw,16rem)]">
        <div className="hero-in">
          <h1 className="sr-only">Draw with your agents</h1>
          <Zed shape={WIDE} className="mt-2 max-sm:hidden" />
          <Zed shape={TALL} className="mt-4 sm:hidden" />
          <div className="mt-9 grid items-start gap-x-14 gap-y-7 sm:mt-11 md:grid-cols-[minmax(0,1fr)_auto]">
            <p className="lead max-w-[35rem] font-medium">
              Zoba is a design app for Mac, Windows and Linux. You, Claude and Codex draw in the same file at the same time, and every
              change keeps the name of who made it.
            </p>
            <div className="max-w-[23rem]">
              <DownloadButton newest={newest} system={system} on="ember" />
              <p className="mt-3 text-[0.9375rem] leading-snug">
                <DownloadFacts newest={newest} system={system} />
              </p>
            </div>
          </div>
        </div>
      </div>
      <section aria-labelledby="window-title" className="-mt-[clamp(6.5rem,13vw,12.5rem)] pb-[clamp(4.5rem,8vw,7rem)]">
        <div className="hero-window">
          <ZobaWindow />
        </div>
        <div className="column mt-10 grid gap-x-14 gap-y-4 lg:mt-14 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
          <h2 id="window-title" className="title-2 max-w-[13ch]">
            Everybody is in the same file
          </h2>
          <div className="lead max-w-[42rem] text-soft">
            <p>
              This is a real design with its real history. Claude made the parts and the first screen. Codex made the second one while
              Claude drew the poster, and then a comment changed it. Go through the last changes to see the design as it was after each of
              them, or click anything in it to see what it is made of.
            </p>
            <p className="mt-4">
              The screens aren’t pictures. They are the web pages Zoba writes when you export a design, so they stay sharp at any size.
            </p>
            <Credits />
          </div>
        </div>
      </section>
    </>
  );
}

/** Who took the photos. Zoba keeps this in the file, next to each picture. */
function Credits() {
  return (
    <p className="mt-6 text-[0.875rem] leading-normal text-faint">
      The agents found the photos on Wikimedia Commons through Zoba, and Zoba cut the birds out:{" "}
      {CREDITS.map((own, at) => (
        <span key={own.page}>
          <a href={own.page} className="underline underline-offset-2">
            {own.title}
          </a>{" "}
          by {own.by},{" "}
          <a href={own.terms} className="underline underline-offset-2">
            {own.licence}
          </a>
          {at < CREDITS.length - 1 ? "; " : ". The cut-outs have the same licences."}
        </span>
      ))}
    </p>
  );
}
