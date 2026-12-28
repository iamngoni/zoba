# Working on Zoba

Read these two Kanso notes first. They are the approved design and the binding file contract:

- `note:-TULMwL9`, "Zoba · Design"
- `note:OZM2YCIu`, "Zoba · File format"

Change the note in the same piece of work when a decision changes.

## Layout

| Crate | Owns | May depend on |
|---|---|---|
| `zoba-file` | Reading and writing `.zob` | nothing of ours |
| `zoba-windows` | Everything Zoba asks of Windows itself, in safe Rust | nothing of ours |
| `zoba-doc` | Layers, edits, undo, components, variables, themes | file |
| `zoba-layout` | Sizes and positions | doc |
| `zoba-draw` | Skia drawing, text, shaders, pictures, SVG and PDF | doc, layout |
| `zoba-fonts` | Google's fonts, downloaded when a design wants them | draw |
| `zoba-script` | The sandbox for edits and script layers | doc, layout |
| `zoba-view` | Designs laid out: pictures, what is where, the stage, `check` | draw, fonts, script |
| `zoba-export` | Layers as pictures, web pages and CSS, and variables as code | view |
| `zoba-pen` | `.pen` import | doc |
| `zoba-web` | The browser that shows web pages, and what it is asked. Nobody ever sees it | windows |
| `zoba-html` | Web pages turned into layers | web, view, image |
| `zoba-image` | Pictures from elsewhere: taken in, made, found, traced, cut out | doc |
| `zoba-library` | Guides, styles, kits, shaders, scripts | doc |
| `zoba-engine` | Open files, queues, journal, history, backups | all above |
| `zoba-linux` | What Zoba asks of Linux itself: which screen a window can open on, and which AppImage it runs from | nothing of ours |
| `zoba-update` | Newer versions: finds them, checks who signed them, and has them take the place of this one | nothing of ours |
| `zoba-hand` | What a mouse, keys and menus do to a design | view |
| `zoba-panel` | What the panels show, and what an answer in them changes | hand, engine, export |
| `zoba-mcp` | The tools and agent sessions | engine, export, html |
| `zoba-app` | The GPUI window | everything |
| `zoba-cli` | The `zoba` command | engine, mcp, update |

Nothing below `zoba-app` may depend on GPUI.

`tools/bundle.sh` makes `Zoba.app` (`--debug`, `--install`), and `tools/icon.sh` its icon from
`assets/icon/zoba.zob`.
`tools/bundle-windows.ps1` makes the zip and the installer for Windows (`packaging/windows`).
`tools/bundle-linux.sh` makes the tarball and the AppImage for Linux, with what is in `tools/linux`.
`tools/package.sh` makes the disk image for the Mac, and the archive that updates come in.
`.github/workflows/release.yml` makes all of it for x64 and arm64, signs the list of it, and publishes it
for a `v*` tag.
`crates/zoba-update/news.json` says what is new in each version, in plain words. Zoba shows it after an
update, and `tools/news.sh` makes the text of the release from it. A test wants it for every new version.

Only what the pipeline builds looks for newer versions by itself (`ZOBA_RELEASED`). `cargo run` and
`tools/bundle.sh` make a Zoba that looks when somebody asks, and never replaces itself.

`site/` is zoba.dev: TanStack Start on a Cloudflare Worker, in strict TypeScript. In it, `npm run dev`,
`npm run typecheck`, `npm run coverage` (at least 95%) and `npm run deploy`. Its download button asks
GitHub which release is the newest. `site/src/lib/facts.test.ts` holds what the site says about tools,
looks, guides and `connect` against the crates, so a change there often needs a line on the site too.

## What installed Zobas rely on

A Zoba updates itself with the code it had when it was released. Whatever that goes by can't change any
more, or those people stay on the version they have:

- The addresses `github.com/iamngoni/zoba/releases/latest/download/SHA256SUMS`, the same with `.sig`, and
  `…/releases/download/v<version>/<file>`. So the newest version is the release that GitHub calls the latest.
- The names `Zoba-<version>-macos-<p>.tar.xz`, `-linux-<p>.tar.gz`, `-linux-<p>.AppImage`,
  `-windows-<p>-setup.exe` and `-windows-<p>.zip`, with `x64` or `arm64` for `<p>`, and a version of three numbers.
- `Zoba-<version>-news.json`, which people read before an update goes in: a list, the newest version first,
  with `version`, `date`, `about`, and `new`, `better` and `know` as lists of `title` and `words`.
- `SHA256SUMS` as `sha256sum` writes it, with the files of one version, and `SHA256SUMS.sig`: Ed25519 over
  every byte of it, in Base64. `crates/zoba-update/keys/releases.pem` is the public half of that key. It can hold
  several, so a new key goes into a release first, and only the one after that is signed with it.
- What is where in them: `Zoba.app`; `Zoba-<version>-linux-<p>/bin/zoba` and `install.sh`, which goes by
  `ZOBA_PREFIX`; `Zoba\zoba.exe`. The installer finds the folder it used before, and knows Inno Setup's switches
  `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /LOG=`.
- `zoba --version`, which says `zoba <version>`. A new version that says anything else isn't taken.
- On a Mac, the identity that signs the app. macOS lets nobody else change it.

## Rules

- Rust 2024. `cargo fmt`, and `cargo clippy --all-targets -- -D warnings` must be clean.
- No `unwrap` or `expect` outside tests. Parse input once into types that can't be wrong.
- At least 95% line coverage in every crate, and property tests with a pinned seed for new logic.
- Tests for `foo.rs` live in `foo_tests.rs` beside it.
- Every handwritten source file starts with the Codecraft header, then a line saying what it owns (`//!` in Rust).
- No Markdown files except this one and the README. Documents go in Kanso.
- Never copy text or code from Pen (pen.dev). Match what it does and write our own.
- Never call Pen's MCP server. The user has only five days of it a month.
- Every MCP call names its file. There is no "current document" to write to.
- Never steal focus. Windows opened for tests stay in the background.
- Nobody ever sees the browser that reads web pages: no window, and no icon in the Dock. For that, every
  program that may open a page calls `zoba_web::stand_in()` first of all in `main`. Before macOS 27 the icon
  is there for half a second all the same, and then among the Dock's recent apps. `browser/mac.rs` says why
  that stays so.
- That browser speaks to nobody but the sites it reads. Left to themselves, Chrome, Edge, Brave and Vivaldi
  all speak to their makers too: `browser/how.rs` stops that, and says how to look whether it still does.
- Disk space is short on this Mac. Use the one `target` folder.
- Commit and push to `main` after each working piece.
