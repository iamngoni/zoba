//
//  Zoba
//  Agents.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What an agent sends to Zoba and what it gets back: the true story of one
// comment, with the poster after each stop, and the tools there are.
import type { CSSProperties } from "react";
import { type Call, STOPS, type Stop, TOOLS } from "../lib/calls";
import { type Piece, REMARK, shown } from "../lib/replay";
import { Code } from "./Code";
import { Shown } from "./Shown";

export function Agents() {
  return (
    <section id="agents" aria-labelledby="agents-title" className="overflow-x-clip bg-canvas py-[clamp(4.5rem,9vw,8rem)]">
      <div className="column">
        <div className="grid gap-x-14 gap-y-5 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
          <h2 id="agents-title" className="title-2 max-w-[13ch]">
            Agents look at what they draw
          </h2>
          <p className="lead max-w-[42rem] text-soft">
            There is no AI in Zoba. It gives fourteen tools to the agents you already have, and what they draw comes back to them as a
            picture. So they see what is wrong, and mend it. This is how the comment on the poster was answered, word for word.
          </p>
        </div>
        <ol className="stops">
          {STOPS.map((stop) => (
            <Told key={stop.version} stop={stop} />
          ))}
        </ol>
        <h3 className="title-3 mt-[clamp(3.5rem,6vw,5.5rem)]">The fourteen tools</h3>
        <dl className="tools">
          {TOOLS.map(([name, does]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{does}</dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  );
}

function Told({ stop }: { readonly stop: Stop }) {
  const poster = shown(stop.version).find((piece) => piece.id === REMARK.on) as Piece;
  return (
    <li>
      <div>
        <p className="flex justify-between pb-1.5 text-[0.8125rem] text-soft" aria-hidden="true">
          <span>Poster</span>
          <span>Version {stop.version}</span>
        </p>
        <Shown piece={poster} label={`The poster as it was in version ${stop.version}`}>
          <Said poster={poster} stop={stop} />
        </Shown>
      </div>
      <div className="min-w-0">
        <h3 className="title-3">{stop.title}</h3>
        {stop.calls.map((call) => (
          <Called key={call.answer} call={call} />
        ))}
      </div>
    </li>
  );
}

/** What was said about the poster, at the place where the comment is. Each stands where the bird of that version isn't. */
function Said({ poster, stop }: { readonly poster: Piece; readonly stop: Stop }) {
  const isAsked = stop === STOPS[0];
  if (!isAsked && stop !== STOPS.at(-1)) return null;
  const x = REMARK.x - poster.x;
  return (
    <div style={{ "--x": x, "--y": REMARK.y } as CSSProperties}>
      <div className="w-pin" data-who="You" style={{ left: x, top: REMARK.y }}>
        Y
      </div>
      <div className="w-talk" data-is-asked={isAsked} style={isAsked ? undefined : { left: x + 12, top: REMARK.y + 126, width: 302 }}>
        <b>{isAsked ? "You" : "Claude"}</b> {isAsked ? REMARK.words : REMARK.answer}
      </div>
    </div>
  );
}

function Called({ call }: { readonly call: Call }) {
  return (
    <div className="call">
      <p className="call-head" data-who="Claude">
        <i className="w-dot" />
        <b>{call.tool}</b>
        {call.what ? <span>{call.what}</span> : null}
      </p>
      <pre>
        <Code code={call.sent} />
      </pre>
      <div className="call-answer">
        <p>Zoba answers{call.hasPicture ? ", with a picture of the poster" : ""}</p>
        <pre>{call.answer}</pre>
      </div>
    </div>
  );
}
