#!/bin/bash
# Publish a router update for this fork's OTA channel.
#
#   BUILD=3 VERSION=0.3.1 scripts/u60/release.sh
#   BUILD=3 VERSION=0.3.1 PUBLISH=1 scripts/u60/release.sh
#
# Output: dist-release/router/ with the files, manifest.json and manifest.json.sig.
# PUBLISH=1 uploads them to GitHub release "router-update" of GH_REPO (default:
# this fork), which is the URL zte-agent checks.
#
# The agent must be built with OPENU60_CHANNEL=public and OPENU60_BUILD=$BUILD;
# a developer build (channel unset = "dev") never updates itself. The manifest is
# signed with $SIGNING_KEY (default ~/u60/update-signing-key.pem); its public half
# is embedded in zte-agent/src/update.rs.
set -eu
HERE="$(cd "$(dirname "$(realpath "$0")")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
: "${BUILD:?BUILD (a number larger than the last release)}" "${VERSION:?VERSION}"
GH_REPO="${GH_REPO:-RuoLv/openu60}"
SIGNING_KEY="${SIGNING_KEY:-$HOME/u60/update-signing-key.pem}"
NOTES="${NOTES:-}"        # optional path to a JSON file {"zh-Hans": "...", "en-US": "..."}
[ -s "$SIGNING_KEY" ] || { echo "signing key not found: $SIGNING_KEY" >&2; exit 1; }

BUILD_DIR="$REPO/target-release-public"
OUT="$REPO/dist-release/router"
rm -rf "$OUT"; mkdir -p "$OUT"
cd "$REPO"

echo "== web panel"
( cd web-admin && pnpm install --frozen-lockfile >/dev/null && pnpm build 2>&1 | grep -E "error|built in" )

echo "== agent (channel public, build $BUILD)"
export OPENU60_CHANNEL=public OPENU60_BUILD="$BUILD" OPENU60_VERSION="$VERSION"
CARGO_TARGET_DIR="$BUILD_DIR" cargo zigbuild --release --target aarch64-unknown-linux-musl -p zte-agent 2>&1 | grep -E "^error|Finished"
echo "== touchscreen"
CARGO_TARGET_DIR="$BUILD_DIR" cargo zigbuild --release --target aarch64-unknown-linux-musl -p openu60-screen --bin openu60-screen 2>&1 | grep -E "^error|Finished"

BIN="$BUILD_DIR/aarch64-unknown-linux-musl/release"
cp "$BIN/zte-agent" "$OUT/zte-agent-public-b$BUILD"
cp "$BIN/openu60-screen" "$OUT/openu60-screen-b$BUILD"
for f in zte-agent-run.sh wifi_uplink.sh wifi_uplink_dhcp.sh; do
    cp "scripts/u60/device/$f" "$OUT/${f%.sh}-b$BUILD.sh"
done

echo "== manifest"
UPDATE_BASE="${UPDATE_BASE:-https://github.com/$GH_REPO/releases/download/router-update}" \
python3 - "$OUT" "$BUILD" "$VERSION" "${NOTES:-}" <<'EOF'
import hashlib, json, os, sys, datetime
r, build, version, notes = sys.argv[1:5]
base = os.environ["UPDATE_BASE"]
def entry(name, file):
    p = os.path.join(r, file)
    return {"name": name, "url": f"{base}/{file}", "sha256": hashlib.sha256(open(p, "rb").read()).hexdigest(), "size": os.path.getsize(p)}
shared = [entry("openu60-screen", f"openu60-screen-b{build}")] + [
    entry(f, f"{f[:-3]}-b{build}.sh") for f in ("zte-agent-run.sh", "wifi_uplink.sh", "wifi_uplink_dhcp.sh")]
m = {"build": int(build), "version": version, "date": datetime.date.today().isoformat(),
     "notes": json.load(open(notes)) if notes else {},
     "channels": {"public": [entry("zte-agent", f"zte-agent-public-b{build}")] + shared}}
open(os.path.join(r, "manifest.json"), "w").write(json.dumps(m, ensure_ascii=False, indent=1))
EOF
openssl pkeyutl -sign -inkey "$SIGNING_KEY" -rawin -in "$OUT/manifest.json" -out "$OUT/manifest.sig.bin"
base64 < "$OUT/manifest.sig.bin" | tr -d '\n' > "$OUT/manifest.json.sig"
rm -f "$OUT/manifest.sig.bin"

echo "== verify"
openssl pkey -in "$SIGNING_KEY" -pubout -out "$OUT/.pub.pem"
openssl pkeyutl -verify -pubin -inkey "$OUT/.pub.pem" -rawin \
    -in "$OUT/manifest.json" -sigfile <(base64 -d < "$OUT/manifest.json.sig") >/dev/null \
    || { echo "signature check failed"; exit 1; }
rm -f "$OUT/.pub.pem"

ls -l "$OUT"
[ "${PUBLISH:-0}" = 1 ] || { echo "OK (local only; PUBLISH=1 uploads)"; exit 0; }

echo "== publish router-update"
gh release view router-update -R "$GH_REPO" >/dev/null 2>&1 || \
    gh release create router-update -R "$GH_REPO" --latest=false \
      --title "Router updates" --notes "Files for OpenU60 online updates." >/dev/null
gh release upload router-update -R "$GH_REPO" --clobber "$OUT"/*
for a in $(gh release view router-update -R "$GH_REPO" --json assets -q '.assets[].name'); do
    [ -f "$OUT/$a" ] || gh release delete-asset router-update "$a" -R "$GH_REPO" -y >/dev/null
done
echo "OK. Published build $BUILD."