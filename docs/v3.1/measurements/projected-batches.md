# Projected batch experiment

## Protocol before collection

This is an offline study of the [private repair kernel](../GOL-Projected-Repair.md).
The [single-edge diagnostic](projected-repair-58b121a.md) remains unchanged.
The new cold baseline includes discarding the checked predecessor, so the two
timing series are distinct.

The [Rust harness](../../../rust/src/rules/sparse/dynamic/batches.rs) uses
synthetic sorted signed Edge tuples in the support channel and the same
two reachability rules for both arms. One thread runs one test. Each arm
independently derives and replays its own predecessor before timing. Each
starts with the same residual work and logical byte budgets from a single
4,000,000 poll and 128 MiB allowance across both cuts. Each result must fit
16,384 rows and 65,536 origins. Warm consumes the prior model and repairs
it. Cold drops it and derives anew. Both timers include independent full
replay. The first result stays alive until the second completes to compare
all tuples, depths, witnesses and alternatives. A separate graph traversal
checks reachability and enabled origin counts for every successful arm,
including when its counterpart refuses. Any error outside the limit profile
fails the run. Never retry a failed branch with the other method.

Both timers exclude construction of the predecessor, input validation,
projection, plan checks, fresh authorization, storage and result disposal.
The quota model omits those surrounding costs except for the derivation
and replay of the predecessor. These private paired limits cannot certify
acceptance under a full public chain. The generation phase ends just before
replay and includes any rank repair and postings. Record elapsed nanoseconds,
logical allocation reservations and work polls for generation and total.
Failed reservations leave the last accepted counter value. Logical bytes
do not measure allocator calls or resident memory. Peak process RSS includes
the test harness, both arms, traversal and other allocations.

| Cohort | Complete with loops | Directed chain | Directed ring | Outward star | Linked blocks |
|---|---|---|---|---|---|
| Development | 8, 15, 22, 25 | 20, 45 | 16, 35 | 22, 54 | — |
| Validation | 11, 17, 21, 24 | 28, 55 | 26, 41 | 27, 60 | 19, 30 |

Each linked block is complete with loops over up to five consecutive nodes.
One directed edge connects the last node of each block to the next block.
Validation holds out all its sizes and the linked-block topology. Sizes and
shapes are synthetic, with no assumption about production frequencies.

Let M be the union edge count. Order edges by the generator's numeric row
and column, and assign position (7919 × index) modulo M. This permutes the
tested ranges. Input tuples are sorted again by their canonical relation
order. Each shape and size has 15 cases.

* Same keeps the full graph.
* Insert and remove change k = max(1, floor(M × level / 100)) edges at
  positions below k. Level 0 means one change. Other levels are 10, 25,
  50 and 100. Insert ends at the full graph. Remove starts there.
* Swap inserts the first k positions and removes the next k. Levels are
  0, 10, 25 and 50. The number of changed elements is 2k. A level of 25
  changes approximately half the union. Always report actual counts.

Each cohort uses five fresh processes. Every process traverses the matrix
in the fixed order above. Each case has a warm-first trial immediately
followed by a cold-first trial. Preserve all 1,500 development and 1,800
validation pairs. Trial zero is included. These are five correlated
process clusters, insufficient for tail or statistical significance claims.

## Decision study

Before timing the arms, separately measure a streaming merge of the sorted
cuts. Count one work poll per distinct tuple in the union, with constant
auxiliary space. Check its edit counts by independent binary searches.
Only the offline study can use those counts, input cardinalities, prior
row and support counts and residual budgets. The shape, cohort, output,
recorded timing and future refusal status are unavailable to selection.
No routing threshold is fixed before development. Freeze one decision
rule in Git before collecting validation. Apply the same rule to every row.

Charge the merge time and polls to either selected branch. A predecessor
refusal precludes selection. Reject if the merge alone exhausts available
work or the selected branch cannot fit the residual work after the merge.
Count all refusals by phase and compare acceptance in both directions
against each fixed arm. The offline estimate excludes the final predicate,
integration and cancellation overhead. Only paired successes can compare
latency. Keep all other cases in the denominator for acceptance. Report
case medians and regressions without treating refusals as fast successes.
No strategy is enabled in the engine. A production change would need
contract parity including cumulative budgets, fresh authorization, replay,
cancellation and representative workload benefits.

## Reproduction

The test harness is in Rust commit `32a2cf1acbcc5d252570da5f5a0e8c2abf37884b`.
Keep the [collector](projected-batches.py) from this documentation checkout
and build that commit in an isolated worktree. The following commands
require uv with Python 3.10+ and Linux or macOS. Replace RELEASE_BINARY with
the exact path printed by Cargo. The collector refuses to overwrite a file.

```sh
script="$PWD/docs/v3.1/measurements/projected-batches.py"
git worktree add --detach ../gol-batches 32a2cf1acbcc5d252570da5f5a0e8c2abf37884b
cd ../gol-batches
CARGO_INCREMENTAL=0 cargo test --release --no-run --locked \
    -p galadril-ontology --no-default-features --features archive --lib
uv run --no-project --isolated python "$script" collect dev RELEASE_BINARY dev.csv
uv run --no-project --isolated python "$script" check dev dev.csv
```

For validation substitute `validation` and `validation.csv` in the last two
commands after freezing the routing rule. The optional `smoke` cohort covers
two small graphs and exercises the collection code without opening either
measurement cohort. The default Rust test runs this smoke cohort.

The CSV has one row per trial. Each process's peak RSS from wait4 is repeated
on all its rows. Count this field once per run. Remaining work and bytes are
the balances after the predecessor. Each arm's phase and total counters
start from that balance. A predecessor refusal has no timed successor,
so all successor fields are zero except its status. The checker validates
ordered cohort membership, edit counts, timing and budget bounds, statuses
and repeatability of all logical counters across trials.

## Archived development cohort

[Development CSV](projected-batches-dev.csv) contains all 1,500 pairs from
five fresh processes of the same release executable. Collector revision
`eb60d7f` used the Rust sources at `32a2cf1`, rustc 1.98.1
(48a229cea), Cargo 1.98.1 and aarch64-apple-darwin. The host was shared.
The process peaks were 41,402,368, 41,730,048, 41,172,992, 39,485,440 and
40,697,856 bytes in run order.

Of the 150 distinct cases, 137 succeeded on both arms, six hit a generation
limit only on warm repair and seven hit generation limits on both arms.
All ten trials of each case agreed on status. No refusal was dropped.
Validation was left unopened. No adaptive rule was fitted or activated.

| Artifact | SHA-256 |
|---|---|
| Development CSV | `9ad6f2b46996931704007f43b8cf329cf91c901af2c04241480aa957d1990fa4` |
| Cargo.lock | `b27f5b223fb4eca487ffda505e03a517903e6e4b77a1c11a2168f783176964f6` |
| Release test binary | `9ff469b1fe36493df444f6f1f04607f82a9c6e6ff6455ce9c7e8b7982b135c3c` |

To check this archive from the repository root without collecting new data:

```sh
uv run --no-project --isolated python docs/v3.1/measurements/projected-batches.py \
    check dev docs/v3.1/measurements/projected-batches-dev.csv
```
