#!/usr/bin/env bash
# Download only licensed source banks. No arbitrary song recordings are scraped.
set -Eeuo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
dest="$root/frontend/static/samples"
mkdir -p "$dest"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
command -v ffmpeg >/dev/null || { echo "Install ffmpeg to import recording banks." >&2; exit 1; }
command -v python3 >/dev/null
command -v git >/dev/null
if [[ ! -s "$dest/sitar/manifest.json" ]]; then
  git clone --depth=1 --filter=blob:none --no-checkout https://github.com/sfzinstruments/Discord-SFZ-GM-Bank.git "$tmp/sitar"
  cd "$tmp/sitar"
  # Select the directory containing the normal sitar SFZ (not sliding articulations).
  sfz="$(git ls-tree -r --name-only HEAD | grep -Ei 'sitar[^/]*\.sfz$' | grep -Eiv 'slid|slide' | head -n1 || true)"
  [[ -n "$sfz" ]] || { echo "Sitar mapping not found." >&2; exit 1; }
  git sparse-checkout init --cone
  git sparse-checkout set "$(dirname "$sfz")"
  git checkout
  python3 "$root/deploy/import-recordings.py" sitar "$tmp/sitar/$sfz" "$dest/sitar" "$tmp/sitar"
fi
