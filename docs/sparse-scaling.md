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

## First diagnostic

Revision `5595185631ee28f7ae7dcb3dbecff7f143c1664e`, Apple M2, Darwin
arm64, rustc 1.98.1. The first run completed its CSV but the sandbox
denied the OS memory counter. This table uses the complete repeat with
the OS counter, [768 records including refusals](v3.1/measurements/sparse-paired.csv). CSV SHA-256
`269264bc162cee9a2f32512e5badd5be87fd04093ad05a0770f104c913872d18`.
Peak RSS across both paths was 41,517,056 bytes. Other validation jobs were
active on the host. This is a diagnostic on one machine.

Times in nanoseconds are median compile / median inference including replay
/ median total / p95 total. Ratios divide sparse total by eager total in
each pair. Report medians for all pairs / eager first / sparse first.
Each limit cell represents 24 refusals. The 128-node cycle alone requires
16,384 Reach rows plus 128 input rows, above the realized row bound.

| Nodes | Shape | Eager | Sparse | Relative cost |
| ---: | --- | ---: | ---: | ---: |
| 4 | Path | 134209 / 21209 / 156896 / 175208 | 2209 / 16042 / 18209 / 25417 | 0.118 / 0.122 / 0.113 |
| 4 | Cycle | 135291 / 25542 / 159395 / 296333 | 2188 / 47813 / 49980 / 72917 | 0.307 / 0.313 / 0.302 |
| 8 | Path | 1058458 / 225542 / 1291062 / 3065584 | 4062 / 89521 / 93375 / 260083 | 0.073 / 0.073 / 0.070 |
| 8 | Cycle | 1001105 / 240458 / 1247292 / 1427167 | 3251 / 197354 / 200604 / 231543 | 0.161 / 0.165 / 0.158 |
| 12 | Path | 3485563 / 720604 / 4229980 / 5206416 | 4855 / 205917 / 211229 / 265500 | 0.049 / 0.051 / 0.047 |
| 12 | Cycle | 3388958 / 816563 / 4210729 / 4682918 | 4959 / 484834 / 490022 / 756334 | 0.114 / 0.115 / 0.112 |
| 15 | Path | 6565313 / 1370104 / 7933396 / 8398374 | 5708 / 318292 / 323021 / 381125 | 0.041 / 0.042 / 0.039 |
| 15 | Cycle | 6674125 / 1548563 / 8286501 / 8959167 | 5938 / 779813 / 786500 / 1020291 | 0.094 / 0.096 / 0.091 |
| 16 | Path | limit | 3271 / 345750 / 348792 / 427625 | — |
| 16 | Cycle | limit | 3584 / 854209 / 858521 / 979042 | — |
| 32 | Path | limit | 5438 / 1698167 / 1702979 / 1822708 | — |
| 32 | Cycle | limit | 7167 / 3988688 / 3995022 / 4882666 | — |
| 64 | Path | limit | 10292 / 7996813 / 8006041 / 8399250 | — |
| 64 | Cycle | limit | 13021 / 18815479 / 18829688 / 20638125 | — |
| 128 | Path | limit | 26021 / 41936834 / 41964958 / 47578917 | — |
| 128 | Cycle | limit | limit | — |

At four nodes on a cycle the sparse solve phase alone costs more. At
15 nodes on a path the compilation difference dominates. Both results
caution against extrapolating these ratios to a warm persistent service.
