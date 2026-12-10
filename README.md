<h1 align="center">larpfm</h1>

<p align="center">
  A terminal radio for building at 3am. YouTube streams, played through mpv, with a background that reacts to the music.
</p>

<p align="center">
  <img src="docs/screenshot.png" alt="larpfm playing a live stream with the Dream visual" width="900">
</p>

## Features

- Plays any YouTube video or live stream as audio only. No browser, no video decoding.
- Stations are your own list: `founder mode`, `9-5 escape`, `dark ambient for building at 3am`, whatever you like. Add, edit, reorder and delete them inside the app.
- Live streams show `LIVE` instead of a timer; regular videos show a progress bar with seeking.
- Four audio-reactive ASCII backgrounds (Bars, Flame, Rain, Dream) driven by the actual audio, split into eight frequency bands.
- Eleven color themes, including one that follows your terminal's own palette.
- Five logo styles.
- Remembers theme, logo, visual, volume and last station.
- Single binary, starts instantly.

## Requirements

- [mpv](https://mpv.io) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) on your `PATH`. Keep yt-dlp up to date, YouTube changes often.
- Linux or macOS. mpv is controlled over a Unix socket, so Windows is not supported.
- A truecolor terminal is recommended for the themes and visuals.
- Rust 1.88 or newer to build.

## Install

```sh
cargo install --git https://github.com/mikahatdichlieb/larpfm
```

Or build from a checkout:

```sh
git clone https://github.com/mikahatdichlieb/larpfm
cd larpfm
cargo build --release
./target/release/larpfm
```

## Usage

Run `larpfm`. The last station starts playing right away. Press `m` for the menu.

| Key | Action |
| --- | --- |
| `space` | Pause / resume |
| `up` / `down`, `k` / `j` | Previous / next station |
| `left` / `right`, `h` / `l` | Seek 10 seconds (not for live streams) |
| `+` / `-` | Volume |
| `e` | Edit stations |
| `s` | Settings |
| `m` | Toggle the menu |
| `q`, `ctrl+c` | Quit |

In settings: `up` / `down` picks the theme, `left` / `right` the logo, `v` cycles the visual.

In the station editor: `a` adds, `enter` edits, `d` deletes, `shift+up` / `shift+down` reorders, `tab` switches between name and link, `esc` goes back.

## Stations

Stations live in `~/.config/larpfm/stations.toml` (or `$XDG_CONFIG_HOME/larpfm/`). The file is created on first run and rewritten when you change stations in the app.

```toml
[[station]]
name = "founder mode"
url = "ytsearch1:deep focus coding music live"

[[station]]
name = "9-5 escape"
url = "ytsearch1:lofi hip hop radio live"
```

`url` is a YouTube link (`https://www.youtube.com/watch?v=...`), or `ytsearch1:your query`, which plays the top search result. The stations created on first run use searches, so a station may land on a normal video instead of a stream. Paste a link to pin a specific stream.

Your choices (theme, logo, visual, volume, last station) are stored next to it in `state.toml`.

## How it works

larpfm starts one mpv process in the background and talks to it over a private IPC socket. mpv resolves YouTube links through yt-dlp. For the visuals, an audio filter inside mpv copies the signal into eight band-limited branches (40 Hz to 14 kHz) and logs the level of each. The audio you hear is not touched. Each band is scaled against its own recent peak, so quiet ambient music moves as much as loud music.

Live streams are recognized from the resolved stream URL, since YouTube reports a rewind window as the duration. Other sources that report no duration are treated as live as well.

## Limitations

- The visuals can run slightly ahead of what you hear, because the analysis happens before the audio output buffer.
- Only YouTube live streams are detected reliably. A live stream on another site that reports a duration will show a timer.
- If larpfm is killed with `SIGKILL`, mpv keeps running. A normal quit, a closed terminal and `SIGTERM` all stop it.

## License

MIT, see [LICENSE](LICENSE).
