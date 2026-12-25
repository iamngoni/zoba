//
//  Zoba
//  Connect.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How agents get to know Zoba, and what to ask them for first.
import { AGENTS, ASKS, BY_HAND, CONNECT } from "../lib/connect";
import { Code, CopyButton } from "./Code";

/** A command with its name, and a button that copies it. */
function Command({ name, command }: { readonly name: string; readonly command: string }) {
  return (
    <li className="command">
      <b>{name}</b>
      <pre tabIndex={0} aria-label={`The command for ${name}`}>
        {command}
      </pre>
      <CopyButton text={command} what={`the command for ${name}`} />
    </li>
  );
}

/** The commands for all agents, which the help page shows too. */
export function Commands() {
  return (
    <ul className="commands">
      <Command name="All it finds" command={CONNECT} />
      {AGENTS.map(([name, command]) => (
        <Command key={name} name={name} command={command} />
      ))}
      <li className="command" data-is-long="true">
        <b>Any other</b>
        <pre tabIndex={0} aria-label="Settings for any other agent">
          <Code code={BY_HAND} />
        </pre>
        <CopyButton text={BY_HAND} what="the settings for any other agent" />
      </li>
    </ul>
  );
}

export function Connect() {
  return (
    <section id="connect" aria-labelledby="connect-title" className="bg-panel py-[clamp(4.5rem,9vw,8rem)]">
      <div className="column">
        <div className="grid gap-x-14 gap-y-5 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
          <h2 id="connect-title" className="title-2 max-w-[13ch]">
            Connect the agents you have
          </h2>
          <p className="lead max-w-[42rem] text-soft">
            Open Zoba, and it lists the agents it finds on your Mac. Press Connect next to one, and that is all. If you would rather do it in
            a terminal, these commands do the same.
          </p>
        </div>
        <div className="mt-10 lg:mt-14">
          <Commands />
        </div>
        <h3 className="title-3 mt-14">Then ask for something</h3>
        <ul className="asks">
          {ASKS.map((ask) => (
            <li key={ask}>
              <p>{ask}</p>
              <CopyButton text={ask} what="these words" />
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
