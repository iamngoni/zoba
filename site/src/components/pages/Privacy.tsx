//
//  Zoba
//  Privacy.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What Zoba and this site do with what belongs to other people. Each line here
// was checked in the code: crates/zoba-update/src/net.rs, crates/zoba-fonts/src/site.rs,
// crates/zoba-image/src, crates/zoba-web/src/browser/how.rs, crates/zoba-mcp/src/html.rs
// and crates/zoba-export/src/page/whole.rs for the app, src/server for the site.
import type { ReactNode } from "react";
import { Article, type Part } from "../Article";
import { SOURCE } from "../../lib/release";

interface Reach {
  readonly when: string;
  readonly who: string;
  readonly learns: string;
}

/** Everybody the app talks to. */
const REACHED: readonly Reach[] = [
  {
    when: "Once a day, unless you turn it off in the settings, and when you ask for it",
    who: "GitHub",
    learns: "That somebody looks for the newest Zoba, and which file is fetched when there is one.",
  },
  {
    when: "A design uses a typeface for the first time",
    who: "Google Fonts",
    learns: "Which typeface it is. The file then stays on your computer.",
  },
  {
    when: "You or an agent look for a photo or a work of art",
    who: "Wikimedia Commons, Openverse and the sites it finds photos on, and the Cleveland Museum of Art",
    learns: "The words that are looked for, and which picture is taken.",
  },
  {
    when: "You or an agent give the address of a picture",
    who: "The site at that address",
    learns: "That somebody fetched it.",
  },
  {
    when: "Something is cut out of a photo for the first time on Windows or Linux",
    who: "Hugging Face",
    learns: "That somebody fetched the model that does it. The cutting out then happens on your computer, as it does on a Mac.",
  },
  {
    when: "You or an agent bring in a web page",
    who: "The site at that address, and those that the page loads things from",
    learns:
      "That somebody looks at it with Chrome or a relative of it. The cookies it sets land in a folder of Zoba’s own, apart from your browser’s.",
  },
  {
    when: "An agent brings in HTML that is written with Tailwind",
    who: "jsDelivr",
    learns: "That somebody fetched Tailwind. It makes the styles on your computer.",
  },
  {
    when: "You or an agent ask for a new picture",
    who: "Your own Codex or Antigravity",
    learns: "What the picture should show, and pictures that go with it. It is your account with them.",
  },
  {
    when: "A design changes while iCloud Drive or OneDrive is on",
    who: "Your own iCloud Drive or OneDrive",
    learns: "It gets a copy of the design. Without it, nothing is sent.",
  },
];

const PARTS: readonly { readonly id: string; readonly title: string; readonly body: ReactNode }[] = [
  {
    id: "app",
    title: "What Zoba collects",
    body: (
      <>
        <p>
          Nothing. There are no accounts and no server of ours. Zoba doesn’t count what you do, and it sends no reports when something goes
          wrong. Your designs, their history and your settings are files on your computer.
        </p>
        <p>
          You don’t have to take our word for it. The{" "}
          <a href={SOURCE} className="link">
            source code
          </a>{" "}
          is open.
        </p>
      </>
    ),
  },
  {
    id: "online",
    title: "When it goes online",
    body: (
      <>
        <p>Zoba works without the internet. These are all the things it uses it for:</p>
        <table className="reached">
          <thead>
            <tr>
              <th scope="col">When</th>
              <th scope="col">Who is asked</th>
              <th scope="col">What they learn</th>
            </tr>
          </thead>
          <tbody>
            {REACHED.map(({ when, who, learns }) => (
              <tr key={when}>
                <th scope="row">{when}</th>
                <td data-title="Who is asked">{who}</td>
                <td data-title="What they learn">{learns}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p>As every site does, they also see your internet address. Only the last two see anything from your design.</p>
        <p>
          Left to itself, a browser also talks to the company that made it, and some tell it which pages you visit. The one that reads web
          pages for Zoba doesn’t. Zoba switches that off.
        </p>
        <p>
          Web pages that you export load their typefaces from Google Fonts, and those with Tailwind load Tailwind from jsDelivr, until you
          change that in the page.
        </p>
      </>
    ),
  },
  {
    id: "agents",
    title: "What your agents see",
    body: (
      <p>
        An agent that you connect can open and change designs on your computer. What it reads and the pictures it asks for go to the company that
        runs it, just as your code does. What that company does with them is up to your agreement with it. An agent you don’t connect sees
        nothing.
      </p>
    ),
  },
  {
    id: "site",
    title: "What this site collects",
    body: (
      <>
        <p>
          Nothing either. There are no cookies and no analytics. Your browser says which system it runs on, so the site offers you the
          download for that, and keeps no note of it. Cloudflare delivers the site, and GitHub delivers the download. Both see your internet
          address, because they couldn’t answer you without it, and count how often they are asked.
        </p>
        <p>
          If this ever changes, this page will say so first, and{" "}
          <a href={`${SOURCE}/commits/main/site/src/components/pages/Privacy.tsx`} className="link">
            its history
          </a>{" "}
          is public too. This version is of 26 December 2026.
        </p>
      </>
    ),
  },
];

export function Privacy() {
  return (
    <Article
      title="Privacy"
      lead="Your designs are yours, and they stay on your computer. This page says what goes over the internet anyway, and why."
      parts={PARTS as readonly Part[]}
    />
  );
}
