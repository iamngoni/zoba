//
//  Zoba
//  Code.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Code to read, with a swatch before every colour in it, and a button that
// copies it.
import { type CSSProperties, Fragment, memo, useEffect, useRef, useState } from "react";
import { parts } from "../lib/code";
import { Icon } from "./icons";

/** What a long line may go on below after: any comma, or the folders of a path. */
type After = "comma" | "folder";
const PLACES: Readonly<Record<After, RegExp>> = { comma: /(?<=,)/, folder: /(?<=[\w.-]\/)(?!\/)/ };

interface CodeProps {
  readonly code: string;
  readonly breaks?: After;
}

/** Code in colours. */
export const Code = memo(function Code({ code, breaks }: CodeProps) {
  let at = 0;
  return (
    <code>
      {parts(code).map((part) => {
        const key = at;
        at += part.text.length;
        const isPlain = part.sort === "plain";
        // A comma in somebody's words is no such place.
        const text = breaks && (isPlain || breaks === "folder") ? <Breaking text={part.text} after={breaks} /> : part.text;
        if (isPlain) return <Fragment key={key}>{text}</Fragment>;
        return (
          <span key={key} data-sort={part.sort}>
            {part.color ? <i className="code-swatch" style={{ background: part.color }} /> : null}
            {text}
          </span>
        );
      })}
    </code>
  );
});

/** Words with the places where they may go on below. Nobody copies these places along. */
export function Breaking({ text, after = "comma" }: { readonly text: string; readonly after?: After }) {
  const [first, ...rest] = text.split(PLACES[after]);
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

interface LinesProps {
  readonly code: string;
  readonly isColoured?: boolean;
}

/** Lines for a terminal or a file. One without enough room goes on below and further in, so that everybody sees where the next one starts. */
export function Lines({ code, isColoured = false }: LinesProps) {
  const lines = code.split("\n");
  return (
    <pre className="wrapped">
      {lines.map((line, at) => (
        <span key={`${at} ${line}`} style={{ "--in": line.search(/\S|$/) } as CSSProperties}>
          {isColoured ? <Code code={line} breaks="folder" /> : <Breaking text={line} after="folder" />}
          {at < lines.length - 1 ? "\n" : null}
        </span>
      ))}
    </pre>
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
