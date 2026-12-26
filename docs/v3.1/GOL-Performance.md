# GOL cost and performance qualification

Draft 1 for review. Extend [P2 §10](../scalable-knowledge.md) and preserve
the [paired cold protocol](../sparse-scaling.md). No measurements in this
document are new. The historical diagnostic at `5595185` includes cold
replay, 24 retained pairs per case and process-wide peak memory. It cannot
establish warm update latency or per-case RSS. Its four-node cycle has a
slower sparse inference median despite cheaper compilation.

## First discriminating experiment

At `569d7b2`, [static sparse evaluation](../../rust/src/rules/sparse.rs)
charges 16,384 rows, 65,536 supports, four million work units and 128 MiB
logical reservations across solve and replay. Keep the limits unchanged.
A cycle on 128 keys already needs 16,384 reachable rows plus 128 base rows.
Record capacity refusal as an outcome. Preserve eager compilation refusal at
16 keys for the two-rule reachability fixture.

Require sparse success for paths and cycles at 32 and 64 keys and the
128-key path. Expect n(n−1)/2 reachable pairs and as many origins on a
directed path, n² pairs and n²+n origins on a directed cycle. Preserve
the documented 128-key cycle refusal. A blanket refusal above 16 fails.

Add a zero-output control R(x) ← A(x,y), B(z,w), C(x,z) with complete
empty C and 64 × 32 rows each in A and B. Canonical A-first traversal
faces 4,194,304 candidate pairs before filtering, beyond the existing work
ceiling. Expect clean refusal under that plan. A future earlier empty check
must still admit independent bounded replay or refuse. Record partial work
privately without emitting a partial result.

The existing [toggle tests](../../rust/src/rules/sparse/tests.rs) start a
fresh solve. Extend the harness with a verified predecessor and one real
revision per edit. Compare these paired paths on the same prefix.

| Path | Start state | Required evidence |
| --- | --- | --- |
| Cold | New process and fresh source | Compile, load, solve, replay and release preparation separately |
| Warm rebuild | Reused checked definitions, no prior result | Entire admitted input, fresh solve and replay |
| Maintained | Prior verified model, complete supports, intact reverse indexes | Batch validation, dirty traversal, reseeding, fresh joins, reranking and independent final replay |
| Recovery | Authenticated checkpoint plus committed changes | Reauthorization, index reconstruction, replay and reconciliation |

Use two disconnected components with distinct predicate families. Remove
one of two producers of a tuple in the first. Its downstream membership
stays fixed. Require the lost support to disappear, and no new derivation
probes in the second component on the local repair path. Count global
reranking and checking separately. Then remove a sole recursive seed, add
a shortcut that changes rank only, insert two premises together and replace
an occurrence by an equal payload. Compare every prefix to warm rebuild
and eager where representable for semantic results. Compare custody against
independent replay of the same operations. A revoked historical influence
can prevent replay while a new calculation succeeds. Report fallback counts
and reasons.

## Cost model and meters

For bounded template width and keys, let N count signed rows, X active
source occurrences, K carrier keys, A enabled rule substitutions, L their
total premise occurrences, c posting multiplicity, P pivot starts and J all
examined prefixes, including failures. Count checker visits independently.

| Phase | Expected accounting under stated representation |
| --- | --- |
| Ordered posting joins | O((P + J + N + A + L) log(2 + N + A)) comparisons for fixed c, plus input validation. Storage O(cN + X + K + A + L) excluding history and staging. |
| Local removal | Dirty rows plus their outgoing postings and dirty-head producer lists, with ordered lookup costs. Add fresh joins, index edits, copies and any global rebuild. |
| Rank repair | O(N + A + L) record visits with dense handles and level queues, plus deterministic ordering. |
| Independent replay | O(aN log(2 + N)) column preparation for maximum arity a, O(aN) references, plus checker probes, binding work and canonical support comparison. |
| Deployment | O(V + E) rank validation for V dense actions and E expanded edges. Charge aliases, emission expansion before deduplication, deterministic queue ordering, join products and up to quadratic ancestry separately. |
| Mapping and evidence | O((n + e) log(2 + n)) ordered mapping for n objects and e references, plus conversions and historical replay. Read all required evidence bytes and charge directory checks under P2 §9.2. |

No locality guarantee applies to the whole request. One bridge can dirty a
component. A complete directed graph with loops has n² reachable pairs and
n³ extension supports. A skewed triangle with R(i,0), S(0,j), T(i,i)
admits n answers after n² possible binary prefixes. Compare index orders
and optional trie intersections against the same checker. A plan that
moves exhaustion into replay has failed end-to-end admission. Metric
qualification charges expanded ticks and shifted coverage even when
intervals compress well. Bound allocations, prefix probes, sorting, page
bytes, intermediate copies, replay and cancellation polling before work.

## Promotion study

Freeze a signed manifest before measurement. Bind exact revisions, build
flags, runner and OS, CPU affinity, memory limits, clock, profile ceilings,
dataset digests and licenses, generator seeds, query distribution, batch
sizes, warmup count, sample size, ordering, timeout policy and per-workload
regression margins. Absent margins or incomplete observations block a
performance claim. Hold oracle labels and test-fold transforms externally.

* Retain the earlier cold results as controls. Extend to stars, paths,
  cycles, dense subgraphs, skewed triangles, diamonds and equality bridge
  churn. Run the P2 grid of 10³, 10⁴ and 10⁵ members through up to 10⁶
  mixed changes only with a qualified dynamic profile. Report unsupported
  sizes and expected capacity failures explicitly.
* Include licensed ontology joins, temporal weather corrections, long
  histories, typed multimodal selectors and concurrent producer windows.
  Exercise hot keys, many independent producers, single and concurrent
  writers, recovery and replay under revocation. External comparisons
  require the same admitted fragment, signs, support and temporal coverage.
* Randomize paired order by registered seed. Record process-isolated RSS,
  CPU time, elapsed p50/p95/p99, completed operations per second, allocation
  and peak scratch, index and projection construction time and bytes,
  certificate and custody bytes, verification work, synchronization and
  lock wait, spill, compaction lag, cancellation latency and recovery cost.
  Distinguish logical charges, actual memory and physical storage.
* Retain sanitized raw observations and hashes. Report success, unsupported,
  invalid, capacity, timeout and other failure counts separately. Use
  nearest-rank quantiles and paired 95% bootstrap intervals resampling
  independent runs, keeping each edit history intact. Report paired ratios
  only for jointly successful cases. Do not infer rare-tail reliability
  from the short cold diagnostic.

Require zero semantic discrepancies, unauthorized effects or visible
hidden-world differences, exact replay on each successful prefix, unchanged
capacity contracts and all registered workload thresholds. Report censored
observations alongside latency. A speed claim requires a paired interval
wholly favoring the stated metric on its declared workload. Qualify any
distributed plan separately only after measuring the single-process limit.
