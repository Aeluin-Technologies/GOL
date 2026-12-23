---
name: gol-quality
description: Assess GOL coverage, CRAP, mutations and strict Rust lint evidence.
---

Use the workspace lint levels and clippy.toml. Check rustfmt with
nightly-2026-08-21 and Clippy on Rust 1.98.1 with all targets, all features
and -D warnings. Run tools/check.sh. Review every expect for narrow scope,
a concrete justification and continued need.

Use bash tools/quality.sh on the tested checkout with cargo-llvm-cov and uv.
Check revision, source and LCOV digests and inspect missing mappings separately
from zero hits. Below 10 meets the CRAP goal, 10 through 30 needs review,
above 30 blocks strict runs. CI annotates elevated scores. Treat missing
evidence as incomplete. Investigate survivors with a focused failing test.
Timeouts and unbuildable mutants do not demonstrate detection. Preserve the
original thresholds and report the exact tested functions and limits.
