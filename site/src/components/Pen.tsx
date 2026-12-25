//
//  Zoba
//  Pen.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Words drawn with a pen, stroke by stroke (src/lib/letters.ts).
import type { CSSProperties } from "react";
import { draw } from "../lib/letters";

interface PenProps {
  readonly words: string;
  /** How thick the strokes are, in the letters' units. */
  readonly ink: number;
  /** Which stroke of the drawing the first one is, for the order they are drawn in. */
  readonly from?: number;
}

/** The strokes alone, to go into another drawing. */
export function Pen({ words, ink, from = 0 }: PenProps) {
  const { strokes } = draw(words);
  return (
    <g className="pen" strokeWidth={ink}>
      {strokes.map((stroke, at) => (
        <path
          key={`${stroke.x} ${stroke.d}`}
          d={stroke.d}
          transform={`translate(${stroke.x} 0)`}
          pathLength={1}
          style={{ "--at": from + at } as CSSProperties}
        />
      ))}
    </g>
  );
}

interface DrawnWordsProps {
  readonly words: string;
  readonly ink: number;
  readonly className?: string;
}

/** Drawn words as a picture of their own. Whoever uses it says the words to those who can't see them. */
export function DrawnWords({ words, ink, className }: DrawnWordsProps) {
  const { width } = draw(words);
  const edge = ink / 2 + 1;
  const [top, bottom] = [138 + edge, (/[gy]/.test(words) ? 48 : 0) + edge];
  return (
    <svg
      viewBox={`${-edge} ${-top} ${width + 2 * edge} ${top + bottom}`}
      className={className}
      aria-hidden="true"
      overflow="visible"
    >
      <Pen words={words} ink={ink} />
    </svg>
  );
}
