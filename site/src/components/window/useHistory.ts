//
//  Zoba
//  useHistory.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Which change of the design is shown. The first time enough of the window can
// be seen, the design draws itself once. That takes less than five seconds, so
// it needs no way to stop it. From then on the list of changes says it.
import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { LAST, STEPS, focus, step } from "../../lib/replay";

/** How long the design takes to draw itself, and how long one change stays at most, in milliseconds. */
export const GROWING = 4_600;
const LONGEST = 550;
/** How much of the window has to be in view for it. */
const ENOUGH = 0.55;

/** A screen this narrow shows one piece of the design at a time (window.css). */
const NARROW = "(max-width: 767px)";

/** The changes the design draws itself with: all of them, or only those of the piece that a phone shows. */
export function wayOf(isNarrow: boolean): readonly number[] {
  const piece = focus(LAST)?.id;
  return STEPS.map((own) => own.n).filter((n) => !isNarrow || focus(n)?.id === piece);
}

export interface History {
  /** The change that is shown: the one the mouse is on, or the one that was picked. */
  readonly n: number;
  readonly picked: number;
  /** Whether the design is drawing itself. */
  readonly isGrowing: boolean;
  readonly pick: (n: number) => void;
  /** Shows a change only as long as the mouse is on it. Nothing ends that. */
  readonly peek: (n: number | null) => void;
  /** Leaves the design as it is now. */
  readonly stay: () => void;
}

/** What is still to come while the design draws itself. */
interface Way {
  readonly next: readonly number[];
  readonly pace: number;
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
    const [now, ...next] = way.next;
    const timer = window.setTimeout(() => {
      if (now !== undefined) setPicked(now);
      setWay(next.length > 0 ? { ...way, next } : null);
    }, way.pace);
    return () => window.clearTimeout(timer);
  }, [way]);

  useEffect(() => {
    const own = on.current;
    if (!own || !("IntersectionObserver" in window)) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    const watch = new IntersectionObserver(
      ([seen]) => {
        // `isIntersecting` would already be true for the first line of pixels.
        if (!seen || seen.intersectionRatio < ENOUGH) return;
        watch.disconnect();
        if (isUsed.current) return;
        const [first = LAST, ...next] = wayOf(window.matchMedia?.(NARROW).matches ?? false);
        setPicked(first);
        setWay({ next, pace: Math.min(LONGEST, GROWING / next.length) });
      },
      { threshold: ENOUGH },
    );
    watch.observe(own);
    return () => watch.disconnect();
  }, [on]);

  return { n: peeked ?? picked, picked, isGrowing: way !== null, pick, peek, stay };
}
