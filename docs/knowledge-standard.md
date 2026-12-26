# Knowledge standard library, profile 1.0.0

This specification extends the [P1 model](proof-model.md). It adopts selected
distinctions from the [design review](research.md). The four source modules
use the existing GOL syntax and exact imports. Their records describe data.
The Rust knowledge module checks the mathematical operations below. A parsed
record by itself is insufficient evidence of an admissible observation,
a valid certificate or an authorized disclosure. These modules require no new
archive tag. Their imports continue to pin the original three 1.0.0 modules.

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
| gol.foundation | Identity, individuals, qualities, situations, events, roles, relations and time | [foundation.gol](../rust/src/knowledge/standard/foundation.gol) |
| gol.measurement | Quantity kind, dimensions, unit, value, observation and procedure | [measurement.gol](../rust/src/knowledge/standard/measurement.gol) |
| gol.evidence | Model, statement, snapshot, assertion, hypothesis, proof, refutation, prediction and intervention | [evidence.gol](../rust/src/knowledge/standard/evidence.gol) |
| gol.operations | Flat observation, unit and evidence records, event participants, history manifest, assessment and conversion | [operations.gol](../rust/src/knowledge/standard/operations.gol) |

The Rust `Identity` key consists of a GOL qualified issuer, a pinned symbol
and a case-sensitive local ID of 1 through 128 ASCII letters, digits or
characters in `_-.:`. These are opaque keys, never filenames. A
`Participation` borrows its individual and situation and checks containment
of the entire role interval. `Interval::intersection` returns the common
half-open interval or none. It never subtracts endpoints. A `Quality` pins
its own identity, bearer and nominal quantity kind. The deployment verifies
the issuer, existence of each referenced entity, agreement of catalog and
property kind, participant lifetimes and identity uniqueness within a tenant.

An observation names a feature's quality and procedure. Validity identifies
the observed phenomenon, production the result event, recording the receiving
history. A prediction may be produced before its validity interval. A late
observation may arrive after that interval. An intervention is a versioned
experimental description. It grants no actuator authority. Proofs name a
checker profile and certificate. Their validity requires independent replay
against the indicated model and fact snapshot. Statistical evidence remains
separate. Positive entailment does not establish a causal or empirical claim.

## Compiling a consumer

With the `parser` feature, collect `syntax::parse_sources(knowledge::standard_sources())`
into a checked vector of syntax trees. Append the consumer tree and pass
the complete slice to `semantic::analyze_project`. Pin all four sources in
the publication manifest. Their packaged contents reside under
`rust/src/knowledge/standard/`. Repository links under `std/` point to the
same files. No module is injected implicitly.

```gol
ontology example.weather version "1.0.0" {
    import gol.operations version "1.0.0" as ops;
    entity Bulletin {
        key number: u64;
        field basis: Ref<ops.ObservationRecord>;
        field assertion: Ref<ops.EvidenceRevision>;
    }
}
```

The first three modules define the vocabulary. The operational profile has
flat instance fields for hosts supporting only primitives, options, enums
and references. It exposes two read-only, idempotent GOL action contracts.
`Convert` reads the sample and both unit definitions. `Assess` reads the
complete authenticated snapshot represented by the manifest. The ordinary
archive compiler records these effect paths. The host must bind each action
to its checked Rust operation and supply routes, permissions and authorities.
Compiling an action never opens a route or executes an effect.

With `archive` enabled, validate each operational instance and its definition
pin against the active authorized publication. Supply the complete admitted
`InstanceBody` to the corresponding decoder. Values use canonical decimal
strings, including integer fields, and exact case-sensitive enum tags.
Fractions are already reduced. Unknown fields, malformed symbols, wrong
widths, unexpected roles and noncanonical values fail. Each string read by
the decoder is limited to 256 bytes. Quality and procedure keys are local to
the issuer in this profile. The host binds the immutable revisions and
authenticates their uses. The decoder does not look up references or inspect
supporting documents.

