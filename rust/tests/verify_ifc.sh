#!/usr/bin/env bash
# Verify the exact executable kernel; an unavailable verifier fails this gate.
set -euo pipefail

verifier="${VERUS_BIN:-verus}"
required='0.2026.10.04.426d8b0'
if ! command -v "$verifier" >/dev/null 2>&1; then
    printf 'Verus %s is required; set VERUS_BIN to the official executable.\n' "$required" >&2
    exit 1
fi
version="$("$verifier" --version)"
if [[ "$version" != *"$required"* ]]; then
    printf 'Expected Verus %s, got %s\n' "$required" "$version" >&2
    exit 1
fi
proof="$(dirname "$0")/../proofs/ifc.rs"
for lemma in family_bounds least_upper greatest_lower no_alternative_release; do
    grep -Eq "^proof fn ${lemma}[(]" "$proof" || {
        printf 'Missing IFC proof %s\n' "$lemma" >&2
        exit 1
    }
done
work=$(mktemp -d "${TEST_TMPDIR:-${TMPDIR:-/tmp}}/gol-proof.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
"$verifier" "$proof" --no-cheating --compile -o "$work/ifc-verified" | tee "$work/report"
grep -Eq 'verification results:: (3[2-9]|[4-9][0-9]|[1-9][0-9]{2,}) verified, 0 errors' "$work/report"

knowledge="$(dirname "$0")/../proofs/knowledge.rs"
"$verifier" "$knowledge" --no-cheating --compile -o "$work/knowledge-verified" | tee "$work/knowledge-report"
grep -Eq 'verification results:: [1-9][0-9]+ verified, 0 errors' "$work/knowledge-report"
