# Type checking across profiles

Review draft for P2.3. Apply [P2](../scalable-knowledge.md) §§3–4 and 7
and the [semantic profile](GOL-v3.1-Semantics.md). This specifies the
bridge between [ordinary types](../../rust/src/semantic/types.rs),
[GOLT v1](../shapes.md) and [rule domains](../../rust/src/rules/typing.rs).
It introduces no syntax or change to their individual decoders.

## Resolution and assignment judgment

Under one admitted graph Γ, retain both a declaration key from P2 §4 and
a source profile for each node. Bind external definitions to tenant,
owner, namespace, ontology identity, version, symbol kind and key, exact
source revision, generation, deployment, digest, mandatory capabilities
and verification evidence. A scoped issuer must distinguish owner system,
installation, workspace and collection. Reusing the same local integer
across issuers never binds two occurrences. Require the independent
[reader expectation](GOL-Migration.md#reader-matrix) before lookup.
A use site consists of owner, member path, access mode and expected node. Perform these checks in order.

1. Resolve exact pinned declarations before expanding aliases. Intern
   applications by constructor and ordered arguments. Reject open terms
   and require an explicit finite instance table closed under all field
   references. Resolve each application against that table, without
   generating additional instances. This rejects an expanding chain
   T(A) → T(List(A)) before recursive specialization.
2. Keep inheritance, inline layout, finite construction and policy
   dependency as four separate graphs. Reject inheritance and inline layout
   cycles. Explicit indirection breaks layout recursion. Compute productive
   nodes by the [v1 construction rules](../shapes.md#substitution-and-productivity)
   extended with empty lists and None. A reference is a finite key whose
   resolution is a separate instance obligation. Require inhabited concrete
   shapes. This structural check gives no existence guarantee for a database
   satisfying arbitrary cross-record constraints.
3. Compute a sufficient, decidable judgment Γ ⊢ T ≤ U at a read site.
   Start with reflexive and declared nominal ancestry, retaining aliases'
   guards. Also seed pairs of options, bounded immutable lists and closed
   applications of the same constructor. Compare wrapped types and require
   producer maximum ≤ consumer maximum for new read-only list uses, equal
   maxima where required by v1. Check every inherited member and constructor
   bound under P2 §4.
   Require invariant argument keys for every parameter reaching a write,
   key or reference position, including through nested applications.
   Propagate such uses to a fixed point before permitting covariance.
   For recursive comparisons maintain candidate node pairs and remove a
   pair whenever a required local comparison fails. Admit cycles of
   comparisons only through a strictly smaller decoded subvalue. Reject
   failed declared edges and unguarded comparison cycles. Never add pairs
   just because two declarations have equal fields.
4. For a common nominal refinement lineage intersect integer bounds by
   maximum lower and minimum upper endpoint. Reject an empty required
   interval. A tag restriction intersects the permitted finite tag set.
   Require every possible producer tag admitted with a compatible payload.
   A closed union has one discriminant and exactly its declared payload.
   Record and interface values retain concrete tags and all concrete fields.
   Require identical inherited invariant obligations or a checked implication
   beyond this fragment. Construction defaults are explicit operations with
   lineage. Two inconsistent schema bounds fail checking. Two conflicting
   reports satisfying the schema can coexist.
5. Apply the source and destination profiles' constraints together. Both
   must admit the same encoding and concrete tag for direct use. Preserve
   v1 list-bound equality whenever that rule applies. A change of encoding,
   unit, nominal family or clock requires an explicit checked map. Ports
   additionally check P2 §4 variance, all reachable dispatch guards and
   the plan's effect conditions. An assignable value can still lack a legal
   destination.

For a finite canonical value x accepted at T, successful direct assignment
implies structural acceptance at U given adequate validation resources.
Induct on decoded size after removing finite alias and ancestry chains.
Interval and tag inclusion prove the scalar cases. For records the original
tag selects the same concrete validator and every required field is present.
Each recursive obligation uses a smaller value. The same induction applies
to a chosen payload, Some and each immutable list member under the admitted
length bound. Invariant slots retain their exact contracts. A mutable
Box<High> widened to Box<Percent> would accept 1 where High requires at
least 80. Join restrictions over every conversion, actual tag and decision
before disclosure. The argument assumes faithful decoding and checked
invariant implications. It proves neither successful allocation nor access.

## Standard bindings

Extend the [existing sources](../../rust/src/knowledge/standard/) under
new exact versions. Preserve the v1 source set and its four-module API.

* An individual has a stable issuer-scoped identity. A quality depends on a
  bearer. An event occurs and a situation holds. A role assignment relates
  a bearer to a context for a contained period. None of those assignments
  changes the bearer's identity. A relation occurrence owns its own key
  and all role occurrences under P2 §4. Validate cardinality and permissions
  on raw targets. Semantic distinctness after equality is an additional
  explicit constraint. Two transfers (A,B,5) and (A,C,7) projected to
  recipients and amounts cannot be rejoined on sender. Require the original
  transfer key to prevent constructing (A,B,7).
* Project each rule domain from a declared finite key collection only.
  Check a bijection between admitted scoped keys and local dictionary
  entries by both inverse laws and coverage. Pin the dictionary for all
  substitutions. Recursive value types never supply an implicit enumeration.
* An observation pins bearer and quality, procedure, instrument and
  calibration where applicable, sample or frame, phenomenon time, result
  availability, recording, uncertainty and missingness. Use an explicit
  missing-result tag instead of a numeric sentinel. Require the catalog to
  authenticate kind, dimension and coefficients before using
  [exact conversion](../../rust/src/knowledge/measurement.rs). In coherent
  coordinates c = sx + o, s positive, omit o for differences. Thus 0 °C
  as a point maps to 273.15 K and a 1 °C difference maps to 1 K. Reject
  energy as torque, overflow and unapproved contextual conversions. A
  rounded estimate requires a fresh derived record with error semantics.

## Discriminating gates

For n closed nodes and e dependencies, productivity with reverse counters
costs O(n+e). A pair worklist costs O(n² + d) records and operations for
dense handles and d expanded comparison dependencies once candidates are
known. Charge ancestry, policy-set closure, application expansion, decoding
depth and bytes separately. Bound d before expansion. A validated dictionary
of k keys uses O(k) entries and O(k log(2+k)) ordered comparisons.

Compare all legacy fixtures to their original validators. Generate bounded
inhabitants for each accepted pair and validate both ends. Include empty
interfaces, guarded recursion with and without a base, an unknown union
tag, inverted bounds, two unrelated percent types, a nested mutable
parameter, a hidden concrete subtype and a stale dictionary inverse.
Require Verus obligations for interval inclusion, guarded descent and
preserved restrictions, with separate parser and hostile archive tests.
