//
//  Zoba
//  variables.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The variables of "shiri.zob", as Zoba exports them. The look "Current" set
// all of them but the last five, which Claude named after the birds.

export interface Variable {
  readonly name: string;
  readonly light: string;
  /** What it is in the dark, when that is something else. */
  readonly dark?: string;
}

export const VARIABLES: readonly Variable[] = [
  { name: "ground", light: "#FFFFFF", dark: "#0B1210" },
  { name: "surface", light: "#F2F5F3", dark: "#141D1A" },
  { name: "sunken", light: "#E4EAE6", dark: "#1F2A26" },
  { name: "line", light: "#DBE3DE", dark: "#2B3833" },
  { name: "ink", light: "#0B1512", dark: "#F1F6F3" },
  { name: "ink-soft", light: "#4A5953", dark: "#A8B7B0" },
  { name: "ink-faint", light: "#75847D", dark: "#7C8C85" },
  { name: "accent", light: "#00694B", dark: "#B6F36B" },
  { name: "on-accent", light: "#FFFFFF", dark: "#0F1F05" },
  { name: "accent-soft", light: "#D5E2DB", dark: "#32462D" },
  { name: "accent-ink", light: "#00694B", dark: "#B6F36B" },
  { name: "second", light: "#B6F36B", dark: "#3FD0A4" },
  { name: "on-second", light: "#0B1512", dark: "#141D1A" },
  { name: "second-ink", light: "#517C00", dark: "#3FD0A4" },
  { name: "good", light: "#007245", dark: "#5FD39B" },
  { name: "good-soft", light: "#D7E5DC", dark: "#254033" },
  { name: "warn", light: "#8C5700", dark: "#F3B65A" },
  { name: "warn-soft", light: "#E5E0D6", dark: "#3F3B2A" },
  { name: "bad", light: "#B8283A", dark: "#FF8E92" },
  { name: "bad-soft", light: "#EEDCD9", dark: "#423532" },
  { name: "shade", light: "#00000000" },
  { name: "font-display", light: "Wix Madefor Display" },
  { name: "font-text", light: "Wix Madefor Text" },
  { name: "font-label", light: "Wix Madefor Text" },
  { name: "font-mono", light: "Red Hat Mono" },
  { name: "weight-display", light: "700" },
  { name: "weight-text", light: "400" },
  { name: "weight-label", light: "600" },
  { name: "radius-s", light: "14" },
  { name: "radius-m", light: "22" },
  { name: "radius-l", light: "32" },
  { name: "border", light: "1" },
  { name: "lilac", light: "#CDB9F6" },
  { name: "sky", light: "#A5DDF4" },
  { name: "sand", light: "#F0D8B4" },
  { name: "sun", light: "#FFD15C" },
  { name: "coral", light: "#FF8F78" },
];
