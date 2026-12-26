# Raw role projection under one owner revision

Run `bash rust/proofs/roles/verify.sh` from the repository root with Verus
`0.2026.10.04.426d8b0` on PATH or an absolute executable in `VERUS_BIN`.
This standalone check leaves the IFC and knowledge proof thresholds unchanged.

## Claim and correspondence

[The lemma](projection.rs) considers any pair of distinct positions in one
ordered roster. Fix a tenant, workspace, installation, owner ID and revision,
declaration and publication cut. Mathematical integers represent role names
and raw target IDs under injective encodings. Each ordinal is local to its
role. Equal raw targets may occur in different roles.

Given equal lengths and pointwise equality of the four fields, the candidate
inherits two properties of the authenticated roster for that pair. The role
and ordinal distinguish the two occurrences. A shared target resolves to the
same revision in both positions. For a roster with fewer than two rows there
is no pair to check.

In [the Rust implementation](../../src/knowledge/roles.rs),
`RoleManifest::project` traverses raw role vectors in declaration-name order.
It compares each role, position and ID to the pin. `check_target` checks the
active target and revision. The endpoint map rejects conflicting revisions or
types for the same ID. The lemma takes these agreements and the owner
properties as premises. It does not verify the Rust loops, collection
operations, reference coverage, cardinalities, budgets, or type resolution.
The host authenticates the roster, active revisions and scope. Authorization,
IFC, freshness and the correctness of that authentication remain outside
this lemma. The [runtime tests](../../src/knowledge/role_projection.rs)
exercise the implementation separately.

## Negative controls

The script generates four temporary copies from the exact successful source.
Each mutation replaces one equality in `matches` with `true`. Dropping
`role` or `ordinal` must break occurrence distinction. Dropping `target` or
`revision` must break shared-target revision consistency. Each run must fail
on the corresponding postcondition with exactly one verification error.
A missing tool, parse error or successful mutant fails the check. These
controls test the premises of the abstract claim, without measuring mutation
coverage of production Rust.
