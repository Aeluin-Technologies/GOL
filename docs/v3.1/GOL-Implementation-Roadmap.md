# GOL v3.1 implementation and promotion

Draft 1 for review. The [P2 acceptance stages](../scalable-knowledge.md)
remain in force. Parallel in-memory work does not advance publication.
Use [R1](research/GOL-R1.md), [R2](research/GOL-R2.md) and
[R3](research/GOL-R3.md) for alternatives and counterexamples.

## Starting point

The base is `569d7b2`, extending `0900d91` (the v0.3.0 tree). The nine
intervening commits carry signature headers and sign-off trailers. This
inventory does not establish signature trust or CI status.

| Reuse unchanged as baseline | Remaining work |
| --- | --- |
| `3fcb39b`, `047255e` finite costs and reviewed P2.1 scope | Preserve the oracle and publication boundary. |
| `c59eac7`, `a8bed11`, `a8134b1` checked static templates, cold indexed joins, independent replay and pivot tests | Carry real predecessor state across edits and verify maintained results. |
| `5595185`, `03f5b50` paired diagnostic and refusals | Add phase-separated warm, refusal and recovery measurements per [performance](GOL-Performance.md). |
| `0ab80fc`, `569d7b2` internal canonical static GOLD v2 | Authenticate outer capabilities and scoped evidence. Keep mask 7 fixed. |

## Disjoint first changes

Start each in an isolated worktree with a failing behavior test. Use the
existing crate and feature gates. The proposed test filters below name new
tests. Confirm each runs a nonzero count. No first slice changes public
wire bytes, enables publication or embeds a host runtime.

| Owner and initial write boundary under rust/src | First red test and minimum green behavior |
| --- | --- |
| D1 · rules/sparse.rs and rules/sparse/ | `maintained_prefix` chains edits through the prior verified static model. Insert Edge(C,D) against surviving Reach(A,C) of depth two. Separate arrival from historic rank. Drop a shortcut and require higher descendant ranks with equal reachable membership. Compare exact origins and ties after each edit. |
| D2 · knowledge.rs and knowledge/ | `nominal_read_view` rejects a lost alias guard or unrelated nominal element while admitting a narrower immutable list under an approved wider bound. Retain the producer tag and guards. Keep writable positions invariant and v1 unchanged. |
| D3 · composition.rs and composition/ | `installed_union` preserves the v1 round trip and rejects a callback through a bound event alias that closes the execution/effect union. Recheck a forged plan with the edge removed. |
| D4 · archive/mod.rs and archive/ | `minimum_profile` rejects an independently required P2 profile when opening an otherwise valid legacy archive before ordinary lookup. Cover a warm cache and keep matching legacy expectations working. Refuse unsupported P2 until catalogue replay exists. |

```sh
cargo test --locked -p galadril-ontology --no-default-features --features archive --lib maintained_prefix
cargo test --locked -p galadril-ontology --no-default-features --features archive --lib nominal_read_view
cargo test --locked -p galadril-ontology --no-default-features --features archive --lib installed_union
cargo test --locked -p galadril-ontology --no-default-features --features archive --lib minimum_profile
```

D1 keeps occurrence multiplicity above the tuple API and preserves duplicate
tuple refusal. D2 owns the shared type and temporal contract. D3 consumes
that contract through a checked port, keeping initial tests on existing
types. D4 owns archive integration, certificates, migration and the shared
proof harness. Each owner supplies local invariants, counterexamples and
checker entry points. Route production kernel changes through D4 in separate
reviewed commits. Serialize changes to shared compiler, syntax, manifests,
CI and exports through the integration lead. No parallel wire allocations.

## Cross-review decisions

* Apply the [semantic profile](GOL-v3.1-Semantics.md) to program kinds,
  conditional model kernels, logical grouping and observable equality.
  Queue failures remain visible even when physical timing is excluded.
* [Type checking](GOL-Type-System.md) retains v1 equal bounds. The D2
  widening case uses only new immutable list contracts with compatible
  element types and preserved restrictions.
* Follow [reasoning](GOL-Reasoning.md) for successor validation and
  independent replay quotas. Test lost postings. Compare historical custody
  to the same operation sequence, never to a fresh calculation.
* Follow [metric lowering](GOL-Temporal.md#metric-lowering) for local ranks
  and exact matching ticks. In the adjacent-source example deleting tick 1
  invalidates both windows because both contain 1. Use tick 0 to invalidate
  only the earlier window. This resolves the earlier research example.
* Keep successful large static controls and the failed-join meter case
  separate from dynamic scaling claims. The profile layouts, host fences,
  migration recovery and production refinement proofs remain open.

## Handoffs and stop conditions

1. **P2.1 evidence.** Verify the inherited static path on the exact assembled
   revision. Distinguish the old cold oracle from actual edit sequences.
2. **P2.2.** D4 integrates independent catalogue and segment validation,
   scoped replay and fault recovery. D1 supplies validated static logical
   views. Freeze byte layouts and independent reader fixtures before
   enabling each codec. Preserve unsupported-feature rejection.
3. **P2.3.** D2 supplies unified type, role and standard contracts. D4 checks
   [migration](GOL-Migration.md), instance compatibility and old replay.
4. **P2.4.** D1 adds versioned dynamic carriers, maintained alternatives and
   equality with full cold parity. Reject incompatible dictionaries or
   rebuild privately under fresh admission.
5. **P2.5–6.** D2 supplies tick-oracle and typed scientific records. D3
   validates [installed plans](GOL-Composition.md), all modes, windows and
   foreign result obligations. D4 binds [claims](GOL-Proof-System.md).
6. **P2.7.** Require independent semantic, security, proof and cost reviews,
   tested restoration and live authority evidence. Withhold unsupported
   capabilities. A host integration needs its own qualification.

Require conventional signed commits with sign-off, exact-revision
[GitHub Actions](../../.github/workflows/verify.yml), the P2 §10 feature
matrix, locked workspace tests, documentation, formatting, Clippy, Verus,
[repository checks](../../tools/check.sh) and [quality evidence](../../tools/quality.sh).
Check coverage revision, source and LCOV digests. Review CRAP 10–30 and
block strict runs above 30. Missing mappings, unbuildable mutants and
timeouts do not demonstrate detection. Retain counterexamples, fuzz seeds,
mutation survivors, theorem bounds, raw observations and skipped checks.
Consumer Bazel checks require BuildBuddy. No release follows from this draft.
