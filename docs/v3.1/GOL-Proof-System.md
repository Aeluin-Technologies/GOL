# GOL evidence and independent checking

Draft 1 for review. Apply [P2 §§3, 5.3, 6, 9.2 and 10](../scalable-knowledge.md)
and retain [GOLE v1](../certification.md). This specifies claim coverage for
the proposed GOLE v2 root. It assigns no bytes or new public authority.
The [current sparse checker](../../rust/src/rules/sparse/checker.rs) already
replays final static joins. Extend its checked boundary to external evidence
without sharing optimizer indexes, revision state or asserted completeness.

## Claim binding

The requester supplies a trusted expected scope, exact profile and checker
pins, supported primitive versions, and a required set of claims. Each
claim names its subject revision, assumptions, dependent claims, evidence
relations and result commitment. Check exact correspondence to the approved
obligation graph, including transitive dependencies. Reject missing,
duplicate, cyclic, substituted or unrecognized obligations. A stronger claim
requires a checked implication or its own evidence. A valid proof for a
smaller partition cannot discharge the requested claim.

Use the P2 §9.2 commitment order and segment checks, including explicit
empty roots. Bind the input manifest to all active occurrence identities,
source revisions, domain members, history and empty seals. Reconstruct the
following canonical output relations as applicable. Require exact key and
value equality, including agreement on an empty relation.

| Relation | Logical key | Checked payload |
| --- | --- | --- |
| Atoms | Signed predicate and typed arguments | Base membership or derived depth |
| Witnesses | Depth and signed derived atom | Qualified rule and full typed assignment |
| Alternatives | Qualified rule and assignment | Head and ordered indexed body recovered from the pinned template, plus any required equality paths |
| Equality | Scoped nominal member | Representative, forest parent and raw edge occurrence when nonroot |
| Time | Revision line, cut, window and signed atom | Active occurrences, coverage, alternatives and support boundaries |
| Influences | Consumer, kind, site, group and ordinal | Exact source revision, role, use and obligations including control inputs |

