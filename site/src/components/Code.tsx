//
//  Zoba
//  Code.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Code to read, with a swatch before every colour in it, and a button that
// copies it.
import { Fragment, type ReactNode, memo, useEffect, useRef, useState } from "react";
import { type Part, parts } from "../lib/code";
import { Icon } from "./icons";

interface CodeProps {
  readonly code: string;
  /** Lets a long line go on below after any comma. */
  readonly breaks?: boolean;
}

/** Code in colours. */
export const Code = memo(function Code({ code, breaks = false }: CodeProps) {
  let at = 0;
  return (
    <code>
      {parts(code).map((part) => {
        const key = at;
        at += part.text.length;
        if (part.sort !== "plain") return <Coloured key={key} part={part} />;
        return breaks ? <Breaking key={key} text={part.text} /> : part.text;
      })}
    </code>
  );
});

/** Plain code that may go on below after any comma. Nobody copies these places along. */
export function Breaking({ text }: { readonly text: string }) {
  const [first, ...rest] = text.split(/(?<=,)/);
  return (
    <>
      {first}
      {rest.map((own, at) => (
        <Fragment key={`${at} ${own}`}>
          <wbr />
          {own}
        </Fragment>
      ))}
      {text.endsWith(",") ? <wbr /> : null}
    </>
  );
}

function Coloured({ part }: { readonly part: Part }): ReactNode {
  return (
    <span data-sort={part.sort}>
      {part.color ? <i className="code-swatch" style={{ background: part.color }} /> : null}
      {part.text}
    </span>
  );
}

type Copied = "no" | "yes" | "failed";
const SAYS: Readonly<Record<Copied, string>> = { no: "Copy", yes: "Copied", failed: "It can’t be copied here" };

interface CopyButtonProps {
  readonly text: string;
  /** What is copied, for those who can't see what the button stands next to. */
  readonly what: string;
  readonly className?: string;
}

/** Copies something, and says so for a moment. */
export function CopyButton({ text, what, className = "" }: CopyButtonProps) {
  const [copied, setCopied] = useState<Copied>("no");
  const timer = useRef(0);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const copy = async () => {
    const done = await navigator.clipboard?.writeText(text).then(
      () => true,
      () => false,
    );
    setCopied(done ? "yes" : "failed");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied("no"), 2_000);
  };
  return (
    <button
      type="button"
      className={`copy ${className}`}
      data-copied={copied}
      onClick={copy}
      aria-label={copied === "no" ? `Copy ${what}` : undefined}
    >
      <Icon name={copied === "yes" ? "check" : "copy"} size={16} />
      <span aria-live="polite">{SAYS[copied]}</span>
    </button>
  );
}