| Input | Rust entry point | Additional checks |
| --- | --- | --- |
| `UnitDefinition` | `UnitDefinition::decode` then `Catalog::new` over `into_entry()` | Positive scale, unique unit symbols, one dimension per quantity kind, at most 4,096 definitions |
| `ObservationRecord` | `ObservationRecord::decode` then `quantity` | Issuer and local keys, exact source symbol, interval and timestamp order |
| `HistorySnapshot` | `SecuredHistory::from_manifest` | Lowercase hex equality with the externally authenticated 32-byte snapshot commitment, complete bounded revision count |
| `EvidenceRevision` | `Revision::decode` then `append_revision` | Exact proposition and model, dense numbering, earlier predecessor, admissible basis, temporal consistency |

The manifest commitment identifies the externally sealed snapshot contents.
Its preimage must exclude its own digest and cover tenant, timeline,
statement, model, ordered rows, security evidence and complete revision count.
The issuer also binds the ontology generation, catalog and applicable policies.
Changing a row requires a new commitment and a new reconstruction. GOL
compares supplied commitments and cannot authenticate the host's seal.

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
query using `Cut::at` includes every row at that time in the supplied
snapshot. For a reproducible tie boundary, `Cut::through(r, i)` requires
that revision i exists and has recording time r. It selects revisions
1 through i, inclusively. A stale or inconsistent pair fails.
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
a conflict nor silently upgrades a hypothesis. `Assessment` retains separate
revision lists for support, refutation and hypotheses. An explicit assertion
or observation may support or refute. A checked proof supports. A refutation
supplies negative evidence. Hypotheses, predictions and interventions only
record candidates. Only a retraction can withdraw. The `Basis` enum checks
these combinations. The host must independently verify a claimed proof or
counterexample before admission.

A correction checks its predecessor in O(log n) against an ordered set.
An ordinary append is amortized O(1). Prefix lookup costs O(log n) by
timestamp or O(1) by exact revision. The status fold costs O(n log n) time
and O(n) space using the prefix's own set of replaced revisions. The snapshot borrows immutable storage.
Durability, uniqueness across histories and transaction isolation are host
obligations.

## Protected evaluation

Use `SecuredHistory::assess` for the action `Assess` and `Gate::convert` for
`Convert`. A `Partition` pairs nonzero commitments for tenant and immutable
snapshot. A `Dependency` pairs that scope with a nonzero obligation commitment
and a conservative flow. The host resolves every commitment to its complete
live permission requirements. A control dependency covers all prior
obligations, request selection, route, purpose and branch conditions. The
boundary additionally covers completeness and absence. Reconstruct history
in trusted storage before opening any user query. For conversion, supply
the coordinate, source unit and destination unit dependencies in that order.

The gate checks that every input belongs to the same partition. It observes
every flow in the ambient computation and verifies the requested release
before invoking the host. A historical query includes **all** snapshot rows,
including withdrawn, superseded and later revisions. This can deny a query
that a more precise isolation proof might admit. It avoids inferring changes
from metadata or invalidation. An empty history still carries its boundary
and controls. The number of obligations is bounded by 4,098 per history
assessment and four per conversion, where each commitment may represent a
separately bounded host bundle.

The host authorizes the full set before reading and again before returning
the result, using a consistent authorization revision for each decision.
Both callbacks must return the expected authenticated partition. The second
pass must detect revocation. A failed gate, invalid cut, incomplete history
or failed conversion poisons the computation. `Reviewed` retains the effective
label, complete obligation commitments and partition. Any later effect
requires fresh checks at its own commit boundary. Lower-level `History` and
`Quantity` methods remain pure operations for an already admitted caller.
They are insufficient as external authorization boundaries.

## Acceptance and evolution

