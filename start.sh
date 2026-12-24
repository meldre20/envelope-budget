#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
umask 077

if [[ -f .env ]]; then
  set -a
  source ./.env
  set +a
fi

export DATABASE_URL="${DATABASE_URL:-sqlite://budget.db?mode=rwc}"

case "${1:-}" in
  backup|backups|restore) exec cargo run --locked --quiet -- "$@" ;;
esac

cargo build --locked
if [[ ! -s .env.owner-hash || ${1:-} == --reset-password ]]; then
  hash=$(cargo run --locked --quiet -- hash-password)
  printf '%s\n' "$hash" > .env.owner-hash
fi
export OWNER_HASH="$(cat .env.owner-hash)"
(
  cd frontend
  # Keep repeat launches offline. Reinstall after a dependency or runtime change.
  stamp=node_modules/.budget-dependencies
  fingerprint=$(node -e '
    const hash = require("node:crypto").createHash("sha256")
    for (const file of ["package.json", "package-lock.json"])
      hash.update(require("node:fs").readFileSync(file))
    console.log(hash.update([process.version, process.platform, process.arch].join(":")).digest("hex"))
  ')
  if [[ ! -x node_modules/.bin/vite || ! -x node_modules/.bin/tsc ||
        ! -f "$stamp" || $(cat "$stamp") != "$fingerprint" ]]; then
    npm ci --include=dev --no-audit --no-fund
    printf '%s\n' "$fingerprint" > "$stamp"
  fi
  npm run build
)
exec cargo run --locked --quiet
