# Finite positive deduction, profile 1

This profile refines the [research review](research.md) and [proof model](proof-model.md).
It specifies a pure Rust component for ground analysis. Only a host holding
an authenticated, complete snapshot may interpret a result for a caller.
A host must sanitize errors, observe all affected labels before evaluation
and recheck authority on release, even for empty results.

## Input and denotation

An authority supplies a nonzero tenant commitment, a nonzero program pin
(both 32 bytes) and a positive u64 revision. They must uniquely identify
the immutable authorized input. The program pin covers the profile, nominal
schema and versions, typed dictionary of ground tuples, and complete rule
map. Each atom is a u16 key into this fixed dictionary. Each ground rule
has a separate u16 key. Keys from two dictionaries are incomparable outside
their scopes. The host checks injective dictionary assignment and prevents
equivocation or reuse of revisions. A scope value alone authenticates nothing.

A fact set E contains at most 4,096 distinct atoms. A program P contains
at most 4,096 uniquely named definite Horn clauses B → h. Each body B is
a nonempty set of up to 32 atoms. Encode unconditional axioms as facts.
Reject repeated body atoms, facts and rule identifiers before evaluation.
Distinct rule identifiers may name equivalent clauses with different origins.
The empty database and empty program are valid. There are no variables,
function symbols, actions, clock reads, new identifiers, arithmetic,
negation by failure, aggregates or implicit identity merges.

Let U be the dictionary and F(X) = X ∪ E ∪ {h | (B → h) ∈ P and B ⊆ X}.
The least model M is the union of the ascending chain from E under F.
Each strict step adds a previously absent rule head, bounding their count
by |P|. Monotonicity follows by inclusion of bodies. Induction shows every
round is contained in every model of E and P. The limit contains E and is
closed, so belongs to the family it lower-bounds. This proves soundness
and completeness for ground positive entailment in the supplied database.
Absence from M expresses lack of derivation. A negative assertion, if any,
needs a distinct explicit atom. Contradictions never license arbitrary facts.

## Certificate replay and alternatives

A certificate carries a scope and a sequence of at most 4,096 rule keys.
Starting from an independent E and P, the checker compares scopes and
replays each named clause. Every premise must already hold, and each
head must be fresh. No engine-supplied premise, count or output is trusted.
Induction on trace prefixes proves X ⊆ M. A final scan requires every
applicable rule head to be present. Hence M ⊆ X. The scan records every
applicable rule key, including alternative proofs, supports for base facts
and cyclic edges. An edge alone cannot seed a derivation. The ordered
first witnesses form a DAG relative to E. The full support graph may
be cyclic and stands for potentially infinitely many unfolded proofs.
A trace can be checked against any independently supplied database at the
same scope. It establishes entailment there, never origin or authenticity.
A specialized engine may reorder independent witnesses or choose a
different supporting rule without changing the certified facts and edges.

## Atomic updates

Keep the same tenant, pin and exact rule map. Advance one revision without
wrapping. Apply an edit as a complete replacement E′ so insertions,
deletions and corrections commit together. Define C as the least superset
of E ∖ E′ closed under edges from any body member to its head in the
selected rule set. For mixed edits or insertions, select the full rule
set. For pure deletions E′ ⊆ E, select all old supports, including cyclic
and alternative supports. By monotonicity every consequence over E′
belongs to the old model. A rule disabled there cannot become enabled
in a subset. Every old proof step belongs to the selected rule set,
so this restriction preserves the old proof and the new least model.
Final replay and support collection always inspect the entire original
program. Traverse the selected edges once per lost atom.
Discard old witnesses with heads in C or promoted to E′. A surviving
witness cannot depend on C because any such edge would place its own
head in C. By induction on old witness order its premises survive or
are now facts. The retained order therefore certifies an initial subset
of the new least model. Overdeletion can remove a whole recursive cycle,
including nodes still supported through an alternative.

