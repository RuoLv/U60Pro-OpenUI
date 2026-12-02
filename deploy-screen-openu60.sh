#!/bin/bash
# Build and install the OpenU60 Rust touchscreen on the OpenUI agent.
#
#   ./deploy-screen-openu60.sh                 # adb if present, else ssh
#   SSH_KEY=~/.ssh/id_ed25519 ./deploy-screen-openu60.sh
#   ./deploy-screen-openu60.sh --no-build      # use an existing binary
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
TARGET=aarch64-unknown-linux-musl
BIN="$ROOT/screen-openu60/target/$TARGET/release/openu60-screen"
DEST=/data/openu60/screen/openu60-screen

build=1
[ "${1:-}" = "--no-build" ] && build=0
if [ "$build" = 1 ]; then
    ( cd "$ROOT/screen-openu60" && cargo build --release --target "$TARGET" )
fi
[ -x "$BIN" ] || { echo "missing $BIN" >&2; exit 1; }

if command -v adb >/dev/null 2>&1 && adb devices 2>/dev/null | grep -qw device; then
    run() { adb shell "$@"; }
    push() { adb push "$1" "$2" >/dev/null; }
else
    GW=${GATEWAY:-192.168.0.1}
    KEY=${SSH_KEY:-$HOME/.ssh/id_ed25519}
    run() { ssh -p 2222 -o BatchMode=yes -o IdentitiesOnly=yes -i "$KEY" root@"$GW" "$@"; }
    push() { scp -q -P 2222 -o BatchMode=yes -o IdentitiesOnly=yes -i "$KEY" "$1" "root@$GW:$2"; }
fi

echo "== stop the old screens"
run 'killall openu60-screen 2>/dev/null; killall openui-screen 2>/dev/null; true'
run 'if [ -x /data/bin/openui-screen ]; then mv /data/bin/openui-screen /data/bin/openui-screen.disabled; fi; true'

echo "== install $DEST"
run 'mkdir -p /data/openu60/screen'
push "$BIN" "$DEST.new"
run "chmod 755 $DEST.new && mv $DEST.new $DEST"

echo "== start the watcher"
# The agent starts its own watcher within a minute; start one now so the UI appears at once.
run 'if command -v start-stop-daemon >/dev/null 2>&1; then start-stop-daemon -S -b -x /data/openu60/screen/openu60-screen -- watch; else ( /data/openu60/screen/openu60-screen watch & ) >/dev/null 2>&1; fi'
echo "done. The OpenUI C screen is disabled; the OpenU60 screen takes the panel."
echo "To go back: mv /data/bin/openui-screen.disabled /data/bin/openui-screen; killall openu60-screen"