//
//  Zoba
//  router.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Stands in for the router: links are plain links, and the newest build is
// what a test says it is. Import it for what it does.
import type { ReactNode } from "react";
import { vi } from "vitest";
import type { Newest } from "../lib/release";

const held = vi.hoisted(() => ({ newest: { is: "none" } as unknown }));

/** Says which build is the newest from now on. */
export function setNewest(newest: Newest): void {
  held.newest = newest;
}

interface LinkProps {
  readonly to: string;
  readonly hash?: string;
  readonly className?: string;
  readonly children?: ReactNode;
}

vi.mock("@tanstack/react-router", () => ({
  Link: ({ to, hash, children, ...rest }: LinkProps) => (
    <a href={hash ? `${to}#${hash}` : to} {...rest}>
      {children}
    </a>
  ),
  getRouteApi: () => ({ useLoaderData: () => held.newest }),
}));
