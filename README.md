# Dino

A small web browser in Rust that an AI can drive. The program is about 1.7 MB because pages are drawn by the web engine the system already has. An MCP server is built in.

**[Site and downloads](https://dinobrowser.web.app)** · [Latest release](https://github.com/ozodbekyusupoff/dino/releases/latest)

| System | File | Engine |
|---|---|---|
| Windows 10, 11 | `Dino-Setup.exe` | WebView2 |
| macOS 12+ (Apple, Intel) | `Dino.dmg` | WebKit |
| Linux x86-64, ARM64 | `Dino-*.deb`, `.rpm`, `.pkg.tar.zst` | WebKitGTK 4.1 |
| Android 8+ | `Dino.apk` | Android WebView |

The files are not signed by a paid certificate yet, so Windows and macOS show a warning on the first start.

![The start page of Dino](site/public/start-en.webp)

**For everyday use:** ad and tracker blocking, tab groups, pinned and side tabs, two pages side by side, a command window (Ctrl+K or ⌘K), reader view, five colours in light and dark, a start page that shows how your computer is doing. Pages are drawn at 120 or 144 frames a second where the screen can do it.

**For an AI:** eight MCP tools, and a panel that shows you each step it takes, with a button that stops it.

## Connect an AI

```bash
claude mcp add --scope user dino -- dino mcp
```

Settings in Dino show the exact line for your computer. Any MCP client works: the command is `dino`, the argument is `mcp`. The browser starts by itself when it is needed. Without an MCP client, `dino call see '{}'` does the same from a shell.

On Android the same server runs inside the app. Connect the phone by USB; Settings in the app show the two lines to run on the computer.

| Tool | What it does |
|---|---|
| `go` | opens an address and returns the page as short lines: `[12] button "Save"` |
| `see` | the page again, only the changes, only matching lines, or plain text |
| `do` | runs a list of steps in one request, across page loads |
| `flows` | replays saved steps with other values, without an AI |
| `tabs` | lists, closes, brings to front |
| `inspect` | styles, CSS rules, listeners and live edits of one element |
| `logs` | console, network and stored response bodies |
| `shot` | a picture of the page |

## How it is quick

- A script in every page keeps a living index. A change marks only the path above it, so a second look costs little.
- The step list runs inside the page, not one message per click. When the page changes, the browser hands the rest to the next one.
- Answers hold only what changed. References survive a redraw of the page.
- Closed shadow roots and frames from other origins are read through private channels.

Same machine (Apple M3 Pro), same page, median, `python3 tests/compare.py target/release/dino`:

| | Dino | Playwright MCP 1.67 | Playwright library 1.67 |
|---|---|---|---|
| 20 fields, one request | 3.3 ms | 45.6 ms | – |
| 20 fields, one request each | 15.2 ms | 57.3 ms | 21.5 ms |
| look again at a page of 1500 cards | 2.0 ms, 28 characters | 69.0 ms, 257,111 characters | 44.2 ms |
| from start to the first page read | 405 ms | 586 ms | 454 ms |

Both Playwright columns use headless Chrome 159. As a plain browser Chrome is a little quicker: Speedometer 3.1 gives it 52.2 and Dino 49.3 (medians of three runs).

The third row compares "only the changes" with a full snapshot. That is the point of it, but it is not the same answer.

## Safety

The server listens on 127.0.0.1 only, wants a random key from a file only you can read, and refuses any request that comes from a web page. Dialogs are answered No unless the AI says otherwise. A robot sign shows while an AI works, and you can pause it. An AI that drives your browser acts with your signed-in accounts, so watch what you ask of it.

## What it does not do

No Chrome extensions, no password storage, no sync. It tells you about a new version but does not install it. The ad list is short: about 150 networks. Clicks made by an AI are script events, and a few sites refuse those. It does not get around CAPTCHAs.

## Build

```bash
cargo build --release
python3 tests/live.py target/release/dino
```

Linux needs `libwebkit2gtk-4.1-dev libgtk-3-dev libdbus-1-dev libxdo-dev`. `scripts/build-mac.sh` makes the disk image, `scripts/build-apk.sh` the Android app (SDK, NDK and a keystore), and [build.yml](.github/workflows/build.yml) the rest.

MIT. Made by [Ozodbek Sobirjonovich](https://ozodbeksobirjonovich.uz).
