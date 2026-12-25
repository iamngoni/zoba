//
//  Zoba
//  Shortcuts.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// All of Zoba's shortcuts, and a field that finds one. src/data/keys.json has
// them as the app has them (crates/zoba-hand/src/acts.rs and
// crates/zoba-app/src/keys.rs).
import { useState } from "react";
import groups from "../data/keys.json";
import { Key } from "./Article";

interface Group {
  readonly title: string;
  readonly keys: readonly (readonly [does: string, keys: readonly string[]])[];
}

const GROUPS = groups as unknown as readonly Group[];

/** What people call the keys that have a sign of their own. */
const CALLED: Readonly<Record<string, string>> = {
  "⌘": "cmd command",
  "⇧": "shift",
  "⌥": "opt option alt",
  "⌃": "ctrl control",
  "⏎": "return enter",
  "⇥": "tab",
  "⌫": "backspace delete",
  "⌦": "delete",
  "=": "= + plus",
  "-": "- minus",
};

/** Everything a key can be found by: "⇧⌘K" is also "shift", "cmd", "command" and "k". */
export function called(key: string): readonly string[] {
  return `${key} ${[...key].map((own) => CALLED[own] ?? own).join(" ")}`.toLowerCase().split(" ");
}

/** The words of a search, where "cmd+k" says the same as "cmd k". */
export function wordsOf(search: string): readonly string[] {
  return search
    .toLowerCase()
    .split(/\s+|(?<=\S)\+(?=\S)/)
    .filter(Boolean);
}

/**
 * The shortcuts that a search finds: those whose name and group have all of its words, or have some of them and the rest in one
 * key. A single letter is a key, so "cmd a" isn't "Save a copy", unless all of it is a name, as "make a component" is.
 */
export function matching(search: string): readonly Group[] {
  const words = wordsOf(search);
  return GROUPS.map((group) => ({
    ...group,
    keys: group.keys.filter(([does, keys]) => {
      const says = `${group.title} ${does}`.toLowerCase();
      const isLetter = (word: string) => word.length === 1;
      const isNamed = words.every((word) => (isLetter(word) ? says.split(" ") : says).includes(word)) && !words.every(isLetter);
      const rest = words.filter((word) => isLetter(word) || !says.includes(word));
      const isIn = (word: string, key: string) => called(key).some((own) => own === word || (!isLetter(word) && own.includes(word)));
      return isNamed || rest.length === 0 || keys.some((key) => rest.every((word) => isIn(word, key)));
    }),
  })).filter((group) => group.keys.length > 0);
}

export function Shortcuts() {
  const [words, setWords] = useState("");
  const found = matching(words);
  return (
    <>
      <label className="find">
        <span>Find a shortcut</span>
        <input type="search" value={words} onChange={(event) => setWords(event.target.value)} placeholder="align, zoom, cmd k" />
      </label>
      {found.length === 0 ? (
        <p role="status">No shortcut is called that. Every command is in the list that opens with ⌘K, also those without a shortcut.</p>
      ) : null}
      <div className="shortcuts">
        {found.map((group) => (
          <div key={group.title}>
            <h3>{group.title}</h3>
            <dl>
              {group.keys.map(([does, keys]) => (
                <div key={does}>
                  <dt>{does}</dt>
                  <dd>
                    {keys.map((key) => (
                      <Key key={key}>{key}</Key>
                    ))}
                  </dd>
                </div>
              ))}
            </dl>
          </div>
        ))}
      </div>
    </>
  );
}
