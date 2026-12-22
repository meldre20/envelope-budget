#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
umask 077

# Stay on the selected Docker context so we keep using the same data volume.
if ! docker info >/dev/null 2>&1; then
  context=$(docker context show)
  if [[ "$context" == desktop-linux && -z ${DOCKER_HOST:-} ]]; then
    echo "Waiting for Docker Desktop to start…"
    docker desktop start --timeout 90 || true
  fi
  if ! docker info >/dev/null; then
    echo "Docker is unavailable on context '$context'. Check 'docker info' before retrying." >&2
    if [[ "$context" == desktop-linux ]]; then
      echo "Open Docker Desktop or run 'systemctl --user start docker-desktop'." >&2
      echo "For startup errors, run 'journalctl --user -u docker-desktop -n 40 --no-pager'." >&2
    fi
    exit 1
  fi
fi

# Keep the database password stable across restarts of the Compose volume.
if [[ ! -s .env.db-password ]]; then
  openssl rand -hex 32 > .env.db-password
fi
export POSTGRES_PASSWORD="$(cat .env.db-password)"
export DATABASE_URL="postgres://envelope:$POSTGRES_PASSWORD@127.0.0.1:5432/envelope"

cargo build
if [[ ! -s .env.owner-hash || ${1:-} == --reset-password ]]; then
  hash=$(cargo run --quiet -- hash-password)
  printf '%s\n' "$hash" > .env.owner-hash
fi
export OWNER_HASH="$(cat .env.owner-hash)"
docker compose up -d --wait db
(
  cd frontend
  if [[ ! -x node_modules/.bin/vite ]]; then npm install; fi
  npm run build
)
exec cargo run --quiet
