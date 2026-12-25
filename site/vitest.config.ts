//
//  Zoba
//  vitest.config.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Tests of the site, in jsdom. Everything the site does by itself is measured.
// The route files and the Worker's entry only connect it to the framework, and
// are checked by the build and on the live site.
import viteReact from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [viteReact()],
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    coverage: {
      provider: "v8",
      include: ["src/lib/**", "src/components/**", "src/server/**"],
      exclude: ["src/**/*.test.{ts,tsx}", "src/test/**", "src/server/fns.ts"],
      thresholds: { lines: 95, statements: 95, functions: 95, branches: 90 },
      reporter: ["text", "text-summary"],
    },
  },
});
