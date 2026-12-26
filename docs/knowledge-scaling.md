# Finite knowledge scaling protocol

Run the following command on the exact Git revision being qualified. Keep the
CSV, the Git SHA, the compiler version, the CPU model and the runner identity
together. The executable is single-threaded, in memory, and requires only the
archive profile.

```sh
cargo run --locked --release --no-default-features --features archive --example knowledge_scaling > knowledge-scaling.csv
```

## Workload and correctness oracle

The finite program has a binary input `Edge` and a binary derived predicate
`Reach`. A direct edge implies reachability. Extending an existing path by one
edge gives another path. Paths have positive length. The two rules ground to
n² + n³ clauses before observing the input. The test rejects 16 nodes, whose
4,352 clauses exceed the current 4,096 limit.

| Nodes | Ground rules | Reach atoms in chain | Reach atoms in cycle |
| ---: | ---: | ---: | ---: |
| 4 | 80 | 6 | 16 |
| 8 | 576 | 28 | 64 |
| 12 | 1,872 | 66 | 144 |
| 15 | 3,600 | 105 | 225 |

Each edit starts from an already verified model at revision 1. Both evaluation
paths receive the same complete revision 2 snapshot, prepared outside the
timers. The program and scope are fixed across the edit except for the revision.
The pins use synthetic collection and tenant identities, a program digest for
the archive commitment and a hash of the input atom keys in graph order.

* `insert_cycle` closes the directed chain 0 → 1 → … → n−1 with the edge
  n−1 → 0. `remove_cycle` performs the exact inverse operation.
* `insert_alternative` adds 0 → 2 to the cycle. `remove_alternative` removes
  that shortcut. Both edits change the applicable justifications while keeping
  every derived atom true.

The oracle constructs the expected base and derived atom set directly. On the
chain, i reaches j exactly when i < j. Each such pair has one enabled rule.
On the cycle, with or without the shortcut, every ordered pair is reachable.
Each of the m input edges enables one direct rule and n recursive rules,
giving m(n + 1) supports, including cyclic supports. The oracle uses the
production dictionary for tuple identifiers. It computes neither a fixed point
nor an invalidation cone.

The process exits with a failure if the scope, atoms, support counts, support
sets, recomputed program digest, canonical proof bytes or IFC result disagree.
Each portable certificate is independently replayed and compared with both
models. A partial CSV from a failed run is invalid.

## Measurements

There are 24 recorded repetitions per size and edit after two warmup passes,
giving 384 rows plus the header. Each pass rotates both the size order and
the edit order. The first path alternates between revision and recalculation,
with twelve samples per order. All times are elapsed nanoseconds measured
with `Instant`. They include allocations and internal cleanup. They exclude
destruction of the returned object and the subsequent oracle assertions.

| Column | Work included |
| --- | --- |
| `compile_ns` | Parse the rules body, resolve types, bound products, ground every substitution, audit fidelity and build GOLD bytes. |
| `derive_ns` | Generate a trace from the complete new snapshot using the reference engine. |
| `replay_ns` | Check that trace, scan for completeness and materialize the verified model. |
| `recompute_ns` | Sum of the preceding two intervals for this sample. |
| `revise_ns` | Check continuity, build indexes, invalidate, resume, replay and materialize a verified model. |
| `encode_ns` | Bind the complete snapshot, canonicalize and encode the verified full model as GOLE. |
| `verify_ns` | Validate the GOLE binding, replay, check saturation and verify canonical ranks and choices. |
| `ifc_ns` | Create a fresh computation, observe one label per grounded clause and check a permitted write. |

The IFC control uses eight repeating compartments, alternating internal and
confidential labels, and two intersecting purpose and destination lists.
It exercises both initial joins and later observations already covered by
the current label. An independent expectation checks the exact eight
compartments, Confidential classification, sole purpose `review` and sole
destination `report`. The control measures the label kernel separately from
the logical phases. `atoms` includes the input facts. `bytes` measures GOLE
alone. `supports` counts all enabled ground clauses.

For each size and edit, report the median and interquartile range of each
time. Compute the paired ratio `revise_ns / recompute_ns` per row before
summarizing it. A ratio above one means revision was slower. Check both
values of `revise_first` separately for order effects. Preserve all samples,
including scheduler outliers. Never derive a latency distribution by pooling
the four edit classes. These repetitions share a process and runner. Independent
runner repetitions are necessary for claims about regression across revisions.

These measurements cover synthetic kernel work. Snapshot acquisition, real
signature checks, remote storage, network calls, live authorization, host
isolation and end-to-end application latency require separate qualification.
