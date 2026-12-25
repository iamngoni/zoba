//
//  Zoba
//  download.tsx
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// Where the newest build is, how to install it, and what there is to know
// about the file.
import { createFileRoute } from "@tanstack/react-router";
import { Lines } from "../components/Article";
import { DownloadButton, DownloadFacts } from "../components/DownloadButton";
import { SiteFooter, SiteHeader } from "../components/SiteChrome";
import { type Newest, type Release, SOURCE, dayInWords, sizeInWords } from "../lib/release";
import { about } from "../lib/site";
import { useNewest } from "../lib/useNewest";

const BUILD = `git clone https://github.com/iamngoni/zoba.git
cd zoba
tools/bundle.sh --install`;

const STEPS: readonly (readonly [title: string, words: string])[] = [
  ["Open the disk image", "It is in your Downloads folder. Drag Zoba onto Applications."],
  ["Open Zoba", "macOS asks once whether you want to open something from the web. Zoba is signed, and Apple has checked it."],
  ["Connect your agents", "The start screen lists those on your Mac. Press Connect next to the ones you use."],
];

export const Route = createFileRoute("/download")({
  head: () =>
    about("Download Zoba", "Zoba for Macs with Apple silicon and macOS 13 or later. Free and open source, with no account.", "/download"),
  component: Download,
});

function Download() {
  const newest = useNewest();
  return (
    <>
      <SiteHeader />
      <main id="main" className="column pt-10 pb-24 sm:pt-16">
        <h1 className="title-1">{newest.is === "none" ? "Almost there" : "Download Zoba"}</h1>
        <div className="mt-8 grid gap-x-16 gap-y-12 lg:mt-10 lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
          <div>
            <Way newest={newest} />
          </div>
          <section aria-labelledby="steps-title">
            <h2 id="steps-title" className="sr-only">
              How to install it
            </h2>
            <ol className="steps-to">
              {STEPS.map(([title, words]) => (
                <li key={title}>
                  <h3 className="title-3">{title}</h3>
                  <p className="mt-1 text-soft">{words}</p>
                </li>
              ))}
            </ol>
          </section>
        </div>
        {newest.is === "out" ? <AboutFile release={newest.release} /> : null}
        <section aria-labelledby="build-title" className="mt-20 max-w-[46rem]">
          <h2 id="build-title" className="title-3 text-[1.5rem]">
            Build it yourself
          </h2>
          <p className="mt-2 text-soft">
            You need{" "}
            <a href="https://rustup.rs" className="link">
              Rust
            </a>{" "}
            and Xcode’s command line tools. These lines put Zoba into Applications:
          </p>
          <Lines code={BUILD} what="the lines that build Zoba" />
        </section>
      </main>
      <SiteFooter />
    </>
  );
}

function Way({ newest }: { readonly newest: Newest }) {
  if (newest.is === "none") {
    return (
      <>
        <p className="lead max-w-[32rem] text-soft">
          The first build isn’t out yet. As soon as it is, the button is here.{" "}
          <a href={SOURCE} className="link">
            Watch the project on GitHub
          </a>{" "}
          to hear about it, or build Zoba yourself today.
        </p>
      </>
    );
  }
  return (
    <>
      <DownloadButton newest={newest} on="page" />
      <p className="mt-4 max-w-[27rem] text-soft">
        <DownloadFacts newest={newest} />
      </p>
      {newest.is === "unknown" ? (
        <p className="mt-4 max-w-[27rem] text-soft">This site can’t reach GitHub at the moment, but you may be able to. All builds are there.</p>
      ) : null}
    </>
  );
}

function AboutFile({ release }: { readonly release: Release }) {
  const { version, file, page, sha256, size, published } = release;
  return (
    <section aria-labelledby="file-title" className="mt-20 max-w-[46rem]">
      <h2 id="file-title" className="title-3 text-[1.5rem]">
        Version {version}
      </h2>
      <p className="mt-2 text-soft">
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
      <p className="mt-4 text-soft">
        The file is {file}
        {size ? `, ${sizeInWords(size)}` : ""}. To make sure that it arrived as it was sent, compare its SHA-256 checksum with this one:
      </p>
      <Lines code={sha256} what="the checksum" />
    </section>
  );
}
