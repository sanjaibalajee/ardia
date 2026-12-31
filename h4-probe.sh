#!/usr/bin/env bash
set -euo pipefail
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
powershell -NoProfile -Command "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name" || true
cargo test --release --locked -p gpui_platform --test attached_windows --no-run 2>&1 | tail -3
exe=$(find target -path '*release*' -name 'attached_windows-*.exe' | head -1)
for i in $(seq 1 ${1:-15}); do echo "PROCESS $i"; H4_PROBE=1 timeout 60 "$exe" 2>&1 | grep -a "MARK\|WINDOW\|panicked" || true; done
