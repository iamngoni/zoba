//
//  Zoba
//  help.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The help page.
import { createFileRoute } from "@tanstack/react-router";
import { Help } from "../components/pages/Help";
import { about } from "../lib/site";

export const Route = createFileRoute("/help")({
  head: () => about("Help with Zoba", "Install Zoba, connect your agents, draw together, and all shortcuts.", "/help"),
  component: Help,
});
