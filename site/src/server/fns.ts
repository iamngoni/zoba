//
//  Zoba
//  fns.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What pages ask the server for.
import { createServerFn } from "@tanstack/react-start";
import { getRequestHeader } from "@tanstack/react-start/server";
import { systemOf } from "../lib/system";
import type { Visit } from "../lib/useVisit";
import { newest } from "./newest";

/** The newest build, and the system it is wanted for. Browsers say which one they run on with everything they ask for. */
export const getVisit = createServerFn({ method: "GET" }).handler(
  async (): Promise<Visit> => ({ newest: await newest(), system: systemOf(getRequestHeader("user-agent") ?? "") }),
);
