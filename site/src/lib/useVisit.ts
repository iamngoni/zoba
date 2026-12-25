//
//  Zoba
//  useVisit.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What the document's own route has asked the server for: the newest build, and
// the system of whoever looks at the page.
import { getRouteApi } from "@tanstack/react-router";
import type { Newest } from "./release";
import type { System } from "./system";

export interface Visit {
  readonly newest: Newest;
  /** Null when it isn't one that Zoba runs on. */
  readonly system: System | null;
}

const root = getRouteApi("__root__");

export function useVisit(): Visit {
  return root.useLoaderData();
}
