//
//  Zoba
//  useDark.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Light or dark for one part of the page: as the visitor's computer has it,
// until they choose.
import { useState, useSyncExternalStore } from "react";

export type Mode = "auto" | "light" | "dark";

const DARK = "(prefers-color-scheme: dark)";

function subscribe(changed: () => void): () => void {
  const own = window.matchMedia?.(DARK);
  own?.addEventListener("change", changed);
  return () => own?.removeEventListener("change", changed);
}

interface Dark {
  readonly mode: Mode;
  /** What `mode` comes to. The server doesn't know the computer's setting, and says no. */
  readonly isDark: boolean;
  /** Changes to the other one. */
  readonly turn: () => void;
}

export function useDark(): Dark {
  const [mode, setMode] = useState<Mode>("auto");
  const likesDark = useSyncExternalStore(
    subscribe,
    () => window.matchMedia?.(DARK).matches ?? false,
    () => false,
  );
  const isDark = mode === "dark" || (mode === "auto" && likesDark);
  return { mode, isDark, turn: () => setMode(isDark ? "light" : "dark") };
}
