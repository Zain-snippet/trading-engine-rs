#!/usr/bin/env bash
#
# End-to-end smoke test for the trading engine HTTP/WebSocket API.
#
# It builds the CLI, starts `serve` on a scratch port backed by a temporary
# config, and asserts that the public JSON endpoints respond with the
# documented `schema_version: 1` snapshot shape. When `E2E_WITH_FRONTEND=1`
# (and npm is available) it also starts the Vite dev server and checks the
# proxied `/api` route that the frontend relies on.
#
# Usage:
#   bash scripts/e2e_smoke.sh
#   E2E_WITH_FRONTEND=1 bash scripts/e2e_smoke.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# The Vite dev proxy targets 8080, so the smoke server must match it for the
# optional frontend-proxy check.
PORT="${E2E_SERVER_PORT:-8080}"
FRONTEND_PORT="${E2E_FRONTEND_PORT:-15173}"
WORKDIR="$(mktemp -d 2>/dev/null || mktemp -d -t e2e)"
SERVER_PID=""
FRONTEND_PID=""

cleanup() {
  terminate "$FRONTEND_PID"
  terminate "$SERVER_PID"
  kill_port "$FRONTEND_PORT"
  kill_port "$PORT"
  rm -rf "$WORKDIR"
}
trap cleanup EXIT

# Last-resort cleanup for Windows/Git Bash, where `$!` yields a Cygwin PID that
# `taskkill` cannot address. Looks up the process listening on a port via the
# Windows netstat and terminates it. A no-op where netstat/taskkill are absent.
kill_port() {
  local port="$1"
  if command -v netstat >/dev/null 2>&1 && command -v taskkill >/dev/null 2>&1; then
    local pid
    for pid in $(netstat -ano 2>/dev/null | grep -E "LISTENING|LISTEN" | grep ":$port " | awk '{print $NF}' | sort -u); do
      taskkill //F //PID "$pid" >/dev/null 2>&1 || true
    done
  fi
}

# Terminates a process and its descendants. `npm run dev` spawns a child
# node/Vite process, so killing only the immediate PID would leave it running.
# Linux uses `pgrep`/`kill`; Git Bash on Windows has neither, so it falls back
# to `taskkill /T` (the doubled slashes stop MSYS path conversion).
terminate() {
  local pid="$1"
  [[ -z "$pid" ]] && return 0
  if command -v taskkill >/dev/null 2>&1; then
    taskkill //F //T //PID "$pid" >/dev/null 2>&1 || true
  fi
  if command -v pgrep >/dev/null 2>&1; then
    local child
    for child in $(pgrep -P "$pid" 2>/dev/null); do
      terminate "$child"
    done
  fi
  kill "$pid" 2>/dev/null || true
}

fail() {
  echo "FAIL: $1" >&2
  exit 1
}

echo "==> Building CLI"
cargo build -p trading-engine-cli

BIN="$ROOT/target/debug/trading-engine"
if [[ -f "$BIN.exe" ]]; then BIN="$BIN.exe"; fi

# Use the checked-in example config so the smoke test never depends on a
# machine-local (git-ignored) config.toml. Its relative state/log directories
# resolve under the repository root and stay git-ignored.
CONFIG="${E2E_CONFIG:-$ROOT/config.example.toml}"
[[ -f "$CONFIG" ]] || fail "config not found: $CONFIG"

echo "==> Starting server on :$PORT"
"$BIN" serve "$CONFIG" --port "$PORT" >"$WORKDIR/server.log" 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 50); do
  if curl -sf "http://127.0.0.1:$PORT/api/health" >/dev/null 2>&1; then break; fi
  sleep 0.2
done

health="$(curl -sf "http://127.0.0.1:$PORT/api/health")" || fail "GET /api/health unreachable"
echo "$health" | grep -q '"status":"ok"' || fail "/api/health did not report status ok"

for path in "/api/snapshot" "/snapshot.json"; do
  body="$(curl -sf "http://127.0.0.1:$PORT$path")" || fail "GET $path unreachable"
  echo "$body" | grep -q '"schema_version":1' || fail "$path is missing schema_version 1"
  echo "$body" | grep -q '"orders"' || fail "$path is missing exchange orders"
done

echo "==> HTTP endpoints OK"

if [[ "${E2E_WITH_FRONTEND:-0}" == "1" ]] && command -v npm >/dev/null 2>&1; then
  if [[ ! -d "$ROOT/frontend/node_modules" ]]; then
    echo "==> frontend/node_modules missing; running npm ci"
    (cd "$ROOT/frontend" && npm ci)
  fi
  echo "==> Starting Vite dev server on :$FRONTEND_PORT"
  (cd "$ROOT/frontend" && npm run dev -- --port "$FRONTEND_PORT" --host 127.0.0.1) \
    >"$WORKDIR/vite.log" 2>&1 &
  FRONTEND_PID=$!

  for _ in $(seq 1 60); do
    if curl -sf "http://127.0.0.1:$FRONTEND_PORT/api/health" >/dev/null 2>&1; then break; fi
    sleep 0.5
  done

  proxied="$(curl -sf "http://127.0.0.1:$FRONTEND_PORT/api/health")" \
    || fail "proxied /api/health unreachable"
  echo "$proxied" | grep -q '"status":"ok"' || fail "proxied /api/health did not report ok"
  echo "==> Vite proxy OK"
fi

echo "==> e2e smoke passed"
