# Noctorium Tauri

The whole Noctorium player in a Tauri window, running on Noctorium's own Kotlin engine. Nothing is cut down:

- every service: YouTube Music, SoundCloud, Bandcamp, Spotify, VK Music, Apple Music, Deezer and Tidal;
- your sign-ins, library, queue, autoplay and radio;
- lyrics, the equaliser and volume boost, downloads and Connect;
- your Noctorium account and Stats, every theme, and every setting.

It's the same engine as Noctorium on the desktop and the phone, and the same player as `noctorium web`.

Tauri draws the window with the system's own web view (WebView2 on Windows, WebKit on macOS and Linux), so the app
around the engine is a few megabytes.

## How it works

1. **The engine starts.** The window runs the Noctorium CLI's engine as `noctorium web --shell`: the Kotlin engine
   that plays, searches, signs in and keeps your library. It listens on this computer only, behind a key, and tells
   the window where it is.
2. **The window opens the player.** It shows a loading screen, then the full player the engine serves.
3. **Links open in your browser,** not in the window.
4. **Closing the window stops the engine.**

Sign-ins and settings are the Noctorium CLI's own.

## Where the engine comes from

The window looks for the engine in this order:

1. `NOCTORIUM_CLI`: a launcher named outright.
2. **The engine packaged with the app**: `engine/`, which `tauri.conf.json` bundles as a resource.
3. **A Noctorium CLI installed on this computer**, as `noctorium` on the PATH.

`node scripts/fetch-engine.js` fills `engine/`:

- with no option, from the latest release;
- with `--tag v0.43.0`, from that release;
- with `--from <folder>`, from a CLI built beside this one.

## Running and building

```bash
cd src-tauri
NOCTORIUM_CLI=/path/to/noctorium cargo run    # run it against an engine of your choice
cargo test                                    # the engine's start, stop and failure cases
cargo install tauri-cli --version "^2"        # once
node ../scripts/fetch-engine.js && cargo tauri build   # the installers for this system
```

On Linux, Tauri needs WebKitGTK and its build libraries:
`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev`.

## License

GPL-3.0, as the rest of Noctorium.
