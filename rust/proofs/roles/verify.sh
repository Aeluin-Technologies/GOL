#!/usr/bin/env bash
# Standalone role projection lemma and four single-field negative controls.
set -euo pipefail

cd "$(dirname "$0")"
verifier="${VERUS_BIN:-verus}"
version="$("$verifier" --version)"
[[ "$version" == *0.2026.10.04.426d8b0* ]] || {
    echo 'Expected Verus 0.2026.10.04.426d8b0' >&2
    exit 1
}
work="$(mktemp -d "${TMPDIR:-/tmp}/gol-role-proof.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
"$verifier" projection.rs --no-cheating | tee "$work/positive"
grep -Fxq 'verification results:: 1 verified, 0 errors' "$work/positive"

for field in role ordinal target revision; do
    case "$field" in
        role|ordinal) claim='candidate[i].role != candidate[j].role' ;;
        target|revision) claim='candidate[i].target == candidate[j].target' ;;
    esac
    mutant="$work/missing_$field.rs"
    report="$work/$field.log"
    test "$(grep -Fc "a.$field == b.$field" projection.rs)" = 1
    sed "s/a\.$field == b\.$field/true/" projection.rs > "$mutant"
    if "$verifier" "$mutant" --no-cheating > "$report" 2>&1; then
        echo "Unexpected success without $field" >&2
        exit 1
    fi
    if ! grep -Fxq 'verification results:: 0 verified, 1 errors' "$report" ||
       ! grep -Fxq 'error: postcondition not satisfied' "$report" ||
       ! grep -Fq "$claim" "$report"; then
        cat "$report" >&2
        exit 1
    fi
    echo "Expected postcondition failure without $field"
done
