//
//  Zoba
//  ZobaWindow.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Zoba's window with a real design in it, and all of its changes. The changes,
// the layers, their values and the light or dark mode work. The tools are only
// shown, because nothing can be drawn on a web page.
import { type RefObject, useEffect, useRef, useState } from "react";
import { find, focus, places, workers } from "../../lib/replay";
import { Icon, type IconName } from "../icons";
import { useDark } from "../useDark";
import { Canvas } from "./Canvas";
import { Left, Right } from "./Panels";
import { useHistory } from "./useHistory";

const TOOLS: readonly IconName[] = [
  "mouse-pointer-2",
  "frame",
  "square",
  "circle",
  "slash",
  "pen-tool",
  "type",
  "image",
  "star",
  "component",
];

export function ZobaWindow() {
  const own = useRef<HTMLDivElement>(null);
  const history = useHistory(own);
  const [selected, setSelected] = useState<string | null>(null);
  const [gone, setGone] = useState<{ readonly to: string; readonly n: number } | null>(null);
  const { mode, isDark, turn } = useDark();
  const scale = useScale(own);
  const { n } = history;
  const at = selected ? find(n, selected) : null;
  // Where a phone looks: where the change was, until somebody goes elsewhere.
  const here = places(n).find((piece) => gone?.n === n && piece.id === gone.to) ?? focus(n);
  const busy = workers(n).filter((agent) => agent.isBusy);
  const select = (id: string | null) => {
    history.stay();
    setSelected(id);
  };
  const goTo = (id: string) => {
    history.stay();
    setGone({ to: id, n });
  };
  return (
    <div
      ref={own}
      className="window"
      role="group"
      aria-label="Zoba’s window with the design of a bird book in it"
      onKeyDown={(event) => event.key === "Escape" && setSelected(null)}
    >
      <div className="w-tabs" aria-hidden="true">
        <div className="w-lights">
          <i />
          <i />
          <i />
        </div>
        <div className="w-tab">
          shiri.zob
          {busy.map((agent) => (
            <span key={agent.name} className="w-dot" data-who={agent.name} />
          ))}
        </div>
        <div className="w-more">
          <Icon name="plus" size={14} />
        </div>
      </div>
      <div className="w-tools">
        <div className="flex" aria-hidden="true">
          {TOOLS.map((name, tool) => (
            <span key={name} className="w-tool" data-name={name} data-on={tool === 0}>
              <Icon name={name} size={17} />
            </span>
          ))}
        </div>
        <div className="w-join max-xl:hidden" aria-hidden="true">
          <span>Union</span>
          <span>Subtract</span>
          <span>Intersect</span>
        </div>
        <button
          type="button"
          className="w-mode"
          aria-label={`Mode: ${isDark ? "dark" : "light"}. Show the design in the ${isDark ? "light" : "dark"}.`}
          onClick={turn}
        >
          Mode: {isDark ? "dark" : "light"}
        </button>
        <span className="w-export" aria-hidden="true">
          Export
        </span>
      </div>
      <div className="w-places" role="group" aria-label="Go to">
        {places(n).map(({ id, name }) => (
          <button key={id} type="button" aria-current={id === here?.id} onClick={() => goTo(id)}>
            {name}
          </button>
        ))}
      </div>
      <div className="w-body">
        <Left n={n} selected={at ? selected : null} onSelect={select} />
        <Canvas n={n} mode={mode} at={here} selected={at ? selected : null} onSelect={select} />
        <Right history={history} at={at} isDark={isDark} onDone={() => setSelected(null)} />
      </div>
      <div className="w-foot" aria-hidden="true">
        <span>{scale}%</span>
        <span>Saved</span>
        <span>History</span>
      </div>
    </div>
  );
}

/** How large the design is shown, in parts of a hundred. */
function useScale(own: RefObject<HTMLElement | null>): number {
  const [scale, setScale] = useState(48);
  useEffect(() => {
    const page = own.current?.querySelector(".w-page");
    if (!own.current || !page || !("ResizeObserver" in window)) return;
    const watch = new ResizeObserver(() => {
      // The page is one unit wide.
      const { width } = page.getBoundingClientRect();
      if (width > 0) setScale(Math.round(width * 100));
    });
    watch.observe(own.current);
    return () => watch.disconnect();
  }, [own]);
  return scale;
}
