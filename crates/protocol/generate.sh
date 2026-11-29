#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
python3 "$root/crates/protocol/tools/generate.py"
echo "Generated Rust and TypeScript types from $root/crates/protocol/schemas"
