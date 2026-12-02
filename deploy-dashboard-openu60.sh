#!/bin/bash
# Build the OpenU60 web panel (single-file SPA) and deploy it to /data/www.
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
APP="$ROOT_DIR/web-admin-openu60"
command -v pnpm >/dev/null 2>&1 || { echo "pnpm is required" >&2; exit 1; }
( cd "$APP" && pnpm install --frozen-lockfile && pnpm build )
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
tar czf "$WORK/dashboard-dist.tar.gz" -C "$APP/dist" .
python3 "$ROOT_DIR/scripts/deploy-components.py" --dashboard "$WORK/dashboard-dist.tar.gz" "$@"
