# Composition of plugin actions

A composition declares a closed set of operations and the property names
through which they interact. Authorization stays with the trusted host.
Only the complete active set can establish the absence of an operational
cycle. Check it on installation, activation, change and withdrawal.

## A round trip between two plugins

The following block belongs inside an ontology with a local entity or
relation named `Anchor`. The anchor governs access to the plan. A type
block, if present, must have the same owner. The compiler resolves one
global composition per project.

```gol
composition Inspect on Anchor {
  plugin capture version "1.0.0";
  plugin review version "2.0.0";

  port sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;
  port sensor.processed: i64 version "1.0.0" label Internal requires data.use;

  action capture.acquire uses camera at lab for quality
    label Internal requires camera.use;
  write capture.acquire to sensor.raw as i64 version "1.0.0";

  action review.inspect uses report at lab for quality
    label Internal requires report.use;
  read review.inspect from sensor.raw as i64 version "1.0.0";
  write review.inspect to sensor.processed as i64 version "1.0.0";

  action capture.save uses record at lab for quality
    label Internal requires record.use;
  read capture.save from sensor.processed as i64 version "1.0.0";

  pipeline inspect = capture.acquire -> review.inspect -> capture.save;
}
```

The two data edges exist even without the pipeline. The final action
depends on both earlier actions, with all five named obligations.
Adding `pipeline feedback = capture.save -> capture.acquire;` closes
a cycle and rejects the whole plan. Reading a property in the action
that writes it is also a cycle in this profile. Model immutable prior
state as a separate pinned external source and obtain deployment approval
for its identity. An alias for the writable property is invalid.

## Contract language

Pass the body between braces to `composition::Plan::compile` when using
the Rust API. Order is immaterial except within a pipeline. All versions
are quoted exact semantic versions, including any build metadata.
A name is a canonical GOL qualified name. Types are local name segments.
The following grammar uses angle brackets for metavariables.

```text
plugin <name> version <version> ;
source <name> : <type> version <version> <policy> ;
port <name> : <type> version <version> <policy> ;
action <plugin>.<action> uses <capability> at <destination> for <purpose> <policy> ;
read <action-name> from <property> as <type> version <version> ;
write <action-name> to <property> as <type> version <version> ;
bridge <name> version <version> from <type> to <type> requires <guard> ;
transform <action-name> via <bridge> version <version> ;
pipeline <name> = <action-name> ( -> <action-name> )+ ;

<policy> = label <classification> requires <guard> <restriction>*
<restriction> = compartment <name> | purpose <name> | destination <name>
```

An action ID consists of a plugin name followed by one segment. Each
action requires a named implementation capability and at least one
read or write. The plugin table pins its implementation version.
A source is an external read-only property. A port has exactly one
writer, including when several pipelines reference the same action.
Effects bind the property version explicitly. Names and version pins
must be reconciled with the actual deployment before scheduling.

With no type schema, `i64`, `bool` and `String` are distinct and invariant.
With a schema, write promises must be assignable to the port and its
values must be assignable to the reader. Without a bridge, every read
type must be assignable to every write type. This conservative rule
requires an explicit contract for a change of representation. A bridge
has one input and one output. An action using it must have exactly one
read and one write. Its read must fit the bridge input and the bridge
output must fit its write promise. An example in a schema with an
interface `Reading` and a refinement `Percent` is

```gol
bridge project version "1.0.0" from Reading to Percent requires data.convert;
transform review.inspect via project version "1.0.0";
```

The checker verifies type inclusion. The host must pin the implementation
and validate actual values. Equivalence of business meanings, losslessness,
physical unit conversion and temporal interpretation require separate
evidence. Use distinct nominal contracts for distinct meanings, especially
when two payloads share the same scalar encoding.

A classification is `Public`, `Internal`, `Confidential` or `Restricted`.
Compartments are conjunctive. Repeated distinct destinations or purposes
give an allowlist for that dimension. An omitted list imposes no extra
restriction. A repeated identical restriction is invalid. All named guards
must be resolved under the approved authority. Unknown or inaccessible
inputs cause refusal.

## Linking and operational semantics

`Plan::link(&[&producer, &consumer], schema)` requires identical schema
digests, including agreement on whether a schema exists. Each action has
one owner. Identical declarations shared across plans can coalesce. An
exported port replaces a same-name source only when the rest of the
contract agrees exactly. The compiler then rechecks the entire union.
For example, one plugin may read a source produced by the other. If both
do this in the same pair of actions, both plans may compile separately
while the link fails with `Error::Cycle`. Authenticate each plan and
anchor independently and restrict linking to the intended tenant and
authority. Never discard an unavailable plan to make the union pass.

