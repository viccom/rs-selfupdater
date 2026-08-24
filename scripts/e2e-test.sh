#!/bin/bash
# End-to-end selfupdate test for rs-selfupdater
# Flow: build v1 + v2 → v2 serves itself as the 2.0.0 release → v1 daemon
#       checks, updates, and restarts → verify the daemon is now 2.0.0.
#
# Runs on Linux/macOS and Windows (Git Bash). No Python needed — the mock
# release server is `testupdater serve` itself, which also exercises the
# manifest generation path (platform key, sha256, size).
#
# Run from the repo root:
#     ./scripts/e2e-test.sh
set -euo pipefail

SRCDIR=$(cd "$(dirname "$0")/.." && pwd)
WORKDIR=$(mktemp -d)
BINDIR="$WORKDIR/bin"
FILE_PORT=19099
DAEMON_PORT=18099

EXE_SUFFIX=""
if [[ "${OSTYPE:-}" == msys* || "${OSTYPE:-}" == cygwin* || "${OS:-}" == "Windows_NT" ]]; then
    EXE_SUFFIX=".exe"
fi

V1="$BINDIR/testupdater-v1${EXE_SUFFIX}"
V2="$BINDIR/testupdater-v2${EXE_SUFFIX}"
DAEMON_PID=""
FILE_PID=""

cleanup() {
    # On Windows the restarted daemon is a fresh detached process (no longer
    # our child), so kill by image name; kill by PID everywhere as well.
    if [[ -n "$EXE_SUFFIX" ]]; then
        taskkill //F //IM "testupdater-v1${EXE_SUFFIX}" 2>/dev/null || true
        taskkill //F //IM "testupdater-v2${EXE_SUFFIX}" 2>/dev/null || true
    fi
    [[ -n "$DAEMON_PID" ]] && kill "$DAEMON_PID" 2>/dev/null || true
    [[ -n "$FILE_PID" ]] && kill "$FILE_PID" 2>/dev/null || true
    rm -rf "$WORKDIR"
}
trap cleanup EXIT

echo "=== rs-selfupdater e2e test ==="
echo "workdir: $WORKDIR ($(uname -s))"

mkdir -p "$BINDIR"

# --- Build v1.0.0 ---
echo ""
echo ">>> Building v1.0.0 ..."
SELFUPDATER_VERSION="1.0.0" cargo build --manifest-path "$SRCDIR/Cargo.toml" -p testupdater --release 2>&1 | tail -1
cp "$SRCDIR/target/release/testupdater${EXE_SUFFIX}" "$V1"
echo "    v1.0.0 → $V1"

# --- Build v2.0.0 ---
echo ""
echo ">>> Building v2.0.0 ..."
SELFUPDATER_VERSION="2.0.0" cargo build --manifest-path "$SRCDIR/Cargo.toml" -p testupdater --release 2>&1 | tail -1
cp "$SRCDIR/target/release/testupdater${EXE_SUFFIX}" "$V2"
echo "    v2.0.0 → $V2"

# --- Test 1: CLI version ---
echo ""
echo ">>> [Test 1] CLI version ..."
V1_OUT=$("$V1" version)
echo "    $V1_OUT"
if echo "$V1_OUT" | grep -q "1.0.0"; then
    echo "    PASS: v1 shows 1.0.0"
else
    echo "    FAIL: expected 1.0.0"
    exit 1
fi

# --- Start mock release server: v2 serves itself as 2.0.0 ---
echo ""
echo ">>> Starting update server (v2 serving itself) on :${FILE_PORT} ..."
"$V2" serve ":${FILE_PORT}" >"$WORKDIR/serve.log" 2>&1 &
FILE_PID=$!
sleep 1
if ! curl -sf "http://localhost:${FILE_PORT}/latest.json" >/dev/null 2>&1; then
    echo "    FAIL: serve not responding"
    cat "$WORKDIR/serve.log"
    exit 1
fi
echo "    release: http://localhost:${FILE_PORT}/latest.json"

# --- Test 2: manifest is fetchable and parses ---
echo ""
echo ">>> [Test 2] GET latest.json ..."
LATEST=$(curl -sf "http://localhost:${FILE_PORT}/latest.json")
echo "$LATEST" | grep -q '"version": *"2.0.0"' \
    && echo "    PASS: manifest advertises 2.0.0" \
    || { echo "    FAIL: manifest missing version 2.0.0: $LATEST"; exit 1; }
