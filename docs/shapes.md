# Versioned immutable type contracts

The GOLT v1 profile gives a plugin a closed vocabulary of wire types. It
models value compatibility. The [flow calculus](gol_ifc.md), current
permissions, approved transformations and execution controls still apply
to every exchange. Read this profile alongside the [knowledge design](knowledge.md).

## One module

A types block has a local security anchor in the enclosing ontology. Its
body declares an exact nominal scope. Pass only the body to
`shapes::Schema::compile`.

```gol
types Sensors on Instrument {
    module sensor.data version "1.0.0";
    refine Percent = i64[0..100] @label(Internal) @requires(sensor.read);
    refine High = Percent[80..100];
    interface Reading { value: Percent; }
    interface Located extends Reading { value: Percent; site: String; }
    record Sample implements Located @compartment(lab) {
        site: String;
        value: High;
    }
    record Audited extends Sample @requires(audit.read) {
        site: String;
        value: High;
        checked: bool;
    }
    record Envelope<T: Reading> @destination(Archive) { source: T; }
    instantiate Message = Envelope<Sample>;
    instantiate AnyMessage = Envelope<Reading>;
    union Outcome @purpose(review) {
        Data: AnyMessage;
        Missing: bool;
    }
}
```

All names in the block resolve in one namespace, independently of declaration
order. Identifiers use the GOL ASCII name grammar. Dotted names are allowed
for the module and policies. The version is an exact quoted semantic version.
Whitespace, line comments and non-nesting block comments separate tokens.
The primitive names `i64`, `bool` and `String` are reserved. An empty module,
field list or variant list is invalid.

| Declaration | Valid substitution |
|---|---|
| `refine A = B[l..h];` | `B` is an integer type and its closed interval contains the entire nonempty child interval. |
| `interface A extends B { … }` | The optional supertype is an interface. The child restates every inherited member with a compatible type. |
| `record A extends B implements I,J { … }` | The optional parent is a concrete record. Each implemented interface is explicit. Both clauses are optional. |
| `record Box<T: I> { item: T; }` | One type parameter appears directly in one or more immutable fields. It cannot shadow a type. The bound is a ground type. |
| `instantiate A = Box<X>;` | `X` satisfies the bound. Each argument and constructor pair has a unique concrete name. Further applications use declared names. |
| `union A { Tag: Payload; … }` | Closed tagged sum. Tags are unique, payloads are ground types and the union has nominal identity. |

Contracts use immutable data, so output fields are covariant. A child may
add fields. Dispatch validates these extra fields using the concrete tag.
An interface cannot appear as a concrete wire tag. There is no implicit
width coercion between unrelated records. A mutable reference, a function
input or an effectful operation would need different variance rules.
The profile has no syntax for them.

## Substitution and productivity

Let `P ≤ C` mean every canonical value accepted for producer `P` is accepted
for consumer `C` under the same schema. The compiler constructs a sufficient,
nominal relation for this implication.

1. Compute the reflexive transitive closure of declared inheritance and
   refinement edges, rejecting ancestry cycles. References to unknown
   names and open constructors fail.
2. For ground applications of a common constructor, compare their arguments
   by the same relation. Each step removes one matching constructor. Check
   all bounds and each inherited field against the resulting relation.
3. Compute a least fixed point of finite inhabitance. Scalars are inhabited.
   A record needs every field, a union needs one alternative and an
   interface needs an inhabited implementation. Each productive iteration
   marks at least one new name. Reject any unmarked concrete type. Abstract
   interfaces may have no implementers.
4. Compute the complete static information dependencies below.

Interval subtyping follows by transitivity of integer order. A well-formed
record value carries the actual descendant tag. Transitivity makes that
tag admissible at every supertype. The same concrete layout is validated at
each of these boundaries. Bound substitution changes only read-only fields,
and comparison of applications descends to the arguments. These facts give
a substitution argument by induction on the finite value. A recursive union
can describe a list with an end marker. A record requiring an infinite chain
of its own values is rejected. Finite inhabitance does not ensure every
inhabitant fits deployment resource limits.

`Schema::assignable` compares names in one schema. For external references,
`assignable_pinned` also compares both module names and versions. Install the
schema only under an authenticated archive commitment. An unchanged semantic
version alone cannot identify the bytes returned by an untrusted source.
Two distinct nominal refinements with the same bounds require a declared
ancestry edge or a separately approved transformation.

## Values and security

