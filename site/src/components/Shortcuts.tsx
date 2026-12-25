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

/** The shortcuts whose name, key or group has all of some words in it. */
export function matching(words: string): readonly Group[] {
  const wanted = words.toLowerCase().split(/\s+/).filter(Boolean);
  return GROUPS.map((group) => ({
    ...group,
    keys: group.keys.filter(([does, keys]) => {
      const all = `${group.title} ${does} ${keys.join(" ")}`.toLowerCase();
      return wanted.every((word) => all.includes(word));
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
        <input type="search" value={words} onChange={(event) => setWords(event.target.value)} placeholder="align, zoom, ⌘K" />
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
