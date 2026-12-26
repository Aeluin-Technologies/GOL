# Exact maintenance of signed supports

Review draft for P2.4. [P2](../scalable-knowledge.md) §§5.1–5.4 define
B, F*, U, pivot order, canonical depth, equality and cold replay. Use
those definitions unchanged. This refinement specifies an executable
survivor partition for §5.4 and a separate equality query convention.
It extends the [static kernel](../../rust/src/rules/sparse.rs) behind the
[semantic profile](GOL-v3.1-Semantics.md). The existing audit accepts a
tuple set and returns no maintained state.

## Revision contract

A private verified predecessor holds active occurrence map X, B, F = F*,
U, canonical witnesses, exact reverse postings from premise to (origin,
position), incoming origins by head, and the complete custody binding.
An origin is the pinned rule and typed assignment. Reconstruct indexed
positions from the original template even where normalization makes two
positions equal. Keep source multiplicity in X, outside U. Verify postings
as exact transposes or rebuild from verified U before reuse.

Validate a single successor batch over immutable occurrence keys. Reject a
missing removal, duplicate operation, stale predecessor or conflicting key
reuse. A journal may deduplicate a complete identical retry under renewed
authorization. Validate dynamic domains and all surviving references
atomically under P2 §5.1. A removed constant invalidates its program.
A new unused member can turn an invalid query into a valid unknown answer.
Require explicit empty membership coverage. Rebuild cold for changed
dictionaries, equality, templates, kinds or incompatible temporal cuts.
A change of authority requires new admission before any computation.

With primes denoting the successor, require signed set differences for F
and U independently. For a bilinear join over signed multiplicity changes,

```text
Δ(R ⋈ S) = ΔR ⋈ S_old + R_new ⋈ ΔS
```

by adding and subtracting R_new ⋈ S_old. Two simultaneous insertions
would be missed using both old sides. This identity alone cannot maintain
recursive distinctness. Threshold by actual active occurrences at the base
and use set membership at each recursive frontier. A negative update to
a negative tuple removes counterevidence.

## Repair under fixed templates and keys

1. Form D by forward traversal from B ∖ B′ through the old reverse
   postings. Touching **one** premise makes the head dirty. Visit each
   reached tuple once and mark every touched origin once. Cyclic counts
   alone would preserve p ↔ q after loss of the sole seed.
2. Let S = F ∖ D. Keep U₀ = {u in U with body(u) contained in S},
   including producers of dirty heads. These are precisely the unmarked
   origins. Locate surviving producers at dirty heads by incoming index.
   In private state initialize

   ```text
   F₋₁ = S
   Δ₀  = (B′ ∪ heads(U₀)) ∖ S
   F₀  = S ∪ Δ₀
   ```

3. Run P2 §5.2 from that partition. Index dispatch by signed predicate
   and canonical occurrence position. Use a separate survivor view and
   fresh arrival layers for probes. [Static postings](../../rust/src/rules/sparse/index.rs)
   ordered by old proof depth cannot identify this frontier. Retain U₀
   and every fresh match, including those for existing heads.
4. Recompute all ranks over the final hypergraph. Activate base tuples at
   zero. For each newly ranked tuple decrement once per indexed premise
   position. When all positions are ranked, propose one plus their maximum
   rank and the origin. Process a full depth before fixing the least origin
   at the next depth. Reject unresolved rows. Even with unchanged membership,
   a new shortcut can lower every downstream depth.
5. Apply P2 §5.3 independently over the successor using the admitted input
   and final rows, never the dirty set or generator indexes. Compare every
   rank, origin, occurrence reconstruction and support. Validate the
   successor difference against the predecessor and refresh commitments,
   explanations, old and new selector dependencies and flow even on zero
   differences. Publish only under the verified predecessor and live fence.

