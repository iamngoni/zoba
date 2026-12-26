//
//  Zoba
//  Questions.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What people ask before they download something. Every answer can be seen.
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { SOURCE } from "../lib/release";
import { BROWSERS } from "../lib/site";

const QUESTIONS: readonly (readonly [question: string, answer: ReactNode])[] = [
  [
    "What does it cost?",
    <>
      Nothing. Zoba is free, and its{" "}
      <a href={SOURCE} className="link">
        source code
      </a>{" "}
      is open under the AGPL. Your agents use the plan you already have with them.
    </>,
  ],
  [
    "Do I need an agent?",
    "No. Frames, layouts, components, variables, the pen and everything else are there for your own hands. An agent can join whenever you want one.",
  ],
  [
    "Which agents work with it?",
    "Claude Code, Codex, Antigravity, Amp and Gemini CLI are connected with one click. Anything else that speaks MCP can be connected by hand.",
  ],
  [
    "Do my designs leave my computer?",
    <>
      Zoba doesn’t send them anywhere. It has no accounts and no server. An agent sends what it looks at to the company that runs it, as it
      does with your code. There is more on the{" "}
      <Link to="/privacy" className="link">
        privacy page
      </Link>
      .
    </>,
  ],
  [
    "Can I bring what I already have?",
    `Yes. Your .pen files come in with their layers, components, variables, themes and pictures, and stay as they are. A web page becomes layers too. Zoba reads it with the ${BROWSERS} you have, without opening a window.`,
  ],
  [
    "Which computers does it run on?",
    "Macs with Apple silicon or Intel and macOS 13 or later, Windows 10 and 11, and Linux as new as Ubuntu 22.04. Windows and Linux are new, and run on ARM as well. If something is odd there, please say so.",
  ],
  [
    "How do I get new versions?",
    <>
      Zoba gets them itself. Once a day it looks for one, fetches it in the background and says when it is ready. It goes in when you quit, or
      right away if you restart. You can also have it look only when you ask. Version 0.1 couldn’t do any of this, so{" "}
      <Link to="/download" className="link">
        download
      </Link>{" "}
      the new one once by hand.
    </>,
  ],
  [
    "What if something is broken or missing?",
    <>
      Please{" "}
      <a href={`${SOURCE}/issues`} className="link">
        open an issue
      </a>{" "}
      and say what you did and what happened. A design or a picture of it helps a lot.
    </>,
  ],
];

export function Questions() {
  return (
    <section id="questions" aria-labelledby="questions-title" className="column py-[clamp(4.5rem,9vw,8rem)]">
      <h2 id="questions-title" className="title-2">
        Good questions
      </h2>
      <dl className="mt-10 grid gap-x-14 gap-y-9 md:grid-cols-2 lg:mt-14">
        {QUESTIONS.map(([question, answer]) => (
          <div key={question}>
            <dt className="title-3">{question}</dt>
            <dd className="mt-2 max-w-[34rem] text-soft">{answer}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
