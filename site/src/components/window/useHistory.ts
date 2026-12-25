//
//  Zoba
//  useHistory.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Which change of the design is shown. The first time enough of the canvas can
// be seen, the design draws itself once. That takes less than five seconds, so
// it needs no way to stop it. From then on the list of changes says it.
import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { LAST, STEPS, type Step, focus, step } from "../../lib/replay";

/** How long the design takes to draw itself, in milliseconds. */
export const GROWING = 4_600;
/** How much of the canvas has to be in view for it, or how much of the screen it has to fill where it is higher than that. */
const ENOUGH = { ofCanvas: 0.5, ofScreen: 0.6 };
const TENTHS = [0.1, 0.2, 0.3, 0.4, 0.5];

/** A screen this narrow shows one piece of the design at a time (window.css). */
const NARROW = "(max-width: 767px)";
/** What there is time for then: the first two screens as they were when they were done, and how the poster came about. */
const SHORT: readonly number[] = [13, 20, 21, 23, 24, 25, 26, 27, LAST];

/** A change on the way, and how long it stays, in milliseconds. */
export interface Stay {
  readonly n: number;
  readonly time: number;
}

/** The changes the design draws itself with. Going to another screen takes as long as two changes. */
export function wayOf(isNarrow: boolean): readonly Stay[] {
  const all = isNarrow ? SHORT : STEPS.map((own) => own.n);
  const parts = all.map((n, at) => (isNarrow && focus(n)?.id !== focus(all[at - 1] ?? 0)?.id ? 2 : 1));
  // Whatever comes last stays, so it takes no time.
  const whole = parts.slice(0, -1).reduce((sum: number, part) => sum + part, 0);
  return all.map((n, at) => ({ n, time: ((parts[at] ?? 1) * GROWING) / whole }));
}

export interface History {
  /** The change that is shown: the one the mouse is on, or the one that was picked. */
  readonly n: number;
  readonly picked: number;
  /** Whether the design is drawing itself. */
  readonly isGrowing: boolean;
  /** All changes, or those that have come in so far while the design draws itself. */
  readonly listed: readonly Step[];
  readonly pick: (n: number) => void;
  /** Shows a change only as long as the mouse is on it. Nothing ends that. */
  readonly peek: (n: number | null) => void;
  /** Leaves the design as it is now. */
  readonly stay: () => void;
}

/** How far the design has come while it draws itself. */
interface Way {
  readonly all: readonly Stay[];
  readonly at: number;
}

export function useHistory(on: RefObject<HTMLElement | null>): History {
  const [picked, setPicked] = useState(LAST);
  const [peeked, setPeeked] = useState<number | null>(null);
  const [way, setWay] = useState<Way | null>(null);
  const isUsed = useRef(false);

  const stay = useCallback(() => {
    isUsed.current = true;
    setWay(null);
  }, []);
  const pick = useCallback(
    (n: number) => {
      stay();
      setPicked(step(n).n);
    },
    [stay],
  );
  const peek = useCallback(
    (n: number | null) => {
      if (n !== null) stay();
      setPeeked(n);
    },
    [stay],
  );

  useEffect(() => {
    if (!way) return;
    const [now, next, ...later] = way.all.slice(way.at);
    const timer = window.setTimeout(() => {
      if (next) setPicked(next.n);
      setWay(later.length > 0 ? { ...way, at: way.at + 1 } : null);
    }, now?.time);
    return () => window.clearTimeout(timer);
  }, [way]);

  useEffect(() => {
    const own = on.current?.querySelector(".w-canvas");
    if (!own || !("IntersectionObserver" in window)) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    const watch = new IntersectionObserver(
      ([seen]) => {
        // `isIntersecting` would already be true for the first line of pixels.
        const enough = Math.min(ENOUGH.ofCanvas, (ENOUGH.ofScreen * window.innerHeight) / own.clientHeight);
        if (!seen || seen.intersectionRatio < enough) return;
        watch.disconnect();
        if (isUsed.current) return;
        const all = wayOf(window.matchMedia?.(NARROW).matches ?? false);
        setPicked(all[0]?.n ?? LAST);
        setWay({ all, at: 0 });
      },
      { threshold: TENTHS },
    );
    watch.observe(own);
    return () => watch.disconnect();
  }, [on]);

  const listed = way ? way.all.slice(0, way.at + 1).map((own) => step(own.n)) : STEPS;
  return { n: peeked ?? picked, picked, isGrowing: way !== null, listed, pick, peek, stay };
}
