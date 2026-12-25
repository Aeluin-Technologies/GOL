# Knowledge standard library, profile 1.0.0

This specification extends the [P1 model](proof-model.md). It adopts selected
distinctions from the [design review](research.md). The three source modules
use the existing GOL syntax and exact imports. Their records describe data.
The Rust knowledge module checks the mathematical operations below. A parsed
record by itself is insufficient evidence of an admissible observation,
a valid certificate or an authorized disclosure. GOLC v1 stays unchanged.

## Identity and dependence

The key of an individual is local to its issuing namespace and kind. It
survives changes in roles and properties. A role is participation by a bearer
in a context during a nonempty interval. An event occurs over an interval,
a situation holds over one, a quality depends on its bearer and a relation
binds typed ends. None of those identifies the bearer. This restricted use of
UFO permits role changes without creating a second individual. It leaves
modal rigidity and real-world identity reconciliation to the source.

| Exact module | Main contracts | Source |
| --- | --- | --- |
| gol.foundation | Identity, individuals, qualities, situations, events, roles, relations and time | [foundation.gol](../std/foundation.gol) |
| gol.measurement | Quantity kind, dimensions, unit, value, observation and procedure | [measurement.gol](../std/measurement.gol) |
| gol.evidence | Model, statement, snapshot, assertion, hypothesis, proof, refutation, prediction and intervention | [evidence.gol](../std/evidence.gol) |

An observation names a feature's quality and procedure. Validity identifies
the observed phenomenon, production the result event, recording the receiving
history. A prediction may be produced before its validity interval. A late
observation may arrive after that interval. An intervention is a versioned
experimental description. It grants no actuator authority. Proofs name a
checker profile and certificate. Their validity requires independent replay
against the indicated model and fact snapshot. Statistical evidence remains
separate. Positive entailment does not establish a causal or empirical claim.

## Exact quantities

Choose a catalog at a fixed module revision. The catalog binds each nominal
quantity kind to one dimension vector. Validate that binding and the
authenticity of the unit definition before arithmetic. A dimension has seven
signed byte exponents in order length, mass, time, electric current,
thermodynamic temperature, amount of substance and luminous intensity. A
product adds exponents pointwise, a quotient subtracts them. Both are partial
operations on the bounded representation. Exponent overflow rejects the
whole operation. Equal dimensions alone never authorize a conversion, for
example between torque and energy.

A unit U is (kind, dimension, a, b), with positive scale a. Coordinates have
a point or difference tag. For a point x, its coherent value is ax+b. For a
difference x it is ax. To convert to V use

    x' = ((x * a_U + e * b_U) - e * b_V) / a_V

where e is 1 for points and 0 for differences. Both kind (including version)
and dimension must agree. Conversion preserves the tag. Substitution proves
that the coherent values agree and that the inverse conversion returns x
when all intermediate values are representable. No implicit cast, logarithmic
scale, arbitrary point addition, uncertainty propagation or floating tolerance
is part of this profile.

Each elementary result must reduce to a signed 64-bit numerator and a positive
32-bit denominator. Division here is only by a positive scale. Pairwise
products fit in signed 128 bits, and the sum of two cross-products uses at
most 97 signed bits. Euclid reduction precedes narrowing. A zero denominator,
nonpositive scale or unrepresentable result rejects the operation even if
later algebraic cancellation could bring the final result back in range.
The primitive cost is logarithmic in the magnitude for reduction and constant
for seven-axis composition, excluding comparison of pinned symbol names.

## Recorded history and visibility

Time coordinates are signed microseconds on the same host-specified continuous
timeline. A producer must convert clock domains first. Validity is [a,b) with
a < b. Touching intervals do not overlap. Production must precede or equal
recording. This says nothing about validity. Production, recording and
validity instants have distinct Rust types.

One history describes one nonzero statement ID in one pinned model and
authenticated partition. Accept at most 4,096 entries. Position starting at
one is the local revision. Entries have nondecreasing recording times, and a
query at a tie includes every row at that time in the supplied snapshot.
A correction names one existing unreplaced revision in that history. It replaces
that whole assertion, including its original validity range. To preserve other
subranges, explicitly append their evidence. Withdrawal requires a predecessor.
Rejection leaves every prefix unchanged. There are no cycles because every
correction edge points strictly backwards. Two independent observations may
disagree without either being a correction.

For a recording cut r, require a fresh decision for the **entire** prefix,
including prior corrections, empty results and its completeness boundary.
Refusal, incomplete coverage and backend failure yield a single unavailable
result. A caller must bind the decision to the tenant, model, statement,
immutable history snapshot, requested cut, purpose, revision and all IFC
observations. The library invokes the caller's check before inspecting the
prefix. It cannot authenticate that check or prevent a trusted host from
supplying a filtered history. The caller must fence any subsequent publication
against revocation. Never infer absence from a filtered partition.

Let P be that authorized prefix. Remove all revisions named as predecessors
anywhere in P, even by entries whose validity does not cover the query time.
A chain therefore never resurrects an older row. At validity time t take
the disjunction of supporting rows and the disjunction of refuting rows
independently over the remaining rows containing t. Neither a hypothesis nor
a withdrawal contributes a bit.

| Support | Refutation | Relative status |
| --- | --- | --- |
| 0 | 0 | Unknown |
| 1 | 0 | Supported |
| 0 | 1 | Refuted |
| 1 | 1 | Conflicting |

This records evidence in one model. It neither derives unrelated facts from
a conflict nor silently upgrades a hypothesis. The append operation scans
at most the existing history for a used predecessor. Prefix lookup costs
O(log n), and the status fold costs O(n log n) time and O(n) space using an
ordered set of replaced revisions. The snapshot borrows immutable storage.
Durability, uniqueness across histories and transaction isolation are host
obligations.

## Acceptance and evolution

Check the three modules together with the existing parser and semantic
resolver. Exercise exact conversions in both directions, revision mismatch,
dimension overflow, historical cuts, ties, withdrawals, independent
counterevidence, refusals and capacity. These are executable checks and
refinement arguments. No Verus proof of rational arithmetic, the temporal
fold or the source-to-domain mapping is claimed here.

Require an explicit catalog binding and a reviewed adapter for each external
quantity kind, temporal reference system and identity namespace. SOSA,
OWL-Time, PROV-O and QUDT motivate these distinctions. This profile embeds
none of their terms and asserts no automatic vocabulary equivalence. Future
extensions need versioned mappings, proofs of preservation across conversions
and test cases for unknown units, incomplete histories and access revocation.
