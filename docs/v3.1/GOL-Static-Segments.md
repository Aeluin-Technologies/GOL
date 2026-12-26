# Private static evidence segments for P2.2 review

Draft 1. Review before implementation. This proposal assigns no registered
identifier. All ASCII tags below are private candidate tags. Nothing here
enables GOLC 3/4, GOLE 2, serving a mixed archive, export or publication.
It specifies the **detached relation catalogue** inside a future static
proof. A definition catalogue also needs a complete, independently approved
roster of all typed declarations, blocks, owner routes and dependencies.
This draft cannot stand in for it.

Apply GOL docs/scalable-knowledge.md §§3, 5.3, 9.1–2 and 10,
docs/gold-v2.md, docs/provenance-pages.md and docs/v3.1/GOL-Proof-System.md.
Baseline 05b4280 and 030984a permit internal tuple replay. The admission
and authority inputs below are required even when those APIs succeed.

## Scope of the claim

One freshly admitted finite program at one cut, with one complete partition.
Only signed static GOLD 2, exact feature mask 7, complete alternative replay.
No history import, maintained predecessor, withdrawals, aliases, equality
quotient, time shifts, dynamic domains, other compiler formats or execution
receipt. A host requesting any such capability must reject the package.
Absent relations in these unsupported families cannot be silently interpreted
as empty under a stronger claim.

Only a private yes/no claim about this closure may be computed. Protect
bytes, keys, roots, costs, error classes and success under all dependencies.
The host owns live fencing, custody and disclosure. A complete source is
independently authorized before reading any candidate. Recheck all current
authority at the final handoff, including empty inputs, controls and obsolete
supports used by any supplied custody chain. A prior computation can never
be recovered using this fresh profile. If a parent or its revocation state
is required, refuse. A separately admitted new calculation has a new
operation identity and cannot discharge the historical receipt.

## Octets and required independent inputs

Concatenation is written with spaces. All integers unsigned big endian,
u8/u16/u32 have 1/2/4 octets. D is exactly 32 bytes. H is SHA-256. A
quoted tag is literal ASCII without NUL. No alignment, implicit values,
extensions, trailing bytes, unknown role, or unknown flag. Reject all-zero
pins except for the explicit empty descriptor sentinel below.
Indices are zero based. Key comparison is unsigned octet lexicographic.
All counts and lengths are checked before addition, multiplication, slicing,
reservation or allocation. Reject overflow, excess and incomplete consumption.

The trusted channel supplies the following prefix P by value, independently
of every submitted file. Compare the full prefix, including all versions.

    "GSCQ" 01 "GOLD" 02 00000007 01
    tenant:D revision:D envelope:D issuer:D owner:D program_name:D
    archive:D compiler:D checker:D gold:D security:D source_snapshot:D

Here 01, 02 and 00000007 denote hex octets. The last 01 selects the exact
packing below. P is 399 bytes. Each D is a distinct typed slot. Pins except
gold are opaque commitments under externally authenticated contracts, never
values chosen by a candidate. The host checks expected type, release profile
and issuing authority, including independent compiler/checker allowlists.
Tenant and revision identify the precise partition and source version cut.
The pre-page envelope covers all P2 §3 fields known before packing including
resource limits, operation kind, owner use site, authorities, stable
source declarations and dictionaries. Exclude every new derived root,
page and manifest. Unique operation
IDs, actual traces and historical parent roots belong to custody only.

The stable source roster lists only issuer namespaces, authorities
and declared relations. Source_snapshot pins the changing active occurrence
roster, raw source identities, supporting revisions, obligations, admitted
observations and exact empty seals before packing. It can change under
unchanged source declarations. The revision slot pins the version cut,
not a digest of the observations selected at that cut. A, B and C are
independent test universes, never successive states under one authority.
Source_snapshot cannot depend on the input directory.

Archive pins a separately
authenticated definition header, never a containing proof or descendant
of this evidence. GOLD is SHA-256 over the full canonical, typed program.
The host also supplies independently authenticated **complete** seal and
active occurrence records, checked as described below, and a trusted
expectation for the detached catalogue digest. Availability of that digest
alone is insufficient. None of these requirements can be read from P as
authority. Synthetic fixture pins are only test doubles.

