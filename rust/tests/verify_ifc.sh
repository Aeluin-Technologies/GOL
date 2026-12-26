#!/usr/bin/env bash
# Verify the exact executable kernel; an unavailable verifier fails this gate.
set -euo pipefail

knowledge="$(dirname "$0")/../proofs/knowledge.rs"
kernel="$(dirname "$0")/../src/knowledge_kernel.rs"
if grep -En '(^|[^[:alnum:]_])(assume|admit|external_body|axiom)([^[:alnum:]_]|$)' "$knowledge" "$kernel"; then
    exit 1
fi
grep -Fxq '#[path = "../src/knowledge_kernel.rs"]' "$knowledge"
for operation in segment_extent legacy_profile delta_member follows covers precedes within compatible exponent product shift bounded_product coordinate equality_edge retained_premise; do
    if ! grep -Fq "pub(crate) fn $operation(" "$kernel" || ! grep -Fq "kernel::$operation(" "$knowledge"; then
        printf 'Missing production decision or Verus binding for %s\n' "$operation" >&2
        exit 1
    fi
done

for lemma in \
    unique_pivot complete_pivot sound_prefix exact_entailment complete surviving_facts invalidate retain \
    dirty_cover finish step_bound revised_under revised_closure pinned_keys \
    pop_one schedule_keys alternative_supports same_supports unique_rank \
    support_lookup replay_reindex deletion_lift deletion_under \
    enumerate represent resolve_name typed_substitution faithful_premises \
    table_binding checked_binding repeated_occurrence repeated_witness \
    dictionary_inverse projection_injective match_resolution audit_premise audited_grounding \
    exact_body audited_instance lex_rank exhaustive_origins \
    no_operational_cycle path_obligations sink_authority no_resurrection \
    historical_stability affine_coordinates shift_bounds window_rank equality_path equality_order survivor_sound empty_frontier mapping_correspondence; do
    if ! grep -q "^proof fn $lemma(" "$knowledge"; then
        printf 'Missing knowledge proof for %s\n' "$lemma" >&2
        exit 1
    fi
done
for check in segment_admission profile_admission survivor_pivot pivot_admission interval_substitution refinement_chain step_or_missing interval_partition \
    dimensional_admission coordinate_arithmetic topological_step grounding_digit equality_coverage survivor_step; do
    if ! grep -q "^fn $check(" "$knowledge"; then
        printf 'Missing executable knowledge property for %s\n' "$check" >&2
        exit 1
    fi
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
grep -Eq 'verification results:: (1[2-9][0-9]|[2-9][0-9]{2,}) verified, 0 errors' "$work/knowledge-report"
