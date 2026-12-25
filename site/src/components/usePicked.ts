//
//  Zoba
//  usePicked.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Which look somebody picked last, and whether it could be loaded. Looks come
// over the internet, so one that was picked earlier may arrive later.
import { useEffect, useRef, useState } from "react";
import { loadLook } from "../lib/looks";

export interface Picked {
  /** The one that was picked last, while it is on its way and afterwards. */
  readonly wanted: string;
  /** Whether that one couldn't be loaded. */
  readonly hasFailed: boolean;
  readonly pick: (name: string) => Promise<void>;
}

/** Loads what is picked, and then has it shown. A link or the browser's Back button may show another one as well. */
export function usePicked(shown: string, show: (name: string) => Promise<unknown>): Picked {
  const [wanted, setWanted] = useState(shown);
  const [hasFailed, setHasFailed] = useState(false);
  const last = useRef(shown);
  /** The last one that was shown because somebody picked it here. */
  const own = useRef(shown);

  useEffect(() => {
    if (shown === own.current) return;
    [own.current, last.current] = [shown, shown];
    setWanted(shown);
    setHasFailed(false);
  }, [shown]);

  const pick = async (name: string) => {
    last.current = name;
    setWanted(name);
    const isThere = await loadLook(name).then(
      () => true,
      () => false,
    );
    // Another one was picked in the meantime, and only that one counts.
    if (last.current !== name) return;
    setHasFailed(!isThere);
    if (!isThere) return;
    own.current = name;
    await show(name);
  };
  return { wanted, hasFailed, pick };
}