## Records and canonical order

Reconstruct GOLD under its exact independent digest, enforcing the existing
262144-byte image and 65536-byte source bounds, canonical source, descriptors
and complete typing. Reject legacy GOLD 1 or unknown bits even if repinned.
Build lexical ordinal tables from canonical ASCII names, never candidate
indices or physical join order. Predicates (input and output together) and
rules have separate u16 ordinal spaces. At most 65536 predicates and
65535 clauses fit, since GOLD stores a u16 clause count. Each
predicate argument and each rule variable has a known domain. Member
ordinals are u8 in ascending member-name order within that nominal domain
(1–256 members). Each identifier satisfies the GOLD scanner, at most 64
bytes. Reject unrepresentable dictionaries. Ordinals have meaning only
under this GOLD pin. No string or variable name is decoded from a record.

A signed atom A is predicate:u16 arity:u8 member:u8 × arity sign:u8.
Arity 1–8 equals the signature exactly. Sign 00 is support and 01 refutation.
A substitution U is rule:u16 width:u8 member:u8 × width. Width 0–16
equals the number of distinct variables in that rule. Include variables
in all body occurrences, in lexical variable-name order. Validate each
ordinal against its own domain before use. Instantiate all head and body
positions from the checked template, preserving coincident occurrences.

Exactly five roles, in this order. The key is always the specified byte
prefix of one full record. No independent key or record lengths inside
a segment. Every variable width is determined by the verified program and
checked against the explicit width.

| Role (hex) | Key | Value | Maximum rows |
| --- | --- | --- | ---: |
| 01 seals | input predicate:u16 sign:u8 | occurrence_count:u32 seal:D | 16384 |
| 02 active occurrences | occurrence:D | source_revision:D obligations:D A | 16384 |
| 03 closure | A | depth:u16 | 16384 |
| 04 first witnesses | depth:u16 A | alternative_ordinal:u32 | 16384 |
| 05 alternatives | U | empty | 65536 |

All keys strictly increase within a role, including across page boundaries.
Verify before insertion. No duplicate is tolerated, even byte identical.
Each declared input has both signs sealed, including zero counts. Seal D
authenticates the exact signed relation under the independently verified
source roster and cut, including explicit emptiness. Occurrence D is an
opaque injective identifier within that roster, covering issuer, assertion,
revision, role, position and use. The host checks the full correspondence
and unique issuer namespaces before admission. Each active source revision
and obligations digest must match the independent manifest at that identity.
Compare the whole sorted input stream to the authorized stream both ways,
including the exact seal roster, counts by signed predicate and checked sum.
No output occurrences. Never use a manifest reconstructed from candidate
rows as the independent oracle.

Only after occurrence equality, project to distinct A for B. Repetition
under different occurrence identities is significant even if B is unchanged.
Role 03 equals B at depth zero with no other input atoms. Every other row
is a derived predicate with depth 1 through |closure|−|B|. Role 04 contains
exactly one matching depth and atom per derived row. Require the exact
one-to-one correspondence with the sorted (depth, A) projection of the
derived rows before inserting any witness into a map. Reject two depths
for the same atom even if the two composite keys differ. The ordinal is
the absolute zero-based record index in the complete role 05 stream.
Check it strictly below that role's count. No witness for a base row. Rule and substitution
determine head, ordered body positions and all bindings. Independently
check descending depths, saturation, exact supports and minimal depth then
least U for ties. Never compare only counts or accept a nonminimal proof.
Neither GOLP nor approval of a digest establishes these properties.

## Packing and commitment order

S0 = H("GSC.scope.1" P). Roles 01 and 02 use binding Bn = S0.
Each role has one directory descriptor even when empty. The descriptor
layout is the same for all roles. The two key lengths are separate u8
values. Keys are at most 32 bytes. Continuation ffff is the terminal u16.

    role:u8 Bn:D ordinal:u16 continuation:u16 count:u32 n:u32
    lo_len:u8 first_key hi_len:u8 last_key child:D

