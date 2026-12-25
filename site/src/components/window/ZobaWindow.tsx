//
//  Zoba
//  ZobaWindow.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Zoba's window with a real design in it, drawn again step by step. The
// layers, the values at the right and the light or dark mode work. The tools
// are only shown, because nothing can be drawn on a web page.
import { type RefObject, useEffect, useRef, useState } from "react";
import { find, workers } from "../../lib/replay";
import { Icon, type IconName } from "../icons";
import { useDark } from "../useDark";
import { Canvas } from "./Canvas";
import { Left, Right } from "./Panels";
import { Steps } from "./Steps";
import { useReplay } from "./useReplay";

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
  const replay = useReplay(own);
  const [selected, setSelected] = useState<string | null>(null);
  const { mode, isDark, turn } = useDark();
  const scale = useScale(own);
  const { n } = replay;
  const at = selected ? find(n, selected) : null;
  const busy = workers(n).filter((agent) => agent.isBusy);
  const select = (id: string | null) => {
    replay.pause();
    setSelected(id);
  };
  return (
    <div>
      <div ref={own} className="window" role="group" aria-label="Zoba’s window with the design of a bird book in it">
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
            aria-pressed={isDark}
            aria-label="Show the design in dark mode"
            onClick={turn}
          >
            Mode: {isDark ? "dark" : "light"}
          </button>
          <span className="w-export" aria-hidden="true">
            Export
          </span>
        </div>
        <div className="w-body">
          <Left n={n} selected={at ? selected : null} onSelect={select} />
          <Canvas n={n} mode={mode} selected={at ? selected : null} onSelect={select} />
          <Right n={n} at={at} isDark={isDark} />
        </div>
        <div className="w-foot" aria-hidden="true">
          <span>{scale}%</span>
          <span>Saved</span>
          <span>History</span>
        </div>
      </div>
      <div className="mt-5">
        <Steps replay={replay} />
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
