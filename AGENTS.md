# Working on Zoba

Read these two Kanso notes first. They are the approved design and the binding file contract:

- `note:-TULMwL9`, "Zoba · Design"
- `note:OZM2YCIu`, "Zoba · File format"

Change the note in the same piece of work when a decision changes.

## Layout

| Crate | Owns | May depend on |
|---|---|---|
| `zoba-file` | Reading and writing `.zob` | nothing of ours |
| `zoba-doc` | Layers, edits, undo, components, variables, themes | file |
| `zoba-layout` | Sizes and positions | doc |
| `zoba-draw` | Skia drawing, text, fonts, shaders, export | doc, layout |
| `zoba-script` | The sandbox for edits and script layers | doc, layout |
| `zoba-pen` | `.pen` import | doc |
| `zoba-web` | Web layers, and pages turned into layers | doc |
| `zoba-image` | New pictures, stock photos, backgrounds, tracing | doc |
| `zoba-library` | Guides, styles, kits, shaders, scripts | doc |
| `zoba-engine` | Open files, queues, journal, history, backups | all above |
| `zoba-mcp` | The tools and agent sessions | engine |
| `zoba-app` | The GPUI window | engine, mcp |
| `zoba-cli` | The `zoba` command | engine, mcp |

Nothing below `zoba-app` may depend on GPUI.

## Rules

- Rust 2024. `cargo fmt`, and `cargo clippy --all-targets -- -D warnings` must be clean.
- No `unwrap` or `expect` outside tests. Parse input once into types that can't be wrong.
- At least 95% line coverage in every crate, and property tests with a pinned seed for new logic.
- Tests for `foo.rs` live in `foo_tests.rs` beside it.
- Every handwritten source file starts with the Codecraft header, then a `//!` line saying what it owns.
- No Markdown files except this one and the README. Documents go in Kanso.
- Never copy text or code from Pen (pen.dev). Match what it does and write our own.
- Never call Pen's MCP server. The user has only five days of it a month.
- Every MCP call names its file. There is no "current document" to write to.
- Never steal focus. Windows opened for tests stay in the background.
- Disk space is short on this Mac. Use the one `target` folder.
- Commit and push to `main` after each working piece.