Exactly one nonempty segment per populated role, ordinal 0000, continuation
ffff. Its descriptor is 79 + lo_len + hi_len bytes. A zero-count role has
ordinal 0000, continuation ffff, n=0, both lengths zero and child=32 zero
bytes, with **no** segment or transport object. Any other spelling fails.
A populated role has both nonempty exact endpoint keys and a nonzero child.
No partial manifests, second segment, overflow chaining or alternate packing.

Each nonempty segment has exactly n logical bytes, at most 8388608.

    "GSCS" 01 role:u8 Bn:D ordinal:u16 count:u32 records

The prefix is 44 bytes. Before hashing any page the reader checks all five
envelopes. Each populated role must have a valid typed prefix, ordinal zero,
positive bounded count and a record area between count times the minimum
and maximum record widths. These checks can only reject. The reader checks
the header again after authentication. Count, role, ordinal, scope and both endpoint keys
must match the descriptor. Split the whole segment at 32768-byte boundaries
using unchanged GOLP v1, even if a record straddles a transport page.
Its three scope components are exactly tenant:D, revision:D and
"GSC.segment.1" Bn role:u8 ordinal:u16. Use the existing u16 component
lengths, scope digest, page hashes and exact v1 manifest bytes.
Child = H("GSC.child.1" manifest_bytes). Maximum manifest is 8233
bytes. Every page is authenticated before use, every repeated address
retains its position. No empty page for an empty role.

Let Dr be the complete descriptor for role r, including an empty descriptor.
Compute I = H("GSC.input.1" S0 D01 D02), S = H("GSC.bound.1" S0 I).
Reconstruct D01 and D02 by canonical packing of the independently
authorized seal roster and active occurrence stream. Require equality
to both submitted descriptors and records. Derive the trusted S from
that independent reconstruction and P. The corresponding internal
binding is exactly StaticProofPin::new(GOLD requirement, S, compiler,
checker, gold) with the nine-byte requirement from P. Never substitute
S0, M, Q or a candidate-selected scope. Do not copy a proof pin into
the trusted side of this comparison.

Roles 03–05 use Bn = S. Compute the private logical commitment
M = H("GSC.model.1" S D03 D04 D05). The detached catalogue Q is exactly

    P D01 D02 D03 D04 D05 I M

Q is 858–1178 bytes by the general bounds. The detached pin is
H("GSC.catalogue.1" Q). Recompute all bindings and compare the external
pin, not a trailing claimed digest. Resolve exactly the five descriptors,
the exact manifest and page sequences, and no extra delivered objects.
A shared backing store may hold unrelated data outside this request.
M concerns a single projected input view under P. Operational history,
release scope, custody parents and traces require a separate commitment
under the full P2 model. No custody root or replay receipt is defined here.

## Checked resource policy and refusal

Bound the catalogue before buffering. Require role totals above and an
aggregate of at most 8388608 logical segment bytes, 260 page references
and five nonempty manifests, checked before fetching pages. Process records
sequentially with at most 108 bytes per single record, one bounded transport
page and independent keys for cross-page ordering. Reject excess lengths
and malformed ordinals before building owned Rust data. Count all attempted
work, including refused attempts and repeated physical pages.

For this proposal separately bound byte and dictionary scans by the size
and shape limits above. Compare input and record streams linearly. Reserve
logical memory before materializing candidates. Charge 2048 + 640×arity
per closure row, distinct input copy and active occurrence, 2048 + 768×width
per support and independently per copied first witness, 512 per seal,
plus all retained segment, dictionary and intermediate buffers. Charge
a repeated copy again unless retained by checked reference. Fit the full
operation within 134217728 logical bytes and 4000000 work units. One work
unit per record visited per pass, per page reference processed, per argument
or variable resolved, per dictionary entry indexed and per comparator call
in replay column sorting, plus the existing sparse checker charges.
One cumulative meter covers decoding, independent input reconstruction,
preflight, replay and any retry within the operation. Pass the same
remaining balances through every phase. Calling the internal verifier
that resets its budget is forbidden on this path. Charge each copied
first witness separately even if an existing support reservation assumes
one. No hidden second budget on reopening.
Require cancellation checks at boundaries
and between records, no partial result after any failure. A production
codec still needs an audited bound for compiler parsing, map costs, sorting,
live memory and independent column construction. Current internal replay
does not by itself implement this policy.

