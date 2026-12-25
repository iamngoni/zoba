//
//  Zoba
//  index.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The first page. Its address says which look the bird book has on, so that a
// look can be sent to somebody: zoba.dev/?look=velvet#looks
import { createFileRoute } from "@tanstack/react-router";
import { Agents } from "../components/Agents";
import { Closing } from "../components/Closing";
import { Connect } from "../components/Connect";
import { Hero } from "../components/Hero";
import { InFile } from "../components/InFile";
import { Looks } from "../components/Looks";
import { Questions } from "../components/Questions";
import { Safe } from "../components/Safe";
import { SiteFooter, SiteHeader } from "../components/SiteChrome";
import { usePicked } from "../components/usePicked";
import { USUAL, lettersOf, loadLook, lookNamed } from "../lib/looks";
import { ABOUT, about } from "../lib/site";
import { useNewest } from "../lib/useNewest";

interface Search {
  /** Left out for the usual one. */
  readonly look?: string;
}

export const Route = createFileRoute("/")({
  validateSearch: (search: Record<string, unknown>): Search => {
    const look = lookNamed(search.look);
    return look === USUAL ? {} : { look };
  },
  loaderDeps: ({ search }) => ({ look: search.look ?? USUAL }),
  loader: async ({ deps }) => {
    const look = await loadLook(deps.look);
    await lettersOf(look);
    return look;
  },
  head: () => about("Zoba: draw with your agents", ABOUT, "/"),
  component: Home,
});

function Home() {
  const look = Route.useLoaderData();
  const navigate = Route.useNavigate();
  const newest = useNewest();
  const { wanted, hasFailed, pick } = usePicked(look.name, (name) =>
    navigate({ search: name === USUAL ? {} : { look: name }, hash: "looks", replace: true, resetScroll: false, hashScrollIntoView: false }),
  );

  return (
    <>
      <SiteHeader isOnEmber />
      <main id="main">
        <Hero newest={newest} />
        <Agents />
        <Looks look={look} wanted={wanted} hasFailed={hasFailed} onPick={(name) => void pick(name)} />
        <InFile />
        <Safe />
        <Connect />
        <Questions />
        <Closing newest={newest} />
      </main>
      <SiteFooter isOnEmber />
    </>
  );
}
