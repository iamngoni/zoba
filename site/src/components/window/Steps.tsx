//
//  Zoba
//  Steps.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The line under the window: a mark for every step in the colour of whoever
// did it. The square on it can be pulled, as the corners of the headline can.
import { LAST, STEPS, type Step, step } from "../../lib/replay";
import { Icon } from "../icons";
import type { Replay } from "./useReplay";

/** A step as a sentence after a name: "added the button and the tabs". */
export function sentence({ what }: Step): string {
  return what.charAt(0).toLowerCase() + what.slice(1);
}

export function Steps({ replay }: { readonly replay: Replay }) {
  const { n, isPlaying, go, play, pause } = replay;
  const now = step(n);
  return (
    <div>
      <div className="steps">
        <button type="button" className="steps-play" onClick={isPlaying ? pause : play} aria-label={isPlaying ? "Pause" : "Play all steps"}>
          <Icon name={isPlaying ? "pause" : "play"} size={20} />
        </button>
        <div className="steps-line">
          <div className="steps-marks" aria-hidden="true">
            {STEPS.map((own) => (
              <i key={own.n} data-who={own.who} data-past={own.n <= n} style={{ left: `${((own.n - 1) / (LAST - 1)) * 100}%` }} />
            ))}
          </div>
          <input
            type="range"
            min={1}
            max={LAST}
            step={1}
            value={n}
            onChange={(event) => go(Number(event.target.value))}
            aria-label="Step of the design's history"
            aria-valuetext={`Step ${n} of ${LAST}: ${now.who} ${sentence(now)}`}
          />
        </div>
      </div>
      <p className="mt-2 flex min-h-[3.1em] items-start gap-x-2.5 text-[1.0625rem] leading-snug sm:min-h-0" data-who={now.who}>
        <span className="mt-[0.36em] size-3 flex-none rounded-full bg-[var(--hue)]" aria-hidden="true" />
        <span>
          <b className="font-semibold">{now.who}</b> {sentence(now)}
          <span className="ml-2 whitespace-nowrap text-faint tabular-nums">
            {n} of {LAST}
          </span>
        </span>
      </p>
    </div>
  );
}
