# Knowledge profiles and admission criteria

Design revision 1, based on the [scientific review](research.md) and
[proof model](proof-model.md). P1 is an experiment on a separate branch
from v0.2.0. Integration requires a qualified P0, replay against that exact
revision, independent review and both CI suites. No new GOLC v1 tags,
automatic effect privileges or service dependencies are introduced here.
The stages below distinguish proposed profiles from implemented subsets.

## Identity and observation

A symbol is an ontology name, exact module version and local name. A domain
identity is a tenant-scoped key of a kind. Identity cannot follow from a
matching display name, field vector or co-location in time. A participant
can enter and leave a role in a relation without changing its key. A
quality depends on its bearer. A situation groups contemporaneous facts.
An event has participants and extent and may change which situation holds.
These constraints follow the distinctions in UFO. Rigidity across possible
worlds and physical identity are assumptions of a source adapter.

An observation ties feature, property, procedure, phenomenon time and
result to an immutable activity. The activity identifies instruments,
model and input revisions. A measured value requires a quantity kind, a
unit and point or difference semantics. Seven SI exponents compose by
checked addition. Equal dimension is necessary but insufficient for a
coercion, as energy and torque illustrate. Use an explicit rational map
to canonical coordinates, f(x) = ax + b with positive a. A difference
uses ax. Conversion is the destination inverse applied to the source map.
Reject unsupported offsets, overflow and any need for implicit rounding.
[Kennedy's analysis of units](https://www.microsoft.com/en-us/research/wp-content/uploads/1997/01/relationalparametricityandunitsofmeasure.pdf)
motivates dimensional checking. Runtime nominal evidence additionally
keeps quantity kind and affine origin visible across plugin boundaries.

Separate valid time v from the recording cut r, following
[Snodgrass](https://www2.cs.arizona.edu/~rts/pubs/TODS87.pdf). Keep result
production time p independent. A forecast may precede its target interval.
At cut r, resolve visible corrections before testing a ≤ v < b. A replacement
outside v cannot revive a superseded value. A partial interval edit needs
explicit split assertions with lineage. Record late data at a new cut.
Replay never substitutes the wall clock for any of the three coordinates.
A deployment must pin epoch, precision, clock authority and leap policy.
A control over an absent correction participates in the read label.

## Typed boundaries

Keep nominal identities invariant. An integer refinement I(l,h) denotes
{x in i64 | l ≤ x ≤ h}. Reject l > h. A port produces a subset of the
consumer's accepted interval iff the consumer's lower bound is no greater
and its upper bound no smaller. No subtraction can overflow this check.
For competing constraints take max lower and min upper or reject.
[Freeman and Pfenning](https://www.cs.cmu.edu/~fp/papers/pldi91.pdf)
motivate a separate refinement layer. This first layer has constant-time
bounds tests. General predicate implication is outside it.

A direct connection also requires equal versioned meaning, representation,
unit and temporal semantics. The source join including controls must flow
to the sink for the requested purpose and destination. Model a service
interface as inputs, outputs and allowed effects. Substitution can widen
accepted inputs and narrow results and effects. Only the single-edge
check is proposed for initial execution. Discriminated sums require
disjoint canonical tags and exhaustive consumers, including unknown
version rejection. Structural matches, silent unit conversion and
unversioned mapping by field name are forbidden.

A future catalog can compose these edges without merging service schemas.
A bridge is a separately approved typed transformation with its own
revision, loss statement, preconditions, evidence and effect budget.
Record producer and consumer pins, bridge hash, authority cut and actual
dependencies. Changing a bridge invalidates all descendants. Acyclic
plans run in topological order. Cycles require a separately checked
monotone finite fixed-point profile. A link validates compatibility only.
The host still authenticates values, permissions, instances, revisions,
refinement membership and each durable effect.

## Evidence and reasoning

At an authorized cut, store positive and negative support independently
for a statement under a specified model. The pairs 00, 10, 01 and 11
mean unknown, supported, refuted and conflicting. The information order
is coordinatewise inclusion, as in [four-valued semantics](https://plato.stanford.edu/entries/logic-manyvalued/).
Conflict has no explosion rule. An inaccessible partition prevents the
answer altogether. A denied query cannot be converted into 00.
Assumptions, empirical estimates, predictions and interventions require
explicit roles. An assertion supported by a model is relative to that
model. Statistical fit cannot prove a rule or a causal intervention.

Fix authenticated ground dictionary, facts, rules, tenant and revision.
The positive fragment uses finite Horn bodies. The least fixed point,
certificate replay, overdeletion and rederivation obey the proofs in the
[proof model](proof-model.md). A generator may vary scheduling and indexing.
An independent checker accepts only grounded steps from known premises
and checks saturation. Keep the finite hypergraph of all enabled supports
separate from an acyclic first proof. Neither suffices as an execution
log. [Motik et al.](https://www.cs.ox.ac.uk/people/boris.motik/pubs/mnph19maintenance-revisited.pdf)
explain why recursion matters for maintenance. Prefer conservative
overdeletion for the reference semantics. A changed program or dictionary
requires fresh certification. A logical deletion changes the model.
Revocation invalidates use even when the model is unchanged.

A guarded query joins the partition, program and control labels before
invoking a generator. Empty results, rejected certificates and selection
of alternative supports all use this context. Revalidate the authenticated
scope and all live inputs before external use. Partition-level overtaint is
intentional. The initial boundary has no shared answer cache. A future
cache must key on all pins, visibility, purpose, observed history and
authority cut and reauthorize on use. A cache miss or denial cannot be
published as a negative fact. Untrusted engines need separate confinement.
Verus checks small local rules. Exhaustive finite tests and written induction
arguments must be distinguished from machine verification of collections.

## Interoperability and release sequence

1. Freeze reusable ontology modules and the Rust value profile. Reject
   malformed intervals, ambiguous units, incompatible endpoints and
   unauthorized retrospective views. Check extreme bounds and corrections.
2. Certify the finite fragment. Differentially compare recursive edits with
   recomputation. Check false seeds, unsupported cycles, omitted consequences,
   changed rules and foreign cuts. Establish IFC before generator invocation.
3. Prototype a separate versioned archive section only after stable replay.
   Bind the dictionary, rule order, body offsets, model pin and resource
   ceilings in the authenticated root. Reject duplicate IDs, unknown
   sections required for interpretation and dangling edges. Keep signatures,
   proof replay and empirical evaluation as independent gates.
4. For LI-ESKG exchange time-indexed assertions, observations, alternatives,
   contradictions and retractions. For Amarth exchange the same observations,
   typed interventions, forecasts, estimation horizon, controls and empirical
   evidence. Require source-level authorization and snapshot alignment in
   each adapter. No causal inference, training, plugin discovery or cross-tenant
   identity reconciliation belongs to this language profile.
5. Before deployment measure join fan-out, history growth, replay costs and
   update cones. Evaluate indexed DRed and differential traces against the
   reference engine on identical edits. Treat stratified negation, aggregates,
   equality, temporal recursion and offline solver certificates as separate
   profiles under the P2/P3 gates. No absence reasoning over incomplete views.
