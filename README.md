<p align="center">
  <img src="assets/icon/zoba.png" width="128" alt="Zoba's icon: a cream Z, drawn in one stroke, on an orange tile">
</p>

<h1 align="center">Zoba</h1>

<p align="center">
  A design tool for the Mac that you and your agents draw in together.<br>
  <a href="https://zoba.dev">zoba.dev</a> · <a href="https://github.com/iamngoni/zoba/releases">Download</a> · <a href="#connect-your-agents">Connect your agents</a>
</p>

*Zoba* means "to draw" in Xhosa. You draw in the window, and Claude Code, Codex or any other agent that speaks MCP draws in the same file at the same time. There are no accounts, no cloud service and no limits.

## What it does

- **Draw together.** Any number of agents can work at once, in one design or in many. Every change is kept with the name of who made it, and can be taken back.
- **Design properly.** Layouts that adapt, components, variables, themes such as light and dark, gradients, shaders, and layers drawn by scripts. Google's fonts are there when a design asks for them.
- **Give agents taste.** Zoba comes with 30 looks and 26 guides, from type and colour to charts and phone screens, and tells an agent what is wrong with what it just drew.
- **Find and make pictures.** Agents find photos and art that anybody may use, cut things out of their background, and turn pictures into shapes. New pictures are made by your own Codex or Antigravity.
- **Bring your work along.** `.pen` files come in with their components and variables, and SVGs as layers you can edit.
- **Take it anywhere.** Layers go out as PNG, JPEG, WebP, SVG, PDF, HTML, Tailwind or CSS.
- **Keep your files.** A design is a `.zob` file in your project: plain text with one line per layer, so git can compare and merge it. Zoba also copies designs to your own iCloud Drive while you work.

It is a native app, written in Rust with [GPUI](https://www.gpui.rs) for the window and [Skia](https://skia.org) for the canvas.

## Install

Zoba needs a Mac with Apple silicon and macOS 13 or later.

Download the DMG from the [Releases page](https://github.com/iamngoni/zoba/releases), open it and drag Zoba to Applications. If there is no release there yet, [build it yourself](#build-it-yourself).

The `zoba` command is inside the app. To use it in a terminal:

```sh
sudo mkdir -p /usr/local/bin
sudo ln -s /Applications/Zoba.app/Contents/Resources/bin/zoba /usr/local/bin/zoba
```

## Connect your agents

```sh
zoba connect
```

This tells Claude Code, Codex, Antigravity, Amp and Gemini CLI about Zoba, whichever are installed. For any other agent that speaks MCP, have it start `zoba mcp`.

Then ask for what you want: "Design a settings screen in designs/app.zob, with a dark theme." Zoba starts by itself when an agent needs it.

Agents get these tools:

| Tool | What it does |
|---|---|
| `guide`, `style` | What to know before drawing, and the looks to start from |
| `files`, `read`, `selection` | Find and read designs, and see what you have selected |
| `edit` | Make and change layers with JavaScript |
| `screenshot`, `check` | Look at the result, and find what is wrong with it |
| `image`, `asset` | Pictures, scripts and shaders |
| `import`, `export` | Bring work in, and take it out |
| `comments`, `history` | Answer comments, undo, and restore versions |

## Command line

Everything agents do works in a terminal too:

```sh
zoba new poster.zob
echo 'insert({type: "frame", name: "Poster", w: 600, h: 800, fill: "#F7C614", children: [
  {type: "text", text: "Hello", font: "League Gothic", size: 280, x: 40, y: 40, fill: "#1746A2"}
]})' | zoba edit poster.zob
zoba export poster.zob Poster --to poster.png
```

`zoba help` lists the rest. `zoba merge` puts two versions of a design together, and `zoba merge --help` says how to have git use it.

## Build it yourself

With [Rust](https://rustup.rs) and Xcode's command line tools installed:

```sh
git clone https://github.com/iamngoni/zoba.git
cd zoba
tools/bundle.sh --install
```

This builds `Zoba.app` and puts it in Applications. While working on Zoba, `cargo run -p zoba-app` opens the window without that.

The code is in `crates/`, and [AGENTS.md](AGENTS.md) says what each crate owns and which rules the code follows. Before you send a change:

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

## Release

1. Set the version in `Cargo.toml` and run `cargo check`, so `Cargo.lock` has it too.
2. Commit that to `main`.
3. Push a tag with the same version: `git tag v0.1.0 && git push origin v0.1.0`.

The [Release workflow](.github/workflows/release.yml) then builds and signs Zoba, has Apple check it, and publishes the DMG with its checksum. Run by hand from the Actions tab, it only makes the DMG.

It needs these secrets in the `release` environment, which only `main` and `v*` tags may use:

| Secret | What it is |
|---|---|
| `MACOS_CERT_P12_BASE64` | The Developer ID Application certificate with its key, as a `.p12` in base64 |
| `MACOS_CERT_PASSWORD` | The password of that `.p12` |
| `APPLE_API_KEY_P8_BASE64` | An App Store Connect API key, in base64 |
| `APPLE_API_KEY_ID` | The ID of that key |
| `APPLE_API_ISSUER` | Its issuer |

## Licence

[AGPL-3.0-or-later](LICENSE).
