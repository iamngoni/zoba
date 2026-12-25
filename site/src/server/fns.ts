//
//  Zoba
//  fns.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What pages ask the server for.
import { createServerFn } from "@tanstack/react-start";
import type { Newest } from "../lib/release";
import { newest } from "./newest";

/** The newest build, or that there is none yet. */
export const getNewest = createServerFn({ method: "GET" }).handler((): Promise<Newest> => newest());