Start from E′ and the retained witnesses. Reconsider all rules with heads
in C and every rule touched by a new fact. Whenever a head becomes newly
true reconsider its consumers. At quiescence suppose an enabled rule has
a missing head. A head in C would have been considered initially and on
every subsequent premise addition. Otherwise it was absent in the old
closure too, so at least one premise arose through insertion or rederivation.
Its final such addition caused reconsideration. Both cases contradict
quiescence. Independent replay then enforces the same least-model criterion
as for initial evaluation. Failure produces no new model and leaves the
previous one unchanged. A change to rules or dictionary requires a fresh
evaluation. Revocation invalidates visibility and cache eligibility. It does
not mutate logical facts.

For r rules, f facts, b body occurrences and maximum width w, a reverse
index stores O(b) edges. A worklist visits each rule initially at most
once and once per newly satisfied premise. This costs O((r + b) w + f)
ordered-map operations plus the cost of building the index. Replay costs
O(f + b) ordered-map operations. Each operation has logarithmic worst-case
key cost. Space is O(f + r + b). Incremental work skips unaffected firings
but rebuilding the index, comparing rules and final replay still scan the
program. No sublinear update guarantee follows. Adapters must bound bytes
and counts before allocation. The API bounds input slices and internal
work. Independent engines need separate resource controls.

## Native lowering

[Typed source rules](rules.md) compile to the ground fragment described
here. Every ground ID retains its named rule and substitution. The
compiler preflights the product of domain sizes and audits the result
using an independent traversal. [GOLC v2](knowledge-archive.md) binds
the resulting program to its source module, version and read anchor.
[GOLE](certification.md) binds a canonical replay to the exact inputs.

The entire authorized snapshot, lookup controls, rule set and selection
history are security inputs. Neither a smaller positive witness nor a
different plugin authorizes downgrading an answer. The host must bind caches
to the exact authority revision, context, purpose and tenant in addition
to the logical snapshot. A plugin needs a trusted or isolated execution
boundary before seeing data. Logical replay gives no integrity guarantee
for the sender, no statistical calibration, no causal interpretation and
no general noninterference guarantee.

## Machine-checked boundary

[Verus](../rust/proofs/knowledge.rs) imports the executable decisions described in the
[verification report](knowledge-proofs.md). A step is permitted exactly when the body is available and
the head is absent. Its negation is the saturation condition. Integer
port inclusion guarantees membership preservation and a failed inclusion
has an endpoint counterexample for every inhabited producer interval.

In the abstract model, map each validated tuple to its integer key and
each rule ID to the clause in the pinned snapshot. Ignore repeated
clauses for truth and keep their distinct IDs for supports. Map a trace
to the corresponding sequence of clauses. The checker starts with the
facts and inserts one fresh head for each step. Induction on the trace
places every prefix inside every model. The final saturation scan makes
the replay itself a model. Membership then coincides with positive ground
entailment. For any forward-closed deletion cone containing removed seeds,
all unaffected old consequences hold in every new model. Any two
independently accepted traces over the new database have equal closures.

The proof assumes faithful set operations, dictionary resolution and
complete enumeration of rules. It does not mechanically verify the Rust
queue, construction of the cone, support collection, host authority or
engine termination. A malicious engine can fail to return a certificate.
An invalid trace denies service. It cannot change an accepted answer.
The guarded query checks the entire label and sink before engine access,
includes control labels even on absence, and consults live host authority
before evaluation and again before returning. The host checks membership
of the target in its authenticated dictionary and remains responsible for
publication fencing, cache isolation and confinement of untrusted engines.

## Grounding evidence from the standard library

The first typed dictionary assigns two distinct atoms to each model-scoped
statement, one for support and one for refutation. Require an injection
from (statement, polarity) to atom within one authenticated tenant and
program pin. The dictionary is constant across revisions of that program.
Unknown emits neither atom. Supported and refuted emit their respective
atom. Conflicting emits both. This mapping never turns a denied read into a
fact set. Only an authorized history snapshot can be projected. Bind each
source snapshot, cut, query instant, model and mapping to the host evidence
before assembling the database. The pure projection does not authenticate
any of these. An unlisted target, fact, premise or conclusion denies a
guarded query even if the pure ground algorithm could evaluate its key.
The bound of 32,768 statements follows from two disjoint u16 keys each.
Validate once at creation and check tuple membership in logarithmic time.