A cached decode never replaces scope validation or changes the charged
logical budget. Fail on missing evidence, incompatible policy, cancellation,
stale pins, revocation, exhaustion or corruption. Expose one private refusal
through the authorized host boundary. Reject GOLC v1/v2 envelopes for P2,
GOLE v1 and any unrecognized capability, without trying a weaker reader.
Old and current ordinary readers must still reject GOLC 3/4. These drafts
do not enable an archive or consume a GOLC version number. Freeze a separate
catalogue and actual old-reader fixture before considering that change.

## Independent vectors

These synthetic test inputs are defined directly from the octet grammar.
Reference values were calculated separately with fixed-width Python
`struct.pack` and `hashlib.sha256`, without importing GOL or reading
Rust output. They are review vectors, not a second production reader.
A future independent reader must reconstruct them from these record bytes,
not regenerate its expected values through the candidate encoder.

Write X(nn) for the single hex byte nn repeated 32 times. Use P as above
with D slots X(01), X(02), X(03), X(04), X(05), X(06), X(07), X(08),
X(09), SHA-256(GOLD), X(0b), X(0c) in order in fixture A. For B and C
change the final source_snapshot to X(0d) and X(0e) respectively,
plus the input seals and rows specified below. Dummy archive, roster and
security commitments stand for explicitly authenticated test double values.
No fixture is a deployable archive.

GOLD is hex 474f4c44020000000700000036 followed by 54 literal ASCII bytes

    domain D=A;input E(D);output R(D);rule a:R(?x):-E(?x);

followed by hex 000101010000. E and R have ordinals 0 and 1, A and a
both have ordinal 0 in their respective tables. Atom E(A) is 0000010000,
R(A) is 0001010000. Every sign is explicit.

| Role | Fixture A canonical records, one per comma |
| --- | --- |
| 01 | 00000000000002 X(11), 00000100000000 X(12) |
| 02 | X(21) X(31) X(41) 0000010000, X(22) X(32) X(42) 0000010000 |
| 03 | 00000100000000, 00010100000001 |
| 04 | 0001 0001010000 00000000 |
| 05 | 00000100 |

B has only the first occurrence, and replaces the first seal by
00000000000001 X(13). C replaces that seal by 00000000000000 X(14)
and has no records in roles 02–05. The negative seal remains explicit.
A and B use identical logical records for roles 03–05, with different
scope-bound commitments. C has one transport page total.

GOLD digest `a7d9835dcb4285631a9a82ff6d98ff6974740004dbd036d8a7212c0ac6b5e274`.

### Fixture A

| Role | Count | n | Child or empty sentinel |
| --- | ---: | ---: | --- |
| 01 | 2 | 122 | `15828fb3539a664dee652b97b7b558edff6f4ed2e11220107eaf10e36a53c9fd` |
| 02 | 2 | 246 | `6f3fa0ff8535d4b3dd8c12c29a9bb62618aaa99cfc81189c596bbba8a04eff5d` |
| 03 | 2 | 58 | `fe67151c3489eaad6770a5bd421e5ba24a291c919b4f96221e8424132d933da7` |
| 04 | 1 | 55 | `49be162b79954bed9ad6436973b635aa425358ace318ccca91272814ce985159` |
| 05 | 1 | 48 | `827a9022622530b059a5560d6c8b3926e523bac23db58cb386ddf928bdefbdbb` |

Q length 960 bytes.

* S0 `65743c7366c9f424d162e9c1e8013593dd2719a0abe361b7377ce12dc01e0a96`
* I `e8fe3ad196e8cecde6f27a45af2909d4427082756a594eb401c2b930894ca50f`
* S `87f0d6a07065d044cb960c629503518fde0ac9b84507956b860231d6218a8eba`
* M `faddb3af140320e46aba1226a96b9633613dcb18b167d5ff2c233070804704da`
* Detached pin `436857c812f133800bd29e22c3a6c7f5ed1f8f67d02ec9b367bc1a119b4f49db`

