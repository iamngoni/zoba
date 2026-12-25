//
//  Zoba
//  connect.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How agents are told about Zoba, as Zoba itself does it
// (crates/zoba-mcp/src/connect.rs).
import { type System, isLikeMac } from "./system";

/** Where the `zoba` command is on a Mac: inside the app. */
export const INSIDE = "/Applications/Zoba.app/Contents/Resources/bin/zoba";

/** The command as a terminal finds it. On Windows and Linux, installing Zoba puts it where terminals look. */
export const zobaOn = (system: System | null): string => (isLikeMac(system) ? INSIDE : "zoba");

/** The command that tells all agents on a computer at once. */
export const connectOn = (system: System | null): string => `${zobaOn(system)} connect`;

/** The agents Zoba knows, each with a command that tells it. */
export function agentsOn(system: System | null): readonly (readonly [name: string, command: string])[] {
  const zoba = zobaOn(system);
  return [
    ["Claude Code", `claude mcp add --scope user zoba -- ${zoba} mcp`],
    ["Codex", `codex mcp add zoba -- ${zoba} mcp`],
    ["Antigravity", `agy mcp add zoba -- ${zoba} mcp`],
    ["Amp", `amp mcp add zoba -- ${zoba} mcp`],
    ["Gemini CLI", `gemini mcp add --scope user zoba ${zoba} mcp`],
  ];
}

/** The settings any other program that speaks MCP takes. */
export const byHandOn = (system: System | null): string => `{
  "mcpServers": {
    "zoba": {
      "command": "${zobaOn(system)}",
      "args": ["mcp"]
    }
  }
}`;

/** Things to ask for, to begin with. */
export const ASKS: readonly string[] = [
  "Design a settings screen in designs/app.zob, with a dark theme.",
  "Look at what I have selected, and make three other versions of it next to it.",
  "Put the look Velvet on this design, and keep my own accent colour.",
  "Build this screen in SwiftUI, with the design’s variables.",
];
