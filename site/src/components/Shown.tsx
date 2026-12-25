//
//  Zoba
//  Shown.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// One screen or component of the bird book, as large as there is room for it.
// It is the web page Zoba exports, so it is put in as it is, and nobody can
// press anything in it. What comes with it is drawn over it, in its own units.
import { type CSSProperties, type ReactNode, useMemo } from "react";
import type { Piece } from "../lib/replay";

interface ShownProps {
  readonly piece: Piece;
  /** What it is, for those who can't see it. */
  readonly label: string;
  readonly className?: string;
  /** Set when a look around it brings the variables. */
  readonly isWorn?: boolean;
  readonly children?: ReactNode;
}

export function Shown({ piece, label, className = "", isWorn = false, children }: ShownProps) {
  const html = useMemo(() => ({ __html: piece.html }), [piece]);
  return (
    <div className={`shown ${className}`} style={{ "--w": piece.w, "--h": piece.h } as CSSProperties} role="img" aria-label={label}>
      <div className="shown-in" aria-hidden="true">
        <div className="shiri" data-mode="auto" data-worn={isWorn || undefined} inert dangerouslySetInnerHTML={html} />
        {children}
      </div>
    </div>
  );
}