Check the four modules together with the existing parser and semantic
resolver. Exercise exact conversions in both directions, revision mismatch,
dimension overflow, historical cuts, ties, withdrawals, independent
counterevidence, refusals and capacity. The production interval membership,
nominal and dimensional compatibility, exponent operations, widened product
and signed rational shift numerator call the same scalar functions as the
Verus harness. Verification results must be read from the exact tested
revision. Euclidean reduction, full affine round trips, time-source accuracy,
the historical fold, authorization callbacks, identity resolution and
source-to-record fidelity remain outside these scalar proofs.

Require an explicit catalog binding and a reviewed adapter for each external
quantity kind, temporal reference system and identity namespace. SOSA,
OWL-Time, PROV-O and QUDT motivate these distinctions. This profile embeds
none of their terms and asserts no automatic vocabulary equivalence. Future
extensions need versioned mappings, proofs of preservation across conversions
and test cases for unknown units, incomplete histories and access revocation.

## Optional scientific result contracts

The four modules returned by `knowledge::standard_sources()` stay unchanged.
With `parser`, append `knowledge::scientific_sources()` to the project inputs
and pin the exact bytes of [gol.science 1.0.0](../std/science.gol) in the
publication manifest. A consumer can then import `gol.science version "1.0.0"`
and refer to its `ResultContract` entity.

With `archive`, including builds without the parser, use
`knowledge::ScientificContract::decode` on an authorized, validated instance
of that exact declaration. It checks ten string fields of 1–256 bytes and
rejects roles, missing or additional fields, invalid symbol references and
unknown result kinds. The three symbol references independently identify
the contract, its subject and its nominal payload. For example, an association
and a probability may share a score type while retaining different kinds.

The host authenticates the definition and resolves the pinned references.
It retains the original instance, document links, field assertions and
access restrictions. Decoding the declaration does not validate an external
run, establish a deduction, admit a payload or authorize disclosure.

### Nominal list views for authorized inputs

With `archive`, construct a `knowledge::ListView` from two bounded list
expressions in the same authenticated module and GOLT schema. The producer's
maximum length must fit the consumer's bound. Reading a list of a nominal
subtype through its parent is allowed. Writing requires identical expressions,
including the original alias keys. A matching numeric interval alone never
establishes ancestry.

The host authenticates the project, binds aliases to live access checks and
supplies the complete history. Call `ListView::observe` in the same checked
computation, even for an empty list. Its borrowed result retains both endpoint
requirements, alias references and the observed restrictions. This profile
limits a read to 4,096 elements and 65,536 bytes in aggregate. The declaration
can impose a tighter bound. Metadata limits apply before copying policy names.

Recheck access, purpose, destination and all dependencies before release.
The view establishes compatibility only. Scientific use also requires a
matching result kind, evidence for the original run and an independent
admission decision. This change leaves the archive and proof formats intact.

### Reading an admitted scientific result

The `archive` profile separates contract decoding from live authorization.
Use `ScientificRead::check` with a read-only list view. Source and receiver
must agree on the result kind and pinned subject. Their payload declarations
must match the two endpoints. A shared key must describe a single contract.

Supply `ScientificRead::observe` with an independently authenticated manifest
and a proposed result. Recover the manifest from the trusted run store.
Never construct it from the candidate. The host binds the producer, input
cut, complete ordered evidence, assumptions, uncertainty, diagnostics and
payload to the seal, including every alias and nominal obligation. The
reader checks flow dominance and relies on the host for that binding.
The operation compares the run identity, producer,
payload handle, seal, count and ordered occurrence/dependency pairs. It
requires exactly one payload and 1 through 4,096 distinct nonzero root
occurrences. Distinct occurrences may share evidence and remain dependent.

All handles are local to the same admitted computation. Deserialization or
cross-process transfer requires fresh admission. The host must authorize the
complete obligation set for the requesting principal and check it again on
release under the requested purpose and destination. Changed partitions,
revocation and substitution invalidate the computation. A reviewed transfer
borrows the original manifest. It grants no further effect, proves no
statistical assumption and creates no new assertion.
