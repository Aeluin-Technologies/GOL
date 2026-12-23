# GOL engineering standard

Keep Rust as the single semantic authority. Preserve the domain, application
ports and adapters in [the architecture](docs/architecture.md). Keep tenant
policies, secrets and service workflows outside this repository. Preserve
concurrent edits. Use conventional, signed commits with Signed-off-by.

Start with a failing behavior or gate test. Use property tests for invariants,
bounded generators for hostile input and frozen fixtures for wire changes.
Document public APIs, errors and invariants in technical English. Prefer
validated types, ownership and bounded work. Propagate every Result. Avoid
unsafe code, panics, unchecked indexing, unwrap, unbounded channels and lint
suppressions. Keep generated wire bindings isolated and verified.

Use [gol-engineering](.agents/skills/gol-engineering/SKILL.md) for implementation
and [gol-quality](.agents/skills/gol-quality/SKILL.md) for risk and coverage.
Never weaken a proof, lint or test to pass a gate. Report skipped checks.
