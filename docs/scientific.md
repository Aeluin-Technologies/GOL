# Scientific composition v1

The archive feature exposes `scientific::Compilation`. This versioned
mathematical IR sits beside ontology source and GOLC. The compiled effects
use the existing [GOLM checker and IFC propagation](composition.md).
An ontology reference or logical rule alone adds no operational edge.

## Compile a protected candidate

Run from the workspace root with a trusted copy of the complete recipe.

```sh
cargo run --locked --release --no-default-features --features archive \
  -p galadril-ontology --example science_compile \
  < rust/tests/fixtures/scientific.json
```

Append `-- --effective` before input redirection to emit substituted action
definitions and the certificate. Both outputs contain protected names.
Default stdout is one certificate object with format, sha256, order,
predecessors, obligations and dependents. On failure discard all output.
The CLI performs offline compilation only. It never authenticates the
caller, executes an equation, issues a grant or activates a generation.

## Recipe

See the [lagged example](../rust/tests/fixtures/scientific.json) and
[wire types](../rust/src/scientific/ir.rs). The example hashes are synthetic.
The input object has format `gol.science.v1` and three required arrays.

- `plugins` binds each GOL name segment to a semver version and a lowercase
  SHA-256 digest of the immutable implementation, including its solvers.
- `symbols` declares each `plugin.name`, role, nominal unit and frequency.
  The label defaults to Restricted. An explicit `external: true` requires
  zero writers. Other symbols require exactly one effective writer.
- `actions` gives each `plugin.name` a contribution kind and equations.
  Each equation defines one output via postfix tokens. Optional `relation`
  distinguishes definitions, identities, objectives, constraints, first
  order conditions, measurement and transition equations. Optional
  `reads` adds symbol effects and `after` adds pipeline predecessors.
  The host must enforce the complete effect set and reject aliases.

A literal has a finite binary64 `value`. A symbol token has a `ref` and an
optional signed integer `shift`. Operators have an `op`. Add and subtract
need equal units. Multiply admits a scalar operand. Divide accepts a scalar
divisor or cancels equal units. Negation preserves units. Power, square root,
log and exponential require scalars. A well-formed expression ends with
exactly one value of the target unit. Parameters and constants are timeless.
All other reads require matching frequencies. Unit algebra beyond this
fragment, numerical domain checks and identification require separate
qualification. The existing serde_json dependency uses float_roundtrip
for precise binary64 replay. Exact decimal arithmetic is outside v1.

The optional assumptions, restrictions, losses and diagnostics arrays carry
text. The optional native array contains immutable artifact digests.
Converters must report unsupported constructs, qualify the executable
fragment separately and bind the actual source revision. Missing translations
cannot be treated as executable via metadata. A distribution, agent rule or
prior may be represented through scalar components and a pinned native
artifact. The compiler does not implement native behavior or statistical
validation.

## Resolution

Action, point and symbol identifiers must be pairwise distinct so their
GOLM obligations cannot collapse under set union.

Optional `points` declare an owner-qualified id, one owner output as target,
a mode, an allowed list of plugin names and optionally a required kind.
Guest actions name the point and provide one equation. The host authenticates
point ownership and the current grant independently of this input.

| Mode | Effective action contract |
| --- | --- |
| replacement, exclusive | Select at most one guest definition of the exact output, falling back to the original. The displaced action must have no solver or additional control or read effects. |
| additive | Add each guest-owned result to the original expression in lexical action order. |
| ordered | Execute guest effects in increasing unique integer priority, then deliver their compatible results to the host. |
| ensemble | Keep each compatible guest result distinct and deliver all to the host. |
| coupled | Insert one pure formula into the host's named simultaneous solver. A separate guest grant check precedes it. |

Ordered and ensemble consumers implement their own pinned aggregation
method. The compiler neither averages members nor infers a transformation.
In coupled mode the guest cannot supply a solver, explicit read or pipeline
edge. Its marker has empty equations in effective output and reads only
the grant. The host solver inherits its obligations and all formula effects.
A solver may bind simultaneous or forward reads only within its own output
set. Explicit reads and triggers remain ordinary edges. A negative shift
requires a pinned `history` digest. The separate history port retains the
symbol label and guard. The host verifies historical lineage, inherited
restrictions, earlier immutable revisions and disjoint storage. The upper
bound on the absolute shift is 1024 periods.

The distinction between algebraic loops and execution dependencies follows
the [FMI model structure discussion](https://fmi-standard.org/docs/3.0.2/).
The temporal notation follows the [Dynare timing conventions](https://www.dynare.org/manual/the-model-file.html).
No compatibility with arbitrary FMUs or native Dynare files is implied.

## Whole-set checks and replay

1. Authenticate each plugin, version, implementation digest, owner,
   installed dependency, point and accepted contribution. Resolve imports
   under one tenant and authority at one immutable cut. The host must
   distinguish an absent producer from an authenticated external source.
   It must never silently change a missing writer into an external input.
2. Submit the full prospective union to `Compilation::compile` on initial
   compilation, linking, installation, activation, update and withdrawal.
   Reconcile shared declarations before submission. Distinct actions may
   connect the same pair of plugins in either direction. A real immediate
   cycle, including a self-read, fails the GOLM check. Independent fragment
   checks cannot establish acceptance of the union.
3. The certificate hashes normalized recipe JSON followed by canonical
   GOLM bytes with SHA-256. Plugin, symbol, point, action, equation, explicit
   read, predecessor and allowlist order are normalized. Expression order,
   assumptions, restrictions, losses and diagnostics remain significant.
   Archive the recipe, certificate, compiler revision, artifacts and current
   authorization evidence. The digest provides identity only. Authenticate
   the complete set externally and recompile before replay.
4. `RevisionWindow` charges a proposal once and stops on a repeated exact
   fingerprint, convergence or budget violation. The host supplies lineage
   depth and fan-out, persists the investigation across restarts and handles
   semantic equivalence beyond exact fingerprints. A metadata change
   currently counts as a new candidate. Hard limits still apply.
5. Keep qualification and approval evidence independent. `Review` checks
   both against the same fingerprint and current generation before
   proposing a successor. Only a fenced host transaction may publish it.
   On withdrawal use `dependents` on the previous graph to invalidate
   results, then recompile and requalify the new union. Recheck current
   authority even when reading historical results.
6. Use `Plan::check_action` with authenticated context before each effect.
   The GOLM carrier is a String under version 1.0.0. It names a separately
   validated scientific value. A solver receives no implicit ability to
   call other actions. The host validates actual values, point grants,
   capability pins, destinations, runtime isolation and stop conditions.
   Active manifests, atomic storage, revocation fences and distributed
   orchestration belong to the consumer.

Input and normalized recipes are capped at 1 MiB. Additional limits are
128 plugins, 512 symbols, 256 points, 256 actions, 64 equations per action
and 4096 tokens per effective equation. All [GOLM bounds](composition.md)
still apply, including 64 combined reads and writes per action.

## Qualification

Run the following command and the [formal gate](scientific-proofs.md).
Require zero oracle mismatches, unchanged binary64 replay, rejection of
unsafe flow and malformed expressions, and reproducible ordering. This
tests compilation and admission. Separate numerical and empirical evidence
is required for each model and solver.

```sh
cargo test --locked --release --no-default-features --features archive \
  -p galadril-ontology --test composition --test scientific --test scientific_proofs
```
