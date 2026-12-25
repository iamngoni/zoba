//
//  Zoba
//  env.d.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What the site uses of the Worker it runs in.
declare module "cloudflare:workers" {
  /** Lets something finish after the answer has been sent. */
  export function waitUntil(work: Promise<unknown>): void;
}
