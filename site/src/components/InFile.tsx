//
//  Zoba
//  InFile.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What a design is on the disk. Every line is about one layer: whoever goes
// over a line sees its layer, and the other way round.
import { type PointerEvent, useState } from "react";
import { DIFF, LINES, idOf, layerAt } from "../lib/lines";
import { LAST, type Piece, nameOf, shown } from "../lib/replay";
import { Breaking, Code } from "./Code";
import { Shown } from "./Shown";

const ROW = shown(LAST).find((piece) => piece.name === "Bird row") as Piece;

export function InFile() {
  const [at, setAt] = useState<string>("9rvkdels");
  const layer = ROW.layers.find((own) => own.id === at);
  const point = (event: PointerEvent<HTMLElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (!box.width) return;
    const unit = ROW.w / box.width;
    const own = layerAt(ROW.layers, (event.clientX - box.left) * unit, (event.clientY - box.top) * unit);
    if (own) setAt(own.id);
  };
  return (
    <section id="file" aria-labelledby="file-title" className="column py-[clamp(4.5rem,9vw,8rem)]">
      <div className="grid items-start gap-x-14 gap-y-10 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <div className="lg:sticky lg:top-10">
          <h2 id="file-title" className="title-2 max-w-[13ch]">
            A design is a text file in your project
          </h2>
          <p className="lead mt-6 text-soft">
            It has one line for each layer. Git can compare two versions and merge them, you can read it, and it still opens in any editor
            should you ever stop using Zoba. These seven lines are this row. Point at a line to see its layer, or at a layer to see its line:
          </p>
          <div className="lines-row">
            {/* As large as the row itself, because that is what the pointer's place is measured in. */}
            <div className="lines-point" onPointerMove={point} onPointerDown={point}>
              <Shown piece={ROW} label="A row of the bird book: African hoopoe, two, digging in the lawn, 06:31">
                {layer ? (
                  <div className="w-pick" style={{ left: layer.x, top: layer.y, width: layer.w, height: layer.h }}>
                    <span>{nameOf(layer)}</span>
                  </div>
                ) : null}
              </Shown>
            </div>
          </div>
        </div>
        <div className="min-w-0">
          <ol className="lines">
            {LINES.map((line) => {
              const id = idOf(line);
              return (
                <li key={id}>
                  <button
                    type="button"
                    aria-pressed={id === at}
                    onPointerEnter={() => setAt(id)}
                    onFocus={() => setAt(id)}
                    onClick={() => setAt(id)}
                  >
                    <Code code={line} breaks="comma" />
                  </button>
                </li>
              );
            })}
          </ol>
          <h3 className="title-3 mt-10">Moving the bird up, as git shows it</h3>
          <div className="diff" role="img" aria-label="One line of the file, before and after: y was 196 and is 168">
            <Side side="before" />
            <Side side="after" />
          </div>
        </div>
      </div>
    </section>
  );
}

function Side({ side }: { readonly side: "before" | "after" }) {
  return (
    <pre data-side={side}>
      <Breaking text={DIFF.start} />
      <mark>{DIFF[side]}</mark>
      <Breaking text={DIFF.end} />
    </pre>
  );
}
