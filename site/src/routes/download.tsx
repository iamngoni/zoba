//
//  Zoba
//  download.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The page with the download.
import { createFileRoute } from "@tanstack/react-router";
import { Download } from "../components/pages/Download";
import { about } from "../lib/site";

export const Route = createFileRoute("/download")({
  head: () =>
    about("Download Zoba", "Zoba for Mac, Windows and Linux, on Intel, AMD and ARM. Free and open source, with no account.", "/download"),
  component: Download,
});
