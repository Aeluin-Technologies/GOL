# Knowledge verification boundary

[The verification harness](../rust/proofs/knowledge.rs) imports
[the production kernel](../rust/src/knowledge_kernel.rs) by path. Run
`bash rust/tests/verify_ifc.sh` with the pinned Verus release. Both verification
units use `--no-cheating --compile`. The gate checks key theorem names,
production bindings, the absence of listed proof escapes and the verified
count. Counts include auxiliary obligations and termination checks. The
statements below give the scope of the guarantees. The [isolated Verus
job](https://github.com/Aeluin-Technologies/GOL/actions/runs/51878359386/job/160391704400)
at `0a0f1a4` reported 98 knowledge checks and zero errors. The isolated
branch omits the consuming modules. Its full Rust lint status therefore
cannot qualify an assembled release.

## Execution and mathematical refinement

The executable predicates operate on primitive Rust values. Every
`verus_keep_ghost` block in the kernel supplies a specification or proves a
bound. It never selects a different computation. Verus proves the following
decisions over their full machine ranges.

| Decision | Property | Consumer |
|---|---|---|
| `follows` | Exactly a satisfied body with a previously absent head | Certificate replay |
| `covers` | Nonempty producer interval included in consumer interval | Refined types and numeric ports |
| `bounded_product` | Exact Cartesian product if representable within budget, rejection otherwise | Expansion preflight |
| `coordinate` | Quotient and remainder with explicit rejection of zero width | Ground tuple enumeration |
| `precedes` | Strict topological rank increase | Operational edge validation |
| `within` | Half-open membership, including at a shared boundary | Valid-time filtering |
| `compatible` | Simultaneous nominal and dimensional agreement | Unit conversion |
| `exponent` | Addition or subtraction on one axis with rejection outside signed byte range | Dimension algebra |
| `product`, `shift` | Exact wide numerator arithmetic without overflow | Rational multiplication and affine origin shifts |

The remaining theorems use mathematical collections. The correspondence to
Rust relies on faithful containers, complete traversals and the input
validations described below. No separate proof-only engine is used to
certify production results.

## Finite positive completion

A rule carries its own 16-bit identifier, body set and head. A checked
snapshot has a unique record for every identifier. The relation
`valid` models the first pass of `deduction::verify` after exact scope and
identifier resolution. A step names a rule in the snapshot, every premise
is already known, and its head is fresh. `certified` adds the second scan
requiring closure under every rule, including disabled alternatives if
they become enabled.

* `sound_prefix` places every prefix in every model containing the facts.
  `exact_entailment` proves that saturated replay contains exactly the atoms
  common to all such models. In particular, a missing atom has the replay
  itself as a countermodel to positive entailment. This says nothing about
  the opposite evidence channel or about inaccessible input.
* `complete` constructs a saturated witness extending any valid prefix.
  Whenever the current set is not a model there is an enabled rule with a
  missing head. Firing it removes one distinct head from the finite budget.
  `head_budget` bounds this budget by the number of rules. `step_bound`
  gives the same bound for any valid trace. Thus a snapshot admitted at the
  4,096-rule limit needs at most 4,096 witness steps, even with recursion.
* `key_image` relates record sets to their exact identifier sets.
  `pinned_keys` derives uniqueness from successful single-valued lookups.
  `pop_one` proves that removing a record from a key-injective queue
  removes exactly its own key. `schedule_keys` proves exact key union
  on rescheduling. `alternative_supports` preserves both keys
  for enabled clauses with the same body and head. `same_supports` gives
  equality of enabled identifiers across certified traces. First witnesses
  may still differ.
* `unique_rank` proves uniqueness of the depth and rule key of every atom
  among two accepted canonical rankings over the same base, closure and
  enabled supports. Facts have rank (0, 0). Each derived atom has a witness
  with strictly shallower premises. Every enabled support bounds its head's
  rank from above by one plus the largest premise depth, breaking ties by rule
  key. Induction on the other ranking's witness depth gives both
  inequalities. This theorem compares valid rank assignments and does not construct
  them. It does not mechanically verify the GOLE byte codec,
  breadth-strata generator, sorted serialization or authenticity.

## Corrections and recursive invalidation

`revised_closure` takes a certified prior trace, any replacement fact set
and the exact finite program. Both a new incremental trace and a fresh trace
are constructed in the proof. Neither trace is a premise of this result.
`revised_under` generalizes the construction to every scheduler selecting
one member of each nonempty pending set. A concrete scheduler that picks
the smallest identifier satisfies this condition under faithful collection
semantics. No fairness hypothesis is needed.

1. `invalidate` constructs the least forward-closed superset of removed
   facts. The closure uses every body-to-head edge, including inactive
   clauses. This conservative cone may contain atoms that keep an
   alternative derivation. It is minimal among forward-closed supersets,
   not among sets of lost conclusions.
2. `retain` filters prior witnesses in order. It drops invalidated heads
   and heads now supplied as facts. Every kept premise is available when
   required. The exact starting set is the new base union the old closure
   outside the cone.
3. `dirty_cover` proves initial scheduling suffices. Every enabled missing
   head is in the cone or has a premise among newly inserted facts. Thus
   scheduling producers of affected heads and consumers of new facts also
   handles lost cyclic justifications and restored alternative supports.
4. `finish` maintains coverage of all enabled missing heads under an exact
   consumer index. Every effective pop spends a previously unused head.
   An ineffective pop strictly shrinks the pending set. The lexicographic
   measure therefore decreases even when a firing reschedules many keys.
   Empty pending implies closure.
5. The two constructed traces respect the program bound. Soundness and
   closure imply equality of their atom sets. Applying `same_supports`
   gives equality for all enabled named alternatives.

This models fact changes under one program. Rust separately checks the
tenant, program, exact rule map and immediate revision successor. An access
revocation requires a new access decision. It does not assert logical
deletion. Changes to program semantics require a new pinned evaluation.

### Indexing only prior supports for pure deletions

Let the prior base be `B`, the certified prior model `M`, and the entire
program `P`. Let `A` contain exactly those records of `P` whose bodies are
subsets of `M`. This includes enabled cyclic and alternative supports,
even those absent from the certificate. With unique rule keys,
`support_lookup` proves that selecting by the identifiers in the verified
support set gives exactly `A`.

For a new base `B′ ⊆ B`, `deletion_under` constructs two bounded traces.
The first calls `revised_under` with `A`, including for cone construction,
retained witnesses and consumer scheduling. The second calls `complete`
from an empty trace with all of `P`. Both are certified for **all** of
`P`. They have the same least model and the same set of enabled rule keys.
The first uses at most `|A|` witness steps. It can still require a scan of
the original program for verification.

The argument applies to every selecting scheduler and every certified
prior trace.

1. `replay_reindex` transports the old trace to `A`. Every prefix is
   contained in `M`, so every rule used by that trace is in `A`.
2. `M` still contains the smaller base and remains closed under `A`.
   Every valid prefix for the smaller base over `A` therefore stays
   within `M`. No rule outside `A` can become enabled.
3. `deletion_lift` transfers any trace certified over `A` back to `P`.
   Its full enabled record set is unchanged by that transfer. The
   ordinary equality results now apply on the complete program.

`Index::for_edit` checks fact inclusion and uses the full index after
any insertion, including a mixed edit. A previously disabled rule can
then fire. For example, with only `p → q` and an empty prior base, the
prior support set is empty. Inserting `p` requires the full program to
derive `q`. Filtering to previous first witnesses would also be unsafe
on pure deletions. If `p → q` and `r → q` both applied and the first was
the witness, deleting `p` must preserve the derivation via `r`.

The Rust verifier still receives the complete new snapshot. The
optimization changes neither scope and revision checks nor live
authorization and has no implication for a change in the rule map.

## Typed grounding and composition

`enumerate` and `represent` prove both inverse laws for the ordered
mixed-radix encoding, with the last variable varying fastest. All domain
widths are positive. The empty variable list has one substitution. The
division step uses the [Verus arithmetic library](https://github.com/verus-lang/verus/blob/main/source/vstd/arithmetic/div_mod.rs).

### Resolution of typed occurrences

The model follows the inverse checks in
[`rules/audit.rs`](https://github.com/Aeluin-Technologies/GOL/blob/8c67f93b84c01b39234a9c74404ba594eafb9f89/rust/src/rules/audit.rs)
on the assembled branch.
The caller supplies a single checked source clause and its corresponding
contiguous block of rule rows and origins. Names represent identities within
the clause. Constant values are their zero-based lexical ranks in their
own nominal domain. A variable key is distinct from a constant even if
their numeric representatives coincide.

`table_binding` concerns the table of distinct names only.
`typed_substitution` reasons about a source argument. Its value from the
nominal binding lookup must equal the corresponding decoded coordinate.
A constant is preserved. `repeated_occurrence` uses two distinct pairs
of literal and argument indices, including positions in one literal.
Repeated occurrences of a variable must have one nominal domain, one
in-range rank and the same value. Uniqueness applies to the table of
variables. No uniqueness condition is imposed on the occurrence sequence.
`repeated_witness` exhibits two different argument positions in the same
negative literal with one bound value, without any caller precondition.

`checked_binding` projects the map onto the ordered variable names and
derives a well-typed digit vector and its inverse rank. `lex_rank`
transports strict lexicographic order to rank order. `exhaustive_origins`
derives the exact rank of each origin from adjacent strict increases and
the cardinality check. The first and last ranks constrain every intervening
rank. There is no assumption that the generator emitted the right sequence.

### Correspondence between audit and execution

A dictionary row is a triple of predicate, polarity and ordered arguments.
`dictionary_inverse` derives lookup inversion from the audited positions
and equal rows for a sequence of distinct map keys. The inverse choice
is used only after existence is established. `matches_row` checks the
concrete row identity, polarity, arity, every constant and every binding
lookup without calling the semantic resolver. `match_resolution` proves
agreement with the independently defined mixed-radix interpretation.

The premises of `instance_check` mirror the two scans of `check_instance`.
For each literal there is a matching body key, and for each body key there
is a matching literal. The head has a separate row check. From these
checks, `exact_body` and `audited_instance` establish the exact key image,
including coalescing literals, and the precise head, predicate and polarity.
`faithful_premises` compares the conjunction with direct observation of
the decoded rows of any known key set. It uses no premise of exact image
or of complete knowledge. `audited_grounding` composes these properties
for each rank in the block with the expected rule identifier offset and
source clause name. `projected_subset` retains the separate abstract image
lemma. The audit proof derives the image directly without invoking it.

The trusted boundary includes parsing and matching the named source block
to the right rows, validating head safety and signatures, preserving sorted
map order and full iteration, and translating finite domain members to
ranks. Scope and polarity identity must be represented faithfully in the
row keys. The proof does not cover enumeration of unused predicates,
execution of the Rust audit loops, archive parsing or authorization.

### Types, interactions and control dependencies

`refinement_chain` proves transitive interval inclusion and membership.
`no_operational_cycle` proves strict rank growth of at least the number of
edges along every nonempty operational path. This excludes self-triggers
and longer cycles when every effective edge has been checked. Ontological
references and positive recursion need no operational rank.
`path_obligations` and `sink_authority` compose edge-local floors and
conjunctive guards along arbitrary finite paths, including data, dispatch
and control dependencies. Restrictions encode mandatory compartments,
guards and forbidden uses in distinct namespaces. The host must identify
the full graph, preserve a fixed name universe for complements, check every
edge and obtain fresh authorization. These lemmas do not prove graph
extraction, global inference of language types or runtime noninterference.

## Time and measurements

`interval_partition` proves exact adjacent partitioning without timestamp
subtraction. `historical_stability` proves that an append leaves applicability
unchanged at every already fixed prefix length. `no_resurrection` excludes
a replaced row at every later cut containing its replacement, independent
of both validity intervals. This applies to authenticated revision cuts.
A wall-clock query that includes all records tied at the cutoff can change
when another record with the same timestamp arrives.

`dimensional_admission` checks the nominal and dimensional gate and proves
that successful exponent addition is inverted by subtraction.
`affine_coordinates` proves coherent coordinate equality and round-trip
equality over exact fractions. The two positive scales and offsets are
expressed over one common denominator. Differences use zero offsets. The
result applies when exact intermediates fit. Catalog resolution, iteration
over all seven axes, GCD reduction, bounded denominator conversion, point
selection and complete recording-prefix computation remain trusted Rust.

## Remaining trust

The modeling boundary includes `BTreeMap`, `BTreeSet`, queues, iteration,
identifier resolution, rejection of duplicate keys, exact inputs and
construction of complete edge indexes. Verus proves transition properties
and total mathematical constructions. It does not verify the machine code
of the collection loops, allocator availability or elapsed execution time.
The compiler, verifier, standard specification library, solver, deployment
authority, cryptographic bindings, evidence storage and live permission
checks remain trusted. No certificate releases data or authorizes execution.
