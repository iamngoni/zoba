//
//  Zoba
//  Help.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// How to use Zoba, from the download to a design that several work on.
import { Link } from "@tanstack/react-router";
import { Article, Key, type Part, Terminal } from "../Article";
import { Commands, Elsewhere } from "../Connect";
import { Shortcuts } from "../Shortcuts";
import { INSIDE } from "../../lib/connect";
import { SOURCE } from "../../lib/release";
import { BROWSERS } from "../../lib/site";

const LINK = `sudo mkdir -p /usr/local/bin
sudo ln -s ${INSIDE} /usr/local/bin/zoba`;

const UNPACK = `tar -xzf Zoba-*-linux-x64.tar.gz
Zoba-*-linux-x64/install.sh`;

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
          the file for your computer. With the app comes a command called <code>zoba</code>, which does everything the agents’ tools do.{" "}
          <code>zoba help</code> lists it all.
        </p>
        <p>
          <b>On a Mac,</b> open the disk image and drag Zoba to Applications. The first time you open it, macOS asks whether you want to open
          something that came from the web. The command is inside the app. To use it in a terminal, link it once:
        </p>
        <Terminal code={LINK} what="the lines that link the command" />
        <p>
          <b>On Windows,</b> open the installer. It isn’t signed yet, so Windows may say that it protected your PC: press More info, and then
          Run anyway. The command works in every terminal you open after that.
        </p>
        <p>
          <b>On Linux,</b> the AppImage is the app and the command in one file. Put it where it can stay, and allow it to run with{" "}
          <code>chmod +x</code>. Opened, it is the app; with words after it, such as <code>connect</code>, it is the command. The tarball puts
          both into your home folder, and Zoba among your apps:
        </p>
        <Terminal code={UNPACK} what="the lines that install Zoba on Linux" />
      </>
    ),
  },
  {
    id: "agents",
    title: "Connect your agents",
    body: (
      <>
        <p>
          The start screen lists the agents on your computer, each with a button that says Connect. In a terminal, one of these lines does
          the same.
        </p>
        <Commands />
        <p>
          <Elsewhere /> An agent that is already running knows about Zoba once you start it again.
        </p>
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
          <Key>⌘K</Key> finds any command, layer or design. On the start screen, <Key>⌘F</Key> finds a design, and a right click on one
          renames, duplicates or removes it.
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
          <b>Don’t wait for each other.</b> You and several agents can change one file at the same time. A change that would undo somebody
          else’s work is refused, and the agent is told why.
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
          Zoba saves by itself, a few seconds after a change. History in the File menu shows every version and who made it. You can go back
          to one, open it as a copy, or take back only that change.
        </p>
        <p>
          Designs are also copied to a folder called Zoba Backups, every ten minutes at most. The last 30 copies stay, and one a day for 90
          days. On a Mac the folder is in iCloud Drive, when that is on. On Windows it is in OneDrive. Without OneDrive, and on Linux, the
          copies stay among Zoba’s own files, in <code>%LOCALAPPDATA%\Zoba\Backups</code> or <code>~/.local/share/zoba/Backups</code>.
        </p>
        <p>
          Git compares designs line by line as they are. To have it merge them layer by layer, link the command as shown above and run these
          lines once, the last one in your project:
        </p>
        <Terminal code={MERGE} what="the lines that teach git about designs" />
      </>
    ),
  },
  {
    id: "playing",
    title: "Playing a design",
    body: (
      <>
        <p>
          <Key>⌥⌘↩</Key> plays the page, one screen at a time. Every frame that lies directly on it is a screen. Without links, a click or an
          arrow key shows the next one, which is all that slides need.
        </p>
        <p>
          To lead somewhere else, select what one would click and choose a screen under “When clicked”. It can come in place of the one that
          is there or lie over it, and it can move. “Go back” goes to where one came from. A component with variants can show another one,
          such as a switch that turns on. What is set to stay doesn’t scroll away with a long screen.
        </p>
        <p>
          While you play, <Key>⌫</Key> goes back, <Key>F</Key> fills the display and <Key>esc</Key> ends it. To show it to somebody without
          Zoba, export the page as a prototype: one web page that works in any browser.
        </p>
      </>
    ),
  },
  {
    id: "in-and-out",
    title: "In and out",
    body: (
      <>
        <p>
          <b>From the web.</b> “Import a web page…” in the File menu makes layers of a page, the way a desktop, a tablet or a phone shows it.
          It takes addresses such as <code>stripe.com</code> and <code>localhost:3000</code>, and HTML files, which you can also drop on the
          window. Agents can do this too, even with HTML that they have only just written.
        </p>
        <p>
          Zoba reads pages with the {BROWSERS} on your computer. No window opens for that, and it knows nothing of your tabs and sign-ins,
          so a page looks as it does to somebody who isn’t signed in.
        </p>
        <p>
          <b>From Pen.</b> “Import from Pen…” in the File menu makes a design from a <code>.pen</code> file, with its components, variables
          and themes. You can also drop the file on the start screen.
        </p>
        <p>
          <b>Drawings and pictures.</b> Paste or drop them on the page. An SVG becomes layers you can change.
        </p>
        <p>
          <b>Out.</b> <Key>⇧⌘E</Key> writes what is selected as PNG, JPEG, WebP, SVG or PDF, or as a web page, with plain CSS or with Tailwind.
          A prototype is one web page with all screens in it.
          Variables become CSS, Tailwind, Swift, Dart or Rust.
        </p>
      </>
    ),
  },
  {
    id: "updates",
    title: "New versions",
    body: (
      <>
        <p>
          Once a day Zoba looks for a newer version, and fetches it in the background. When it is there, “Update ready” appears at the top of
          the window. Press it to see what is new and to restart, or go on working: it goes in when you quit. After that Zoba shows what is new,
          and “What’s new” in the menu does so at any time.
        </p>
        <p>
          “Check for updates…” in the menu looks right away, and so does <code>zoba update</code> in a terminal. On Windows and Linux, the
          menu is the button with three lines at the top left. In the settings you can have Zoba look only when you ask.
        </p>
        <p>
          Zoba checks with a key of ours that a new version really comes from us, and tries it before it takes the place of the old one. If
          something goes wrong on the way, you keep the version you have. Your designs aren’t touched.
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
          the internet once. Typefaces that are installed on your computer work without it.
        </p>
        <p>
          <b>A web page looks a little different as layers.</b> What moves stands still, and a typeface that Google Fonts doesn’t have is
          replaced by one like it. Zoba says so when the page comes in.
        </p>
        <p>
          <b>A design isn’t what it was.</b> Open its history. If the file itself is gone, look among{" "}
          <a href="#files" className="link">
            its copies
          </a>
          .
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

export function Help() {
  return <Article title="Help" lead="From the download to a design you and your agents work on together." parts={PARTS} />;
}
