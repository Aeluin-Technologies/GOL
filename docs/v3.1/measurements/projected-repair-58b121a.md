# Projected repair diagnostic

[Raw pairs](projected-repair-58b121a.csv) compare the private
[projected repair](../GOL-Projected-Repair.md) kernel with fresh derivation.
The release test checks exact equality of rows, ranks, chosen witnesses
and alternatives. Each timer includes independent replay. Both timers
exclude template compilation, projection, admission, predecessor creation,
comparison, final result disposal, storage and publication. "Cold" means
a fresh solve on the same lowered input inside the same process.

| Graph | Edit | Warm µs | Cold µs | Change | Warm work | Cold work | Warm bytes | Cold bytes |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Complete 7 | Same | 842.67 | 1579.75 | −46.7% | 1623 | 2125 | 1994496 | 1994496 |
| Complete 7 | Insert | 1479.50 | 1619.54 | −8.6% | 5069 | 2125 | 3024032 | 1994496 |
| Complete 7 | Remove | 1690.50 | 1579.21 | +7.0% | 6255 | 2092 | 3061544 | 1957120 |
| Chain 24 | Same | 681.75 | 1332.12 | −48.8% | 1547 | 2519 | 2178560 | 2178560 |
| Chain 24 | Insert | 1420.00 | 1329.29 | +6.8% | 5258 | 2519 | 3657376 | 2178560 |
| Chain 24 | Remove | 980.62 | 1195.25 | −18.0% | 3106 | 2322 | 2255380 | 1999360 |

The complete directed graph has 49 edges including loops. The directed
chain has 23 edges. The reduced graph lacks the first tuple in sorted
order, respectively D0 → D0 and D0 → D1. Insert restores that tuple.
Remove drops it. Same keeps the full graph. Each trial independently builds
the predecessor. The six cases always run in table order. Within each case,
even trials time warm first and odd trials time cold first.

Times are medians over all 121 observations per case, including trial zero.
Change is 100 × (median warm / median cold − 1). The CSV records elapsed
nanoseconds. Work counts deterministic meter polls. Bytes are logical
reservations. Both counters increased on every edit, including the two
that ran faster. A shared chain budget may therefore exhaust sooner.
These measurements neither predict resident memory nor establish tail
latency, production throughput or a general speedup. Other compilation
work shared the host. The 11 trials per process are correlated.

## Provenance

The measured Rust sources correspond to commit
`58b121a8d35743658a35fa050b6c3f823582312b` (rust/src tree
`a1a6727d75a1fb7d6be4708710d369b14b17ac9c`). The build started in the
working tree before that commit. The following test-only additions in
`5dc94fc` are outside the measured binary. Run 0 came from Cargo's test
invocation. Runs 1–10 used the same executable directly. No samples were
discarded. A later script smoke test is separate from this dataset.

The host was aarch64-apple-darwin with rustc 1.98.1 (48a229cea),
LLVM 22.1.8 and Cargo 1.98.1 (797e8a9bc). The workspace release profile
uses optimization level 3, LTO and one code generation unit. The test binary
used the archive feature without defaults and incremental compilation off.

| Artifact | SHA-256 |
|---|---|
| CSV | `1f48c034a3e33d0cbaa9ffb2071a22aa6a26196330b7da685ba8d42251bcb687` |
| Cargo.lock | `b27f5b223fb4eca487ffda505e03a517903e6e4b77a1c11a2168f783176964f6` |
| Measured executable | `6a2047672a5ebe135a34a5d9f48f98bf34094b45d8617922a5e12eb6236d328d` |

## Reproduce

From the repository root, use uv with Python 3.10 or later. The
[script](projected-repair.py) uses only the standard library. The report
checks the schema, all 726 keys in order and stable counters per case.

```sh
measurements=docs/v3.1/measurements
uv run --no-project --isolated python "$measurements/projected-repair.py" report \
    "$measurements/projected-repair-58b121a.csv"
```

For a new sample, keep the script from this checkout and build the measured
revision in a separate clean checkout. Use the exact test executable path
printed by Cargo in place of RELEASE_TEST_BINARY. The collector starts
11 fresh processes directly, validates the completed sample and refuses
to overwrite the output. Expect elapsed times and binary hashes to vary.

```sh
script="$PWD/docs/v3.1/measurements/projected-repair.py"
git worktree add --detach ../gol-repair-sample 58b121a8d35743658a35fa050b6c3f823582312b
cd ../gol-repair-sample
CARGO_INCREMENTAL=0 cargo test --release --no-run --locked \
    -p galadril-ontology --no-default-features --features archive --lib
uv run --no-project --isolated python "$script" collect RELEASE_TEST_BINARY new-sample.csv
```
