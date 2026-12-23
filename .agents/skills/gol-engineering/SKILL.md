---
name: gol-engineering
description: Change GOL Rust semantics, compiler, archive or SDK boundaries.
---

Trace the input through the grammar, checked model, compilation and authorized
reader. Identify who supplies current evidence. Test rejection before changing
behavior. Preserve the GOLC fixture, IFC provenance and fail-closed decisions.
Run the relevant feature matrix from .github/workflows/verify.yml, then
`cargo test --locked --workspace --all-features`, `bazel test //...` and
`bash rust/tests/verify_ifc.sh`. Compare the production kernel with the proof
import and report the exact verifier count. Keep service code in consumers.
