//
//  Zoba
//  Pointer.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Somebody's pointer with a name on it, the way everybody in a file has one.
import type { CSSProperties } from "react";
import type { Author } from "../lib/replay";

interface PointerProps {
  readonly who: Author;
  /** Where it points, in parts of a hundred of what it is in. */
  readonly x: number;
  readonly y: number;
  /** When it arrives, counted from the first one. */
  readonly at?: number;
}

export function Pointer({ who, x, y, at = 0 }: PointerProps) {
  const style = { left: `${x}%`, top: `${y}%`, "--x": x, "--at": at } as CSSProperties;
  return (
    <div className="pointer" data-who={who} style={style} aria-hidden="true">
      <svg viewBox="0 0 26 26">
        <path
          d="M3.4 4.7 9.6 21.4a1.3 1.3 0 0 0 2.45-.06l2.05-6.3a1.3 1.3 0 0 1 .83-.83l6.3-2.05a1.3 1.3 0 0 0 .06-2.45L4.98 3.1A1.25 1.25 0 0 0 3.4 4.7Z"
          fill="var(--hue)"
          stroke="#fff"
          strokeWidth="2"
          strokeLinejoin="round"
        />
      </svg>
      <span>{who}</span>
    </div>
  );
}
