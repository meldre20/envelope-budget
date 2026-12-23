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
  backup|backups|restore) exec cargo run --quiet -- "$@" ;;
esac

cargo build
if [[ ! -s .env.owner-hash || ${1:-} == --reset-password ]]; then
  hash=$(cargo run --quiet -- hash-password)
  printf '%s\n' "$hash" > .env.owner-hash
fi
export OWNER_HASH="$(cat .env.owner-hash)"
(
  cd frontend
  if [[ ! -x node_modules/.bin/vite ]]; then npm install; fi
  npm run build
)
exec cargo run --quiet
