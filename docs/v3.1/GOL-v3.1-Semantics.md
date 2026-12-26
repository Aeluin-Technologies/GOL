# GOL v3.1 semantic profile

Review draft. The name identifies the architecture. It grants no release,
wire version, permission or deployment. [P2](../scalable-knowledge.md)
§§3–10 is normative for its respective capabilities. These four semantic
documents refine its open choices for new readers. Existing profiles keep
their existing meaning. Refuse an unsupported combination before evaluating
it, including a request whose results would fit a weaker profile.

## Inherited work and ownership

The [implementation inventory](GOL-Implementation-Roadmap.md#starting-point)
records the signed series through `569d7b2`, after P2 §1. Preserve the
[internal audit](../../rust/src/rules/sparse.rs) and [static GOLD v2](../gold-v2.md)
with exact required bits 7. Dynamic declarations require a distinct
mandatory encoding, reader gate and [maintained semantics](GOL-Reasoning.md).

Rust Core checks the [type graph](GOL-Type-System.md), temporal and logical
judgments, flow and proof obligations. The explicitly imported Standard
Library defines versioned scientific records under P2 §7. GOLC transports
approved definitions subject to P2 §9. A specialized solver owns its
numerical method and scientific assumptions. Independently implemented
replay checks claims against independently supplied pins and admitted inputs.
A host owns immutable storage, completeness attestations, authority, effects
and recovery. No host code, solver callback, mutable procedure or arbitrary
program is a rule term. A successful internal audit releases no model.

## Meaning of a result

Fix P2 §3 scope S. Bind each program and its full dependency closure to one
epistemic kind K by a required authenticated table keyed by exact definition
and predicate. Verify total coverage, aliases, imports and all producer
bindings. Signed rule syntax alone supplies no kind. K classifies the
subject of discourse. Origin classifies how a result was obtained.
A deduction in a measurement program is still a deduction. Export it with
its premises, checker, assumptions and conditions, never as a sensor reading.

1. Authenticate a complete permitted input projection, including the closed
   schema, empty collections and selector versions. Resolve the
   [record cut](GOL-Temporal.md) and validate original bindings before
   any quotient. A restricted view needs its own explicit request.
2. Require the [basis and attitude check](../../rust/src/knowledge/history.rs)
   and independent evidence validation at ingress. An assertion constructed
   with attitude alone cannot establish its basis. A typed projection names
   its source, procedure, target predicate, sign, mapping, assumptions and
   source occurrences. Retain the checked inverse from each output to its
   contributors. A withdrawal edits a line. Hypotheses, predictions and
   intervention proposals supply no bits to the proposition they describe.
   A separate assertion that a particular proposal exists is a different
   proposition with its own authority.
3. Compute the P2 §5.1 pair only over the verified closure. At a complete
   cut, both signs of A enable both rules B ← +A and C ← −A. With no
   other rules D stays unknown. A postcondition accepting only support
   without refutation changes from true to false on adding −A. Keep it
   outside monotone closure and invalidate it on either bit change.
4. Distinguish a verified answer from unsupported capability, invalid
   evidence, incomplete evaluation and denied release. The latter four
   yield no pair. Return only permitted failure detail. Neither an unsealed
   partition nor a failed checker is a proof of absence.

## External inference and influence

Require a closed result tag, exact contract and run, ordered inputs,
conditioning cut, variable domains, units, uncertainty, assumptions,
dependence groups and root occurrences. Preserve distinctions in P2 §7
through every exchange. Identification, bounds, estimates, simulations,
abstention, similarity, posterior and decision require different tags.
A score threshold cannot create a logical premise. Validate the following
additional fields when a model combines upstream state U and downstream V.

| Mode | Required evidence |
| --- | --- |
| Cut by default | Coherent weighted U draws, conditional V model and unchanged upstream law when only downstream evidence changes |
| Semi-modular | Approved feedback path, explicit tempered auxiliary target, parameter strictly between zero and one, normalizers, separate tuning data and sensitivity including both endpoints |
| Joint | One declared normalized joint target with common support where conditionals are required, one solver contract and explicit approximation diagnostics |

For the [composition target](GOL-Composition.md#feedback-and-correction)
with upstream evidence X and downstream observations Y, require
h(v|u) = p(v|u,X) and L(Y|u,v) = p(Y|u,v,X). Suppressing X in computation
requires separately established conditional independences. For example,
let U,V be independent fair bits and X measure V with symmetric 90%
accuracy. With uninformative Y, observing X=1 gives probability 0.9 for
V=1. A conditional prior that ignores X would incorrectly give 0.5.
For each mode require an observation-to-likelihood accounting map. Shared
stochastic contributions require an explicit joint dependence model, never
a second independent factor. Refuse an unsupported conditional, or report
its unresolved mass under an explicit partial-result contract. A new
feature derived from a fitted result retains the same roots. Reject a path
from a proposed identity through cohort selection and a fitted label back
to independent confirmation of that identity, including through a copy.
A checker can validate declared dependencies and finite tables. Truthful
root disclosure and model adequacy remain external assumptions.

Represent influence from input revision to consumer revision with a kind,
site and group. Preserve logical AND positions and OR alternatives separately
from probabilistic factors, causal mechanisms, associative scores, provenance
ancestry and execution edges. Keep recursive logical edges inside one
certified result with well-founded run ancestry. On correction follow old
reverse edges and changed membership selectors in **both** cuts. An empty
input has no row edge to follow when its first match arrives. Revalidate
consumers even if only evidence or obligations change. Use AND/OR groups
only for logical supports. A ranking input cannot become optional by
analogy. Convergence compares effective dependencies and obligations,
excluding fresh opaque receipt identifiers, timestamps and run IDs.
Allocate new custody once at acceptance. Invalidation grants no effect. A graph walk costs
linear time in visited nodes and postings with dense handles, before joins,
replay and external computations. Missing coverage requires rebuilding the
affected projection or refusing it.

## Observable equivalence

Strengthen P2 §3 for deterministic releases. Given equal authorized
projection histories, effective permissions at observations, query,
configuration and coupled random tape, require equal visible transcript
bytes, including handles, effects, refusal classes, page boundaries and
logical budget outcomes. Derive public randomness by visible stage and key.
Align observations at externally specified steps. Exclude internal denials,
queue state, scans, cache state, private epochs and invalidations from the
antecedent. Fix service opportunities and per-scope queue capacity. A
foreign backlog causing visible admission failure violates the guarantee
even when timing is excluded. Test busy versus idle and warm versus evicted.
Keep physical epochs, private custody commits and cache hits private.
A hidden edit may require internal revalidation. It cannot consume visible
work or change an answer through a cache miss. An actual revocation fences
all later releases, including subsequent chunks, until fresh admission.

The conditional argument is induction over corresponding observable steps.
Hidden steps must leave the projected state unchanged. Equal states must
take equal projected transitions and charges, with the same release decision
ordered against authority changes. Thus prefixes agree. This requires
isolated progress, reservations and termination behavior. Shared contention,
physical timing and the correctness of the host fence require separate
evidence. Test hidden conflicting inputs, shorter private equality paths,
private schema additions, another tenant's revisions, warm restart and
revocation after selecting a witness but before replay and release.
P2 §10 remains the promotion gate. No executable proof is claimed here.
