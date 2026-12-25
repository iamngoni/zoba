//
//  Zoba
//  Connect.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How agents get to know Zoba, and what to ask them for first.
import { ASKS, INSIDE, agentsOn, byHandOn, connectOn } from "../lib/connect";
import { isLikeMac } from "../lib/system";
import { useVisit } from "../lib/useVisit";
import { CopyButton, Lines } from "./Code";

const ALL = "All agents";

/** A command with its name, and a button that copies it. */
function Command({ name, command }: { readonly name: string; readonly command: string }) {
  return (
    <li className="command">
      <b>{name}</b>
      <Lines code={command} />
      <CopyButton text={command} what={`the command for ${name === ALL ? "all agents" : name}`} />
    </li>
  );
}

/** The commands for all agents, which the help page shows too. */
export function Commands() {
  const { system } = useVisit();
  const byHand = byHandOn(system);
  return (
    <ul className="commands">
      <Command name={ALL} command={connectOn(system)} />
      {agentsOn(system).map(([name, command]) => (
        <Command key={name} name={name} command={command} />
      ))}
      <li className="command" data-is-long="true">
        <b>Any other</b>
        <Lines code={byHand} isColoured />
        <CopyButton text={byHand} what="the settings for any other agent" />
      </li>
    </ul>
  );
}

/** What is different about the commands on the other systems. */
export function Elsewhere() {
  const { system } = useVisit();
  return isLikeMac(system) ? (
    <>
      On Windows and Linux the command is just <code>zoba</code>, and <code>zoba connect</code> tells all of them.
    </>
  ) : (
    <>
      {system === "linux" ? (
        <>
          The AppImage is the command as well: write where it is instead of <code>zoba</code>.{" "}
        </>
      ) : null}
      On a Mac the command is inside the app: <code>{INSIDE}</code>.
    </>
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
            Open Zoba, and it lists the agents it finds on your computer. Press Connect next to one, and that is all. If you would rather do it in
            a terminal, these commands do the same.
          </p>
        </div>
        <div className="mt-10 lg:mt-14">
          <Commands />
          <p className="reading mt-5 max-w-[46rem] text-soft">
            <Elsewhere /> An agent that is already running knows about Zoba once you start it again.
          </p>
        </div>
        <h3 className="title-3 mt-14">Then ask for something</h3>
        <ul className="asks">
          {ASKS.map((ask) => (
            <li key={ask}>
              <p>{ask}</p>
              <CopyButton text={ask} what={`“${ask}”`} />
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
