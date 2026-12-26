# P2 · Scalable knowledge and scientific foundations

**Design freeze for P2.1.** Independent mathematical and authority reviews
accepted the amended specification for in-memory analysis, evaluation and
checking. Publication of a project containing a sparse block remains forbidden
until format, replay and release gates pass. This text defines
acceptance criteria and proposed formats. Only the baseline section describes
the current implementation. No benchmark or proof result is claimed here.

GOL defines the meaning of types, statements, temporal cuts, typed operations,
evidence and release obligations. The Rust implementation owns checking,
compilation, deduction, replay and value validation. A host authenticates the
provided inputs, enforces policy and isolation, supplies storage and schedules
effects. A statistical solver, ranker or causal estimator supplies a typed,
versioned result under a declared contract. No service, inference library,
database driver or plugin runtime is a dependency of the semantic kernel.

## 1. Audit of the baseline

At `0900d918baa06eae6836a1427ee8aaa062c65d40`, the tree is
`8ea95af90f0e4ffc3dddd96fe8a5da98316eb42f`, identical to v0.3.0.
These observations concern source and tests, without a new runtime measurement.

| Boundary | Existing behavior and constraint | Implication |
| --- | --- | --- |
| Source and project | [Grammar](../rust/src/syntax/gol.pest#L6) recognizes three nested profiles. [Resolution](../rust/src/semantic/extensions.rs#L108) requires a local entity or relation anchor and limits the project to 64 profiles, 8 MiB total, one type universe and one plan sharing an anchor. A build lacking archive support rejects profiles. | Add an explicit opt-in construct. Resolve references and security ownership in the common project before compiling plans. |
| Ordinary and advanced types | [TypeRef](../rust/src/value_type.rs#L55) includes named values, wrappers, entity references and external types. [Compatibility](../rust/src/semantic/types.rs#L361) peels aliases and requires equal list bounds. [Shape checks](../rust/src/shapes/check.rs#L11) separately compute nominal subtyping, covariance, finite inhabitance and guard propagation. | These are different source capabilities. Sharing names or matching JSON cannot prove substitutability. |
| Relation instances | [Roles](../rust/src/declaration.rs#L70) have names, entity types and multiplicities. [Full validation](../rust/src/instance/check.rs#L40) checks the owner, fields and invariants. [Role validation](../rust/src/instance/check.rs#L177) rejects duplicate IDs within a role, checks bounds and emits typed references. Up to 128 references are collected. The host checks existence and key uniqueness. | Reuse the validators, preserve role identity and bind target revisions. No reduction to untyped pair edges. |
| Rule compilation | [Program](../rust/src/rules.rs#L148) parses, plans, expands, audits and encodes. [Planning](../rust/src/rules/typing.rs#L76) multiplies all argument and variable domains before seeing any facts. [Expansion](../rust/src/rules/expand.rs#L86) deduplicates coincident premises. [Audit](../rust/src/rules/audit.rs#L153) checks all origins. [GOLD v1](../rust/src/rules/wire.rs#L38) encodes the products. | The limits of 16,384 signed tuples and 4,096 ground clauses apply even to an empty input. Binary reachability over 16 constants requires 256 + 4,096 clauses. Changing only the engine cannot admit it. |
| Execution and revision | [Ground keys](../rust/src/deduction.rs#L17) use 16 bits. [Revision](../rust/src/deduction/engine.rs#L180) requires unchanged rules, program, tenant and an immediate successor. [Verification](../rust/src/deduction/checker.rs#L58) checks first witnesses then scans all rules for saturation and alternatives. | Preserve this oracle where representable. A new checker must establish closure without a materialized Cartesian program. |
| Time and evidence | [History](../rust/src/knowledge/history.rs#L330) limits one statement to 4,096 revisions. [Secured assessment](../rust/src/knowledge/protected.rs#L286) covers the entire supplied history including retired entries. [Grounding](../rust/src/grounding.rs#L16) assigns a fixed pair of atoms per statement. [The library](knowledge-standard.md) separates identity, quantity, evidence and operation. | Preserve historical ties, source occurrences and full security dependencies across paging. The standard's [revision invariant](../std/evidence.gol) also needs a new module version. |
| Composition | [Linking](../rust/src/composition.rs#L158) requires one schema pin. [Producer checks](../rust/src/composition/analysis.rs#L44) enforce one writer per internal port. Multiple predecessors already contribute to scheduling and flow. A [bridge](../rust/src/composition/analysis.rs#L216) requires exactly one read and one write. | Specify multiple named inputs and correlation semantics explicitly. A control dependency alone conveys no value. |
| Archives | [Writer](../rust/src/archive/writer.rs#L213) treats any nonempty extension map as knowledge. The [header](../rust/src/archive/container.rs#L86) accepts v1 content 0–2 or v2 content 3. [Opening](../rust/src/archive/reader.rs#L385) checks authority first and fetches protected blocks lazily. [Instance archives](../rust/src/archive/instances.rs#L20) bound rows and bytes separately. | An opaque P2 block inside v2 could escape notice until lookup, allowing a partial interpretation. Require an incompatible outer version and mandatory capability manifest. |
| Certificates and custody | [GOLE v1](../rust/src/certification.rs#L16) permits 4,096 two-byte steps. [Guard](../rust/src/certification/guard.rs#L162) joins partition, program, controls and previous flow before evaluation. [GOLP](provenance-pages.md) binds up to 8 MiB per manifest with scoped pages. | Page complete evidence, certify all enabled substitutions and retain historical authorization dependencies. A transport digest alone proves neither closure nor access. |
| Proof perimeter | [Verus gate](../rust/tests/verify_ifc.sh) imports the production predicates and checks named obligations. [Current guarantees](knowledge-proofs.md) include finite closure, deletion, grounding, order, conversion and temporal predicates. | Ordered collections, host completeness, permission snapshots, compiler correspondence and actual execution still need separate evidence. |

## 2. Research decisions

The references motivate tests and alternative implementations. They do not
supply GOL authority or measurements for this workload. Source links to moving
branches identify inspected implementations. Freeze exact revisions, build
flags, language fragments, distribution terms and dataset licences before
running comparative benchmarks.

| Approach | Decision and distinguishing experiment |
| --- | --- |
| [Soufflé synthesis](https://www.souffle-lang.com/pdf/cav16.pdf), [index selection](https://github.com/souffle-lang/souffle/blob/master/src/ram/analysis/Index.cpp) and [semi-naive translation](https://github.com/souffle-lang/souffle/blob/master/src/ast2ram/seminaive/UnitTranslator.cpp) | Plan by bound positions. Share prefix-compatible ordered indices, keep a deterministic portable plan and compare index bytes, probes and output with scans. Exclude native code generation and foreign functors from proof replay. |
| [Leapfrog Triejoin](https://arxiv.org/abs/1210.0481) | Stream matching prefixes for cyclic joins. Compare skewed triangles with binary plans. Worst-case join bounds concern the fixed conjunctive query, excluding recursion, history and proof storage. |
| [RDFox equality rewriting](https://arxiv.org/abs/1411.3622), [maintenance with equality](https://www.cs.ox.ac.uk/isg/tools/RDFox/2015/IJCAI/FullPaper/paper.pdf) and [Motik et al.](https://www.sciencedirect.com/science/article/pii/S0004370218307495) | Retain original terms, track equality evidence and rederive after splits. Compare cold, overdelete/rederive and backward support checks on diamonds, cycles and high-fanout classes. No claim of full OWL semantics. |
| [Differential Dataflow](https://www.cidrdb.org/cidr2013/Papers/CIDR13_Paper111.pdf) and [Rust arrangements](https://github.com/TimelyDataflow/differential-dataflow/blob/master/differential-dataflow/src/operators/arrange/arrangement.rs) | Separate update epoch from nested iteration, reuse scoped traces, charge compaction and lag. Never infer that progress or a negative weight grants access or denotes refutation. |
| [DBSP](https://arxiv.org/abs/2203.16684) and [recursive circuits](https://github.com/feldera/feldera/blob/main/crates/dbsp/src/operator/recursive.rs) | Use the difference of the integrated result as the reference semantics of a maintained view. Measure set thresholding and empty-to-present transitions. Share neither computation history nor authority across independent views. |
| [DatalogMTL](https://www.ijcai.org/Proceedings/2019/261), [finite materialisability](https://proceedings.kr.org/2021/59/), [MeTeoR](https://github.com/wdimmy/MeTeoR) and [DRedMTL](https://arxiv.org/abs/2511.12169) | Metric recursion may require periodic representations even with bounded intervals. Compare the finite common sublanguage to a discrete point oracle. Keep unconstrained temporal recursion and periodic inference outside the first temporal profile. |
| [Open Ontologies](https://github.com/fabio-rovai/open-ontologies/blob/main/docs/reasoning.md), [OWL profiles](https://www.w3.org/TR/owl2-profiles/) and [SHACL](https://www.w3.org/TR/shacl/) | Separate instance conformance, class reasoning and explanation. Report fragment and assumptions. A clash in a classical ontology engine cannot decide which observation to delete from a signed input. |
| [Paraconsistent reasoning](https://cdn.aaai.org/FLAIRS/2005/Flairs05-122.pdf), [provenance semirings](https://www.cs.ucdavis.edu/~green/papers/pods07.pdf) | Positive evidence for each sign, disjunction over derivations and conjunction over premises. Preserve a finite support graph in recursion. Keep execution custody separate from selectable explanations. |
| [ProbLog](https://arxiv.org/abs/1304.6810), its [grounding engine](https://github.com/ML-KULeuven/problog/blob/master/problog/engine.py) and [Scallop](https://arxiv.org/abs/2304.04812) | Model shared probabilistic choices explicitly. Compare exact world enumeration with weighted counting on tiny acyclic examples. Keep truncated differentiable provenance as model output. A top-k explanation cannot replace a closure certificate or reduce a flow label. |
| [Functorial data migration](https://www.sciencedirect.com/science/article/pii/S0890540112001010) | Test identity, composition, key and reference preservation on typed mappings. Require explicit evidence for information loss and inverse laws. No assumption that arbitrary application transforms satisfy them. |
| [SOSA/SSN](https://www.w3.org/TR/vocab-ssn/), [Web Annotation](https://www.w3.org/TR/annotation-model/), [PROV-O](https://www.w3.org/TR/prov-o/) and [Pearl](https://ftp.cs.ucla.edu/pub/stat_ser/r350.pdf) | Separate phenomenon, selector, activity, intervention, identification and estimation. Compare round trips with immutable source coordinates, changed time bases and explicit missingness. |

## 3. Admitted universe and noninterference

Let S denote a trusted envelope binding tenant, collection and audience,
workspace, installation, capability, owner, principal, full delegation
chain, operation, purpose, destination, policy epoch, a version vector of
source revisions and authority epochs, obligations by use site and target,
unique issuer namespace per source, deployed plan and fixed segment cut,
archive and dependency pins, schema, program, scientific model pins, complete
partition, recording cut, valid window, time basis, resource profile and
input manifest. A pin identifies a revision. Only a live authority can
authorize its use. An input source supplies a complete finite relation or
an explicit signed empty relation together with its authority, label, count,
version and integrity commitment. Empty relations, domain membership, absence
of a replacement, upper bounds, rejected alternatives and ordering decisions
are control inputs. A missing, partial or disallowed relation stops the
calculation without a logical answer.

The host constructs an authorized universe independently of hidden matches.
Never build a global index then remove denied results. A logical proof covers
its entire declared partition. A separately authorized projection has its own
scope, compiler binding and semantics. A denial on the original scope cannot
select that projection as an implicit fallback.

For every operation define the accumulated obligations O as the union of
all data, control and prior obligations. Join the corresponding flows using
the [existing lattice](gol_ifc.md), taking the maximum classification, union
of compartments and intersection of permitted purposes and destinations.
An explicit empty allowlist denies release. Preserve the actual producer
type and every guard through upcasts, transforms, selections and conversion.
A rejected observation poisons the computation. Account for the empty branch,
replay and final diagnostic. Verify clearance, concrete object permissions,
label flow and actual route before input transfer and again before every
write, model invocation or response. Require a host fence against policy
change through the effect's linearization point. The current callback API
alone cannot provide this distributed guarantee.

Use distinct admission, computation, verification and release states. Only a
verified model associated with the same admitted envelope can reach release.
The host owns storage and live authorizations through existing ports and a
bounded snapshot/page provider. Its untrusted generator supplies candidate
evidence. The independent Rust verifier has no side effects on the active
model until successful completion. Never cache a grant in a decoded archive.

For histories H and H′ with identical admitted data, controls, prior custody
and visible frontiers, every visible result, score, status, explanation,
ordering, cursor and budget outcome must agree at the same query and random
tape. This follows by induction on deterministic transitions using the same
admitted input, canonical keys and scoped budget. For opaque randomized
handles compare authorized decodings and distributions. This argument assumes
isolation of cache keys, model state, index statistics, domain ordinals,
progress and logical capacity. A hidden insertion must consume no public
slot or advance a public cursor. The host must provide independent reservations
even on physically deduplicated storage. Scheduler interference, wall time and
physical outages need separate controls and measurements. Without these
premises the strong profile cannot be offered.

## 4. One type universe, occurrence identity and migration

The compiler resolves ordinary declarations and advanced types into one
nominal graph. A declaration key includes qualified module, exact version,
kind, local name and enclosing owner if applicable. Bind it under the
authenticated project and exact import pins. A role key includes its
declaring relation and member name. A type application includes constructor
and ordered argument keys. Encodings use project-local references internally
to avoid self-referential archive digests. Cross-project references include
the external generation. Reject ambiguous imports and identical spellings
with conflicting definitions.

1. Reuse nominal resolution, alias checks, value cycle rejection and existing
   role validation. Intern primitive, nominal, option, bounded list, enum,
   record, sum, refined scalar, interface, closed application, entity reference
   and approved external type nodes. An alias retains its authority even when
   its value normalizes to the target.
2. Write T ≤ U only if every admitted canonical T value satisfies U and
   substitution preserves its source restrictions. For read-only records
   require declared ancestry, every required field, covariant values and no
   weaker invariant. For a closed variant, every possible tag has a compatible
   payload and the declared nominal relation. For integer ranges use interval
   inclusion with the same nominal base. For immutable bounded lists require
   element inclusion and producer bound ≤ consumer bound in the new profile.
   Mutable positions, business keys, references and unverified external
   types are invariant. Operation inputs are contravariant and outputs
   covariant under equal or stricter obligations. Keep v1 equality of list
   bounds and v1 wire interpretation unchanged.
3. Reuse shape productivity and dispatch-floor analysis across modules.
   Reject inheritance cycles, infinite unboxed layouts, expanding generic
   instantiation and open type variables at publication. Recursive sums need
   a finite constructor, checked depth and size. Never infer compatibility
   solely from a structural match. For an invariant implication outside the
   decidable fragment require an independently checked mapping or reject.
4. Instantiate one compiled validator for instance fields, role endpoints,
   rule signatures, operation ports, source projections and migration results.
   Apply the existing exact dimension and quantity-kind checks. A physical
   vector or score with an identical encoding in two models is not inherently
   interchangeable. Validate bytes, source tag, complete definition pins,
   binding and controls before exposing a value.

An occurrence key is (tenant, issuer, assertion ID, revision, role key,
ordinal). Occurrences have distinct identities even when a target is repeated
in another role. Preserve ordered role positions. For a set-valued role
validate unique targets and assign ordinals by canonical target order.
Legacy role vectors retain their original positions and per-role uniqueness.
Any repeated target within one role requires an explicit new sequence profile
and a distinct occurrence ID. A binding includes the target key, expected
type and addressing mode. Resolve a stable reference to a pinned revision
at the cut. Reject foreign, missing or unauthorized endpoints and incomplete
mandatory roles as one tuple. No equality rewrite changes an occurrence,
ownership key, permission target or raw endpoint.

A migration M from schema A to B is a versioned finite typed mapping of
declarations, fields, roles, predicates, defaults, units, clock domains and
reference keys plus a checked value transform. Declare its domain precondition
D, failure cases, inverse if any, preserved query fragment Q, key map k and
authorized destination. For every admitted x satisfying A and D require

```text
B(M(x))
ref_B(M(x)) = k(ref_A(x))          for every retained reference
q_B(M(x)) = map_q(q_A(x))          for each promised q in Q
O(M(x)) ⊇ O(x)                    and Flow(x) ≤ Flow(M(x))
N(M(x)) = x                        when an inverse N is claimed on D
```

Equality is semantic equality at the pinned types. Require injective key
maps on the migrated scope, commuting reference paths and explicit accounting
for every dropped field. A reversible interchange also checks M(N(y)) = y
on the declared target subset. Exact rational affine conversion checks kind,
dimension, point/difference and representability at both ends. Partial maps
quarantine rejected values without publishing partial referential closure.
Lossy maps produce derived evidence under new keys, retain prior custody and
cannot replace the source for replay. Prove mapping laws compositionally for
approved primitives. Bounded examples alone cannot certify arbitrary code.
Stage an authenticated snapshot, check source and target constraints and
fingerprints, reconcile every target and predecessor, recheck authority and
switch the publication atomically under its expected prior epoch. Keep old
pins and replay until a tested rollback or compatible reader exists.

## 5. Signed, sparse deduction

### 5.1 Program and truth domain

Add `sparse_rules Name on Anchor { … }` alongside the unchanged [rules
grammar](rules.md#syntax-and-types). The first release accepts its existing
finite declaration syntax. Keep source, name, variable, body, arity and
per-enumeration bounds. Remove the need to enumerate all tuples and rules
in this opt-in representation. Separate common well-formedness checking from
the eager preflight. In particular inspect every signature for unknown domains
even when the predicate occurs in no clause. Reject duplicate declarations,
missing input predicates, programs without clauses, input predicates in a
head, empty bodies, repeated source literals, unknown
constants, head variables absent from the body and mixed nominal domains.
Initially admit only one epistemic kind per program and linked dependency
closure. Reject mixed kinds even through intermediate predicates and
aliases until kind checking and explicit projections are proved sound.

A later versioned capability adds a domain declared by a pinned finite key
type and a required input collection. The authority supplies all admitted
members at cut r, including an explicit empty domain when permitted. Dynamic
keys are typed, canonical and scoped. A value mentioned by a rule constant
must remain in its domain. Every external fact, query and substitution must
resolve under this exact manifest. An unknown key is an invalid request.
A known key with no supporting tuple can have an unknown answer. Do not
derive domain membership by scanning other collections, issue stable IDs
from traversal order or allocate a domain from the ambient tenant. Validate
insertions, removals and changed facts in the same revision. Authenticate
membership changes with old and new roots. Never reuse an ordinal outside
its dictionary. Bind witnesses by typed keys or by a checked dictionary
inverse. Allow no function symbol creating fresh terms during evaluation.

For each predicate p with argument domains D₁ to Dₖ let its logical carrier
be {+,−} × D₁ × … × Dₖ. This product is a mathematical set. Its sparse
implementation stores the admitted keys and realized tuples. Define B as
the set of signed atoms with at least one active, admitted extensional
occurrence. A negative literal is an explicit refutation. For a finite
positive signed program R define

```text
F₀ = B
Fᵢ₊₁ = Fᵢ ∪ { hθ | (h ← b₁,…,bₖ) ∈ R, θ well typed, all bⱼθ ∈ Fᵢ }
F* = least fixed point above B
U  = { (rule key, θ, indexed body occurrences, hθ) | all bⱼθ ∈ F* }
v(p,t) = (1[(+,p,t) ∈ F*], 1[(−,p,t) ∈ F*])
```

The evidence order is componentwise, its join is Boolean OR per coordinate,
and explicit sign reversal swaps coordinates. Values 00, 10, 01 and 11 mean
unknown, supported, refuted and conflicting. A conflicted positive atom still
matches a positive literal. No rule follows from contradiction alone. No
negation by failure, arbitrary classical implication, contraposition or
closed-world inference is implicit. Facts about a hypothesis require a
predicate declared for hypotheses. They cannot discharge an observation
premise. Each rule is monotone in this order. A strict round adds at least
one signed atom, so at most the sum of carrier sizes can be strict. Avoid
forming this bound in machine arithmetic. Enforce independent realized-work
budgets. An exhausted calculation has no four-valued result.

### 5.2 Indexed joins and selective instantiation

Assign canonical occurrence positions by the checked rule's canonical body
order. Keep the mapping back to authored occurrences and source spans in
separate diagnostic metadata outside semantic bytes. Generate a join plan
using constant and already-bound argument positions, including repeated
variable checks within one tuple. Choose ordered indexes by access patterns,
sharing prefix-compatible permutations within one admitted view. A candidate
probe is only an optimization. Verify sign, predicate, full type, constants,
equalities and every position before extending the binding. Carry both raw
occurrences even if two distinct source literals instantiate to one premise.
Conjunction for entailment is idempotent. Named rules and different
substitutions remain distinct supports.

Process the whole program synchronously first. Let Δ₀ = B, F₋₁ = ∅ and
Δᵢ = Fᵢ ∖ Fᵢ₋₁. For each nonempty body and each pivot j join

```text
positions < j from Fᵢ₋₁, position j from Δᵢ, positions > j from Fᵢ.
matchesᵢ = union of these joins over all rules and pivots
Δᵢ₊₁ = heads(matchesᵢ) ∖ Fᵢ
Fᵢ₊₁ = Fᵢ ∪ Δᵢ₊₁
```

Emit the support for every match, including known heads. Deduplicate heads
before forming Δᵢ₊₁. The first position whose value was introduced in the
latest round is unique. Thus every enabled substitution is emitted at the
first round in which all premises are present, including simultaneous arrivals,
self-joins and coincident ground premises. Exhaust the last nonempty delta
even if no fresh head is expected. Continue until the next delta is empty.
An optimization by strongly connected components must explicitly seed
clauses whose bodies lie entirely in completed predecessor components.
Changing join order cannot change occurrence identity or proof order.

The base profile instantiates only substitutions matching actual facts.
A future query-directed profile may narrow the obligation to a declared
goal. Construct the backward demand closure from **both** signs of the
query. For each matching head, propagate bound arguments through all possible
body occurrences, retaining unbound positions as wildcards and considering
every rule and legal continuation. A conservative predicate-level closure
with full relations is sufficient. Verify the closed demand set independently
or fall back to complete evaluation in the same authorized scope before
claiming success. Bind the goal and restriction in the certificate. No
whole-model export, unrelated negative answer or deletion of security
dependencies follows from a goal-specific proof. Never use vector top-k,
time budget or a probabilistic filter as a logical completeness criterion.

For a fixed program with N realized atoms, J candidate probes, A enabled
substitutions and Bₒ emitted body occurrences, ordered maps cost roughly
O((N + J + A + Bₒ) log(2 + N + A)) comparisons for a fixed number of
indexes and bounded keys, excluding plan setup, serialization and replay.
Count failed joins and scans in J. With c indexed permutations, resident
state is O(cN + A + Bₒ) records before paging. Binary intermediates can
be quadratic and transitive closure over a dense graph can have cubic
supports. A sparse plan does not guarantee a small answer. Preflight bounded
sources, bytes, tuples, indexes, substitutions, page counts, candidate
probes, iterations, deadlines and cancellation before spending resources.
Use deterministic logical budgets per admitted scope, checked arithmetic
and no partial publication. Spilling uses protected host storage with
scope-specific limits. Evictable indexes cannot be independent truth stores.

### 5.3 Independent verification and canonical proof

Check the admitted inputs and resolve every key against the validated
program and immutable source manifest. Verify the proposed finite derived
set by a strictly increasing derivation depth from B. Each first witness
has a declared rule, complete typed substitution, exactly the source body's
occurrences, premises at smaller depth and the claimed fresh head. The
checker reconstructs occurrences from the source template. No unauthenticated
row supplied by an engine may enlarge B.
Require F = B ∪ {heads of steps}, exactly one step per atom in F ∖ B,
no step for a base and integer step depths in [1, |F ∖ B|]. Order U by
rule key then lexicographic assignment in canonical variable order. Each
key determines its complete indexed body and head through the template.

Then independently enumerate all matching substitutions over the proposed
final relations. Use a separate source-order backtracking join with its own
indexes derived from those relations, no optimizer or generator delta state.
Check every resulting head is present and compare the entire support relation
against the canonical submitted stream, rejecting missing, extra and duplicate
entries. The witness induction gives F ⊆ F*. Saturation with B ⊆ F gives
F* ⊆ F. The equality check for U is stronger than truth equality. A proof
of one path cannot certify absence, completeness or all alternatives.

Canonicalize first witnesses using minimal depth (base 0, otherwise one
plus the minimum over enabled rules of the maximum premise depth). At a
fixed minimal depth choose the least rule key and lexicographic typed
substitution. Sort steps by depth then signed atom. The verifier checks the
minimum and tie using the complete support stream. A cycle cannot supply
its own finite first witness. Different execution schedules, joins and
page fetch orders must yield identical semantic proof bytes under identical
pins. Distinct custody histories may still have different execution receipts.

### 5.4 Revisions, alternative supports and equality

A batch at revision r + 1 declares its exact predecessor and stores signed
changes in occurrence multiplicity. For a finite relation X, require

```text
Xᵣ₊₁ = Xᵣ + δX                       nonnegative final multiplicities
Bᵣ(t) = 1[Xᵣ(t) > 0]                 per signed tuple
δF = 1[F*(Bᵣ₊₁)] − 1[F*(Bᵣ)]         pointwise integer difference
```

Occurrence IDs forbid replaying the same insertion twice or removing a
missing source. Two independent assertions supporting the same tuple keep
two provenance leaves. A multiplicity change leaving B fixed still changes
the input commitment and may affect explanations and flow. Keep every enabled
rule edge and reverse premise index. From newly absent base atoms walk
the old enabled edges forward and tentatively remove all reached derived
heads. Retain unaffected facts, reseed remaining bases and propagate all
insertions. Rejoin every possible producer of a dirty head against surviving
premises, including unchanged ones, then saturate. Recheck supports whose
heads survived. A surviving witness with no affected premise is sound by
induction on its old depth. Every lost witness either uses a deleted atom
or depends on such a witness and is in the forward closure. Rebuilding to
closure establishes equivalence by section 5.3. Recompute the entire admitted
cut if indexes, temporal dependencies or dictionaries are incompatible.
Recanonicalize witnesses and downstream descendants even when δF = 0.
Adding a shortcut may lower their depth or change a tie without changing
membership. Recompute all witness ranks until an incremental proof covers this.
Never reinterpret a revoked grant as δX.

Keep authoritative equality in a distinct typed relation. Statistical
co-reference, similarity, causal association and a shared identifier string
cannot insert equality. The first profile allows only explicitly authorized
equality assertions over one nominal identity domain. No equality-generating
recursive rule or equality between schema symbols is admitted. Let E be the
active positive edges at one temporal slice. For each e in E retain every
original evidence occurrence. Define ≡ as reflexive, symmetric and transitive
closure of E on admitted keys. Use the least canonical scoped member as
representative for positions explicitly marked substitutable. Preserve
original keys and signed assertions in the ledger. Rewrite query constants
and rule constants in those positions consistently. Require the same equality
mode at all occurrences of a variable. Evaluate all other positions by exact
identity. A support additionally references raw-to-canonical evidence and a
checked path for each substitution that used equality.

An explicit negative equality is counterevidence. Report a conflict if
its endpoints have the same representative. The designated positive channel
continues to support substitution within that profile. Irreversible actions
depending on a conflicted equivalence require a separate policy decision.
No contradiction collapses another class or affects permissions. Reject
duplicate role IDs on the original instance under its declared contract.
Equality cannot merge role occurrences or grant access to another endpoint.

On deletion, recover the full affected old components and any new components
joined by additions. Recompute connectivity on the final admitted edge set,
retaining isolated keys. Verify each component with a spanning forest of
actual edges and check every active edge's endpoints share a class. Together
these establish both inclusions. Root each tree at its least member and
replay breadth-first with a FIFO queue, marking at discovery. Visit neighbors
by increasing canonical key and break parallel edge ties by least complete
evidence occurrence key. The checker reconstructs that exact forest.
Initially recompute cold on any equality edit. A later optimization must
invalidate every rule whose rewritten constant changes on merge or split
even with δB = 0. For B = {P(a)}, a < b and Q(a) ← P(b), merging a ≡ b
enables Q(a) without changing B. Splitting removes it. Re-key affected
facts and constants, preserve
parallel supports and run deletion plus insertion maintenance through all
consumers. A split can require a full rebuild. Compare against exhaustive
pair closure after each edit, including removal of a redundant bridge,
the final bridge and a negative equality. A single destructive union-find
without source edges cannot satisfy this contract.

## 6. Bitemporality and metric reasoning

A timeline pin declares tick unit, epoch and clock conversion. The first
profile uses signed integer microseconds on one timeline. Represent an
instant t as the singleton {t}, a period as [a,b) with a < b, and an open
end as a tag. Do not compute a successor of the largest machine integer.
Unknown time may be retrieved under an explicit undated policy and cannot
satisfy a certain-time premise. Production and recording have distinct
types with production ≤ recording. Causally closed recording cuts refer
to an immutable manifest and ordered commit position, including a tie
breaker where necessary. A change at one commit has at most one successor
per line, a checked predecessor and one idempotent transaction identity.
In a History v1 migration every assertion without `replaces` starts its
own line even for the same statement. Follow local predecessor links within
that history, preserve revision order at ties and reject orphan withdrawals.

Select the latest revision of each line at that cut **before** valid-time
filtering. Ignore tombstones. A replacement with a disjoint valid period still
retires the prior version. Model partial corrections as a single transaction
retiring the old line and inserting checked residual and replacement segments.
Preserve separate conflicting lines. At each tick derive F* on exactly the
active signed bases, equality and participants. Intersect premises in time.
A returned interval may coalesce adjacent slices only when the fact, source
lineage, alternatives and security projection agree. An instant inside a
period participates at that tick alone. Maintain point overrides without
silently filling an adjacent gap.

For a later bounded metric profile, fix a finite requested horizon H and
finite nonnegative integer offsets I = [l,u], l ≤ u. A is a signed literal.
Allow operators only on such literals, with no external negation. Define past existential
PᵢA(t) iff some d in I has A(t−d), past universal HᵢA(t) iff every such d
has A(t−d), and future operators using t+d. Bounds outside the machine
timeline fail. Require authorized and complete coverage of the entire shifted
input horizon before either result. Do not trim at a window boundary or
treat a missing source as false. Prohibit nonzero shifts within a recursive
component in the first metric release. Propagate required horizons backwards
through the resulting component DAG, using the union over all consumers.
Disallow future operators for online prediction unless every input is
available by its forecast origin and the task explicitly permits it.

For A true over [a,b), the past existential contributes [a+l,b+u).
The past universal over one continuous component contributes [a+u,b+l)
when nonempty. For universal truth, first compute coverage across all
alternative source intervals, preserving where the evidence changes.
Use the union's connected components for the truth calculation. Never
require one individual witness to cover a union. Retain the full source
coverage explanation. Compute only over the requested domain. Check all
bound arithmetic in widened coordinates. An input edit on E changes only
candidate past outputs in E + I and candidate future outputs in E − I,
before propagation through other rules. Compare optimized interval sweeps
with tick-wise replay and the cold history at each prefix. Full dense-time
DatalogMTL, periodic extrapolation and unbounded shifting feedback remain
unsupported and rejected.

## 7. Standard library and independent scientific engines

Publish new exact versions of the affected standard modules. Keep the four
existing 1.0.0 sources and operational decoders byte-stable. New standard
sources must live beside [the existing sources](../rust/src/knowledge/standard/),
be distributed with the crate and imported explicitly. Supply a separate
versioned source set, without changing the existing four-element API.
The following names describe the proposed module families. Their records,
operation signatures, Rust validators and canonical projections must agree.

| Family | Required semantics |
| --- | --- |
| `gol.foundation`, `gol.measurement`, `gol.evidence`, `gol.operations` | Typed origin, role, assertion, revision line, temporal coordinates, quantity, procedure, evidence kind, control manifest and operation. Replace the fixed history length assumption with authenticated append segments and checked predecessor order. Preserve existing scalar and unit validators. |
| `gol.media` | Immutable artifact and rendition, extraction procedure, selectors for text, page region, image region, timestamped video and audio samples, source extent, alignment, coordinate frame, observed property, uncertainty and missingness. |
| `gol.association` | Occurrence-to-occurrence link, metric family, compatible encoder space and revision, direction, score range, transform, neighborhood, temporal eligibility, normalization and approximation contract. |
| `gol.hypothesis` | Candidate identity or latent n-ary relation, ordered role bindings, scope, exclusion group, hard constraint, alternative hypotheses, observed inputs, decision loss, review, supersession and withdrawal. |
| `gol.probability` | Outcome space, random variable, categorical distribution, joint or marginal belief, dependence group, observed conditioning set, model and calibration pins, exactness, uncertainty and convergence diagnostics. |
| `gol.causality` | Variable, domain, unit, lag, structural mechanism, exogenous inputs, assumptions, intervention, estimand, identification record, estimate and sensitivity evidence. |

**Media.** A text selector specifies a half-open range over a pinned encoding,
normalization and offset unit. Check UTF-8 boundaries for byte selectors.
A page or image region names the frame, orientation, dimensions and transform.
An audio or video interval names a track, origin and exact rational tick scale.
Validate containment, monotonic alignment and representable conversion.
Do not infer time solely from frame number at a variable frame rate. A
derived passage references its source, extraction revision, ordinal and
selector. Equal text at two places has two occurrences. A cross-modal match
is a separately revisioned result and its lineage includes the aligner.

**Evidence kinds.** Distinguish an observed value, asserted claim, certified
deduction, association score, probability, hypothesis, decision, prediction,
causal mechanism and intervention. A rule can explicitly reason about the
existence of such a result while preserving its type. No implicit cast to
truth, identity, equality or causal effect is defined. Result validity,
empirical accuracy, proof validity and permission to release are separate.
Portfolio or customer-specific scoring and thresholds stay outside the
library. GOL checks the approved operation contract, result type, provenance
and applicable constraints without implementing an engine's training loop.

**Probability.** Require a nonempty finite support for a categorical result,
one typed value per outcome, nonnegative finite masses and total one. Exact
rationals use checked arithmetic. For approximate masses the admitted numeric
profile fixes a maximum absolute normalization error, summation order,
precision and handling of rounding before evaluation. Reject values outside
[0,1], violated bounds, undeclared states and missing alternatives. A selected
subset must declare its excluded mass or carry a distinct incomplete result
type. Densities, logits, distances and confidence intervals are separate
types. Never silently renormalize an incomplete result. A zero-probability
conditioning event cannot define a posterior. Verify marginal consistency
against available joint tables by summation. A marginal alone does not
justify a joint decision or a pair probability.

For a finite joint distribution w on worlds Ω the exact evidence probability
of A given E is Σω w(ω)1[A∧E] / Σω w(ω)1[E] when the denominator is positive.
Two proofs A∧B and A∧C with three independent fair choices have union mass
3/8. Summation gives 1/2 and independent proofs give 7/16 incorrectly. Preserve the
shared choice identity. A truncation, approximate belief, model score or
top-k provenance is a separately labelled result, never a proof of all
alternatives. A normalized statistical output can be inaccurate. Calibration,
loss and distribution shift require external measurement.

**Identity and relations.** A new singleton has one canonical representation.
An unanchored block of size at least two uses exactly one shared latent key
defined by its ordered admitted membership and hypothesis scope. A persisted
latent anchor can explain a singleton. Noise creates no identity. A relation
candidate has its own occurrence key, participant roles and temporal extent.
Conditional choices sharing observations must declare their dependence and
feasibility constraints. A merge decision cannot mutate source IDs or
produce equality without a separate approved assertion.

**Causality.** A mechanism specifies typed parents, lag convention, function
or model reference, domain and declared exogenous dependence. In the first
acyclic profile require a topological order within one time slice and strictly
past inputs for delayed feedback. An intervention replaces a selected
mechanism under an explicit regime. Conditioning on a measured value and
intervening on it are different operations. An estimate references a declared
estimand, identification status, assumptions, method, population, cut,
uncertainty and supporting evidence. If identification is unavailable return
that state. A value alone cannot upgrade the status. Distinguish proposed
mechanisms, identified effects and simulations. Never grant actuator access
through any of them.

## 8. Contribution linking and execution

The embedded GOLM describes static interfaces, required contributions,
constraints and local declaration references. It contains neither its own
archive digest nor deployed installation identities. After publication the
host binds exact installation and capability revisions, archive digests,
authority epochs and concrete port assignments in a separate deployed plan.
Verify that plan against each static contract and pin its digest in S.
Never write this downstream digest back into a contributing archive.

Preserve one writer for each concrete port. Multiple producers write distinct
named, versioned contributions to a logical relation. The declared relation
owner supplies a finite contribution interface and permits a closed set of
installations and producer contracts. Bind the exact set and each contribution
key in the linked plan. An absent mandatory producer is a failure. A declared
empty input requires a complete empty snapshot. Removal, replacement or a
changed contributor set invalidates the plan until relinked and readmitted.

Distinguish three graphs.

* The publication graph pins exact interfaces. Move common declarations to
  an independently published interface when two plugins contribute to each
  other. Link against that version without circular publication imports.
* The logical graph allows mutual positive recursion within a closed typed
  component. Evaluate it as one fixed point under the union of input and
  control requirements. It cannot issue effects.
* The expanded action graph includes every concrete writer-to-reader edge,
  explicit order, transformation, scheduler trigger, callback and alias.
  Require a strictly increasing topological rank on every immediate edge.
  A producer A.capture feeding B.review feeding A.save is legal. Feedback
  into A.capture in the same epoch is rejected. A prior-state read must
  address an immutable earlier revision with separate admission. A retry
  of the same idempotent command cannot create a new logical edge.

A join contract declares distinct named inputs, key projection paths and
one common nominal key type, event-time relation, grouping and multiplicity,
output layout, merge mode, completion bounds and guard set. For k complete
relations Rⱼ and key maps Kⱼ define an inner join as the ordered tuples
(x₁,…,xₖ) with xⱼ ∈ Rⱼ, all Kⱼ(xⱼ) equal and temporal constraints satisfied.
Use exact identity unless the declared key is equality-enabled. Preserve
each contribution occurrence. A union keeps producer identity even when
payloads coincide. For a functional input reject duplicates. For an explicit
many-to-many join preflight the product of matching group sizes with checked
arithmetic and charge probing costs even when no match is returned.
Do not implicitly choose the latest, first or highest scoring producer.
A left join or absent result requires a typed optional output and a
completeness witness for the missing side. Reject unsupported modes.

A transform has one immutable product of named inputs and a typed output
record. Resolve producer → port → argument and result → port → consumer
using the common type graph. Check mandatory guards, declared units,
partiality, missingness, preconditions, postconditions, determinism and
implementation identity. Approved pure built-ins can project, rename,
construct tuples and perform checked unit conversion. A foreign transform
is a separate authorized operation with validated input and proposed output.
A type proof alone does not establish functional correctness. Unknown paths,
field omission, unapproved fan-in, implicit conversions and writes through
aliases all fail linking.

Each invocation binds the plan, installation vector, cut, key, window and
ordered input occurrence manifest. All contributing checkpoints and empty
seals must match that binding. Propagate every predecessor's flow and
obligations including controls. A control-only edge gives no payload.
Close a window only when all source frontiers establish completeness.
A timeout or revoked input cannot become an empty row. A late update starts
a new revision with lineage. The host checks cancellation, fences attempts,
retains authenticated inputs through recovery and publishes outputs with
the new frontier atomically. No partial effects on one parent's arrival.
With V actions and E expanded edges, topological scheduling takes O(V+E)
with a queue, plus ordering costs for deterministic ties. Materialized
ancestor sets can be quadratic. Budget closure and policy propagation
separately from join output.

## 9. Compiled formats, durable evidence and downgrade protection

### 9.1 Mandatory negotiation

Introduce GOLC version 3, content 4 for P2 definitions. Keep the 64-byte
little-endian [outer framing](gol_archive.md#container-format-v1), directory,
bounded ranges, authority record and independently trusted header pin.
A P2 compiler must choose v3 whenever any declaration, imported capability,
validation requirement or operation needs P2 semantics. Never encode a
required new constraint as optional metadata inside v1 or v2. Retain the
legacy byte stream for unchanged legacy projects. A P2 definition that also
contains a v1 program still needs a v3 reader.

Before making a definition usable, validate a mandatory authenticated root
record identifying the compiler profile, required capability versions,
declaration universe, exact dependencies, owner-to-profile map, security
contract and typed block commitments. Every referenced block has an exact
kind, owner, name, format version, logical size and digest. Require its
directory binding to agree. Reject unknown capabilities, unlisted semantic
blocks, missing owners, duplicate keys, ambiguous tags and unsupported
combinations. Check the manifest coverage at publication and at opening
with a bounded directory audit or an equivalent authenticated catalogue
proof. A reader that cannot check this fails before ordinary symbol lookup.
Keep protected payload decoding lazy behind the existing live route. No
capability, manifest, hidden name or count is public merely because the
reader checked it. Never authorize a request through a fallback reader.

The v0.3.0 header check rejects version 3 before decoding extensions. Test
this actual reader against a newly published fixture, including an ordinary
symbol unaffected by the new block. Also test a recomputed header pin on a
mismatched version/content pair and a v2 envelope with a P2 payload against
the new reader. An old reader cannot be retrofitted to detect all such
disguised payloads. Therefore the trusted publisher must bind the required
profile independently with the archive pin, forbid a downgraded container
and fail activation with any incapable serving reader. Never trust a profile
selected by the artifact itself. Exercise local, cached, remote, export and
parser-free builds. Reject a P2 source in a parser-only build lacking
semantic support rather than silently dropping the extension.

Every open variant, including a warm cache hit, remote range read and
export, requires the independently authenticated minimum profile alongside
the pin. Validate it before returning even an ordinary symbol in a mixed
archive. Include the minimum profile, reader capabilities, authority and pin
in cache identity and recheck live access. Reject a repinned v2 envelope
with its manifest stripped and a cached reader of the wrong profile.
Reject all instance snapshots requiring P2 until an incompatible instance
format binds the profile, exact definition generation and validation rules.
In particular a v1 instance carrying the digest of a v3 definition must
fail on write, load, cache reuse, replay and export. A matching digest
cannot upgrade its semantics. Exercise this refusal with authenticated
fixtures, including an independently required P2 profile on a legacy route.

| Proposed encoding | Authenticated content |
| --- | --- |
| GOLD v2 | Canonical typed rule templates, signed signatures, ordered occurrences, static declarations or dynamic collection descriptors, compiler feature vector and checkable plan metadata. No fact-dependent Cartesian expansion. |
| GOLT v2 | Resolved unified type graph, nominal roles, invariants, migration mappings, layout descriptors, dispatch closure and security floors. |
| GOLM v2 | Linked interfaces, exact contributor contracts, product inputs, joins, transformations, data/control edges, ordering constraints and effective requirements. |
| GOLE v2 | Certificate root with scope, checker profile, domain and input manifests, active occurrence relation, equality partition, temporal coverage, closed model, first witnesses and complete support commitments. |
| GOLP v1 | Existing scoped transport for each bounded segment. Large relations use a new verified directory of segments. No change to v1 page or byte limits. |

Give each new inner record a distinct typed prefix, explicit version, fixed
field order, canonical key ordering, checked counts and length-prefixed
variable fields. Use big-endian unsigned lengths inside these new profiles.
Reject unknown variants, nonminimal representations, unconsumed bytes,
out-of-order records, overflow and excessive depth before allocation.
Validate compiler products against source-independent structural invariants
and reconstruct trusted logical definitions on read. Plans are hints that
must pass access-path, occurrence and binding checks. Freeze exact layouts,
domain separators and byte fixtures with independent readers before activating
each capability. Reserve no silent extension or implicit minor-version default.

### 9.2 Evidence directory and replay

Commit first to a scope prefix S₀ containing the envelope fields known
before paging, including source versions, segment cut and packing profile,
excluding the new input manifest and all dependent roots. Bind input pages
to S₀, then commit their ordered directories into the input manifest. Finish
S by binding that manifest. Output pages bind S, then their directory roots
feed the semantic root, then the custody root. A continuation references a
position or an already computed successor. No page includes a parent digest,
and no commitment depends directly or indirectly on itself.

Split each canonical relation into bounded sorted segments at deterministic
record boundaries. Each directory entry binds the role of the relation,
scope, ordinal, lower and upper key, count, byte length, child commitment
and ordered continuation. Empty relations have a distinct zero-count root
and no fabricated transport page. Use bounded fanout and depth. Validate
checked cardinality sums, strict key order, range containment, exact child
sequence, total length and full coverage against the expected root. Repeated
physical pages retain distinct logical positions. Reject omissions, duplicates,
cross-scope substitution, mixed revisions, truncation and trailing data.
A hash tree can establish correspondence to a trusted root. Only a trusted
snapshot authority can establish the complete inputs, and only independent
saturation can establish the complete outputs.

Maintain two commitments. The deterministic semantic root covers profile,
program, type and domain pins, cut, source occurrences and canonical result
relations. The custody root additionally covers the operation, historical
parents, actual control dependencies, previous authority bindings, intermediate
state, release scope and semantic root. Separate domains prevent interpreting
a semantic proof as an execution receipt. A compact checkpoint retains a
verifiable transitive manifest of all earlier obligations and control flows.
It may share immutable segments. It cannot erase provenance merely because
a new first witness now suffices. Recheck every dependency on recovery,
including obsolete supports previously used. If a parent cannot be authorized,
deny replay. A separately admitted new calculation starts fresh custody.

Stage protected pages before atomically publishing a root by expected
predecessor. Never expose a prefix, a generation with uncommitted dependencies
or a failed reader's partial result. After a crash reconcile idempotently,
retain all pinned roots, and reclaim only proven unreachable objects. A
revoked scope invalidates execution caches without deleting facts. A physical
storage failure or expired historical pin prevents replay. With L logical
bytes and segment size b, verification reads O(L) bytes and O(1+L/b)
segment metadata for bounded record size and amortized packing. Closure joins
are additional work. Streaming proof bytes alone does not bound the memory
used by relation indexes or explanations.

## 10. Delivery, proof and qualification

### First failing test and Rust boundary

In [semantic tests](../rust/tests/semantic.rs), under parser and archive,
call `parse_source` and `analyze_project` with an empty external type registry
on this ontology.

```gol
ontology network version "1.0.0" {
    entity Graph {}
    sparse_rules Paths on Graph {
        domain Node = A|B|C|D|E|F|G|H|I|J|K|L|M|N|O|P;
        input Edge(Node, Node);
        output Reach(Node, Node);
        rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
        rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);
    }
}
```

Expect success without instantiation. The baseline fails at the new keyword.
Changing only the keyword to `rules` must still fail at the eager limit.
Require both paths to reject a missing anchor, no clauses, unknown unused
domain, input head, free head variable, unknown constant or domain conflict.
Check these negatives on small carriers so capacity cannot mask a type error.
Keep a red archive refusal test even for mixed projects containing ordinary
symbols. The first analyzer milestone grants no publication capability.

Extend [syntax](../rust/src/syntax/gol.pest) and project analysis using
the same [source parser](../rust/src/rules/source.rs) for rule bodies.
Extract signature validation and variable binding from `Schema::plan` and
`Schema::variables`, retaining eager product checks and wire identity.
Build a validated template type with private fields. Use separate Rust modules
for physical planning, indexed evaluation and checking. Only checked inputs
enter evaluation. Expose read-only results only after verification, scope
recheck and transaction commit. No unchecked construction through decoding,
feature flags or alternate entry points.

Use all 512 directed edge subsets on three vertices including loops. Compare
every single insertion and deletion from each, varying iteration order and
index choices. Repeat with signs, repeated positions, constants, disconnected
cycles, diamonds, overlapping premises and independent evidence occurrences.
Compare F and the exact set of enabled (Origin.rule, Origin.bindings) from
GOLD v1. Reconstruct indexed body occurrences from the templates because
the old grounded representation may collapse coincident premises. Test the
15-member chain inside both limits. At 16 members an oriented chain with 15
edges gives 120 derived pairs and 120 supports. Closing the cycle gives 256
pairs and 272 supports. Check these independently of the eager compiler.
Mutate every certificate relation, depth, scope, dictionary, cut, key and
page boundary. Exercise cancellation, overflow, exhausted quotas and crashes
before each publish boundary. No partial result may escape.

### Proof obligations

Follow the production [kernel](../rust/src/knowledge_kernel.rs) and
[Verus](../rust/proofs/knowledge.rs) pattern. Bind verified functions to the
compiled implementation through [the proof gate](../rust/tests/verify_ifc.sh).
Document all trusted parsing, storage, policy and runtime assumptions. No
abstract proof alone certifies its Rust adapter.

| Step | Required refinement or invariant |
| --- | --- |
| Types and joins | Total decoding on admitted bytes, nominal type preservation, substitution consistency, preservation under permutation, complete probes, unique first delta pivot, sound heads and termination on finite carriers. |
| Checking | Depth induction, saturation, exact supports, canonical witness selection, checked arithmetic, segment coverage and rejection of altered bindings. |
| Maintenance | Source multiplicities remain nonnegative. Unaffected witnesses survive overdeletion. Rederivation equals cold closure. Forest paths and component completeness imply exact equality. No split retains a stale substitution. |
| Time and migration | Unique heads, valid-time restriction after revision selection, interval and tick agreement, coverage under offsets, commutation for preserved queries, retention of original authority. |
| Flow | Paired admitted inputs yield equal public results, error classes and logical budgets. Every execution or transfer joins all transitive control and data dependencies. Type conversion, caching, alternative proof selection and compaction preserve that lower bound. |

### Independent promotion gates

| Stage | Deliverable and evidence required to advance |
| --- | --- |
| P2.0 | Freeze workload, supported fragments, pins and limits. Resolve independent design review before structural edits. |
| P2.1 | Shared validation, opt-in template analysis, indexed fixed point and independent in-memory checker. Keep publication disabled. Require eager differential parity, negative cases and kernel proofs. |
| P2.2 | GOLC v3, GOLD v2 and GOLE v2, authenticated segments, live scoped recovery and capability negotiation. Require independent byte fixtures, old-reader refusal and replay fault injection. |
| P2.3 | Unified GOLT v2 universe, versioned standard contracts, instance successor format and migration checker. Require legacy conformance, round trips for reversible mappings, downgrade tests and migration reports. |
| P2.4 | Dynamic domains, revision maintenance, equality and alternative supports. Require full replay equivalence at every update and measured memory bounds under skew. |
| P2.5 | Temporal and scientific contracts. Require tick oracle parity, labelled uncertainty and conflict cases, coverage checks and forbidden-conversion tests. |
| P2.6 | GOLM v2 composition. Require deterministic linking under producer permutations, missing-contributor refusal, typed join and mutual recursion tests, denial of effect cycles and hostile control-flow tests. |
| P2.7 | Independent security, performance and proof review. Publish only qualified capabilities behind signed version pins. Rehearse shadow migration, atomic cutover and rollback retaining all admission checks. |

Benchmark sparse stars, paths, cycles, skewed joins and bounded dense
subgraphs at 10³, 10⁴ and 10⁵ members with up to 10⁶ mixed changes. Separate
cases expected to exhaust budgets from successful workloads. Include LUBM
joins with separately labelled identity perturbations, temporal weather
windows, large histories and typed multimodal references from independent
producers. Use an admitted public workload paired with changes to inaccessible
data and with revocation during replay. Compare cold eager where feasible,
cold sparse, maintained sparse, scan and indexed plans. Compare external
engines from section 2 only on licensed common fragments with equivalent
set, sign and temporal semantics. Report unsupported and censored cases.

Preregister resource ceilings, regression thresholds, seeds, sample sizes
and query distributions. Pin hardware, compiler, profile, revisions,
datasets and cache policy. Separate compile, load, ingestion, maintenance,
query, checking, recovery and compaction. Report throughput, p50/p95/p99
latency, peak RSS, index and proof bytes, probes, emitted substitutions,
spill, lag and failed runs with paired confidence intervals by workload.
Keep reproducible manifests and sanitized raw observations. Require zero
semantic or authorization discrepancies. Speedups cannot compensate for
an incomplete checker.

Use signed atomic commits and [CI](../.github/workflows/verify.yml) on exact
revisions. Include parser-free archive, remote and export combinations,
all-feature locked workspace tests and Clippy with warnings denied, pinned
nightly formatting, Verus, [checks](../tools/check.sh) and
[quality gates](../tools/quality.sh). Consumer Bazel qualification runs
exclusively on BuildBuddy. Retain the previous verified reader and immutable
roots until rollback, evidence replay and consumer recovery are qualified.
Where legacy semantics cannot represent a new write, rollback must freeze
that writer and retain the compatible reader.
