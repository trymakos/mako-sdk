#!/usr/bin/env sh
set -eu

MAX_LINES=500
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
PURE_CRATES="mako-core mako-theme mako-glass mako-ui mako-render-cpu mako-test"
FAILED=0
COUNT=0

for file in $(find "$ROOT" -name '*.rs' -not -path '*/target/*' 2>/dev/null); do
    COUNT=$((COUNT + 1))
    LINES=$(wc -l < "$file" | tr -d ' ')
    if [ "$LINES" -gt "$MAX_LINES" ]; then
        echo "[FAIL] Max line limit ($MAX_LINES): $file has $LINES lines" >&2
        FAILED=1
    fi
done

for crate in $PURE_CRATES; do
    LIB_RS="$ROOT/crates/$crate/src/lib.rs"
    if [ -f "$LIB_RS" ]; then
        if ! grep -q '#!\[forbid(unsafe_code)\]' "$LIB_RS"; then
            echo "[FAIL] Missing #![forbid(unsafe_code)] in $LIB_RS" >&2
            FAILED=1
        fi
    fi
done

if [ "$FAILED" -ne 0 ]; then
    exit 1
fi

echo "[OK] Structural rules passed ($COUNT Rust files checked)."