For action set A, materialize an edge (a,b) whenever a writes a property
read by b or the pair appears consecutively in a pipeline. A reference
in the ontology contributes no edge. Recursive positive rules operate
inside their bounded logical evaluator. Their evaluation creates no
permission to execute an action. External triggers and emissions must be
represented by declared pipeline edges or typed property effects. Reject
implementations with hidden effects.

The compiler removes ready actions in lexical order using Kahn's
algorithm. It then verifies full coverage, uniqueness and strict rank
increase on every materialized edge. A cycle would give a chain of
strict increases back to its own rank. Conversely every nonempty finite
acyclic graph has an indegree-zero node, since repeatedly following an
incoming edge would otherwise repeat a node. Removing a ready node
preserves acyclicity. This proves completeness of the ordering check on
the materialized finite graph. The production rank comparison is shared
with the Verus kernel. The abstract no-cycle theorem assumes that the
edge relation is complete and ordered. Parsing, graph construction, the
map from real effects to names and the scheduling implementation remain
trusted. A permutation oracle checks all 512 three-action relations,
including self-loops, independently of topological sorting.

For each action a, let L(a) join its own policy, all input and output
property labels, all endpoint type floors and both bridge type floors.
Let G(a) collect the corresponding guards, including the bridge guard.
In the verified order the compiler computes

```text
F(a) = L(a) join all F(p) for predecessors p
O(a) = G(a) union all O(p) for predecessors p
```

Induction over ranks gives exactly the join and union over the entire
ancestor set including a. The compiler separately retains ancestor IDs,
direct guards and endpoint bindings. Equal guard names at different
sites can require distinct concrete permission checks. Every property
must dominate its type floor. Every output must dominate F(a), and the
destination and purpose must be admitted by F(a). Output floors
participate because write outcomes can control later effects. This
conservative model can reject an otherwise safe multi-output action.

## Execution and revocation

1. Authenticate archive pins, schema, anchor, plugin versions, capability
   implementations, bridges and all property bindings. Verify the full
   linked plan at a consistent configuration cut. Confine implementations
   to declared effects. Reject aliases and unexpected event sources.
2. Establish the tenant, principal, instance history and current controls
   in an IFC computation. Include anchor, branch decisions, cache lookups,
   prior failures and all observed labels. Validate payloads against the
   pinned type schema.
3. Call `Plan::check_action` with that computation and a callback making
   one coherent live decision for the whole obligation set, including
   every ancestor site and actual object. It checks clearance, purpose,
   destination and writes before calling the authority. Any rejection
   poisons the computation. Treat diagnostic data as protected.
4. Repeat the check immediately before each effect using current evidence.
   The host must fence revocations and stale attempts, persist exact
   provenance and enforce effect ordering and idempotence. This API
   caches no grant and provides no distributed transaction.

## Bounds and encoding

The flat scanner accepts ASCII names, quoted versions, whitespace and
GOL line and block comments. Each raw body and normalized body is limited
to 65,536 bytes. A link admits at most 256 plans and 65,536 total bytes
of normalized inputs before deduplication. Additional bounds are 1,024
statements, 160 tokens per statement, 128 bytes per token, 256 actions,
64 effects per action, 64 actions per pipeline and 4,096 generated edge
occurrences before deduplication. Each checked combined set of guards,
compartments, purposes and destinations is limited to 512 entries.
Admission fails before issuing a partial schedule.

With V actions, E edge occurrences and B bounded set size, scheduling
costs O((V + E) log(V + 1)) ordered-map operations. Propagation includes
O(E B log(B + 1)) set work and at most V² ancestor memberships. Direct
substitution checks at most the product of read and write counts per
action. These bounds exclude schema compilation and external permission
checks.

The composition payload begins with ASCII `GOLM`, byte 1, then the
big-endian u32 length and bytes of the normalized UTF-8 statements.
Each statement uses single spaces between tokens, a semicolon and LF.
Restrictions sort by (kind, name). Statements sort by bytes. A zero byte
means no schema. Byte 1 introduces the 32-byte SHA-256 digest of the
canonical schema. The remainder contains ordered UTF-8 action names,
each followed by a zero byte. Total size cannot exceed 100,000 bytes.
`Plan::from_bytes` recompiles the recipe and compares the entire encoding,
including order and schema identity. The enclosing archive must prevent
replacement by a different valid plan. Changing these semantics requires
a new payload version and explicit recompilation from reviewed sources.
