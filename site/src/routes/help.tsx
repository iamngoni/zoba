//
//  Zoba
//  help.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How to use Zoba, from the download to a design that several work on.
import { Link, createFileRoute } from "@tanstack/react-router";
import { Article, Key, Lines, type Part } from "../components/Article";
import { Commands } from "../components/Connect";
import { Shortcuts } from "../components/Shortcuts";
import { SOURCE } from "../lib/release";
import { about } from "../lib/site";

const LINK = `sudo mkdir -p /usr/local/bin
sudo ln -s /Applications/Zoba.app/Contents/Resources/bin/zoba /usr/local/bin/zoba`;

const MERGE = `git config --global merge.zob.name "Zoba designs"
git config --global merge.zob.driver "zoba merge %O %A %B"
echo '*.zob merge=zob' >> .gitattributes`;

const PARTS: readonly Part[] = [
  {
    id: "install",
    title: "Install Zoba",
    body: (
      <>
        <p>
          <Link to="/download" className="link">
            Download
          </Link>{" "}
          the disk image, open it, and drag Zoba to Applications. The first time you open it, macOS asks whether you want to open something
          that came from the web.
        </p>
        <p>
          There is a command called <code>zoba</code> inside the app, which does everything the agents’ tools do. To use it in a terminal,
          link it once:
        </p>
        <Lines code={LINK} what="the lines that link the command" />
        <p>
          <code>zoba help</code> lists what it can do.
        </p>
      </>
    ),
  },
  {
    id: "agents",
    title: "Connect your agents",
    body: (
      <>
        <p>
          The start screen lists the agents on your Mac, each with a button that says Connect. In a terminal, one of these lines does the
          same.
        </p>
        <Commands />
        <p>An agent that is already running knows about Zoba once you start it again.</p>
      </>
    ),
  },
  {
    id: "first",
    title: "Make a first design",
    body: (
      <>
        <p>
          <b>With an agent.</b> Start it in your project and say what you want: “Design a settings screen in designs/app.zob, with a dark
          theme.” Zoba opens by itself, and you watch the design grow.
        </p>
        <p>
          <b>By hand.</b> Press New design. <Key>F</Key> draws a frame, <Key>R</Key> a rectangle, <Key>T</Key> words, and <Key>P</Key> is the
          pen. <Key>⇧A</Key> gives a frame a layout, so that what is in it arranges itself.
        </p>
        <p>
          <Key>⌘K</Key> finds any command, layer or design.
        </p>
      </>
    ),
  },
  {
    id: "together",
    title: "Draw together",
    body: (
      <>
        <p>
          <b>Point at things.</b> Select a layer and tell your agent “make this one larger”. It can ask Zoba what you have selected. “Copy a
          reference for an agent” in the Edit menu gives you words to paste.
        </p>
        <p>
          <b>Leave comments.</b> Press <Key>C</Key> and click where it matters. Agents read open comments and answer them there.
        </p>
        <p>
          <b>See who is at work.</b> The panel on the left lists the agents in the file, what each did last, and an Undo for it.
        </p>
        <p>
          <b>Don’t wait for each other.</b> Several can change one file at the same time. A change that would undo somebody else’s work is
          refused, and the agent is told why.
        </p>
      </>
    ),
  },
  {
    id: "files",
    title: "Your files",
    body: (
      <>
        <p>
          A design is a <code>.zob</code> file. One that belongs to a project is best kept in it. Designs without a project go to
          Documents/Zoba.
        </p>
        <p>
          Zoba saves by itself, a few seconds after a change. File, History shows every version with who made it. You can go back to one, open
          it as a copy, or take back only that change.
        </p>
        <p>
          When iCloud Drive is on, designs are also copied to the folder Zoba Backups in it, every ten minutes at most. The last 30 copies
          stay, and one a day for 90 days.
        </p>
        <p>Git compares designs line by line as they are. To have it merge them layer by layer, link the command as shown above and run these lines once, the last one in your project:</p>
        <Lines code={MERGE} what="the lines that teach git about designs" />
      </>
    ),
  },
  {
    id: "in-and-out",
    title: "In and out",
    body: (
      <>
        <p>
          <b>From Pen.</b> “Import from Pen…” in the File menu makes a design from a <code>.pen</code> file, with its components, variables
          and themes. You can also drop the file on the start screen.
        </p>
        <p>
          <b>Drawings and pictures.</b> Paste or drop them on the page. An SVG becomes layers you can change.
        </p>
        <p>
          <b>Out.</b> <Key>⇧⌘E</Key> writes what is selected as PNG, JPEG, WebP, SVG or PDF, or as a web page, with plain CSS or with Tailwind.
          Variables become CSS, Tailwind, Swift, Dart or Rust.
        </p>
      </>
    ),
  },
  { id: "shortcuts", title: "Shortcuts", body: <Shortcuts /> },
  {
    id: "trouble",
    title: "When something is wrong",
    body: (
      <>
        <p>
          <b>An agent says it has no tool for that.</b> Connect it, and start it again. In Claude Code, <code>/mcp</code> shows what it is
          connected to.
        </p>
        <p>
          <b>Words have the wrong typeface.</b> Zoba fetches a typeface from Google Fonts the first time a design asks for it, so it needs
          the internet once. Typefaces that are installed on your Mac work without it.
        </p>
        <p>
          <b>A design isn’t what it was.</b> Open its history. If the file itself is gone, look into Zoba Backups in iCloud Drive.
        </p>
        <p>
          <b>Anything else.</b>{" "}
          <a href={`${SOURCE}/issues`} className="link">
            Open an issue on GitHub
          </a>
          , and say what you did and what happened.
        </p>
      </>
    ),
  },
];

export const Route = createFileRoute("/help")({
  head: () => about("Help with Zoba", "Install Zoba, connect your agents, draw together, and all shortcuts.", "/help"),
  component: Help,
});

function Help() {
  return <Article title="Help" lead="From the download to a design you and your agents work on together." parts={PARTS} />;
}
