# Finite single-program shadow replay

Review decision against 5d334f3. Accepted for private comparison only.
Apply [the migration contract](GOL-Migration.md) §§ Mapping certificate
and Recovery protocol. P2.3 restricted to the identity mapping of one explicitly selected static
rules block in real GOLC 2/3. No interpretation of a project, package upgrade,
new format, serialization, GOLE 2, recovery, release or persistent identity.
No conversion of type universes, plans, dynamic or historical domains, source
occurrence identifiers or reference/role layouts. Refuse all but static
signed tuple queries at one admitted cut. No safety claim over mixed projects.
Use existing low-level GOLE verification only inside trusted host admission.

One independent host expectation (typed struct), one in-memory untrusted
correspondence claim with exactly equal typed bindings, no new wire:
* exact versioned SymbolRef + rules Name (same on both sides), legacy
  deduction::Scope (tenant, GOLD 1 digest, revision), certification::Pin
  (collection, GOLC header pin, complete raw inputs), source SHA256, old
  GOLE SHA256, old checker identity, StaticProofPin (exact GOLD 2 mask 7,
  independently approved scope, target/compiler/checker), mapping revision
  commitment and immutable common obligation/custody commitment. No zero slots.
  Common approved envelope covers issuer, original compiler, stable references,
  complete sources and signed seals incl empty relations, cut and custody,
  dependency closure and policy, authority and release targets, revocation
  state, both exact artifacts and operation. All authority authentication,
  generation, per-use obligation and host attestation checks are external.
  Independent host predicate over the approved typed record must remain
  true at admission, each logical poll and handoff, even on empty input.
  It is never inferred from candidate commitments. No privilege comparison
  or widening by the verifier. Exactly one host-supplied authorized fact
  set of local v1 Atom IDs bound by this expectation and GOLE snapshot.
* Candidate supplies immutable GOLC bytes (or RangeReader), original rules
  text, GOLE 1, proposed GOLD 2 bytes. Deny unless typed bindings identical,
  live read route against approved owner and name and GOLC opened fresh
  with independently expected pin and MinimumProfile::Knowledge. Existing
  program lookup validates GOLD 1 canonical recompilation. Hash original
  source before compiling again from it and require exact GOLD 1 bytes.
  Check supplied GOLE bytes against approved digest, reconstruct snapshot
  under exact scope and facts and replay original GOLE canonically.
  Independently load GOLD 2 by pin, require exact typed schema equality
  incl unused declarations, labels of signed channels, sorted body positions
  and all terms. No inference of occurrence positions from collapsed rules.
* Mapping D = all finite typed signed tuples and ground substitutions in the
  audited v1 dictionary, not arbitrary business objects. Map v1 tuple IDs
  to the identical typed tuples, rule IDs to exact (name, bindings) and
  positions by canonical literal ordinal under schema equality. v1 audit
  already proves coverage and injectivity via both inclusions and counts.
  Inputs lifted through dictionary, never by assuming shared numeric IDs.
  Private fresh static proof generation using existing join, independent
  checker::verify_detached under same 4M work and 128 MiB logical meter.
  Compare every v1 closure tuple and enabled rule origin to the v2
  rows and supports in lockstep. Check equal lengths and strict order
  of decoded v1 identifiers in each relation before accepting equality. Includes both signs, all cyclic
  and alternative supports. No reliance on matching witness order. Exact
  query law for all signed tuple membership incl negatives. No facts, proof
  or authority returned, only private pass/refusal. Preserve old proofs.
* Existing v1 decoding, authorized I/O, source recompilation, GOLE verification
  and GOLD parsing remain separately bounded non-preemptible operations,
  fenced between phases. No refreshed meter for new sparse work. Recheck
  original access through live policy after replay as well as final host fence.
  Verus abstracts the paired streams as ranks and proves
  injectivity and exact query equivalence from strict order, equal
  cardinalities and elementwise equality. Bound every input before hashing. Differential tests use real programs, GOLE and GOLC,
  denial/repinning/mismatched bindings plus alternatives, collapsed premises,
  cyclic proofs and all signed inputs over a small domain.