For the [metric profile](GOL-Temporal.md#metric-lowering), prefix atom,
witness, alternative and equality keys by component and tick. Order components
and witnesses by that profile. For every shifted body position bind the
required ticks W, complete coverage and all matching ticks M with their
original supports and equality paths. Recompute W and M independently.
Apply descent and saturation below per component and tick. Local B includes
verified completed predecessor inputs and validated shifted relations at
local rank zero. Follow their proofs to earlier components. Only admitted
source rows are ultimate leaves. Unshifted programs keep global P2 ranks.

External decoding must preflight its own allocation and work quotas before
building checker columns. Verify canonical lengths, widths, signs, typed
membership, exact occurrence multiplicity, ordering and uniqueness before
inserting into maps. The internal helper assumes caller validation and
generator reservations. Never export it directly.

The semantic commitment binds the canonical logical result with its
declared pins. Check custody separately against actual prior generations,
controls, discarded candidates and execution dependencies. Comparing two
algorithms with different execution histories compares logical relations
under matched inputs and verifies each custody chain against its own history.
No private root doubles as a public identifier.

## Independent acceptance predicates

1. **Deduction.** Reconstruct base B from admitted occurrences. Check each
   typed row of candidate C. Require B ⊆ C, precisely the base rows at
   rank zero and one descending grounded witness per other row. Induction
   on rank gives C ⊆ lfp(T), where T adds B and all enabled heads.
2. **Completeness.** Enumerate all rule matches over C in an independent
   traversal. Every head must belong to C. Thus T(C) ⊆ C and lfp(T) ⊆ C.
   Check exact alternative keys, positions, depth minima and canonical ties
   per P2 §5.3. A rootless cycle can pass closure alone. Dropping an enabled
   consequence can pass descent alone. Dropping a second support can pass
   both. Run all three mutations.
3. **Composition.** Reconstruct the [installed plan](GOL-Composition.md)
   from approved contracts, alias classes and route roster. Check every
   mode and edge, ranks, protocol and flow. Omit a save callback from a
   submitted graph and require failure even if its ranks remain valid.
4. **Transition.** Given invariant I, exact predecessor s, operation c,
   permitted writes W and successor t, require I(s), guard(s,c), exact
   read bindings, allowed outcome R(s,c,t), I(t) and equality of all
   locations outside W, including key presence. Check the actual change
   set against W. Reject stale generations and changed command payloads.
   This checks safety of the step. Progress requires separate evidence.
5. **Provenance.** Resolve every influence to a scoped admitted root or
   earlier checked generation. Compare against the actual read and control
   trace, including previous authority, empty sources and rejected options.
   Check monotone IFC joins at every use. A shorter witness cannot remove
   an obligation. Require trusted mediation or verified confinement to claim
   trace completeness for foreign code.
6. **Temporal.** Reconstruct each head at the recording cut before validity
   filtering. Check the complete backward-expanded horizon, clock conversion,
   signs, equality, boundaries and alternative lineage against the discrete
   semantics of P2 §6. Reject a disjoint replacement that resurrects its
   predecessor, or any interval merge concealing a change of support.
7. **Migration.** Require the [declared mapping laws](GOL-Migration.md),
   old replay with original bindings, target validation and new replay.
   Label finite snapshot checks separately from universal preservation.
8. **Non-interference.** A run receipt checks scope and observed release
   conditions. A relational claim additionally needs the paired theorem
   below for the exact implementation and its operating assumptions.

Internally distinguish verified claims, invalid evidence, unsupported
profiles, denied release and incomplete work. Budget exhaustion, cancellation or missing
authority supplies no logical evidence. Release only an authorized result
or a fixed safe failure according to the host disclosure contract. Keep
partial pages and detailed failures private.

## Relational obligation

Let A be the full permitted projection and effective decisions for the
requested operation and permitted data at externally specified steps.
Exclude internal denials, invalidations, scan counts, cache and queue state.
For fixed operation, query, configuration and random tape, equal A histories
must yield equal visible transcripts. Include
rows, scores, order, pages, visible IDs, effects, errors, explanations and
logical budget outcomes. Couple random choices by visible keys and stage.
Private policy tokens and generation numbers may differ.

Relate states with equal visible inputs, remaining logical reservations,
pending public outputs and authorized execution state. Prove initialization
after admission before candidate generation, a stuttering step for hidden
changes, matching transitions and output for each visible step, and an
ordered current-authority gate before every transfer, stream chunk or
effect. Require progress under the same visible schedule to exclude a
hidden infinite stall. Fix per-scope queue capacity and guaranteed service
opportunities independent of hidden workloads. Compare foreign busy and
idle histories. A resulting visible queue denial violates the property
even with wall time excluded. Induction on matched steps then gives trace equality.
A cache hit must preserve the observable budget behavior of an equivalent
miss. Equivalence of one pair of replayed histories is a test of this law.

Mutate hidden hubs, documents, links, identities and foreign tenants before
candidate construction, during ranking, inference, checking and recovery.
Compare cold and warm transcripts byte-for-byte. Revoke a discarded source
between check and release and exercise both orders of the race. A revocation
ordered first blocks transfer. A prior completed transfer remains historical.
Test physical timing, shared capacity, storage and scheduler channels under
separate isolation assumptions. Without the required host fencing and
isolation, withhold the strong profile.

## Verification perimeter

Extend the [existing Verus boundary](../knowledge-proofs.md) through
[the production gate](../../rust/tests/verify_ifc.sh). Maintain a ledger
per obligation with theorem, executable function, abstraction relation,
assumptions, trusted calls, tested revision and checker output.

| Next proof family | Required bridge to execution |
| --- | --- |
| Sparse updates | Lift scalar pivot checks to complete occurrence enumeration over survivors and arrivals. Prove surviving witnesses, exact remaining supports, rank minima and saturation against independently rebuilt postings. |
| Types and time | Show admitted values retain source floors under substitution. Prove cut precedence and machine-safe window expansion against the discrete model. |
| Linking and effects | Prove complete route expansion relative to supplied bindings, rank increase on the union, frame preservation and monotone obligation propagation. |
| Evidence and migration | Prove exact directory coverage, path commutation under composition and custody retention across replay. |
| Paired execution | Bind public state projection, logical charges and matching release steps to production transitions under explicit host premises. |

Untrusted inputs include generated plans, solvers, indexes, stored pages
and proposed proofs. The trusted base includes the checked language
interpretation, verifier, remaining parsers and collections, arithmetic and
compiler/runtime assumptions, authenticated pins and snapshot authorities.
The host supplies completeness, policy enforcement, effect mediation and
durability. The verifier establishes no empirical model accuracy or actual
host compliance. Keep external solver proofs disabled until the translator,
fragment, original obligation binding and complete proof replay are checked.
Reject holes, unsupported steps and inconclusive results. A theorem count
alone cannot qualify an adapter.

## Implemented static replay boundary

The [in-memory verifier](../../rust/src/rules/sparse/replay.rs) supports one
claim family for [static GOLD v2](../gold-v2.md). The host supplies the exact
nine-byte GOLD requirement (version 2 and mask 7), authenticated scope,
compiler build, checker build and canonical program commitments. Reject
unknown masks and missing commitments. The static proof type fixes the
interpretation to signed tuple closure, canonical minimum-depth witnesses
and complete substitutions. It has no GOLE encoding.

After independent host admission, the producer uses
`SparseProgram::prove_static`. At verification the caller supplies the
expected pins, GOLD bytes and complete authorized input tuples again.
`StaticProof::verify` checks the bindings and reconstructs the typed
program under the independent digest. It preflights nominal membership,
base and derived row shape and logical reservations for rows and supports
before the separate source-order checker builds its columns. Verification
starts with fresh logical limits and never consumes generator indexes.
The candidate uses internal ordered maps. No external decoder accepts
untrusted lengths, order or duplicate keys. The verifier returns only
success or private failure. It provides no access to the candidate.

The scope pin must bind the full [admission envelope](../scalable-knowledge.md#3-admitted-universe-and-noninterference),
including occurrence identities, empty seals and historical obligations.
The host supplies the authorized projection to distinct tuples and verifies
binary identity and current authority. The checker establishes tuple-level
claims only. It cannot establish occurrence completeness, authenticated
catalogue coverage, live custody, release permission or recovery. P2
publication and portable GOLE v2 replay remain disabled.
