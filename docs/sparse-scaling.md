# Paired cold cost protocol for finite templates

Use one release process, one caller thread, the checked-in lockfile, no
network during measurement, the archive feature alone and the same complete
input for both paths. Record the revision, operating system, CPU, compiler,
peak process RSS and SHA-256 of the unmodified CSV.

```sh
cargo build --offline --locked --release --no-default-features --features archive --example sparse_scaling
/usr/bin/time -l target/release/examples/sparse_scaling > sparse.csv
```

Time parse and compilation separately from encoding the supplied facts,
derivation and independent verification. The second interval includes
dictionary lookup, snapshot preparation and release of temporary results.
Eager compilation also constructs the canonical program encoding. Sparse
analysis has no published format. These compare total in-memory paths at
their current assurance levels. They cannot establish production equivalence.

Use directed paths and cycles at sizes 4, 8, 12, 15, 16, 32, 64 and 128.
Alternate the first implementation. Discard two warmups per scenario, then
retain all 24 paired repetitions including refusal records. Report median
nanoseconds, the median paired ratio and the two order strata. Use the
nearest larger order statistic for p95. Report capacity failures separately
and exclude refused pairs from speed ratios. Require zero execution errors
except explicit resource refusals. Require both profiles through 15 vertices,
sparse success at 16, and eager refusal from 16 onward. Require the exact
set and support differential suite before interpreting times. No latency
threshold, rollout decision or claim about incremental updates follows from
this diagnostic. The process high-water mark cannot distinguish a specific
scenario or implementation. Use separate processes for per-case RSS in
promotion studies. These workloads are synthetic. They do not qualify the
larger dynamic-domain or multimodal workloads in the P2 plan.
