#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
# Project-specific launcher, independent of the current working directory.
mkdir -p "$HOME/.local/bin"
printf '#!/usr/bin/env bash\nexec bash %q "$@"\n' "$root/deploy/server-build.sh" > "$HOME/.local/bin/server-build"
chmod 755 "$HOME/.local/bin/server-build"
marker='# Swara Studio server-build command'
if ! grep -Fq "$marker" "$HOME/.bashrc" 2>/dev/null; then
  printf '\n%s\nexport PATH="$HOME/.local/bin:$PATH"\n' "$marker" >> "$HOME/.bashrc"
fi
echo 'Installed. Run: source ~/.bashrc && server-build'
