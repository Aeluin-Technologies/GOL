# Finite knowledge baseline before P2

The [scaling protocol](knowledge-scaling.md) ran to completion at
`0900d918baa06eae6836a1427ee8aaa062c65d40` on an Apple M2, Darwin arm64,
rustc 1.98.1 (48a229cea 2026-09-01). The source tree matches v0.3.0.
The single release process produced 384 samples after warmup. Its CSV
SHA-256 was `17e3522f29b9fe5e7f6dad00a11c8c666df5205c53559dbe34b6b4987ca5cfcd`.
The [unaltered sample file](v3.1/measurements/gol-baseline.csv) preserves
paired timings and execution order.

Each row covers 24 repetitions. Times are medians in microseconds. The
ratio is the median of paired revision time divided by cold recomputation
time with the central 50% interval. Interpolate the sorted data at
p times (sample count minus one). The last column separates median ratios
for the twelve revision-first and twelve recomputation-first measurements.

| Nodes | Edit | Compile | Recompute | Revise | Relative cost [Q1, Q3] | By order |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 4 | insert_cycle | 135.395 | 20.980 | 16.625 | 0.869 [0.796, 0.928] | 0.935 / 0.808 |
| 4 | remove_cycle | 136.937 | 15.396 | 13.166 | 0.814 [0.683, 0.969] | 0.981 / 0.679 |
| 4 | insert_alternative | 136.416 | 22.729 | 14.604 | 0.685 [0.571, 0.751] | 0.751 / 0.571 |
| 4 | remove_alternative | 132.250 | 20.730 | 17.750 | 0.914 [0.717, 1.011] | 1.013 / 0.716 |
| 8 | insert_cycle | 986.646 | 160.250 | 111.583 | 0.693 [0.680, 0.711] | 0.71 / 0.689 |
| 8 | remove_cycle | 998.583 | 127.105 | 64.125 | 0.504 [0.482, 0.514] | 0.511 / 0.482 |
| 8 | insert_alternative | 985.354 | 170.625 | 89.250 | 0.534 [0.487, 0.552] | 0.551 / 0.51 |
| 8 | remove_alternative | 1009.688 | 163.916 | 79.626 | 0.489 [0.477, 0.507] | 0.509 / 0.478 |
| 12 | insert_cycle | 3360.876 | 549.833 | 359.396 | 0.653 [0.641, 0.671] | 0.651 / 0.655 |
| 12 | remove_cycle | 3362.792 | 433.229 | 178.333 | 0.408 [0.396, 0.415] | 0.415 / 0.396 |
| 12 | insert_alternative | 3380.771 | 540.979 | 268.959 | 0.500 [0.479, 0.505] | 0.506 / 0.479 |
| 12 | remove_alternative | 3354.376 | 536.604 | 222.208 | 0.413 [0.402, 0.417] | 0.416 / 0.404 |
| 15 | insert_cycle | 6649.458 | 996.209 | 652.375 | 0.639 [0.634, 0.657] | 0.639 / 0.642 |
| 15 | remove_cycle | 6665.249 | 854.854 | 324.625 | 0.383 [0.370, 0.410] | 0.407 / 0.374 |
| 15 | insert_alternative | 6687.834 | 1026.792 | 484.458 | 0.477 [0.466, 0.483] | 0.48 / 0.466 |
| 15 | remove_alternative | 6622.500 | 1008.334 | 387.250 | 0.382 [0.376, 0.388] | 0.387 / 0.376 |

Compilation expands 3,600 ground rules at 15 nodes. The 16-node case
requires 4,352 under this encoding and fails preflight independently of
edge density. This threshold is an oracle boundary. A sparse profile must
keep the current rejection on the original syntax, preserve every enabled
support in the common fragment and separately account for indexed probes,
verification and retained history. Measure at equal scopes and report
unsupported cases instead of extrapolating beyond this range.

The 4-node removal of an alternative illustrates the importance of order.
Its median ratio crosses one depending on evaluation order. These data come
from one process and one machine with concurrent host activity. They do
not establish a universal speedup or a production latency budget. No P2
implementation, remote storage or live policy service was measured.
