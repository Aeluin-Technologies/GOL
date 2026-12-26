# Local immutable read families

This protocol addresses the assignment judgment in
[GOL-Type-System](../../../docs/v3.1/GOL-Type-System.md) under a single
authenticated module and its matching GOLT schema.

1. The host authenticates the complete ordered roster of 1–32 unique local
   producer slots, the selector, source profiles, use site and destination.
   Resolve every endpoint through ListView, including unused producers.
   Only canonical GOLT elements are eligible. The legacy compatibility
   restriction requires identical maxima and ground symbols after alias
   expansion on both sides when either endpoint requests it. No ordinary
   wire values, migrations, writes, keys or foreign type references enter.
2. Keep nominal assignability mandatory. Intersect each interval restriction
   with the declared bounds. Restrict a closed union to a nonempty supplied
   subset of its declared variants. Reject unknown or duplicate tags, empty
   meets and incompatible producer subsets before any value is selected.
   For a union, nominal identity fixes the tag to payload correspondence.
   For records and closed applications the existing checked schema owns
   dispatch, ancestry, productivity, argument bounds and covariance.
3. Charge all branch comparisons before union, including repeated uses of
   the consumer. Preserve every alias and guard and intersect release lists.
   The host authorizes all dependencies before calling the observation API.
   Observe the joint floor before looking up the selected slot. Retain the
   original producer view and check canonical bytes at both endpoints plus
   both restrictions. No authority decision is cached.
4. This is a type judgment for a chosen input. Installed route selection,
   epistemic kinds, effect permissions and reauthorization before disclosure
   remain separate obligations. No wire capability is assigned.

## Verification

Run `bash rust/proofs/types/verify.sh` with Verus 0.2026.10.04.426d8b0.
The three lemmas prove that an integer admitted in a nonempty producer
intersection remains in the receiving interval, that an admitted tag belongs
to the receiving set, and that an obligation of any branch remains in the
carried history under set inclusion. Five negative controls individually
drop the lower or upper inclusion check, tag inclusion, or either guard
inclusion. They require a failed postcondition in the relevant lemma.

The lemmas assume one fixed nominal universe, faithful tag and guard IDs
and the inclusion premises. They do not prove Rust resolution, the JSON
codec, guard binding, alias closure, confidentiality, metadata budgets or
host authorization. The separate runtime differential tests exercise the
checked implementation in [read_family.rs](../../src/knowledge/read_family.rs).