### Fixture B

| Role | Count | n | Child or empty sentinel |
| --- | ---: | ---: | --- |
| 01 | 2 | 122 | `492e03e2881a1ad5d1833027c2816bd2ae54106c8c4695f1e7dbe763c864591a` |
| 02 | 1 | 145 | `194f7aab1e46faa74778bb8c0ca8c1f3caf1023f310fb4384ee6bc433c29d324` |
| 03 | 2 | 58 | `aab2613a38880b11c5d680ae292eb9296f2b9048adf8d94f76e54c1cb63c3865` |
| 04 | 1 | 55 | `c7e8d19a0cabb7a07689beaa0f2084a1b5ddd8575294fd4cd44163567011e1be` |
| 05 | 1 | 48 | `db7519a5bb1d95774664302fcf9899d6a2deb60dbde49d87b2636ab44cd81b5a` |

Q length 960 bytes.

* S0 `aabaced3e16e14b0c6af33c4d94c453581994db2200491a8917a392cb87d0c90`
* I `dd0e136e17cf3f7a20002bebaa5440adab750a57065bf9f6c3ef089510a83687`
* S `45e79d5a2a2a118ab5668253eb1cb947f5c9d3a9936a3943e7b2b5ca95b6dad4`
* M `926ca1de392f1154f2d8560cd1494ee7736930cfe99a63559d63a25fc18b5ed9`
* Detached pin `4e2717d33af2a77ccfc608e2d6969be8ae4bee551d58edf8ea5e1d729131feea`

### Fixture C

| Role | Count | n | Child or empty sentinel |
| --- | ---: | ---: | --- |
| 01 | 2 | 122 | `0f4af199b10428a173a1b251f64300d8e0ebc4e43b5191e23fc3180734507292` |
| 02 | 0 | 0 | `X(00)` |
| 03 | 0 | 0 | `X(00)` |
| 04 | 0 | 0 | `X(00)` |
| 05 | 0 | 0 | `X(00)` |

Q length 864 bytes.

* S0 `af13080142ed298cda1bdd054d5ddfac7a239c07f7631651d60486b00e522a5c`
* I `16013a2b8b1cf55424b9b4764e804955a6ecad95d13615a5193837afd2325ef0`
* S `79c2e137ddd0931854bc213a05a318524d4ebb3c7543a02eace3d91e39d5ef8e`
* M `35ab4af5a891a69af6b597a1b6142f7464ce5e8a78cc4b6e26c27595ec13f813`
* Detached pin `432837a388cb9802c7d07612f0de5a943b2fbe0a6ee71e8a65e6b5538fc11394`

Fixture A full occurrence segment and its GOLP v1 manifest in hex, one per line.

    47534353010265743c7366c9f424d162e9c1e8013593dd2719a0abe361b7377ce12dc01e0a9600000000000221212121212121212121212121212121212121212121212121212121212121213131313131313131313131313131313131313131313131313131313131313131414141414141414141414141414141414141414141414141414141414141414100000100002222222222222222222222222222222222222222222222222222222222222222323232323232323232323232323232323232323232323232323232323232323242424242424242424242424242424242424242424242424242424242424242420000010000
    474f4c50014be8cd4ea8379eb31c3c4f5908951630bc55c57d5eb52fb6a1ca13fdfd111f65000000f6e52025eeafa4230752653320b8da2f33145bfe4388d21903dbbbdd9c6964cfb8

## Mandatory independent reader exercises

For each semantic corruption case refresh even the detached catalogue
pin under the fixture authority, leaving the independent semantic expectation
fixed. Instrument the private test harness to assert the intended inner
check ran. A failure at an earlier transport check supplies no evidence
for the inner predicate. Exercise stale external pins separately.

1. Reconstruct the frozen octets directly from the tables with a separate
   implementation. Parse the two literal hex lines without calling an encoder.
   Require exact SHA-256 checks, both occurrences, the one distinct base
   atom, one witness and one support in A. Confirm B has one less occurrence
   and C has no nonempty child except the seals. Never infer successful
   closure from matching hashes.
