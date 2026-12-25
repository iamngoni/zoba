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
cargo run -p zoba-app            # the window
cargo install --path crates/zoba-cli   # the `zoba` command
```

Zoba needs macOS on Apple silicon and the Rust version in `rust-toolchain.toml`.

## Release

Set the version in `Cargo.toml`, run `cargo check` so `Cargo.lock` has it too, commit, and push a tag with the same version:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

The Release workflow builds Zoba, signs it, has Apple check it and publishes the DMG. Run by hand from the Actions tab, it only makes the DMG. `tools/package.sh` makes the same one on your own Mac.

It needs a Mac with Rust and the GitHub CLI as a self-hosted runner, and these repository secrets:

| Secret | What it is |
|---|---|
| `MACOS_CERT_P12_BASE64` | The Developer ID Application certificate with its key, exported as `.p12`, in base64 |
| `MACOS_CERT_PASSWORD` | The password of that `.p12` |
| `APPLE_API_KEY_P8_BASE64` | An App Store Connect API key, in base64 |
| `APPLE_API_KEY_ID` | The ID of that key |
| `APPLE_API_ISSUER` | Its issuer |

## Agents

`zoba connect` tells Claude Code, Codex, Antigravity, Amp and Gemini CLI about Zoba, whichever are installed. For another agent that speaks MCP, have it start `zoba mcp`.

Zoba is only started when an agent uses it. Any number of agents can work at the same time, in one design or in many.

## Command line

`zoba help` lists everything. `zoba import`, `export`, `read`, `screenshot`, `check` and `edit` do what agents can do, and `zoba merge` puts two versions of a design together for git.

## Licence

AGPL-3.0-or-later. See [LICENSE](LICENSE).
