//
//  Zoba
//  Looks.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The 30 looks. Whoever picks one sees the bird book in it, and this whole
// part of the page as well, with the code Zoba writes for it underneath.
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { LANGUAGES, LOOKS, type Language, type Look, loadLook, rulesOf } from "../lib/looks";
import { LAST, type Piece, shown } from "../lib/replay";
import { Code, CopyButton } from "./Code";
import { Shown } from "./Shown";
import { useDark } from "./useDark";

const [TODAY, ROLLER] = ["Today", "Roller"].map((name) => shown(LAST).find((piece) => piece.name === name)) as [Piece, Piece];

interface LooksProps {
  readonly look: Look;
  /** The one that was asked for, while it is on its way. */
  readonly wanted: string;
  readonly hasFailed: boolean;
  readonly onPick: (name: string) => void;
}

export function Looks({ look, wanted, hasFailed, onPick }: LooksProps) {
  const { mode, isDark, turn } = useDark();
  return (
    <section id="looks" aria-labelledby="looks-title" className="looks" data-mode={mode}>
      <style>{rulesOf(look, ".looks")}</style>
      <div className="column">
        <h2 id="looks-title" className="looks-title">
          One design, thirty looks
        </h2>
        <p className="lead mt-6 max-w-[42rem]">
          Pick one. The bird book puts it on, and so does this part of the page. A look is a set of variables for colours, letters and
          corners, so an agent can change it in one line, and everything that follows them changes too.
        </p>
        <div className="looks-in">
          <fieldset className="looks-names" ref={intoView}>
            <legend className="sr-only">Look</legend>
            {LOOKS.map(({ name, title }) => (
              <label key={name} onPointerEnter={() => void loadLook(name).catch(() => null)}>
                <input type="radio" name="look" value={name} checked={name === wanted} onChange={() => onPick(name)} />
                <span style={{ fontFamily: `"${title}, the look", var(--font-text)` }}>{title}</span>
              </label>
            ))}
          </fieldset>
          <div className="looks-screens">
            <Shown piece={TODAY} isWorn label={`The bird book’s first screen in the look ${look.title}`} />
            <Shown piece={ROLLER} isWorn label={`Its page about the lilac-breasted roller in the look ${look.title}`} />
          </div>
          <About look={look} missing={hasFailed ? wanted : null}>
            <button type="button" className="looks-mode" onClick={turn}>
              {isDark ? "Show it in the light" : "Show it in the dark"}
            </button>
          </About>
          <Exported look={look} isDark={isDark} />
        </div>
      </div>
    </section>
  );
}

/** Brings the picked name into view where the names are a row to swipe, without moving the page. */
function intoView(names: HTMLElement | null) {
  const own = names?.querySelector<HTMLElement>("label:has(:checked)");
  if (names && own) names.scrollLeft = own.offsetLeft - (names.clientWidth - own.clientWidth) / 2;
}

interface AboutProps {
  readonly look: Look;
  /** The look that was picked and couldn't be loaded. */
  readonly missing: string | null;
  readonly children: ReactNode;
}

function About({ look, missing, children }: AboutProps) {
  return (
    <div className="looks-about">
      <div>
        <h3>{look.title}</h3>
        {/* It may take a moment until a look is there. */}
        <p role="status" className="sr-only">
          The look {look.title} is on.
        </p>
      </div>
      {missing ? (
        <p role="alert" className="font-bold">
          {LOOKS.find((own) => own.name === missing)?.title} didn’t load. When you are online again,{" "}
          <a href={`/?look=${missing}#looks`} className="underline underline-offset-[0.18em]">
            open the page with it
          </a>
          .
        </p>
      ) : null}
      <p>{look.what}</p>
      <p>
        <b>The idea.</b> {look.idea}
      </p>
      <p>
        <b>Never.</b> {look.not}
      </p>
      {children}
    </div>
  );
}

/** Where the values for the light and for the dark begin in a language's file, which is what people want to see first. */
const VALUES: Readonly<Record<Language, readonly [light: string, dark: string]>> = {
  css: ["", '[data-mode="dark"]'],
  tailwind: ["", '[data-mode="dark"]'],
  swift: ["    static let light", "    static let dark"],
  dart: ["  static const light", "  static const dark"],
  rust: ["    pub const LIGHT", "    pub const DARK"],
};

function Exported({ look, isDark }: { readonly look: Look; readonly isDark: boolean }) {
  const [language, setLanguage] = useState<Language>("css");
  const tabs = useRef<HTMLDivElement>(null);
  const page = useRef<HTMLPreElement>(null);
  const code = look.code[language];
  const from = Math.max(0, code.indexOf(VALUES[language][isDark ? 1 : 0]));

  // The values that are shown above are the ones to see here.
  useEffect(() => {
    const own = page.current;
    const start = own?.querySelector<HTMLElement>("[data-from]");
    if (own && start) own.scrollTop = from > 0 ? start.offsetTop - own.offsetTop - 8 : 0;
  }, [look, language, from]);

  const move = (event: KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const at = LANGUAGES.findIndex((own) => own.id === language);
    const next = LANGUAGES[(at + step + LANGUAGES.length) % LANGUAGES.length];
    if (!next) return;
    setLanguage(next.id);
    tabs.current?.querySelector<HTMLElement>(`#code-${next.id}`)?.focus();
  };

  return (
    <div className="looks-code">
      <div className="looks-bar">
        <div ref={tabs} role="tablist" aria-label="Written as" onKeyDown={move}>
          {LANGUAGES.map(({ id, title }) => (
            <button
              key={id}
              id={`code-${id}`}
              type="button"
              role="tab"
              aria-selected={id === language}
              aria-controls="code-of-look"
              tabIndex={id === language ? 0 : -1}
              onClick={() => setLanguage(id)}
            >
              {title}
            </button>
          ))}
        </div>
        <CopyButton text={code} what={`the variables as ${LANGUAGES.find((own) => own.id === language)?.title}`} />
      </div>
      <pre ref={page} id="code-of-look" role="tabpanel" aria-labelledby={`code-${language}`} tabIndex={0}>
        {from > 0 ? <Code code={code.slice(0, from)} /> : null}
        <i data-from="" />
        <Code code={code.slice(from)} />
      </pre>
    </div>
  );
}
