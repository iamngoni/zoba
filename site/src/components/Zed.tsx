//
//  Zoba
//  Zed.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The headline: a Z as wide as the page with the words on its two bars. Its
// corners can be pulled with a mouse, a finger or the arrow keys. Whoever's
// corner it is comes and brings it back.
import { type CSSProperties, type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from "react";
import {
  CORNERS,
  type Corner,
  type Corners,
  MENDERS,
  MENDING,
  type Mender,
  type Point,
  type Shape,
  TUGGING,
  home,
  line,
  mend,
  menderOf,
  pull,
  pulled,
  restOf,
  tilt,
  tug,
} from "../lib/zed";
import { Pen } from "./Pen";
import { Pointer } from "./Pointer";

/** How long the drawing takes to draw itself once, in milliseconds. */
const DRAWING = 2600;
/** When Claude pulls its corner a little after that began, which shows once that corners can be pulled. */
const TUGS_AT = 2300;
/** How long a corner waits for somebody after it was let go. */
const PATIENCE = 260;
/** The same after an arrow key, because another one may follow. */
const LONGER = 900;
/** How far an arrow key takes a corner, in the drawing's units. */
const NUDGE = 0.045;

const TITLES: Readonly<Record<Corner, string>> = {
  start: "upper left",
  turn: "upper right",
  back: "lower left",
  end: "lower right",
};

const ARROWS: Readonly<Record<string, Point>> = {
  ArrowLeft: { x: -1, y: 0 },
  ArrowRight: { x: 1, y: 0 },
  ArrowUp: { x: 0, y: -1 },
  ArrowDown: { x: 0, y: 1 },
};

type Hands = Readonly<Record<Mender, Point>>;

/** A corner that somebody holds: how far it is pulled, and where that began on the screen. */
interface Hold {
  readonly corner: Corner;
  readonly from: Point;
  readonly by: Point;
}

interface ZedProps {
  readonly shape: Shape;
  readonly className?: string;
}

export function Zed({ shape, className }: ZedProps) {
  const { corners, hands, held, isNew, grab, move, release, nudge } = useCorners(shape);
  const edge = shape.pen / 2;
  const view = { x: -edge, y: -edge, w: shape.w + shape.pen, h: shape.h + shape.pen };
  const across = (x: number) => ((x - view.x) / view.w) * 100;
  const down = (y: number) => ((y - view.y) / view.h) * 100;
  const path = line(shape, corners);
  return (
    <div className={`zed ${className ?? ""}`} data-new={isNew}>
      <svg viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`} aria-hidden="true">
        <path className="zed-under" d={path} strokeWidth={shape.pen} pathLength={1} transform={`translate(0 ${shape.pen * 0.075})`} />
        <path className="zed-line" d={path} strokeWidth={shape.pen} pathLength={1} />
        <g color="var(--c-rust)">
          <g transform={`${tilt(corners.start, corners.turn)} translate(${shape.top.x} ${shape.top.y}) scale(${shape.size})`}>
            <Pen words={shape.top.text} ink={shape.ink} />
          </g>
          <g transform={`${tilt(corners.back, corners.end)} translate(${shape.bottom.x} ${shape.bottom.y}) scale(${shape.size})`}>
            <Pen words={shape.bottom.text} ink={shape.ink} from={16} />
          </g>
        </g>
      </svg>
      {CORNERS.map((corner, at) => (
        <button
          key={corner}
          type="button"
          className="corner"
          data-held={held === corner}
          aria-label={`Move the ${TITLES[corner]} corner of the Z with the arrow keys. ${menderOf(corner)} brings it back.`}
          style={{ left: `${across(corners[corner].x)}%`, top: `${down(corners[corner].y)}%`, "--at": at } as CSSProperties}
          onPointerDown={(event) => grab(corner, event)}
          onPointerMove={(event) => move(event, view.w)}
          onPointerUp={release}
          onPointerCancel={release}
          onKeyDown={(event) => nudge(corner, event)}
        />
      ))}
      {MENDERS.map((who, at) => (
        <Pointer key={who} who={who} at={at} x={across(hands[who].x)} y={down(hands[who].y)} />
      ))}
      {held ? <Pointer who="You" x={across(corners[held].x)} y={down(corners[held].y)} /> : null}
    </div>
  );
}

/** Where everybody is: the corners, those who bring them back, and the visitor. */
function useCorners(shape: Shape) {
  const [corners, setCorners] = useState<Corners>(() => home(shape));
  const [hands, setHands] = useState<Hands>(() => resting(shape));
  const [held, setHeld] = useState<Corner | null>(null);
  const [isNew, setIsNew] = useState(true);
  const hold = useRef<Hold | null>(null);
  const now = useRef(corners);
  const isUsed = useRef(false);
  const ways = useRef(new Map<Mender, () => void>());

  const put = (corner: Corner, to: Point) => {
    now.current = { ...now.current, [corner]: to };
    setCorners(now.current);
  };

  useEffect(() => {
    const done = window.setTimeout(() => setIsNew(false), DRAWING);
    const own = ways.current;
    let frame = 0;
    const shows = window.setTimeout(() => {
      if (isUsed.current || prefersStill()) return;
      const start = performance.now();
      const go = (time: number) => {
        const to = tug(shape, time - start);
        put(restOf("Claude"), to);
        setHands((all) => ({ ...all, Claude: to }));
        if (time - start < TUGGING) frame = requestAnimationFrame(go);
      };
      frame = requestAnimationFrame(go);
      // Whoever takes one of its corners ends it, and then Claude brings both back.
      own.set("Claude", () => cancelAnimationFrame(frame));
    }, TUGS_AT);
    return () => {
      window.clearTimeout(done);
      window.clearTimeout(shows);
      for (const stop of own.values()) stop();
    };
  }, [shape]);

  const stop = (who: Mender) => {
    ways.current.get(who)?.();
    ways.current.delete(who);
  };

  /** Sends whoever's corner it is, after a while. */
  const call = (corner: Corner, patience: number) => {
    const who = menderOf(corner);
    stop(who);
    let frame = 0;
    const wait = window.setTimeout(() => {
      const target = home(shape);
      const away = CORNERS.filter((own) => menderOf(own) === who && !isSame(now.current[own], target[own]));
      const next = away[0];
      if (!next) return;
      if (prefersStill()) {
        for (const own of away) put(own, target[own]);
        return;
      }
      const [rest, from] = [target[restOf(who)], now.current[next]];
      const start = performance.now();
      const go = (time: number) => {
        const after = time - start;
        const at = mend(rest, from, target[next], after);
        put(next, at.corner);
        setHands((own) => ({ ...own, [who]: at.hand }));
        if (after < MENDING) frame = requestAnimationFrame(go);
        else if (away.length > 1) call(next, 0);
      };
      frame = requestAnimationFrame(go);
    }, patience);
    ways.current.set(who, () => {
      window.clearTimeout(wait);
      cancelAnimationFrame(frame);
      setHands((own) => ({ ...own, [who]: home(shape)[restOf(who)] }));
    });
  };

  const grab = (corner: Corner, event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    stop(menderOf(corner));
    isUsed.current = true;
    const by = pulled(shape, corner, now.current[corner]);
    hold.current = { corner, from: { x: event.clientX, y: event.clientY }, by };
    setHeld(corner);
    setIsNew(false);
  };
  const move = (event: PointerEvent<HTMLButtonElement>, width: number) => {
    const own = hold.current;
    if (!own) return;
    const drawing = event.currentTarget.parentElement?.getBoundingClientRect().width ?? 0;
    const unit = drawing > 0 ? width / drawing : 1;
    const by = { x: own.by.x + (event.clientX - own.from.x) * unit, y: own.by.y + (event.clientY - own.from.y) * unit };
    put(own.corner, pull(shape, own.corner, by));
  };
  const release = () => {
    const own = hold.current;
    if (!own) return;
    hold.current = null;
    setHeld(null);
    call(own.corner, PATIENCE);
  };
  const nudge = (corner: Corner, event: KeyboardEvent) => {
    const way = ARROWS[event.key];
    if (!way) return;
    event.preventDefault();
    isUsed.current = true;
    setIsNew(false);
    const by = pulled(shape, corner, now.current[corner]);
    const step = shape.w * NUDGE;
    put(corner, pull(shape, corner, { x: by.x + way.x * step, y: by.y + way.y * step }));
    call(corner, LONGER);
  };
  return { corners, hands, held, isNew, grab, move, release, nudge };
}

function prefersStill(): boolean {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

function resting(shape: Shape): Hands {
  const at = home(shape);
  return { Claude: at[restOf("Claude")], Codex: at[restOf("Codex")] };
}

function isSame(a: Point, b: Point): boolean {
  return Math.abs(a.x - b.x) < 0.05 && Math.abs(a.y - b.y) < 0.05;
}
