//
//  Zoba
//  Closing.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The end of the first page: the orange again, and words drawn with the same
// pen. The footer lies on it too, over the room this leaves at the bottom.
import type { Visit } from "../lib/useVisit";
import { DownloadButton, DownloadFacts } from "./DownloadButton";
import { DrawnWords } from "./Pen";

export function Closing({ newest, system }: Visit) {
  return (
    <section aria-labelledby="closing-title" className="ember over-footer pt-[clamp(4.5rem,9vw,8rem)]">
      <div className="column">
        <h2 id="closing-title" className="sr-only">
          Your turn
        </h2>
        <DrawnWords words="Your turn" ink={24} className="h-auto w-full max-w-[58rem]" />
        <div className="mt-[clamp(2.5rem,5vw,4.5rem)] flex flex-wrap items-center gap-x-8 gap-y-5">
          <DownloadButton newest={newest} system={system} on="ember" />
          <p className="max-w-[26rem] text-[1.0625rem] leading-snug">
            <DownloadFacts newest={newest} system={system} />
          </p>
        </div>
      </div>
    </section>
  );
}
