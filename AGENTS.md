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
| `zoba-web` | Web layers, and pages turned into layers | doc |
| `zoba-image` | Pictures from elsewhere: taken in, made, found, traced, cut out | doc |
| `zoba-library` | Guides, styles, kits, shaders, scripts | doc |
| `zoba-engine` | Open files, queues, journal, history, backups | all above |
| `zoba-linux` | What Zoba asks of Linux itself: which screen a window can open on | nothing of ours |
| `zoba-hand` | What a mouse, keys and menus do to a design | view |
| `zoba-panel` | What the panels show, and what an answer in them changes | hand, engine, export |
| `zoba-mcp` | The tools and agent sessions | engine, export |
| `zoba-app` | The GPUI window | everything |
| `zoba-cli` | The `zoba` command | engine, mcp |

Nothing below `zoba-app` may depend on GPUI.

`tools/bundle.sh` makes `Zoba.app` (`--debug`, `--install`), and `tools/icon.sh` its icon from
`assets/icon/zoba.zob`.
`tools/bundle-windows.ps1` makes the zip and the installer for Windows (`packaging/windows`).
`tools/bundle-linux.sh` makes the download for Linux, with what is in `tools/linux`.
`tools/package.sh` makes the download, and `.github/workflows/release.yml` publishes it for a `v*` tag.

`site/` is zoba.dev: TanStack Start on a Cloudflare Worker, in strict TypeScript. In it, `npm run dev`,
`npm run typecheck`, `npm run coverage` (at least 95%) and `npm run deploy`. Its download button asks
GitHub which release is the newest. `site/src/lib/facts.test.ts` holds what the site says about tools,
looks, guides and `connect` against the crates, so a change there often needs a line on the site too.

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
- Disk space is short on this Mac. Use the one `target` folder.
- Commit and push to `main` after each working piece.
