//
//  Zoba
//  Safe.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Why nobody has to be afraid of letting agents into a design.
import { keyOn } from "../lib/system";
import { useVisit } from "../lib/useVisit";

const factsWith = (undo: string): readonly (readonly [title: string, words: string])[] => [
  [
    "Undo is yours",
    `${undo} takes back your own last change. What your agents did in the meantime stays as it is, and each agent has its own Undo too.`,
  ],
  [
    "Every version stays",
    "The history says who did what, and when. Go back to any version, or take back a single change from the middle of it.",
  ],
  [
    "It gets over a crash",
    "We stopped Zoba’s engine dead 4,800 times in the middle of its work, and looked after each. Not one change it had confirmed was lost.",
  ],
  [
    "There is a second copy",
    "When iCloud Drive or OneDrive is on, a design you work on is copied there every ten minutes: the last 30 copies, and one a day for 90 days.",
  ],
  ["Large designs are fine", "A design with 19,663 layers opens in 0.4 seconds on an M4 Pro."],
  [
    "In and out",
    "Web pages, SVGs and .pen files, with their components and variables, become layers. Out go PNG, JPEG, WebP, SVG, PDF, HTML, Tailwind and CSS, and a flow of screens as one page to click through.",
  ],
];

export function Safe() {
  const { system } = useVisit();
  return (
    <section aria-labelledby="safe-title" className="column pb-[clamp(4.5rem,9vw,8rem)]">
      <h2 id="safe-title" className="title-2">
        Nothing gets lost
      </h2>
      <dl className="mt-10 grid gap-x-14 gap-y-9 sm:grid-cols-2 lg:mt-14 lg:grid-cols-3">
        {factsWith(keyOn(system, "⌘Z")).map(([title, words]) => (
          <div key={title}>
            <dt className="title-3">{title}</dt>
            <dd className="mt-2 text-soft">{words}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
