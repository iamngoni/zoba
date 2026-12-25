//
//  Zoba
//  connect.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How agents are told about Zoba, as Zoba itself does it
// (crates/zoba-mcp/src/connect.rs).

const ZOBA = "/Applications/Zoba.app/Contents/Resources/bin/zoba";

/** The command that tells all agents on a Mac at once. */
export const CONNECT = `${ZOBA} connect`;

/** The agents Zoba knows, each with a command that tells it. */
export const AGENTS: readonly (readonly [name: string, command: string])[] = [
  ["Claude Code", `claude mcp add --scope user zoba -- ${ZOBA} mcp`],
  ["Codex", `codex mcp add zoba -- ${ZOBA} mcp`],
  ["Antigravity", `agy mcp add zoba -- ${ZOBA} mcp`],
  ["Amp", `amp mcp add zoba -- ${ZOBA} mcp`],
  ["Gemini CLI", `gemini mcp add --scope user zoba ${ZOBA} mcp`],
];

/** The settings any other program that speaks MCP takes. */
export const BY_HAND = `{
  "mcpServers": {
    "zoba": {
      "command": "${ZOBA}",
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
