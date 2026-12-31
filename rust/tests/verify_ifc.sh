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

for lemma in \
    sound_prefix exact_entailment complete surviving_facts invalidate retain \
    dirty_cover finish step_bound revised_under revised_closure pinned_keys \
    pop_one schedule_keys alternative_supports same_supports unique_rank \
    support_lookup replay_reindex deletion_lift deletion_under \
    enumerate represent resolve_name typed_substitution faithful_premises \
    table_binding checked_binding repeated_occurrence repeated_witness \
    dictionary_inverse match_resolution audit_premise audited_grounding \
    exact_body audited_instance lex_rank exhaustive_origins \
    no_operational_cycle path_obligations sink_authority no_resurrection \
    historical_stability affine_coordinates; do
    if ! grep -q "^proof fn $lemma(" "$knowledge"; then
        printf 'Missing knowledge proof for %s\n' "$lemma" >&2
        exit 1
    fi
done
for check in interval_substitution refinement_chain step_or_missing interval_partition \
    dimensional_admission coordinate_arithmetic topological_step grounding_digit; do
    if ! grep -q "^fn $check(" "$knowledge"; then
        printf 'Missing executable knowledge property for %s\n' "$check" >&2
        exit 1
    fi
done

scientific="$(dirname "$0")/../proofs/scientific.rs"
decisions="$(dirname "$0")/../src/scientific_kernel.rs"
production="$(dirname "$0")/../src"
grep -Fxq 'mod scientific;' "$knowledge"
grep -Fxq 'mod scientific_kernel;' "$production/lib.rs"
grep -Fxq '#[path = "../src/scientific_kernel.rs"]' "$scientific"
if grep -En '(^|[^[:alnum:]_])(assume|admit|external_body|axiom)([^[:alnum:]_]|$)' "$scientific" "$decisions"; then
    exit 1
fi
for operation in permits_point permits_revision publishable invalidated; do
    if ! grep -Fq "pub(crate) fn $operation(" "$decisions" ||
        ! grep -Fq "scientific_kernel::$operation(" "$scientific" ||
        ! grep -Fq "scientific_kernel::$operation(" "$production/scientific.rs" "$production"/scientific/*.rs; then
        printf 'Missing scientific decision or Verus binding for %s\n' "$operation" >&2
        exit 1
    fi
done
for lemma in reciprocal_witness stale_after_commit cyclic_rejection rejected_unchanged approved_execution authorized_writes \
    inherited_authority withdrawal_closure withdrawal_minimal finite_revisions; do
    grep -q "^proof fn $lemma(" "$scientific" || {
        printf 'Missing scientific proof for %s\n' "$lemma" >&2
        exit 1
    }
done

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
grep -Eq 'verification results:: (3[4-9]|[4-9][0-9]|[1-9][0-9]{2,}) verified, 0 errors' "$work/report"

"$verifier" "$knowledge" --no-cheating --compile -o "$work/knowledge-verified" | tee "$work/knowledge-report"
grep -Eq 'verification results:: (11[7-9]|1[2-9][0-9]|[2-9][0-9]{2}|[1-9][0-9]{3,}) verified, 0 errors' "$work/knowledge-report"
