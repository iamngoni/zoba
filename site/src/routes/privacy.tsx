//
//  Zoba
//  privacy.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The page about privacy.
import { createFileRoute } from "@tanstack/react-router";
import { Privacy } from "../components/pages/Privacy";
import { about } from "../lib/site";

export const Route = createFileRoute("/privacy")({
  head: () =>
    about("Zoba and your privacy", "Zoba has no accounts, no server and no analytics. This is everything it goes online for.", "/privacy"),
  component: Privacy,
});
