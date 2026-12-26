# Temporal selection and bounded metric evidence

Review draft for P2.5. Apply [P2](../scalable-knowledge.md) §6 for the
timeline, line selection and operator definitions, §§3 and 5 for admission
and signed closure. Keep [History v1](../../rust/src/knowledge/history.rs)
unchanged. This profile adds a replay order, metric evidence and an
equality restriction for the [reasoning contract](GOL-Reasoning.md).

## Cut and correction

A recording cut is a sealed prefix of a causally closed transaction
manifest. Order equal recording times by authenticated commit position.
A timestamp-only as-of request includes all commits at that tick and
requires a seal through the tie. For a version at position k with next
position j on that line, its record interval is [k,j), open at the right
when no successor exists. Derive ends without editing prior payloads.
Use an explicit end tag. A closed source endpoint requires a separate point
with declared adjacent-window ownership, even at the largest tick. Independent issuers
need a pinned common cut with verified dependencies, never an ordering by
local counter spelling. Keep this order distinct from valid time,
result availability, proof rank and update iteration.

Validate predecessor chains before selecting heads. Check every source,
including retired controls, under current authority. A historical answer
must be reproducible from its immutable cut subject to that authority.
Preserve production ≤ recording and require a verified availability bound
at or before forecast origin for online use, including fitted procedures
and all upstream inputs. For online replay also restrict the recording
cut to that origin. A missing clock mapping, unsupported precision or
uncertain placement cannot silently become an exact tick. Require an
explicit undated route or refuse an affected certain-time request.

For a partial replacement on a period, validate that the replacement
and residual pieces are disjoint, contained and cover the old period.
Explicitly mark any removed portion as a withdrawal. Retire the old line
and issue separately keyed surviving segments with predecessor lineage
in the same transaction. A full replacement may instead change extent.

| Commit | Operation at a common recording timestamp | Active status at valid tick 2 |
| --- | --- | --- |
| 1 | Start positive line on [1,5) | 10 |
| 2 | Start independent negative line on [2,3) | 11 |
| 3 | Replace the first line in full by [6,8) | 01 |
| 4 | Withdraw the second line | 00 |

Filtering by valid time before head selection resurrects commit 1.
A timestamp-only query after sealing this tie observes row 4. Replay a
prior cut using its commit position. A later correction must invalidate the
successor's affected windows without rewriting any earlier receipt.

## Metric lowering

Treat each signed predicate as a dependency vertex, with edges from body
to head. Label a shifted occurrence by direction, quantifier and integer
offset range I = [l,u]. Treat [0,0] as an ordinary occurrence. Reject a
nonzero shift inside a strongly connected component even if a particular
dataset has a short derivation. A single seed at 0 and A(t) ← A(t−1)
would reach every later tick on an unrestricted timeline.

1. Propagate finite demanded tick sets backwards in reverse component
   order. Share the union of demands within each component. For head
   demand H pass H to a direct occurrence, H−I to a past occurrence and
   H+I to a future occurrence, using all pairwise differences or sums.
   Union every consumer's contribution. Preflight expansion and arithmetic
   in widened coordinates, retaining isolated maximum-tick instants.
   Require complete admitted coverage, including explicit empty periods
   and selector seals, across each demanded set. An existential hit never
   licenses truncating the remaining window.
2. Require every variable and constant to be in its declared domain at
   each use. For this first shifted profile require identical key domains
   across the consuming and referenced ticks of a shifted argument and,
   for substitutable positions, identical equality partitions throughout
   that dependency's demanded horizon. Verify membership and partitions,
   retaining actual paths and controls per tick even if equivalence is
   stable. If a=b only at 0 and P(a,0) holds, testing previous P(b) at
   1 succeeds using source-time equality and fails using output-time
   equality. Reject that combination pending a separate binding semantics.
3. In topological order evaluate shifted body occurrences from already
   settled components. For ground signed literal A at head tick t, let W
   be the required input ticks and M the subset where A holds. Existential
   requires M nonempty, universal requires M = W. W is never empty.
   Use the accepted bindings as a finite read-only relation at t for
   ordinary closure in the consuming component. Include predecessor-only
   rules at initialization. No absence of +A creates −A.
4. Bind each derived origin by head tick, original rule and assignment.
   For each shifted position retain W, its coverage manifest and **all**
   matching ticks M linked to their signed rows, supports and equality
   evidence. A compressed representation must decode to these exact sets.
   An operator is a deterministic check on completed predecessor rows.
   For canonical local ranks treat its validated relation and all completed
   predecessor inputs as level zero within the component. Keep their
   original proofs attached. This is a separate metric proof profile,
   distinct from P2 global cold depths. For the
   [proof system](GOL-Proof-System.md), scope each atom, alternative,
   witness and forest by its tick and applicable component. A predecessor
   reference at local zero must resolve to its generating proof.
   Order witnesses first by component
   in deterministic topological order with least qualified signed key
   breaking ties, then tick, local depth and P2 atom order. No auxiliary
   relation is an observation. Unshifted programs retain P2 global ranks.

The backward induction covers every required lookup because the predecessor
ticks of a union are the union of the predecessor ticks. Forward induction
then gives exact M for each occurrence. P2 §5.3 establishes the local least
model. A witness descends in component order or, in one component at a
single tick, in local rank. A checker must independently reconstruct the
demands, temporal matches and local saturation. Validate negative and
positive channels separately, including windows with both signs present.

## Sweeps and invalidation

For a maximal continuous run [a,b) of signed truth, future existential
contributes [a−u,b−l) and future universal contributes [a−l,b−u) when
nonempty. Indeed some t+d belongs to the run exactly when t+u ≥ a and
t+l < b. Every t+d belongs exactly when t+l ≥ a and t+u < b. Since W is
contiguous it cannot span disjoint runs under universal coverage. Use
P2 §6 for past operators. Clip output only after confirming required
input coverage. A widened exclusive sentinel may delimit a run internally.
Never cast it to an out-of-range instant.

Sweep the union of truth for testing, splitting evidence whenever any
support, path, authority or lineage changes. For distinct sources on [0,2)
and [2,4), past universal [0,2] holds at 2 and 3. Eroding sources before
union loses both. The windows are {0,1,2} and {1,2,3}. Removing tick 0
removes the answer at 2 alone. Removing tick 1 invalidates both. Changing
only the source at 2 changes both proofs. For output 0 and past [1,2],
missing coverage at −2 invalidates even a known hit at −1.

Collect changes from both old and new selected heads and all changed
selectors. Propagate E+I for past consumers and E−I for future consumers
along the component DAG, including evidence-only edits. Recheck stability
over the full demand before attempting local repair. If coverage cannot
be reconstructed refuse the result. If only acceleration indexes are
missing, use authorized cold replay.

With T demanded ticks, per-tick closure cost bounded by C and window width
w, a point oracle costs O(TC) plus O(Tw) per ground metric occurrence
examined over T ticks. T can be exponential in encoded horizon length.
Sorting m endpoints costs O(m log(2+m)) before join work and evidence.
Nested intervals can require quadratic active-set listings. Bound expanded
demands, matches, evidence, replay and arithmetic before allocation.
Compare every edit prefix with independent point evaluation. Mutate a tie,
a seal, a matching tick and a hidden correction. Test both machine extrema,
open ends, stale forecast inputs and interrupted replay. Require Verus
obligations for revision precedence, shift bounds and sweep equivalence.
These are acceptance conditions without a runtime qualification claim.
