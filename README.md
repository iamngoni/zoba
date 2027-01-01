<p align="center">
  <img src="assets/icon/zoba.png" width="128" alt="Zoba's icon: a cream Z, drawn in one stroke, on an orange tile">
</p>

<h1 align="center">Zoba</h1>

<p align="center">
  A design tool for Mac, Windows and Linux that you and your agents draw in together.<br>
  <a href="https://zoba.dev">zoba.dev</a> · <a href="https://zoba.dev/download">Download</a> · <a href="#connect-your-agents">Connect your agents</a>
</p>

*Zoba* means "to draw" in Xhosa. You draw in the window, and Claude Code, Codex or any other agent that speaks MCP draws in the same file at the same time. There are no accounts, no cloud service and no limits.

## What it does

- **Draw together.** Any number of agents can work at once, in one design or in many. Every change is kept with the name of who made it, and can be taken back.
- **Design properly.** Layouts that adapt, components, variables, themes such as light and dark, gradients, shaders, and layers drawn by scripts. Google's fonts are there when a design asks for them.
- **Give agents taste.** Zoba comes with 30 looks and 27 guides, from type and colour to charts and phone screens, and tells an agent what is wrong with what it just drew.
- **Find and make pictures.** Agents find photos and art that anybody may use, cut things out of their background, and turn pictures into shapes. New pictures are made by your own Codex or Antigravity.
- **Show how it works.** Say where a click leads, and play a page one screen at a time: slides, or an app with sheets, switches and bars that stay while a screen scrolls. Send it to anybody as one web page to click through.
- **Bring your work along.** Web pages become layers you can edit, as a desktop, a tablet or a phone shows them. `.pen` files come in with their components and variables, and SVGs as layers too.
- **Take it anywhere.** Layers go out as PNG, JPEG, WebP, SVG, PDF, HTML, Tailwind or CSS, and a whole flow as one web page.
- **Keep your files.** A design is a `.zob` file in your project: plain text with one line per layer, so git can compare and merge it. Zoba also copies designs to your own iCloud Drive or OneDrive while you work.

It is a native app, written in Rust with [GPUI](https://www.gpui.rs) for the window and [Skia](https://skia.org) for the canvas.

## Install

[zoba.dev](https://zoba.dev/download) has the right download for your computer, and the [Releases page](https://github.com/iamngoni/zoba/releases) has all of them, each for x64 (Intel and AMD) and for arm64 (Apple silicon and other ARM processors).

From then on Zoba updates itself. Once a day it looks for a newer version and fetches it in the background, and that one goes in when you quit or restart Zoba. In the settings you can have it look only when you ask. `zoba update` does it in a terminal.

### Mac

You need macOS 13 or later. Open the `.dmg` and drag Zoba to Applications.

The `zoba` command is inside the app. To use it in a terminal:

```sh
sudo mkdir -p /usr/local/bin
sudo ln -s /Applications/Zoba.app/Contents/Resources/bin/zoba /usr/local/bin/zoba
```

### Linux

You need Ubuntu 22.04 or something as new as that, with Wayland or X11.

The `.AppImage` is the app and the `zoba` command in one file. Put it where it can stay, because agents start it from there:

```sh
chmod +x Zoba-*.AppImage
./Zoba-*.AppImage            # opens Zoba
./Zoba-*.AppImage connect    # is the same as zoba connect
```

The `.tar.gz` puts the app among your others and the `zoba` command in `~/.local/bin`, for you alone:

```sh
tar -xzf Zoba-*-linux-*.tar.gz
Zoba-*-linux-*/install.sh
```

`install.sh --uninstall` takes them away again and leaves your designs.

### Windows

You need Windows 10 or 11. Open the `-setup.exe`. It installs Zoba for you alone, without an administrator, and the `zoba` command works in every terminal opened after that. The installer isn't signed yet, so Windows may say that it protected your PC: choose *More info* and then *Run anyway*. Taking Zoba off in the settings leaves your designs.

The `.zip` is the same without an installer. Unpack it where it can stay.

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
| `import`, `export` | Turn web pages, HTML, `.pen` files and SVGs into layers, and take layers out |
| `comments`, `history` | Answer comments, undo, and restore versions |

## Command line

Everything agents do works in a terminal too:

```sh
zoba new poster.zob
echo 'insert({type: "frame", name: "Poster", w: 600, h: 800, fill: "#F7C614", children: [
  {type: "text", text: "Hello", font: "League Gothic", size: 280, x: 40, y: 40, fill: "#1746A2"}
]})' | zoba edit poster.zob
zoba export poster.zob Poster --to poster.png
zoba import localhost:3000 app.zob --device phone
```

The last line makes layers of a web page. Zoba reads pages with the Chrome, Edge, Brave, Vivaldi or Chromium on your computer, without opening a window.

`zoba help` lists the rest. `zoba merge` puts two versions of a design together, and `zoba merge --help` says how to have git use it.

## Contributing

Found a bug or missing something? [Open an issue](https://github.com/iamngoni/zoba/issues). Pull requests are welcome too; for anything big, open an issue first so we can agree on it.

To build Zoba you need [Rust](https://rustup.rs), and Xcode's command line tools on a Mac:

```sh
git clone https://github.com/iamngoni/zoba.git
cd zoba
cargo run -p zoba-app
```

`tools/bundle.sh --install` builds the whole app and puts it in Applications.

On Ubuntu or Debian it needs these packages instead, and `tools/bundle-linux.sh --install` does the same there:

```sh
sudo apt install clang cmake pkg-config libfontconfig-dev libfreetype-dev libssl-dev \
  libwayland-dev libx11-xcb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev mesa-vulkan-drivers
```

On Windows it needs [Visual Studio's build tools](https://visualstudio.microsoft.com/downloads/) for C++, and `tools/bundle-windows.ps1` makes the installer.

Before you open a pull request, make sure these pass:

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

## Licence

[AGPL-3.0-or-later](LICENSE).
