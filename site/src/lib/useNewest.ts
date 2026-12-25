//
//  Zoba
//  useNewest.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The newest build, which the document's own route has asked for.
import { getRouteApi } from "@tanstack/react-router";
import type { Newest } from "./release";

const root = getRouteApi("__root__");

export function useNewest(): Newest {
  return root.useLoaderData();
}
