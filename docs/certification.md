# Canonical finite deduction certificates

The Rust `certification` module ships with the `archive` feature. A reader
can check a proof without a source parser or a solver. A proof establishes
the least positive model **relative to an independent, complete snapshot**.
It carries no cryptographic signature, confidence estimate or permission.

## Authority and versioning

1. Authenticate a complete collection, its tenant, an immutable GOLC
   revision and the program commitment. Include the typed ground dictionary
   and substitutions in the program commitment. A rule key has meaning only
   inside that program.
2. Authenticate the exact source records and the temporal cut. Preserve
   observation identities, evidence versions, corrections, revocations,
   alternatives, control observations and the policy dependencies needed
   for future checks. Supply an unambiguous digest of this evidence as
   `Pin::inputs`. Equal atom sets may arise from different source records.
3. Build the expected `deduction::Snapshot` independently from that input.
   The scope revision is a positive logical database revision. Policy
   revision and physical storage version are separate.
4. Pin the collection identity, archive digest and evidence digest with
   `Pin::new`. Missing or zero commitments fail admission. Accept a pin
   only from an authenticated channel. Never take the expected pin or
   snapshot from an untrusted certificate.

The transport has a separate version from GOLC. Existing in-memory
`deduction::Certificate` values are proposals from an engine. To export a
proposal, independently replay it and call `certification::encode` on
the checked model. No implicit interpretation of older bytes is allowed.

## GOLE v1 binary profile

All integers are unsigned big-endian. All digests are 32 octets. This
profile encodes a complete closure at a single scope. The outer store
frames each record and limits it to `MAX_BYTES = 8,229` before allocation.

| Byte range | Contents |
| --- | --- |
| 0 through 3 | ASCII `GOLE` |
| 4 | Version byte 1 |
| 5 through 36 | SHA-256 snapshot commitment |
| 37 through the end | Zero to 4,096 two-byte ground rule identifiers |

The digest input is a concatenation of the following fields in order.

- ASCII `GOL/deduction/snapshot/v1` followed by one zero byte.
- Tenant, typed program, collection, archive and physical input digests.
- The eight-byte logical revision.
- The ascending sequence of two-byte base atom identifiers.
- The ascending sequence of ground rules ordered by identifier. Each rule
  includes its two-byte identifier, two-byte head and the ascending
  sequence of two-byte premise identifiers.

Every sequence, including a nested premise sequence, prefixes **each**
element with byte 1 and terminates with byte 0. Empty sequences consist
of just byte 0. These markers occur only in the digest preimage. The
witness vector in the envelope uses the record boundary. A partial key,
unknown version, redundant step or omitted consequence fails validation.
Even disabled rules contribute to the commitment.

For a snapshot with no facts or rules, revision 1, and five digests filled
respectively with bytes 1, 2, 3, 4 and 5, the complete hex encoding is

```text
474f4c4501aa6537f68ffb94772b1884ef3885b607d333198bae3f791b12ef8c6850ce55bb
```

## Canonicality and independent replay

Facts have depth zero. For each enabled rule, its offered depth is one
plus the maximum depth of its premises. Each derived head uses the
minimum pair of offered depth and rule identifier in lexicographic
order. Emit one witness per derived head, ordered by depth and then
head identifier. Keep every applicable rule in the verified model,
including alternative witnesses and cyclic support edges.

The encoder builds a reverse index over enabled edges. It consumes one
breadth frontier at a time and decrements one counter for each observed
premise. A rule reaches zero at its last premise. A head admitted at
that frontier cannot have a shallower derivation, or it would have
appeared in an earlier frontier. Selecting the least rule at that point
removes solver scheduling and edit order from the encoding.

The decoder independently replays the submitted steps from the base facts,
requires grounded premises and a new head at each step, and checks
saturation over every clause. This establishes inclusion in the least
model by induction on the trace. Conversely any closed set containing
the facts contains the least model, so saturation gives the reverse
inclusion. Cycles without a seed cannot supply their own first witness.

The decoder computes ranks along this grounded trace, checks strict
ordering by depth and head, and compares each head against every enabled
rule's offer. Each assigned depth has a concrete witness tree, so it
cannot be lower than the minimum. Induction on a shortest tree shows
the assigned depth is at most that tree's height, because every offered
rank bounds the head from above. Equality follows, and the same check
enforces the least identifier on ties. This argument needs both grounded
replay and the final scan. The decoder never calls the encoder or engine.

