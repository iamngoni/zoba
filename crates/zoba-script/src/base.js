//
//  Zoba
//  base.js
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//
//  What every script can use: a console whose lines are kept.

(() => {
  const LINES = 200;
  const LONGEST = 2000;
  const lines = [];

  const written = (value) => {
    if (typeof value === "string") return value;
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    if (typeof value === "function") return `[function ${value.name}]`;
    if (typeof value !== "object" || value === null) return String(value);
    try {
      return JSON.stringify(value) ?? String(value);
    } catch {
      return String(value);
    }
  };
  const log = (...values) => {
    if (lines.length > LINES) return;
    if (lines.length === LINES) {
      lines.push("… and more");
      return;
    }
    const line = values.map(written).join(" ");
    lines.push(line.length > LONGEST ? `${line.slice(0, LONGEST)}…` : line);
  };
  const names = ["log", "info", "warn", "error", "debug", "table", "dir"];
  globalThis.console = Object.freeze(Object.fromEntries(names.map((name) => [name, log])));
  globalThis.print = log;

  // Where the first number that isn't one is, such as `[3].x is NaN`.
  const oddNumber = (value, at, depth) => {
    if (typeof value === "number" && !Number.isFinite(value)) return `${at || "it"} is ${value}`;
    if (typeof value !== "object" || value === null || depth > 60) return undefined;
    if (Array.isArray(value)) {
      for (let index = 0; index < value.length; index += 1) {
        const found = oddNumber(value[index], `${at}[${index}]`, depth + 1);
        if (found) return found;
      }
      return undefined;
    }
    for (const key of Object.keys(value)) {
      const found = oddNumber(value[key], at ? `${at}.${key}` : key, depth + 1);
      if (found) return found;
    }
    return undefined;
  };

  return Object.freeze({
    lines: () => lines.splice(0).join("\u0000"),
    oddNumber: (value) => oddNumber(value, "", 0) ?? "",
  });
})()
