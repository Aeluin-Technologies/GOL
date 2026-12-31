# Scientific composition verification

## Qualification protocol

Run `bash rust/tests/verify_ifc.sh` from the repository root with the pinned
[Verus](https://github.com/verus-lang/verus) release. Require full
`--no-cheating --compile` results for IFC and knowledge, including the
[scientific module](../rust/proofs/scientific.rs). Fail on missing proof
bindings or regressions in the number of verified obligations. Count proof
obligations separately from application tests.

For independent differential qualification, enumerate all 512 directed
graphs on three distinct actions, including self edges. Each plugin owns one
action and its output. Use immediate scalar definitions without a solver.
Compute reachability independently by transitive closure. Require rejection
of every graph with a nonempty return path and acceptance of all others.
For accepted graphs require exact predecessor sets, increasing order along
edges, inheritance of every ancestor's obligation and exact removal impact
for each plugin. No mismatch is acceptable. The test domain excludes
temporal effects, solver internals and deployment authority.

## Executable boundary

The knowledge harness imports the same [scalar helpers](../rust/src/scientific_kernel.rs)
used by scientific compilation and review. The harness checks maximum-width
generation arithmetic and one-unit budget consumption in the success branch.
It checks grants, target matching, conflict resolution and withdrawal
decisions over every Boolean input. A safe arithmetic continuation in the
harness does not establish that the caller updates its state correctly.

## Mathematical boundary

- `cyclic_rejection` composes the existing strict-rank argument with a
  guarded publication transition. Any nonempty closed walk in the complete
  proposed action graph excludes publication, including one introduced by
  linking previously independent plans. Vertices represent actions, so the
  same plugin may own multiple vertices along a valid path.
- `rejected_unchanged` preserves the old generation number and complete
  plan on refusal. `approved_execution` proves that a request checked against
  the newly published pin matches both qualification and approval evidence
  for that plan, and that publication advances the expected base exactly
  once. A pin denotes an immutable contract identity.
- `authorized_writes` applies to the selected replacements. Every selected
  author has the corresponding grant, the output matches the declared
  target and distinct selected replacements cannot write the same output.
- `inherited_authority` composes the [knowledge policy model](knowledge-proofs.md)
  along every finite dependency path. Each edge must preserve the
  classification floor and all obligations. Clearance and active guards at
  the sink then cover every ancestor by applying the theorem to suffixes.
- `withdrawal_closure` and `withdrawal_minimal` characterize the least
  forward-closed superset of directly affected actions. The scan marks a
  vertex exactly when it is directly affected or a predecessor was marked.
  Every reachable descendant is marked. Conversely a marked vertex outside
  the direct set has a marked predecessor of strictly smaller nonnegative
  rank. This induction excludes spurious marks under the scan equation.
  The result is relative to the old graph. Restoration of a displaced
  definition requires fresh compilation of the new graph.
- `finite_revisions` bounds every successful proposal trace by the initial
  fuel. Every step spends one unit, records a fresh key, respects the depth
  and propagation limits and passes the stop criterion. A repeated key,
  including a return to any previously recorded specification, cannot
  appear. The bound is per persistent window and excludes retries that do
  not spend fuel. It establishes neither convergence nor a wall-clock bound.

## Production correspondence and limitations

[Point resolution](../rust/src/scientific/points.rs) computes authorization
from the author's membership and optional action kind. For replacement,
exclusive and coupled points it checks equality to the target and at most
one proposal. Other modes require an author-owned output. The theorem on
replacement uniqueness applies only to the single-writer selection.
[Lowering](../rust/src/scientific/lower.rs) must preserve every dependency,
including those created by substitutions. The [GOLM
checker](../rust/src/composition/analysis.rs) validates rank for every
predecessor and joins controls. [Withdrawal](../rust/src/scientific.rs)
uses the prior order and marks direct owners of actions or port obligations.
A complete, authentic old graph and exact iteration are premises.

[Proposal admission](../rust/src/scientific/revisions.rs) seeds one window
with the original key, stops on refusal, decrements on success and records
the admitted key. Freshness uses equality of the supplied keys. It cannot
decide general mathematical equivalence. Hosts must bind depth, fanout and
the stop signal to the investigation, persist the window across generations,
and separately bound rejected traffic and resource use. Review checks the
candidate fingerprint against both pieces of evidence. A caller must still
verify signatures, authenticate ownership, check the exact plan again at
execution, reauthorize each effect and atomically compare the active
generation before advancing it. `stale_after_commit` excludes replay of
another proposal based on the same generation under this serialization.
`reciprocal_witness` constructs a two-replacement accepted state without
preconditions to check that the model permits publication.

Verus checks the shared scalar code directly. The transition model abstracts
collection operations, parsing, hashing, graph extraction and binding to
the runtime. It does not verify distributed storage, process isolation,
external solver behavior, scientific validity or cryptographic assumptions.

## Local evidence

On macOS arm64 with Verus `0.2026.10.04.426d8b0` and Rust `1.98.1`, the full
gate reported 34 IFC and 117 knowledge obligations, zero errors. The
baseline was 34 and 98. The 19 additional checks include termination and
auxiliary obligations. In isolated copies, each of 15 single-condition
mutations of executable code failed a postcondition under
`verus rust/proofs/knowledge.rs --no-cheating --verify-module scientific`.
The mutations fixed each point input to a constant in turn, changed the
fuel, depth and width comparisons, inverted each stop flag, changed the
base and overflow comparisons, bypassed each of the three review flags
and suppressed each of the two withdrawal inputs. These are targeted
mutation checks only.

Reproduce [the independent Rust oracle](../rust/tests/scientific_proofs.rs)
with `cargo test --locked --release -p galadril-ontology --test scientific_proofs`.
Both the expression and pipeline encodings accepted 25 graphs and rejected
487 with `Cycle`, for 1,024 decisions. A separate coupled-point regression
confirmed that removal uses the actual grant and history owners even with
unrelated plugins named `grant` and `history`. A further test covered 144
generation and evidence combinations, including generation exhaustion,
as well as finite fuel, depth, width, convergence, oscillation and permanent
refusal. All three tests passed in a local Rust 1.98.1 harness linked to
the release libraries with ThinLTO.

A separate local CLI run on release binary SHA-256
`24f7f706903cb98ef32b4d956ccec4bb8b3acd51a4fd427d697f9328bed6d7df`
encoded edges by source using explicit reads, pipeline constraints and
expression references respectively. For each of the 512 graphs it enumerated
the six permutations and kept those satisfying every strict edge. Exactly
25 graphs had a valid permutation. The CLI returned a valid order and
distinct fingerprint for each, and rejected all 487 others with `Cycle`
and empty stdout. Each accepted predecessor set matched the input.
An action was in another's removal impact exactly when the former never
preceded the latter across valid permutations. The corresponding action
obligation was present in the same cases. This local CLI check was a
separate experiment outside the repository test suite.