For F facts, R rules and P premise incidences, the index and rank checks
use O(F + R + P) auxiliary space and O((F + R + P) log(F + R + 2))
ordered-map work. F and R are each bounded by 4,096, and each rule has
at most 32 distinct premises. Counter descent visits each enabled
premise at most once. The codec performs no recursive descent on a proof
tree. Incremental evaluation still pays for whole-model validation and
canonicalization. Its total cost is not proportional to just the edit.

## Guarded operation and persistence

Use `Guard::evaluate`, `Guard::revise` and `Guard::recover`, or their
`_async` variants. Full access to every fact, rule, alternative and
absence in the collection is mandatory. Filtering an inaccessible
premise out of the input changes the logical problem. Deny instead.
A missing positive witness alone never implies a refutation.

- Supply authentic `partition`, `program` and `control` upper bounds. The
  guard observes them before calling any engine. For an edit, it also
  observes the previous stored flow. The destination must preserve the
  resulting restrictions and permit the declared purpose and destination.
- The authorization port must authenticate the principal and match
  `Request::scope`, `pin` and `snapshot` to an independently authorized
  snapshot. For both recovery and incremental edits, resolve and recheck
  the record identified by `Request::previous` and every ancestor. Validate the real route, environment and operation
  captured by the host. Return `Some(request.commitment())` only after
  independent approval. Return `None` if any dependency cannot be checked.
- The port runs before engine access and after validation, including for
  empty results. Use one consistent permission revision per decision and
  revalidate current authority before release. The stage affects the
  commitment. A read decision cannot substitute for release. A digest
  cannot establish freshness, identity or revocation status on its own.
- The calculation returns a single opaque error on failure and poisons
  the computation. Dropping an in-flight asynchronous authorization also
  poisons the computation. Cancellation before the first poll observes
  nothing. Suppress sensitive external diagnostics, traces and timing
  channels. The host owns worker isolation, supervision and admission.
- Journal the actual observations and authorization dependencies. Bind
  `Certified::history()`, `flow()`, the complete physical provenance,
  program, pin, scope, bytes and destination to a signed custody record.
  Retain links to prior records. A digest cannot replace this journal.
  Never persist an access grant in place of its obligations.
- On recovery, authenticate that record before reading its data. Supply
  its nonzero digest as the `custody` argument, immediately after the proof
  bytes. Include the stored flow and any cache or lookup dependencies in
  `control`. Both decisions receive `Request::previous() == Some(custody)`.
  Reauthorize the authenticated record and all retained ancestry there.
  Reject records lacking this ancestry. Hashing only the GOLE bytes
  loses dependencies and cannot identify the record.
- Recovery binds operation tag 3, the custody digest, and SHA-256 of
  the exact GOLE bytes into the execution commitment alongside the
  snapshot and labels. Tag 1 from pre-release proof-only recovery is
  retired. Records from that version require fresh independent validation
  of their original custody before reuse. An incremental revision binds
  tag 2 and its parent's execution commitment. Distinct authenticated
  histories therefore remain distinct across recovery and later edits,
  even when canonical logical certificates and output labels coincide.
  The host remains responsible for authenticating these inputs.
- After an edit, revoke stale publication handles and publish the new
  revision atomically. A withdrawal of permission requires denial and
  cache invalidation. It never authorizes deleting a premise and
  publishing a weaker conclusion.

The asynchronous methods await the two host decisions. Solver work is
synchronous and bounded for the reference engine. Schedule it on an
appropriate worker and confine any third-party solver. The synchronous
and asynchronous adapters share the wire format and checker.

## Evidence boundary

The mathematical arguments above specify the transport. The Verus
knowledge harness covers its explicitly named kernel and abstract replay
properties. The byte codec, SHA-256 implementation, container behavior,
canonical rank construction, host authentication, external authorization,
availability and persistence remain outside that proof. The test suite
includes a frozen vector, byte corruption and truncation, changed scopes
and disabled clauses, competing witnesses, a maximum-depth chain,
1,024 ordered pairs of recursive snapshot revisions, cancellation and
release denial. These tests are finite evidence, with CI results recorded
separately for the tested commit.