Values use compact UTF-8 JSON with recursively sorted keys and canonical
serde_json escapes. Integers must use the exact signed integer representation.
Strings and booleans are primitive JSON values. Record values have only
`fields` and `type`. A sum has only `tag` and `value`. A valid `Outcome` is

```json
{"tag":"Data","value":{"fields":{"source":{"fields":{"site":"A","value":80},"type":"Sample"}},"type":"Message"}}
```

The implementation sorts and re-encodes before accepting a value. Duplicate
keys, insignificant whitespace, unknown members, missing fields, unknown
tags and floating point substitutes for integers fail closed.
`Schema::validate` is for trusted checks on already authorized inputs.

Annotations precede a field list or the terminating semicolon. One optional
`@label` selects `Public`, `Internal`, `Confidential` or `Restricted`.
Repeat `@compartment`, `@purpose`, `@destination` or `@requires` with
distinct names. Within a declaration purpose and destination names form
their respective allowlists. Missing lists are unrestricted at this layer.

Admission must resolve every declared guard, including those on currently
unused templates. `Schema::policies` enumerates authored policies in nominal
order. `Schema::floors` exposes the effective policies on ground types,
including interfaces and the three built-in primitives.

The dependency graph includes every field and alternative, integer ancestors,
generic constructors, bounds and actual arguments. Record dispatch links
parents and children in both directions. This intentionally overapproximates
possible branches, including other implementations of a shared interface.
For each ground type the compiler joins the policies of all reachable names,
including itself. Confidentiality takes the maximum, compartments and guard
names take unions and release lists intersect. An empty intersection
prohibits release. Extending an existing dispatch family without modifying
old declarations cannot lower its previously computed floor. The compiled
schema must still be repinned after any such extension.

Even `{"tag":"Missing","value":false}` retains the `lab` compartment,
`sensor.read`, `audit.read`, the destination `Archive` and purpose `review`.
A domain-specific missing marker has no authority to reveal which data was
inaccessible.

For an actual transfer, the host must authenticate the schema, source type,
value, tenant, control dependencies and all prior evidence. Resolve every
guard to its concrete policy and object. Authorize the read before exposing
bytes. Pass the original producer type and the accumulated requirements to
`Schema::observe`. It observes the joined label before inspecting the value,
poisons the computation on failure and returns the full flow and combined
guards on success. A scalar upcast loses its source tag in JSON, so discarding
the producer history would be unsound. Keep the returned requirements for
subsequent values and transformations. Include destination requirements,
check the actual channel and purpose and reauthorize the complete evidence at
one consistent decision before effects. The IFC computation tracks labels.
It cannot recover dropped guard mappings or concrete object identities.

## Archive and budgets

GOLT v1 begins with ASCII `GOLT`, one byte `01`, the body length as a
big-endian unsigned 32-bit integer and the exact canonical type text.
Declarations, field names, tags, interfaces and annotation sets are sorted
by name. Public labels are elided. Decimal integers are normalized, and
only required token separators remain. `Schema::from_bytes` rejects any
other version, recompiles all declarations and compares the complete encoding
byte for byte. The enclosing archive authenticates this payload. Migrating
a contract requires recompilation and republication with an approved pin.
The standalone payload provides no signature, lookup authority or permission.

| Resource | Upper bound |
|---|---:|
| Source body or encoded value | 65,536 bytes |
| Declarations excluding primitives | 128 |
| Members or tags per declaration | 32 |
| Annotations in the module | 256 |
| Identifier, qualified name or version | 128 bytes |
| Value root depth | 0 |
| Maximum nested value depth | 32 |
| Typed nodes visited per value | 4,096 |

With `n` ground names, `e` graph edges, `f` members per declaration and
`p` policy atoms, repeated reachability costs at most
`O(n (n + e) log n)` ordered-set operations. Covariance has at most
`n²` pairs times `n` constructor descents. Field checks take at most
`O(n² f)` relation lookups. Each root joins at most `n` policies with at
most `p` atoms each. Space includes the `O(n²)` relation and
`O(n (f + p))` materialized layouts and floors. Wire decoding and canonical
comparison precede bounded typed traversal.

The production interval checks call the same `knowledge_kernel::covers`
predicate as the Verus harness. The parser, fixed-point loops, generic
substitution, dispatch closure, JSON codec, guard binding and host read and
release decisions remain in the trusted boundary. The argument above is
mathematical. The tests in `rust/tests/shapes.rs` exercise it through a
finite interval oracle, negative examples, a frozen payload, recursive
values and monotone dispatch policies.
