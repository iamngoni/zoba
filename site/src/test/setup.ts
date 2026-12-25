//
//  Zoba
//  setup.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What every test starts with: matchers for the page, a clean page after each,
// and generated values that are the same every time. FAST_CHECK_SEED tries
// others.
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, vi } from "vitest";

declare const process: { readonly env: Readonly<Record<string, string | undefined>> };

fc.configureGlobal({ seed: Number(process.env.FAST_CHECK_SEED ?? 20261225), numRuns: 200 });

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