echo "$LATEST" | grep -q '"sha256": *"' \
    && echo "    PASS: manifest carries sha256" \
    || { echo "    FAIL: manifest missing sha256: $LATEST"; exit 1; }

# --- Test 3: start v1 daemon with REST API ---
echo ""
echo ">>> [Test 3] Starting v1 daemon on :${DAEMON_PORT} ..."
"$V1" daemon "http://localhost:${FILE_PORT}/latest.json" "localhost:${DAEMON_PORT}" >"$WORKDIR/daemon.log" 2>&1 &
DAEMON_PID=$!
sleep 2

if ! curl -sf "http://localhost:${DAEMON_PORT}/api/version" >/dev/null 2>&1; then
    echo "    FAIL: daemon not responding"
    cat "$WORKDIR/daemon.log"
    exit 1
fi
echo "    daemon running (PID: $DAEMON_PID)"

# --- Test 3a: GET /api/version ---
echo ""
echo ">>> [Test 3a] GET /api/version ..."
VERSION_JSON=$(curl -s "http://localhost:${DAEMON_PORT}/api/version")
echo "    $VERSION_JSON"
if echo "$VERSION_JSON" | grep -q '"version": *"1.0.0"'; then
    echo "    PASS: version is 1.0.0"
else
    echo "    FAIL: expected version 1.0.0"
    exit 1
fi

# --- Test 3b: GET /api/check (must find the 2.0.0 asset for THIS platform) ---
echo ""
echo ">>> [Test 3b] GET /api/check ..."
CHECK_JSON=$(curl -s "http://localhost:${DAEMON_PORT}/api/check")
echo "    $CHECK_JSON"
if echo "$CHECK_JSON" | grep -q '"has_update": *true' \
    && echo "$CHECK_JSON" | grep -q '"latest": *"2.0.0"'; then
    echo "    PASS: detected update to 2.0.0"
else
    echo "    FAIL: expected has_update=true, latest=2.0.0"
    exit 1
fi

# --- Test 3c: GET /api/progress ---
echo ""
echo ">>> [Test 3c] GET /api/progress ..."
PROGRESS_JSON=$(curl -s "http://localhost:${DAEMON_PORT}/api/progress")
echo "    $PROGRESS_JSON"
echo "    PASS: progress endpoint works"

# --- Test 4: POST /api/update (download + swap + release port + restart) ---
echo ""
echo ">>> [Test 4] POST /api/update ..."
UPDATE_JSON=$(curl -s -X POST "http://localhost:${DAEMON_PORT}/api/update")
echo "    $UPDATE_JSON"
echo "$UPDATE_JSON" | grep -q '"accepted": *true' \
    || { echo "    FAIL: update not accepted"; exit 1; }

echo "    waiting for update + restart ..."
sleep 5

# After restart, the daemon on the same port should report 2.0.0.
echo ""
echo ">>> [Test 4a] Checking version after update ..."
VERSION_AFTER=""
for _ in 1 2 3 4 5; do
    VERSION_AFTER=$(curl -s "http://localhost:${DAEMON_PORT}/api/version" 2>/dev/null || true)
    if echo "$VERSION_AFTER" | grep -q '"version": *"2.0.0"'; then
        break
    fi
    sleep 2
done

if echo "$VERSION_AFTER" | grep -q '"version": *"2.0.0"'; then
    echo "    $VERSION_AFTER"
    echo "    PASS: daemon upgraded to 2.0.0 (new process serving the same port)"
else
    echo "    version after update: $VERSION_AFTER"
    echo "    daemon log tail:"
    tail -5 "$WORKDIR/daemon.log" || true
    # Fall back to checking the binary on disk before declaring failure.
    DISK_VERSION=$("$V1" version 2>/dev/null || echo "unknown")
    echo "    binary on disk: $DISK_VERSION"
    if echo "$DISK_VERSION" | grep -q "2.0.0"; then
        echo "    PARTIAL: binary upgraded but daemon didn't restart cleanly"
        exit 1
    fi
    echo "    FAIL: update did not complete"
    exit 1
fi

# --- Cleanup ---
echo ""
echo "=== Done ==="
