# Noctorium Tauri

A front-end of Noctorium: the whole player, every service and setting, in a Tauri window. It is not installed on its own: Noctorium downloads it from **Settings › Front end**, for the same version as itself, and opens it from there.

## How it works

1. **Noctorium is the engine.** It plays the music and keeps the sign-ins, the library and the queue. When it opens this front-end it serves the player's page on this computer only, behind a key, and passes the address in `NOCTORIUM_ADDRESS`.
2. **This window shows that page.** Started any other way, it says to open it from Noctorium's Settings › Front end; an address that is not on this computer is refused.
3. **Noctorium waits in the tray** while this is open, and its window comes back when this closes.

## As a remote control

Opened on its own, it asks for an address instead: the one Noctorium shows under **Settings › Control from a browser** (`http://localhost:<port>/?key=…`). It then shows Noctorium's player, with its queue, themes and keyboard use, and drives it. Only an address on this computer is taken: Noctorium serves on 127.0.0.1 only, never on the network. The address is remembered for next time.

## Running and building

```bash
cd src-tauri
NOCTORIUM_ADDRESS=http://127.0.0.1:7320/?key=… cargo run   # against a running Noctorium
cargo test                                    # which addresses it takes
cargo install tauri-cli --version "^2"        # once
cargo tauri build                             # for this system
```

On Linux, Tauri needs WebKitGTK and its build libraries:
`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev`.

## License

GPL-3.0, as the rest of Noctorium.
