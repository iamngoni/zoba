//
//  Zoba
//  Download.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// The newest build for every system, how to install it there, and how to make
// sure that it arrived whole.
import type { ReactNode } from "react";
import { Terminal } from "../Article";
import { DownloadButton, DownloadFacts } from "../DownloadButton";
import { SiteFooter, SiteHeader } from "../SiteChrome";
import { type Release, SOURCE, dayInWords, sizeInWords } from "../../lib/release";
import { SYSTEMS, type System } from "../../lib/system";
import { type Visit, useVisit } from "../../lib/useVisit";
import { Icon } from "../icons";

const BUILD = `git clone https://github.com/iamngoni/zoba.git
cd zoba
tools/bundle.sh --install`;

interface Home {
  readonly name: string;
  /** What Zoba needs there. */
  readonly needs: string;
  readonly steps: readonly (readonly [title: string, words: ReactNode])[];
  /** Whether the steps are done one after the other. Otherwise one of them is enough. */
  readonly isInOrder: boolean;
  /** What there is to say about the files that the steps leave out. */
  readonly rest?: ReactNode;
}

/** How to install Zoba on each system. */
const HOMES: Readonly<Record<System, Home>> = {
  mac: {
    name: "Mac",
    needs: "macOS 13 or later. About This Mac, in the Apple menu, says whether yours has an Apple chip or an Intel processor.",
    steps: [
      [
        "Open the disk image",
        "It is in your Downloads folder. Drag Zoba onto Applications. If version 0.1 is there, replace it: it can’t update itself yet.",
      ],
      ["Open Zoba", "macOS asks once whether you want to open something from the web. Zoba is signed, and Apple has checked it."],
    ],
    isInOrder: true,
  },
  windows: {
    name: "Windows",
    needs: "Windows 10 or 11. Most PCs are x64. The settings say which processor yours has, under System and then About.",
    steps: [
      ["Open the installer", "It installs Zoba for you alone, and doesn’t need an administrator."],
      [
        "Tell Windows that it is fine",
        "The installer isn’t signed yet, so Windows may say that it protected your PC. Press More info, and then Run anyway.",
      ],
    ],
    isInOrder: true,
    rest: (
      <>
        The zip is the same without an installer. Unpack it where it can stay, and open <code>zoba-app.exe</code>.
      </>
    ),
  },
  linux: {
    name: "Linux",
    needs: "Ubuntu 22.04, or anything with glibc 2.35 or newer. It uses Wayland, and X11 where there is no Wayland.",
    steps: [
      [
        "Run the AppImage",
        <>
          Put it where it can stay, allow it to run with <code>chmod +x</code>, and open it. Agents start it from there.
        </>,
      ],
      [
        "Or install the tarball",
        <>
          Unpack it and run <code>install.sh</code> in it. That puts Zoba among your apps, for you alone.
        </>,
      ],
    ],
    isInOrder: false,
  },
};

export function Download() {
  const { newest, system } = useVisit();
  return (
    <>
      <SiteHeader />
      <main id="main" className="column pt-10 pb-24 sm:pt-16">
        <h1 className="title-1">{newest.is === "none" ? "Almost there" : "Download Zoba"}</h1>
        <div className="mt-8 lg:mt-10">
          <Way newest={newest} system={system} />
        </div>
        {newest.is === "out" ? <Builds release={newest.release} /> : null}
        <section aria-labelledby="build-title" className="reading mt-20 max-w-[46rem]">
          <h2 id="build-title">Build it yourself</h2>
          <p>
            You need{" "}
            <a href="https://rustup.rs" className="link">
              Rust
            </a>{" "}
            and Xcode’s command line tools. These lines put Zoba into Applications on a Mac:
          </p>
          <Terminal code={BUILD} what="the lines that build Zoba" />
          <p>
            <a href={`${SOURCE}#contributing`} className="link">
              The readme
            </a>{" "}
            says what Linux and Windows need.
          </p>
        </section>
      </main>
      <SiteFooter />
    </>
  );
}

function Way({ newest, system }: Visit) {
  if (newest.is === "none") {
    return (
      <p className="lead max-w-[32rem] text-soft">
        The first build isn’t out yet. As soon as it is, the button is here.{" "}
        <a href={SOURCE} className="link">
          Watch the project on GitHub
        </a>{" "}
        to hear about it, or build Zoba yourself today.
      </p>
    );
  }
  if (newest.is === "out" && !system) {
    return <p className="lead max-w-[34rem] text-soft">Zoba runs on computers. Pick yours below, or open this page there.</p>;
  }
  return (
    <>
      <DownloadButton newest={newest} system={system} on="page" />
      <p className="mt-4 max-w-[30rem] text-soft">
        <DownloadFacts newest={newest} system={system} isAmongAll />
      </p>
      {newest.is === "unknown" ? (
        <p className="mt-4 max-w-[27rem] text-soft">This site can’t reach GitHub at the moment, but you may be able to. All builds are there.</p>
      ) : null}
    </>
  );
}

/** Every file, and all about the build. */
function Builds({ release }: { readonly release: Release }) {
  const { version, page, published, downloads } = release;
  return (
    <>
      <div id="all" className="homes">
        {SYSTEMS.map((system) => {
          const files = downloads.filter((own) => own.system === system);
          const { name, needs, steps, isInOrder, rest } = HOMES[system];
          const Steps = isInOrder ? "ol" : "ul";
          if (files.length === 0) return null;
          return (
            <section key={system} id={system} aria-labelledby={`${system}-title`}>
              <h2 id={`${system}-title`} className="title-3">
                {name}
              </h2>
              <ul className="files">
                {files.map(({ file, title, url, size }) => (
                  <li key={file}>
                    <a href={url} title={file}>
                      <span>{title}</span> {size ? <span className="text-soft">{sizeInWords(size)}</span> : null}
                      <Icon name="download" size={18} />
                    </a>
                  </li>
                ))}
              </ul>
              <p className="needs">{needs}</p>
              <div className="steps-to">
                <Steps>
                  {steps.map(([title, words]) => (
                    <li key={title}>
                      <h3 className="font-semibold">{title}</h3>
                      <p className="mt-1 text-soft">{words}</p>
                    </li>
                  ))}
                </Steps>
                {rest ? <p className="text-soft">{rest}</p> : null}
              </div>
            </section>
          );
        })}
      </div>
      <div className="reading mt-14 max-w-[46rem]">
        <p>
          Then open Zoba and connect your agents. Its start screen lists those on your computer: press Connect next to the ones you use.
          From then on Zoba gets new versions itself. Windows and Linux are new in version 0.2, so if something is odd there, please{" "}
          <a href={`${SOURCE}/issues`} className="link">
            say so
          </a>
          .
        </p>
      </div>
      <section aria-labelledby="version-title" className="reading mt-20">
        <h2 id="version-title">Version {version}</h2>
        <p>
          {published ? `It came out on ${dayInWords(published)}. ` : ""}
          <a href={page} className="link">
            What is new in it
          </a>
          , and{" "}
          <a href={`${SOURCE}/releases`} className="link">
            all older versions
          </a>
          , are on GitHub.
        </p>
        <p>To make sure that a file arrived as it was sent, compare its SHA-256 checksum with the one it has here:</p>
        <Terminal code={downloads.map(({ sha256, file }) => `${sha256}  ${file}`).join("\n")} what="the checksums" isWide />
      </section>
    </>
  );
}
