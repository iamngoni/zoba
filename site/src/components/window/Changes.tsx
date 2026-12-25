//
//  Zoba
//  Changes.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// All changes of the design, the newest first, as the app lists them. Whoever
// goes over one with the mouse sees the design as it was after it, and a click
// or the arrow keys keep it that way.
import { LAST, sentence } from "../../lib/replay";
import type { History } from "./useHistory";

export function Changes({ history }: { readonly history: History }) {
  const { n, picked, isGrowing, listed, pick, peek } = history;
  return (
    <div className="w-part w-changes" data-is-growing={isGrowing}>
      <div className="w-title" id="changes-title">
        Last changes <span>{n === LAST || isGrowing ? n : `${n} of ${LAST}`}</span>
      </div>
      <div className="w-scroll" role="radiogroup" aria-labelledby="changes-title" onPointerLeave={() => peek(null)}>
        {/* While the design draws itself, each change comes in at the top. */}
        {listed.toReversed().map((own) => (
          <label
            key={own.n}
            className="w-change"
            data-who={own.who}
            data-is-later={own.n > n}
            data-is-shown={own.n === n}
            onPointerEnter={(event) => event.pointerType === "mouse" && peek(own.n)}
          >
            <input type="radio" name="change" value={own.n} checked={own.n === picked} onChange={() => pick(own.n)} />
            <i className="w-dot" />
            <span>
              <span className="w-quiet">{own.who}</span> {sentence(own)}
            </span>
          </label>
        ))}
      </div>
    </div>
  );
}
