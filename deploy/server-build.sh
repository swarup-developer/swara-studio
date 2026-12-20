#!/usr/bin/env bash
# Build on the production host, then publish only when both builds succeed.
set -Eeuo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
host="titanium@server.swarupbaral.in"
key="$HOME/.ssh/id_ed25519"
[[ -r "$key" ]] || { echo "SSH key not found: $key" >&2; exit 1; }
ssh_cmd=(ssh -F /dev/null -i "$key" -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=15)
command -v rsync >/dev/null || { echo "Install rsync locally first." >&2; exit 1; }
echo "Checking SSH connection..."
"${ssh_cmd[@]}" "$host" 'command -v rsync; test -d "$HOME/swara-studio"; mkdir -p "$HOME/.swara-build"'
echo "Uploading source (database, secrets and existing recordings untouched)..."
rsync -az --delete -e "ssh -F /dev/null -i '$key' -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=yes" \
  --exclude=.git --exclude=.agents --exclude=.codex --exclude=.aws --exclude=data \
  --exclude=target --exclude=node_modules --exclude=.svelte-kit --exclude=build --exclude=frontend/static/samples \
  --exclude=.env --exclude='*.env' --exclude='*.db*' \
  "$root/" "$host:.swara-build/"
"${ssh_cmd[@]}" "$host" 'bash -s' <<'REMOTE'
set -Eeuo pipefail
export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"
stage="$HOME/.swara-build"
live="$HOME/swara-studio"
exec 9>"$HOME/.swara-deploy.lock"
flock -n 9 || { echo "Another deployment is running." >&2; exit 1; }
command -v cargo >/dev/null
command -v bun >/dev/null
command -v curl >/dev/null
sudo -n true || { echo "Non-interactive sudo is required to restart the service." >&2; exit 1; }
# Retain any existing local banks, and fetch the optional licensed sitar bank if absent.
mkdir -p "$stage/frontend/static/samples"
if [[ -d "$live/frontend/static/samples" ]]; then
  rsync -a "$live/frontend/static/samples/" "$stage/frontend/static/samples/"
fi
python3 "$stage/deploy/fetch-piano.py"
if [[ ! -s "$stage/frontend/static/samples/sitar/manifest.json" ]]; then
  echo "Fetching recorded sitar library..."
  bash "$stage/deploy/fetch-recordings.sh" || echo "Sitar library could not be fetched; existing instruments remain available." >&2
fi
cd "$stage/frontend"
bun install
bun run check
bun run test
BASE_PATH="" bun run build
cd "$stage"
cargo test --features server
cargo build --release --features server -j 1
test -s "$stage/frontend/build/index.html"
test -x "$stage/target/release/swara-server"
backup="$HOME/.swara-rollback-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$backup" "$live/target/release" "$live/frontend"
echo "Publishing verified build..."
sudo -n systemctl stop swara-studio
rollback() {
  echo "Release failed; restoring previous files." >&2
  if [[ -e "$backup/swara-server" ]]; then cp -a "$backup/swara-server" "$live/target/release/swara-server"; fi
  if [[ -d "$backup/build" ]]; then rm -rf "$live/frontend/build"; mv "$backup/build" "$live/frontend/build"; fi
  sudo -n systemctl restart swara-studio || true
}
trap 'rollback' ERR
if [[ -e "$live/target/release/swara-server" ]]; then cp -a "$live/target/release/swara-server" "$backup/"; fi
if [[ -d "$live/frontend/build" ]]; then mv "$live/frontend/build" "$backup/build"; fi
cp -a "$stage/target/release/swara-server" "$live/target/release/swara-server.new"
mv -f "$live/target/release/swara-server.new" "$live/target/release/swara-server"
cp -a "$stage/frontend/build" "$live/frontend/build"
sudo -n systemctl start swara-studio
for attempt in {1..20}; do
  if curl --fail --silent --max-time 3 http://127.0.0.1:8095/api/health; then break; fi
  if [[ "$attempt" == 20 ]]; then false; fi
  sleep 1
done
curl --fail --silent --max-time 15 https://studio.swarupbaral.in/api/health
trap - ERR
# Preserve source for the next deployment and operator inspection, not runtime data.
rsync -a --exclude=target --exclude=build --exclude=node_modules --exclude=.svelte-kit --exclude=data "$stage/" "$live/"
echo
echo "Deployment complete: https://studio.swarupbaral.in/"
REMOTE
