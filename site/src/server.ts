//
//  Zoba
//  server.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The Worker. It sends www to the bare name and downloads to GitHub, leaves
// pages to TanStack Start, and gives every answer the same safe headers.
import handler, { createServerEntry } from "@tanstack/react-start/server-entry";
import { handOut } from "./server/downloads";
import { pack, redirect, secure } from "./server/headers";
import { newest } from "./server/newest";

export default createServerEntry({
  async fetch(request) {
    const answer = redirect(new URL(request.url)) ?? (await handOut(request, newest)) ?? (await handler.fetch(request));
    return pack(request, secure(answer));
  },
});
