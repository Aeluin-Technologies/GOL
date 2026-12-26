#!/usr/bin/env bash
# Verify the exact executable kernel; an unavailable verifier fails this gate.
set -euo pipefail

knowledge="$(dirname "$0")/../proofs/knowledge.rs"
kernel="$(dirname "$0")/../src/knowledge_kernel.rs"
if grep -En '(^|[^[:alnum:]_])(assume|admit|external_body|axiom)([^[:alnum:]_]|$)' "$knowledge" "$kernel"; then
    exit 1
fi
grep -Fxq '#[path = "../src/knowledge_kernel.rs"]' "$knowledge"
for operation in follows covers precedes within compatible exponent product shift bounded_product coordinate; do
    if ! grep -Fq "pub(crate) fn $operation(" "$kernel" || ! grep -Fq "kernel::$operation(" "$knowledge"; then
        printf 'Missing production decision or Verus binding for %s\n' "$operation" >&2
        exit 1
    fi
done

if ! grep -Fq 'proof fn alternative_supports(' "$knowledge"; then
    printf 'Missing proof for distinct named supports of equal clauses\n' >&2
    exit 1
fi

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
work=$(mktemp -d "${TEST_TMPDIR:-${TMPDIR:-/tmp}}/gol-proof.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
"$verifier" "$proof" --no-cheating --compile -o "$work/ifc-verified" | tee "$work/report"
grep -Eq 'verification results:: (2[8-9]|[3-9][0-9]|[1-9][0-9]{2,}) verified, 0 errors' "$work/report"

"$verifier" "$knowledge" --no-cheating --compile -o "$work/knowledge-verified" | tee "$work/knowledge-report"
grep -Eq 'verification results:: [1-9][0-9]+ verified, 0 errors' "$work/knowledge-report"
