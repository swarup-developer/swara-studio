# Swara Studio

Live site: **https://studio.swarupbaral.in/**

An accessible, installable (PWA) multi-instrument note player & music studio. Write or paste **Western** (`C4 D4 E4 F#4 Bb`) or **Indian Sargam** (`Sa Re Ga Ma Pa Dha Ni`) notes, chords (`[C4 E4 G4]:2`), holds (`:2`), rests (`-`), inline comments (`// ...`), or import **MIDI (`.mid`)** and **MusicXML (`.xml` / `.musicxml`)** files to play them on real acoustic instrument recordings.

> **License Notice:** Swara Studio is **proprietary / source-available**. Viewing and submitting Pull Requests are permitted; copying, re-hosting, or redistributing this project is **not permitted**. See [LICENSE](./LICENSE).

## Features
- **Home (`/`)** — Greeting, **Instant Process & Play**, **Tip of the Day**, and **Recent Announcement**
- **Live Studio (`/studio/`)** — Tabbed studio with 9 instruments, Room Acoustics, Auto Bass, Stereo Panning, Sustain, Humanize, Metronome, MIDI/WAV export
- **Download Center (`/downloads/`)** — Download open-source piano & sitar recordings directly into browser storage with live progress bars
- **Settings (`/settings/`)** — Manage browser storage usage, remove individual packs, clear audio/app cache, theme/text size, and account session
- **Account & Auth (`/login/`)** — Sign in, create account, logout, and Google Sign-In support (`GOOGLE_CLIENT_ID` on server)
- **Blog (`/blog/`) & Help Center (`/help/`)** — Announcements (with RSS at `/api/blog/feed.xml`) and searchable guides
- **Admin Console (`/admin/`)** — Distraction-free management panel (Overview, Blog, Help Articles, Inbox, Users, Site Settings)

## Architecture
- **Frontend:** Svelte 5 + SvelteKit (`@sveltejs/adapter-static`), built with Bun (`BASE_PATH=""`)
- **Backend:** Rust (`axum` + `tokio` + bundled SQLite `rusqlite` + `tower-http`)
- **Offline Audio:** Browser Cache Storage (`swara-samples-v1`) + Service Worker (`sw.js`)

## Local Verification
```bash
# Frontend
cd frontend && bun install && bun run check && BASE_PATH="" bun run build

# Backend
cd .. && cargo test --features server
cargo build --release --features server -j 1
```

## Contributing & Releases
- Pull Requests are welcome! Please read [CONTRIBUTING.md](./CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md).
- Every Pull Request runs automated CI checks.
- Merging into `main` automatically creates a **GitHub Release** and deploys to `https://studio.swarupbaral.in/`.
- *(For maintainers: configure the `DEPLOY_SSH_KEY` repository secret to enable automated production deployment.)*

## Third-Party Audio Attribution
- **Salamander Grand Piano V3 (Yamaha C5)** — Alexander Holm, **CC BY 3.0** (`https://archive.org/details/SalamanderGrandPianoV3`)
- **Indian Sitar** — Dr. Narayan Bhagawan Raikar, **CC0** (`https://github.com/sfzinstruments/Discord-SFZ-GM-Bank`)
- Other instruments use MusyngKite soundfont patches via `smplr`.

## License
Copyright © 2026 Swarup Baral. All Rights Reserved. See [LICENSE](./LICENSE) for full terms.
