#!/usr/bin/env sh
# Plan 1b Task 1: every 1a design must give the same SimResult bytes as on main (7e0518e),
# except new null metric keys. Pass --write only when regenerating on purpose (say why).
set -e
cd "$(dirname "$0")/.."
cargo build -q --profile ci -p sim-cli
node tools/legacy-results/check.mjs target/ci/sim-cli "$@"
