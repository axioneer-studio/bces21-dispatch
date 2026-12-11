#!/usr/bin/env bash
set -Eeuo pipefail

###############################################################################
# dev.sh
# Starts the Rust backend and the Nuxt frontend in development mode through the
# bces-dev launcher (launcher/). Arguments are passed on, e.g.:
#   ./dev.sh            # start
#   ./dev.sh status
#   ./dev.sh stop
###############################################################################

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

if ! command -v cargo >/dev/null 2>&1; then
    echo "[dev] Cargo is not installed. Install Rust with rustup: https://rustup.rs" >&2
    exit 1
fi

exec cargo run --quiet --release --manifest-path "$ROOT/launcher/Cargo.toml" -- --root "$ROOT" "$@"
