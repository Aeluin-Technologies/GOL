# GOLC migration and compatibility

Draft 1 for review. Apply [P2 §§3–4, 6, 9–10](../scalable-knowledge.md)
and [GOLC v2](../knowledge-archive.md). The architectural name v3.1
allocates no package version. Preserve legacy bytes and APIs for unchanged
projects. Plan a 0.4 Rust line if mandatory admission changes break 0.3
callers. Decide the release after an API and consumer audit.

## Reader matrix

| Independently expected artifact | Permitted interpretation |
| --- | --- |
| GOLC version/content 1/0 or 2/3 | Existing ordinary or knowledge definitions respectively, under their original feature sets and exact pin. |
| GOLC 1/1 or 1/2 | Legacy instance revision or snapshot under its authorized legacy definition. Refuse a P2 definition even with a matching digest. |
| GOLC 3/4 | Proposed P2 definition under the full authenticated P2 §9.1 catalogue and required capabilities. Any P2 dependency forces the outer upgrade. |
| GOLD 2 | Only [static mask 7](../gold-v2.md) at the reviewed baseline. Dynamic domains need an independently versioned incompatible capability with separate fixtures. |
| GOLT 2 and GOLM 2 | Proposed type and composition contracts. Require exact feature sets, owner, compiler, artifact and dependency bindings. |
| GOLE 1 or 2 | Original finite proof or separately verified new proof under its own checker. Keep GOLP v1 as bounded page transport. |
| P2 instance | Refuse until a separately incompatible format binds the exact definition, validation semantics, occurrence layout and minimum reader. |

Require an authenticated external expectation binding issuer, target, use
site, owner, artifact pin, content kind, minimum profile and exact required
capabilities. Check feature support before ordinary lookup, including on
legacy, warm, parser-free, local, remote and export paths. A minimum is a
set of requirements, never a numeric version comparison alone. Reject
unknown combinations. Authenticate the bounded directory and check both
directions of catalogue coverage before exposing a definition. Continue
to authorize protected payloads lazily. Include expectation and capabilities
in cache identity. Never persist an authorization decision as a definition.

A genuine 3/4 header must fail in the actual 0.3.0 reader. A disguised
2/3 archive could pass an older reader at ordinary lookup. Require an
independent publisher and capable-reader inventory before routing P2.
Test stripped manifests, substituted owners, valid refreshed transport pins,
unknown inner bits, legacy instances, mixed-generation pages and stale cache
hits. Require refusal before disclosure even on a request for an unrelated
ordinary symbol. Keep sparse project publication disabled through these gates.

## Mapping certificate

For source A, target B, record the exact input scope and cuts, mapping
revision, finite domain D, mapping primitives, stable-key and revision
maps, reference paths, value and query translations, preserved fragment Q,
failure cases, approved losses, authority map and optional inverse. Apply
the P2 §4 laws to every retained object and reference. Additionally require

* A total injective key correspondence over D preserving issuer and object
  identity. Record every source occurrence and target role ordinal, including
  repeated endpoints across roles. Verify predecessor order, withdrawals,
  versions, conflict lines and historical reference targets at each cut.
* Per-use obligations mapped to the same protected targets or approved
  successors, with no weaker flow and no enlarged release authority.
  Structural query equality compares corresponding admitted views. Claim
  full behavioral equivalence only when the authorization domains also agree.
* For sequences M then L, require M(D) inside the domain of L and every
  translated query in the fragment preserved by L. Substitution of the two
  reference and query equations gives the composite laws. Compose inverse
  functions in reverse order and check both directions on the promised sets.
* Label evidence as a finite snapshot check or a universal proof over
  declared primitives. Replaying a finite corpus cannot promote arbitrary
  transforms. Reject an undeclared loss. A lossy derivative receives a
  fresh identity, lineage and full duties and cannot replace its source.

For the first finite migration, preserve all v1 blocks allowed inside
3/4 byte-for-byte with original owners or refuse unsupported combinations.
Where upgrading GOLD v1 to static GOLD v2, require the pinned original
logical source and independent recompilation matching the original object.
Compare signed facts and every rule/substitution origin in the common
fragment. Recover body positions from the typed source. Collapsed grounded
premises alone cannot reconstruct positions. Retain the old proof with its
original pin, checker, inputs and custody. Generate a new proof against the
target, linking both through the correspondence certificate. Never change
an old proof's archive field to claim a target proof.

For History v1, map each independent root to its own line. Follow local
predecessors and preserve revision ties under P2 §6. Test two roots of
opposite sign with a disjoint replacement of the first. After replacement
the old window retains only the opposing line. Earlier record cuts still
return both under current authority. Reject orphan withdrawals, merged
lines, reordered roles, unrepresentable affine conversions, and a type
widening that loses an alias guard.

## Recovery protocol

1. Inventory readers, originals, compatible checker binaries, exact source,
   policy dependencies and retained evidence. Fail on missing prerequisites.
   Install and test capable readers before enabling any new writer.
2. Stage privately by expected predecessor, command identity and payload
   digest. Validate both formats, mappings, historical queries and proofs.
   Quarantine any partial map and its affected referential closure. Publish
   no part of the promised snapshot on failure.
3. Shadow-read both generations. Freeze writes or replay intervening changes
   through the same map to an authenticated common cut. Recheck all current
   authority and atomically switch the active root, dependencies and replay
   record at the expected predecessor. Reject competing predecessors.
4. On interruption reconcile the durable command record and actual active
   generation before retry. Equal payloads may recover an existing outcome
   under fresh admission. Conflicting reuse fails. Treat an unacknowledged
   external effect as unresolved until the effect owner reconciles it.
5. For rollback, retain new history and reconcile every post-switch write.
   Require a checked inverse or independently verified reconstruction at
   the current cut. Otherwise freeze incompatible writes and retain the
   capable reader. No rollback restores stale grants. Retire originals
   only if all retention and independent replay obligations remain met.

Inject cancellation, crash, lost acknowledgement, concurrent write and
revocation at each boundary. Require an authorized coherent old or new
generation, or safe refusal. Recovery must preserve issuance high-water
marks, tombstones, reverse dependencies and currently required history.
The host owns the durability and linearization assumptions.
