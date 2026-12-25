//
//  Zoba
//  Panels.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The panels beside the canvas: layers and agents at the left, and what is
// known about a layer or the page at the right.
import type { CSSProperties } from "react";
import { inspect } from "../../lib/inspect";
import {
  ANSWERED,
  ASKED,
  type Found,
  type Layer,
  type Piece,
  REMARK,
  find,
  nameOf,
  shown,
  workers,
} from "../../lib/replay";
import { VARIABLES } from "../../lib/variables";
import { Icon, type IconName } from "../icons";
import { Changes } from "./Changes";
import type { History } from "./useHistory";

/** The icon the app gives a layer. */
export function iconOf({ keys }: Layer): IconName {
  if (keys.component === true || keys.variants) return "component";
  if (keys.type === "use") return "diamond";
  if (keys.type === "text") return "type";
  if (keys.type === "icon") return "star";
  if (keys.type === "script") return "braces";
  if (keys.type === "rect") return typeof keys.fill === "object" ? "image" : "square";
  if (keys.layout === "row") return "columns-2";
  return keys.layout === "column" ? "rows-2" : "frame";
}

/** The rows of the list: everything on the page, and the way down to what is selected. */
export function rows(n: number, selected: string | null): readonly { readonly piece: Piece; readonly layer: Layer }[] {
  const at = selected ? find(n, selected) : null;
  return shown(n).flatMap((piece) => {
    const [top] = piece.layers;
    if (!top) return [];
    if (piece !== at?.piece || at.layer === top) return [{ piece, layer: top }];
    const open = new Set<Layer>();
    let depth = at.layer.depth;
    for (const layer of piece.layers.slice(0, piece.layers.indexOf(at.layer)).toReversed()) {
      if (layer.depth >= depth) continue;
      open.add(layer);
      depth = layer.depth;
    }
    let inside: Layer[] = [];
    return piece.layers.flatMap((layer) => {
      inside = [...inside.slice(0, layer.depth), layer];
      return inside.slice(0, -1).every((up) => open.has(up)) ? [{ piece, layer }] : [];
    });
  });
}

interface LeftProps {
  readonly n: number;
  readonly selected: string | null;
  readonly onSelect: (id: string | null) => void;
}

export function Left({ n, selected, onSelect }: LeftProps) {
  const all = workers(n);
  return (
    <div className="w-side">
      <div className="w-side-in">
        <div className="w-part">
          <div className="w-title">
            Pages <span aria-hidden="true">Add</span>
          </div>
          <div className="w-row w-only">Bird book</div>
        </div>
        <div className="w-part w-scroll">
          <div className="w-title">
            Layers <span aria-hidden="true">Find a layer</span>
          </div>
          <ul>
            {rows(n, selected).map(({ piece, layer }) => {
              const at = layer.depth === 0 ? all.find((own) => own.at === piece.id && own.isBusy) : undefined;
              const isReuse = layer.keys.component === true || Boolean(layer.keys.variants) || layer.keys.type === "use";
              return (
                <li key={layer.id}>
                  <button
                    type="button"
                    className="w-row"
                    style={{ "--depth": layer.depth } as CSSProperties}
                    data-reuse={isReuse}
                    aria-pressed={layer.id === selected}
                    onClick={() => onSelect(layer.id === selected ? null : layer.id)}
                  >
                    <Icon name={iconOf(layer)} size={14} />
                    <span>{nameOf(layer)}</span>
                    {layer.keys.variants ? <span className="w-quiet">3 variants</span> : null}
                    {at ? <i className="w-dot" data-who={at.name} title={`${at.name} is here`} /> : null}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
        <div className="w-part">
          <div className="w-title">
            Agents at work <span>{all.length}</span>
          </div>
          {all.map((own) => (
            <div key={own.name} className="w-agent" data-who={own.name}>
              <i className="w-dot" data-busy={own.isBusy} />
              <b className="font-medium">{own.name}</b>
              <span className="w-quiet" aria-hidden="true">
                Undo
              </span>
              <p>{own.what}</p>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

interface RightProps {
  readonly history: History;
  readonly at: Found | null;
  readonly isDark: boolean;
  /** Lets go of the layer that is selected. */
  readonly onDone: () => void;
}

export function Right({ history, at, isDark, onDone }: RightProps) {
  return (
    <div className="w-side">
      <div className="w-side-in">
        {at ? <AboutLayer layer={at.layer} isDark={isDark} onDone={onDone} /> : <AboutPage history={history} isDark={isDark} />}
        <div className="w-part w-roomy">
          <div className="w-title" style={{ paddingBottom: 0 }}>
            {at ? "Export this layer" : "Export all screens"} <span>PNG, 2x</span>
          </div>
        </div>
      </div>
    </div>
  );
}

interface AboutLayerProps {
  readonly layer: Layer;
  readonly isDark: boolean;
  readonly onDone: () => void;
}

function AboutLayer({ layer, isDark, onDone }: AboutLayerProps) {
  return (
    <div className="w-scroll">
      <div className="w-part">
        <div className="w-title" style={{ paddingBottom: 2 }}>
          <b>{nameOf(layer)}</b>
          <button type="button" className="w-done" aria-label="Back to the last changes" onClick={onDone}>
            Back
          </button>
        </div>
      </div>
      {inspect(layer).map((section) => (
        <div key={section.title} className="w-part">
          <div className="w-title">{section.title}</div>
          <div className="w-cells">
            {section.cells.map((cell) => (
              <div key={`${cell.label ?? ""} ${cell.value}`} className="w-cell" data-wide={cell.isWide ?? false}>
                {cell.swatch ? <span className="w-swatch shiri" data-mode={isDark ? "dark" : "light"} style={{ background: cell.swatch }} /> : null}
                {cell.label ? <i>{cell.label}</i> : null}
                <b>{cell.value}</b>
              </div>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

function AboutPage({ history, isDark }: { readonly history: History; readonly isDark: boolean }) {
  const isOpen = history.n >= ASKED && history.n < ANSWERED;
  return (
    <>
      <div className="w-part w-roomy">
        <div className="w-title" style={{ paddingBottom: 2 }}>
          Bird book
        </div>
      </div>
      <Changes history={history} />
      {isOpen ? (
        <div className="w-part w-roomy">
          <div className="w-title">Comments</div>
          <div className="w-row" data-who="You">
            <i className="w-dot" />
            <span>{REMARK.words}</span>
          </div>
        </div>
      ) : null}
      <div className="w-part w-variables w-roomy">
        <div className="w-title" id="variables-title">
          Variables <span>{VARIABLES.length}</span>
        </div>
        {/* It takes the focus so that the arrow keys can scroll it. */}
        <div className="w-scroll" role="group" aria-labelledby="variables-title" tabIndex={0}>
          {VARIABLES.map((own) => {
            const value = isDark ? (own.dark ?? own.light) : own.light;
            return (
              <div key={own.name} className="w-row">
                {value.startsWith("#") ? (
                  <i className="w-swatch" style={{ background: value }} />
                ) : (
                  <i className="grid w-3.5 place-items-center text-faint not-italic">{/^\d/.test(value) ? "#" : "T"}</i>
                )}
                <span>{own.name}</span>
                <span className="w-quiet">{value}</span>
              </div>
            );
          })}
        </div>
      </div>
    </>
  );
}
