# Swara Studio

**Live site:** https://studio.swarupbaral.in/

An accessible music studio that runs right in your browser. Write or paste **Western notes** (`C4 D4 E4`), **Indian Sargam** (`Sa Re Ga Ma`), **Devanagari swaras**, or **numbered notation**, and play them on real acoustic instrument recordings — including a **Yamaha C5 concert grand piano**.

> **License Notice:** Swara Studio is proprietary / source-available. You may view the source and submit Pull Requests, but copying, re-hosting, or redistributing this project is not permitted. See [LICENSE](./LICENSE).

## What You Can Do

- **Play real instruments** — Concert Grand Piano (Yamaha C5), Electric Piano, Acoustic Guitars, Concert & Pan Flute, Orchestral Strings, Indian Sitar, and Studio Drum Kit.
- **Paste any melody** — Paste Western, Sargam, Hindi, or numbered notes and Swara detects the format and turns it into playable music.
- **Use built-in music tools** — Pitch Tuner, 16-step Beat Maker, Lyrics Finder, MIDI Extractor, and WAV/MIDI export.
- **Work offline** — Save piano and sitar recordings in your browser storage from the Download Center.
- **Accessible by design** — Keyboard-friendly navigation, screen reader support, and Dark, Light, and High Contrast themes.

## Project Structure

- `frontend/` — SvelteKit web app (Svelte 5, built with Bun)
- `src/` — Rust backend API
- `deploy/` — Scripts for fetching audio recordings and deployment

## Getting Started Locally

### 1. Download the Yamaha C5 Grand Piano Recordings

```bash
python3 deploy/fetch-piano.py
```

This downloads the open-licensed Salamander Grand Piano V3 (Yamaha C5) recordings into `frontend/static/samples/splendid-grand/`.

### 2. Run Frontend Checks & Build

```bash
cd frontend
bun install
bun run check
bun run test
bun run build
```

### 3. Run Backend Tests & Build

```bash
cd ..
cargo test --features server
cargo build --release --features server
```

## Contributing

Pull Requests are welcome! Please read [CONTRIBUTING.md](./CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md) before opening a PR.

## Third-Party Audio Credits

- **Salamander Grand Piano V3 (Yamaha C5)** — Alexander Holm, **CC BY 3.0** ([Archive.org](https://archive.org/details/SalamanderGrandPianoV3))
- **Indian Sitar** — Dr. Narayan Bhagawan Raikar, **CC0** ([Discord-SFZ-GM-Bank](https://github.com/sfzinstruments/Discord-SFZ-GM-Bank))
- **Other sampled instruments** — MusyngKite soundfont patches via `smplr`

## License

Copyright © 2026 Swarup Baral. All Rights Reserved. See [LICENSE](./LICENSE) for full terms.
