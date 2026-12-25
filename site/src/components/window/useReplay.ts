//
//  Zoba
//  useReplay.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Which step of the replay is shown, and whether it goes on by itself.
import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { ANSWERED, ASKED, LAST, step } from "../../lib/replay";

/** How long a step stays, in milliseconds: the small parts at the start go by quickly, words take time to read. */
export function stays(n: number): number {
  if (n === ASKED || n === ANSWERED) return 2400;
  if (n <= 5) return 420;
  return step(n).what.startsWith("Put in the photo") ? 520 : 850;
}

export interface Replay {
  readonly n: number;
  readonly isPlaying: boolean;
  /** Shows a step, and stops there. */
  readonly go: (n: number) => void;
  /** Goes on from where it is, or from the start when it is at its end. */
  readonly play: () => void;
  readonly pause: () => void;
}

/**
 * It starts with the finished design. The first time enough of it can be seen
 * it plays once, unless somebody has used it already or doesn't want motion.
 */
export function useReplay(on: RefObject<HTMLElement | null>): Replay {
  const [n, setN] = useState(LAST);
  const [isPlaying, setIsPlaying] = useState(false);
  const isUsed = useRef(false);

  const go = useCallback((to: number) => {
    isUsed.current = true;
    setIsPlaying(false);
    setN(step(to).n);
  }, []);
  const play = useCallback(() => {
    isUsed.current = true;
    setN((now) => (now >= LAST ? 1 : now));
    setIsPlaying(true);
  }, []);
  const pause = useCallback(() => {
    isUsed.current = true;
    setIsPlaying(false);
  }, []);

  useEffect(() => {
    if (!isPlaying) return;
    const next = window.setTimeout(() => {
      if (n >= LAST) setIsPlaying(false);
      else setN(n + 1);
    }, stays(n));
    return () => window.clearTimeout(next);
  }, [isPlaying, n]);

  useEffect(() => {
    const own = on.current;
    if (!own || !("IntersectionObserver" in window)) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    const watch = new IntersectionObserver(
      ([seen]) => {
        if (!seen?.isIntersecting) return;
        watch.disconnect();
        if (isUsed.current) return;
        play();
      },
      { threshold: 0.55 },
    );
    watch.observe(own);
    return () => watch.disconnect();
  }, [on, play]);

  return { n, isPlaying, go, play, pause };
}
