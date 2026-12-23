# Zoba

A design tool for the Mac that you and your agents draw in together. You draw by hand, and agents draw through MCP. No accounts, no cloud service, no limits.

*Zoba* means "to draw" in Xhosa.

- **Native.** Rust, with a GPUI window and a Skia canvas.
- **Plain files.** A `.zob` file is text, with one line per layer, so git and agents can read it.
- **Agents outside.** `zoba mcp` gives any agent the whole tool, in as many files at once as you like.
- **Nothing lost.** Every change is recorded with its author, kept in history and backed up to iCloud Drive.
- **Brings your work along.** Imports `.pen`, SVG, HTML and pictures.

## Build

```sh
cargo run -p zoba-app
```

Zoba needs macOS on Apple silicon and the Rust version in `rust-toolchain.toml`.

## Licence

AGPL-3.0-or-later. See [LICENSE](LICENSE).
