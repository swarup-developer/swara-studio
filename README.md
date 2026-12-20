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

### Security and upgrade notes

- Run `cargo test --features server`, `cd frontend && bun run check && bun run test && bun run build`, and `python3 -m unittest discover -s deploy` (from the repository root) before deploying.
- Back up the SQLite database using a consistent SQLite backup before upgrading. The new schema stores hashes of session tokens; existing plaintext sessions are invalidated and users must sign in again. Legacy password hashes upgrade to Argon2id on successful sign-in. A rollback to a pre-Argon2id build will not be able to verify upgraded passwords.
- Google accounts are now keyed by Google subject ID. Existing password-based accounts are not automatically linked by matching email. Old, Google-only Gmail/Workspace accounts can migrate when their email is authoritative; other legacy accounts may require manual support.
- Use the service's loopback listener behind a trusted Caddy reverse proxy. Set `SWARA_TRUST_PROXY=1` only if the proxy controls the forwarded client address. Without this setting the limiter groups callers into a shared local bucket. Apply the updated systemd service configuration (including `UMask=0077`) separately if it was previously installed.
- GitHub production deployment requires both `DEPLOY_SSH_KEY` and `DEPLOY_SSH_KNOWN_HOSTS` (a verified known_hosts entry for the server; obtain it from a trusted administrator, not an unauthenticated network scan).
- Keep SQLite files, environment files, and owner setup credentials private. New setup links carry tokens in the URL fragment and the client submits them using a POST request.

### Configure Google Sign-In

1. In Google Cloud Console, create an OAuth 2.0 **Web application** client for Swara Studio.
2. Add `https://studio.swarupbaral.in` under Authorized JavaScript origins. For local development, add the exact local origin separately.
3. On the production host, set `GOOGLE_CLIENT_ID=YOUR_WEB_CLIENT_ID.apps.googleusercontent.com` in `~/swara-studio/data/admin.env`. This integration uses the public client ID, not a client secret.
4. Restart the service with `sudo systemctl restart swara-studio`.
5. Check `curl -fsS https://studio.swarupbaral.in/api/auth/providers`; it should report `"google":true` and the configured public client ID.

The same official Google button supports both sign-in and registration. If the provider is not configured, the page shows an explicitly disabled Google button, a status explanation, and a retry action instead of silently omitting it.