External replay must preflight its own quotas before constructing column
lists, independent of generator reservations. Check bounded lengths, tuple
widths, signs, membership, complete source coverage and sorted uniqueness
before collection. Duplicate records can disappear in a map. The internal
[checker](../../rust/src/rules/sparse/checker.rs) relies on prior validation.

**Correctness under the stated premises.** A survivor's old first witness
has no dirty premise by forward closure. Induction on its old rank proves
membership in the new least model. Old saturation and S ⊆ F imply that
every instance enabled on S belongs to U₀. Hence each seed is founded.
Any other enabled instance has a unique first body position of maximal
fresh arrival, even with repeated ground premises. That pivot emits it
once. Induction on fresh rounds proves soundness and exhausting the frontier
gives saturation and all supports. The P2 finite carrier bounds strict
rounds. For ranking, after level i every origin with all premises at depths
at most i has fired. Thus a first proposal at i+1 is minimal and all ties
are available. None of these arguments applies to a newly added template
which can match survivors without any fresh arrival.

## Equality and counterevidence

For a fixed admitted slice use the exact forest of P2 §5.4. Write c(x)
for its representative. For an equality query on admitted a,b return

```text
support = (c(a) = c(b))
refute  = exists active negative edge (x,y) with
          (c(x),c(y)) equal to (c(a),c(b)) in either order
```

Retain each raw opposing occurrence. A negative edge inside a class
conflicts even with a reflexive query on that class. Continue permitted
positive substitution under conflict. Require a separate decision for an
irreversible use. Counterequality is symmetric without transitive closure.
From a≠b and b≠c alone, distinct isolated a and c have status 00.
Recompute normalized negative pairs after splits. Keep original occurrences
and canonical position order when two formerly distinct literals normalize
to the same literal. Raw access checks precede rewriting. Never rewrite
authorization keys.

## Work and first failing cases

Beyond P2 §5.2 charge changed occurrence validation, postings visited
from D, incoming lists of dirty heads, fresh probes and writes, full copies
and checker work separately. With dense handles, N rows, A origins and L
premise occurrences, ranking takes O(N+A+L) visits plus ordering. Incoming
and reverse lists occupy O(N+A+L) records. Sorted adjacency gives linear
forest traversal after sorting. Dense transitive closure can emit cubic
origins for quadratic rows. A local generator makes no sublinear claim for
independent full replay. Preserve existing meters and refuse exhausted work.

Extend [cold toggle cases](../../rust/src/rules/sparse/tests.rs) by actually
passing the verified predecessor. Compare each prefix to independent cold
replay and eager origins on the common fragment. Record generator probes
separately so an unconditional fresh solve cannot pass as local maintenance.
Compare semantic rows and ranks against the cold current cut. Compare
custody and release against independent replay of the same operations under
the [proof contract](GOL-Proof-System.md). If A and B prove H, deleting
then revoking A may permit a fresh computation over B while forbidding
reuse of the old checkpoint. Never substitute fresh custody for history.

* Remove x in x→p, y→p, p→q. The unchanged y origin must reseed p.
  Replace an occurrence of y by a distinct equivalent source. F and U
  agree while custody changes. Remove the last root of a recursive cycle.
* Insert Edge(C,D) beside a surviving depth-two Reach(A,C). The new
  round-zero pivot must join the survivor to derive Reach(A,D).
* Add a shortcut, undo it, then replace an equal-depth tie. Alter one
  reverse position or omit one alternative while preserving all heads.
  Test a simultaneous two-input join and a disconnected untouched component.
* Apply P2's rewritten-constant example with parallel bridges, withdraw
  each, then add a negative edge inside the class. Compare each cut to raw
  pair enumeration, including isolated vertices and inaccessible bridges.
* Prove survivor induction, transpose coverage, pivot uniqueness with
  survivors and level completeness against production functions in Verus.
  Exercise cancellation, stale predecessor, revocation and interrupted
  recovery independently. Existing pivot lemmas alone cannot certify repair.
