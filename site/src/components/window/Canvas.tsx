//
//  Zoba
//  Canvas.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The canvas: the screens as Zoba exported them, with what the app draws over
// a design. Everything is placed in the design's own units (window.css makes
// them smaller), so a place in the file is a place here.
import { type CSSProperties, type MouseEvent, useMemo, useRef, useState } from "react";
import {
  ANSWERED,
  ASKED,
  type Box,
  type Found,
  type Piece,
  REMARK,
  find,
  shown,
  step,
  under,
  workers,
} from "../../lib/replay";
import type { Mode } from "../useDark";

/** How much of the page a phone shows at once, and how much stays free over a screen. */
const PHONE = { w: 660, over: 92 };

interface CanvasProps {
  readonly n: number;
  readonly mode: Mode;
  /** What a phone shows, which has no room for the whole page. */
  readonly at: Piece | null;
  readonly selected: string | null;
  readonly onSelect: (id: string | null) => void;
}

export function Canvas({ n, mode, at, selected, onSelect }: CanvasProps) {
  const page = useRef<HTMLDivElement>(null);
  const [over, setOver] = useState<string | null>(null);
  const pieces = shown(n);
  const now = step(n);
  const to = at
    ? { x: at.x + at.w / 2 - PHONE.w / 2, y: at.h > 400 ? at.y - PHONE.over : at.y + at.h / 2 - 505 }
    : { x: 0, y: 0 };
  const picked = selected ? find(n, selected) : null;
  const passed = over && over !== selected ? find(n, over) : null;
  const touched = now.touched.map((id) => find(n, id)).filter((found): found is Found => found !== null);

  const layerAt = (event: MouseEvent): string | null => {
    const box = page.current?.getBoundingClientRect();
    if (!box?.width) return null;
    // The page is one unit wide, so its width on the screen is how large a unit is.
    return under(n, (event.clientX - box.left) / box.width, (event.clientY - box.top) / box.width)?.layer.id ?? null;
  };

  return (
    <div
      className="w-canvas"
      style={{ "--fx": to.x, "--fy": to.y } as CSSProperties}
      onPointerMove={(event) => event.pointerType === "mouse" && setOver(layerAt(event))}
      onPointerLeave={() => setOver(null)}
      onClick={(event) => onSelect(layerAt(event))}
    >
      <div ref={page} className="w-page">
        <div className="shiri" data-mode={mode} inert>
          {pieces.map((piece) => (
            <Screen key={piece.id} piece={piece} />
          ))}
        </div>
        {pieces.map((piece) => {
          const keys = piece.layers[0]?.keys;
          const isSet = Boolean(keys?.variants);
          return (
            <div key={piece.id} aria-hidden="true">
              {isSet ? <div className="w-variants" style={{ ...place(piece), borderRadius: 22 }} /> : null}
              <div
                className="w-name"
                data-reuse={keys?.component === true || isSet}
                data-on={piece.id === selected}
                style={{ left: piece.x, top: piece.y }}
              >
                {piece.name}
              </div>
            </div>
          );
        })}
        <div aria-hidden="true">
          {workers(n)
            .filter((agent) => agent.isBusy)
            .map((agent) => {
              const piece = pieces.find((one) => one.id === agent.at);
              return piece ? (
                <div key={agent.name} className="w-hold" data-who={agent.name} style={{ ...place(piece), borderRadius: roundness(piece) }}>
                  <span>{agent.name}</span>
                </div>
              ) : null;
            })}
          {touched
            .filter((found) => now.who !== "You" && found.layer.depth > 0)
            .map((found) => (
              <div key={`${n} ${found.layer.id}`} className="w-touch" data-who={now.who} style={{ ...place(found.box), ...turned(found) }} />
            ))}
          {/* What was only written about has its pin instead. */}
          {now.who === "You" && n !== ASKED && !picked
            ? touched.map((found) => <Picked key={found.layer.id} found={found} isYours />)
            : null}
          {passed ? <div className="w-over" style={{ ...place(passed.box), ...turned(passed) }} /> : null}
          {picked ? <Picked found={picked} /> : null}
          {n >= ASKED && n <= ANSWERED ? <Remark on={pieces.find((piece) => piece.id === REMARK.on)} isAnswered={n === ANSWERED} /> : null}
        </div>
      </div>
    </div>
  );
}

/** One screen or component. It is what the export says, so it is put in as it is. */
function Screen({ piece }: { readonly piece: Piece }) {
  const html = useMemo(() => ({ __html: piece.html }), [piece]);
  return <div className="w-piece" style={place(piece)} dangerouslySetInnerHTML={html} />;
}

function Picked({ found, isYours = false }: { readonly found: Found; readonly isYours?: boolean }) {
  const { box } = found;
  return (
    <div className="w-pick" data-who={isYours ? "You" : undefined} style={{ ...place(box), ...turned(found) }}>
      <i style={{ left: 0, top: 0 }} />
      <i style={{ left: "100%", top: 0 }} />
      <i style={{ left: 0, top: "100%" }} />
      <i style={{ left: "100%", top: "100%" }} />
      <span>
        {Math.round(box.w)} × {Math.round(box.h)}
      </span>
    </div>
  );
}

interface RemarkProps {
  readonly on: Piece | undefined;
  readonly isAnswered: boolean;
}

/** A comment: its pin, and what was said last. window.css says where that stands. */
function Remark({ on, isAnswered }: RemarkProps) {
  const { x, y, words, answer } = REMARK;
  const at = { "--x": x, "--end": on ? on.y + on.h : y } as CSSProperties;
  return (
    <>
      <div className="w-pin" data-who="You" style={{ left: x, top: y }}>
        Y
      </div>
      <div className="w-talk" data-is-answer={isAnswered} style={at}>
        <b>{isAnswered ? "Claude" : "You"}</b> {isAnswered ? answer : words}
      </div>
    </>
  );
}

function place({ x, y, w, h }: Box): CSSProperties {
  return { left: x, top: y, width: w, height: h };
}

function turned({ layer }: Found): CSSProperties {
  return typeof layer.keys.rotate === "number" ? { rotate: `${layer.keys.rotate}deg` } : {};
}

function roundness(piece: Piece): number {
  const radius = piece.layers[0]?.keys.radius;
  return typeof radius === "number" ? radius : 0;
}