2. Keep A's trusted inputs but substitute B's occurrence stream and recompute
   **all** downstream hashes, lengths and transport pins. Repeat while also
   changing the counts and seals. Require refusal under independent source
   and seal checks. Change one occurrence ID, revision or obligations pin,
   duplicate a key with identical or conflicting bytes, swap records and
   change a sign. Drop only the empty negative seal. Reuse an expired or
   retired identity under a mocked source authority and require denial.
3. At fixed program and inputs, mutate every role, ordinal, continuation,
   count, endpoint, child and scope. Truncate at every offset, append a zero,
   multiply a count past bounds, insert another descriptor, mix A and B
   pages, omit a populated role, duplicate a page, or fabricate an empty
   page. Repeat with refreshed container hashes and with stale or swapped
   tenant, owner, compiler, checker, archive, capability and name pins.
4. Exercise exact and split page boundaries. Start from A with a fresh source
   roster and seals for 325 occurrences, sorted keys u256 big endian
   1 through 325, matching independent source revisions and obligations,
   and the same E(A). The occurrence segment has 32869 bytes, split as
   32768 and 101. The last record begins exactly at offset 32768. To
   force a split inside a record instead, use 326 records with the same
   keys extended to 326 and a new two-argument E(A,A) program. The
   102-byte records start at offset 44. Record index 320 starts at
   offset 32684, leaving 84 bytes before the page boundary. Validate
   the 18-byte suffix only from the authenticated second page. Refuse
   interruption, missing suffix, exchanged page order and an oversized
   final page. All modified program and source pins require new admission.
5. Under a small enumerated source compare the independent cold oracle
   for both signs, duplicate source assertions, equal first-witness ranks,
   constants and repeated variables. Drop one alternative without changing
   the closure, choose a later tie, increase depth, add a rootless cycle,
   invent an output as a base, or use a variable from a different domain.
   Every altered logical relation must fail even with fresh transport pins.
6. Revoke a used or discarded source just before final transfer. Couple
   cache hit/miss, idle/busy foreign tenant, cancelled and restarted reads
   under equal logical reservations. A failed reader is terminal. Retry
   only from byte zero with a fresh reader, reauthenticated pins, current
   admission and the same remaining logical balances. Require identical admitted transcripts
   or withhold the strong profile. A failed operation yields no prefix,
   no receipt, no cached grant and no active-state changes.

Only the vectors A–C are frozen in this proposal. Larger cases above
are test designs. Acceptance still requires independent reader and writer
review, adversarial test execution, actual old-reader refusal, audited
resource bounds, verified lifecycle and recovery, and a distinct authority
and publication review.

## Private verifier implementation notes

The [audit entry point](../../rust/src/rules/sparse/replay/segments.rs)
takes borrowed, contiguous logical segments and corresponding manifest
slices. The caller must enforce acquisition limits before buffering. No
storage traversal or production writer is registered. The verifier derives
canonical page boundaries from logical lengths, checks each GOLP v1
manifest under its derived scope and charges immediately before hashing
each page. A failed gate stops the scan before that page is hashed. It
compares the two independent authorized streams byte for byte and validates
their unique packing before computing the bound scope. It regenerates Q
from the five authenticated deliveries, then requires exact catalogue byte
equality under the separately approved digest. No allocation uses an offset
or length read from Q.

The private audit returns no model. It has no retry or continuation API.
The host supplies a current, fenced admission callback and must protect all
diagnostics and prevent restarting a failed operation with fresh budget.
The shared operation meter additionally reserves 256 logical bytes per
GOLD image byte before parsing, plus explicit dictionary, column,
scratch and transport costs. Each scratch entry costs 16 logical bytes
on every target. The minimum table pays separately for copied input rows,
reconstructed heads and proposed witnesses. Charge each record in the
support projection, seal and occurrence comparisons, tuple projection
and final paired equality pass. Detached column sorting and binary search
stop at the first unpayable comparison. The parser and standard collections remain in the
trusted base. Logical reservations are not a measured heap bound. The
[fixture assembler](../../rust/src/rules/sparse/replay/segments/tests/vectors.rs)
is test-only and uses separate hash and record construction.
