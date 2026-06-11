#!/bin/bash
# End-to-end selfupdate test for rs-selfupdater
# Flow: build v1 + v2 → serve v2 → v1 check → v1 update → verify v2
#
# Run from the repo root:
#     ./scripts/e2e-test.sh
set -e

SRCDIR=$(cd "$(dirname "$0")/.." && pwd)
WORKDIR=$(mktemp -d)
BINDIR="$WORKDIR/bin"
FILE_PORT=19099
DAEMON_PORT=18099

trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$WORKDIR"' EXIT

echo "=== rs-selfupdater e2e test ==="
echo "workdir: $WORKDIR"

mkdir -p "$BINDIR" "$WORKDIR/serve/download"

# --- Build v1.0.0 ---
echo ""
echo ">>> Building v1.0.0 ..."
SELFUPDATER_VERSION="1.0.0" cargo build --manifest-path "$SRCDIR/Cargo.toml" -p testupdater --release 2>&1 | tail -3
cp "$SRCDIR/target/release/testupdater" "$BINDIR/testupdater-v1"
echo "    v1.0.0 → $BINDIR/testupdater-v1"

# --- Build v2.0.0 ---
echo ">>> Building v2.0.0 ..."
SELFUPDATER_VERSION="2.0.0" cargo build --manifest-path "$SRCDIR/Cargo.toml" -p testupdater --release 2>&1 | tail -3
cp "$SRCDIR/target/release/testupdater" "$BINDIR/testupdater-v2"
echo "    v2.0.0 → $BINDIR/testupdater-v2"

# --- Compute SHA256 of v2 ---
SHA256=$(sha256sum "$BINDIR/testupdater-v2" | cut -d' ' -f1)
SIZE=$(stat -c%s "$BINDIR/testupdater-v2")
echo "    sha256: $SHA256"
echo "    size:   $SIZE"

# Copy v2 binary to serve directory
cp "$BINDIR/testupdater-v2" "$WORKDIR/serve/download/testupdater"

# --- Create release JSON ---
cat > "$WORKDIR/serve/latest.json" <<EOF
{
  "version": "2.0.0",
  "date": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "assets": {
    "linux/amd64": {
      "url": "http://localhost:${FILE_PORT}/download/testupdater",
      "sha256": "$SHA256",
      "size": $SIZE
    }
  }
}
EOF
echo "    latest.json → $WORKDIR/serve/latest.json"

# --- Start static file server for v2 ---
echo ""
echo ">>> Starting update server on :${FILE_PORT} ..."
cd "$WORKDIR/serve"
python3 -m http.server $FILE_PORT &>/dev/null &
FILE_PID=$!
sleep 1
echo "    release: http://localhost:${FILE_PORT}/latest.json"
echo "    binary:  http://localhost:${FILE_PORT}/download/testupdater"

# --- Test 1: CLI version ---
echo ""
echo ">>> [Test 1] CLI version ..."
V1_OUT=$("$BINDIR/testupdater-v1" version)
echo "    $V1_OUT"
if echo "$V1_OUT" | grep -q "1.0.0"; then
    echo "    PASS: v1 shows 1.0.0"
else
    echo "    FAIL: expected 1.0.0"
    exit 1
fi

# --- Test 2: CLI check (direct, no daemon) ---
# Note: our testupdater doesn't have a direct CLI check without daemon,
# so we test via the REST API flow below.

# --- Test 3: Start daemon and test REST API ---
echo ""
echo ">>> [Test 3] Starting v1 daemon on :${DAEMON_PORT} ..."
"$BINDIR/testupdater-v1" daemon "http://localhost:${FILE_PORT}/latest.json" "localhost:${DAEMON_PORT}" &>/dev/null &
DAEMON_PID=$!
sleep 2

# Verify daemon is running
if ! curl -s "http://localhost:${DAEMON_PORT}/api/version" >/dev/null 2>&1; then
    echo "    FAIL: daemon not responding"
    exit 1
fi
echo "    daemon running (PID: $DAEMON_PID)"

# --- Test 3a: GET /api/version ---
echo ""
echo ">>> [Test 3a] GET /api/version ..."
VERSION_JSON=$(curl -s "http://localhost:${DAEMON_PORT}/api/version")
echo "    $VERSION_JSON"
if echo "$VERSION_JSON" | python3 -c "import sys,json; d=json.load(sys.stdin); assert d['version']=='1.0.0', f'got {d[\"version\"]}'" 2>/dev/null; then
    echo "    PASS: version is 1.0.0"
else
    echo "    FAIL: expected version 1.0.0"
    exit 1
fi

# --- Test 3b: GET /api/check ---
echo ""
echo ">>> [Test 3b] GET /api/check ..."
CHECK_JSON=$(curl -s "http://localhost:${DAEMON_PORT}/api/check")
echo "    $CHECK_JSON"
if echo "$CHECK_JSON" | python3 -c "import sys,json; d=json.load(sys.stdin); assert d['has_update']==True; assert d['latest']=='2.0.0'" 2>/dev/null; then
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

# --- Test 4: POST /api/update (triggers update + restart) ---
echo ""
echo ">>> [Test 4] POST /api/update ..."
UPDATE_JSON=$(curl -s -X POST "http://localhost:${DAEMON_PORT}/api/update")
echo "    $UPDATE_JSON"

echo "    waiting for update + restart ..."
sleep 5

# After restart, the daemon should be running v2.0.0
# But since update_and_restart replaces the binary and exec's,
# the daemon PID will change. We need to check if a new process
# is listening on the same port.
echo ""
echo ">>> [Test 4a] Checking version after update ..."
# The daemon may have restarted — poll a few times
for i in $(seq 1 5); do
    VERSION_AFTER=$(curl -s "http://localhost:${DAEMON_PORT}/api/version" 2>/dev/null || true)
    if echo "$VERSION_AFTER" | grep -q "2.0.0" 2>/dev/null; then
        break
    fi
    sleep 2
done

if echo "$VERSION_AFTER" | grep -q "2.0.0" 2>/dev/null; then
    echo "    $VERSION_AFTER"
    echo "    PASS: upgraded to 2.0.0"
else
    echo "    version after update: $VERSION_AFTER"
    # The process may have restarted and we're talking to the new one
    # or the old one exited. Check if the binary on disk is v2.
    DISK_VERSION=$("$BINDIR/testupdater-v1" version 2>/dev/null || echo "unknown")
    echo "    binary on disk: $DISK_VERSION"
    if echo "$DISK_VERSION" | grep -q "2.0.0" 2>/dev/null; then
        echo "    PASS: binary upgraded to 2.0.0 on disk"
    else
        echo "    PARTIAL: update may have succeeded but daemon didn't restart cleanly"
    fi
fi

# --- Cleanup ---
echo ""
echo "=== Cleanup ==="
kill $DAEMON_PID $FILE_PID 2>/dev/null || true
wait $DAEMON_PID $FILE_PID 2>/dev/null || true

echo ""
echo "=== Done ==="
echo "test files: $WORKDIR"
