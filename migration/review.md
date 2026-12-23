# Independent migration review

The [attestation](attestation.md), [path selection](paths) and [mapping](commit-map)
are authenticated by commit `d69770ec837cde5d80f8cb3a71c97a5b15589d05`.
Use a trusted public key for the migration signer. Verify original signatures
against the original repository only.

## Replay the history

Run the following from the GOL repository. The replay uses a disposable
clone of the public source and never writes to the original Galadril checkout.
Review the path list before replay. Only a historical change affecting the
selected trees or their ancestry should survive.

```bash
set -euo pipefail
git verify-commit d69770ec837cde5d80f8cb3a71c97a5b15589d05
git verify-tag v0.1.0
source_rev=ab7fc0fb2ea0b37e926ab74aa2510a313759a657
filtered=fda6b3e04d76947519c9d12fa3b70b6196689f11
scratch=$(mktemp -d)
git clone --no-tags --single-branch --branch main \
  https://github.com/Aeluin-Technologies/Galadril.git "$scratch/source"
git -C "$scratch/source" branch migration-base "$source_rev"
git clone --no-local --no-tags --single-branch --branch migration-base \
  "$scratch/source" "$scratch/replay"
paths="$PWD/migration/paths"
(
  cd "$scratch/replay"
  uvx --from git-filter-repo==2.47.0 git-filter-repo \
    --preserve-commit-hashes --paths-from-file "$paths"
)
test "$(git -C "$scratch/replay" rev-parse HEAD)" = "$filtered"
test "$(git rev-list --count "$filtered")" = 40
awk '$2 !~ /^0+$/' "$scratch/replay/.git/filter-repo/commit-map" \
  | diff -u migration/commit-map -
git diff --exit-code "$filtered" v0.1.0 -- \
  rust/proofs rust/src/authorization/kernel.rs rust/wire/block.fbs rust/wire/src
git diff --stat "$filtered" v0.1.0 -- rust/src
git diff --exit-code v0.1.0 924829f5bc0c554be6751de0d3348c666c0bbaeb -- \
  rust/src rust/proofs rust/wire "python/src/gol/*.py"
```

The only Rust source delta at v0.1.0 should be the test module declaration
and the additional kernel tests. Inspect the
[standalone changes](https://github.com/Aeluin-Technologies/GOL/compare/fda6b3e04d76947519c9d12fa3b70b6196689f11...0e58f1990c6cb1f289719c079a64e4af8ea34a43)
and [Python package fix](https://github.com/Aeluin-Technologies/GOL/commit/924829f5bc0c554be6751de0d3348c666c0bbaeb)
separately. The latter was pushed directly to main under an administrator
exemption. Its signature is verifiable. Independent approval remains a
separate review step.

## Compatibility evidence

The original compiler at the source revision above produced SHA-256
`f1bb67d6b0ce58966f048214aecf3f6e978ddfc407e390162733e498a7d8ef4f`
for the archive fixture built by `project(0, false)`. The
[regression test](../rust/tests/archive.rs) checks the entire artifact,
compares the independently recorded header pin and reopens the archive.
This evidence covers one fixed fixture. Inspect denials, receipt provenance
and isolation separately in [the host integration](https://github.com/Aeluin-Technologies/Galadril/pull/225).

The [v0.1.0 run](https://github.com/Aeluin-Technologies/GOL/actions/runs/51447659072)
verified 13 Verus obligations, caught 30 IFC mutants and recorded one
unbuildable mutant. Its LCOV report measured 8,999 of 12,281 executable
lines in the Rust source trees. Crapper flagged 47 of 805 functions above
30, including generated code. These are review findings, even when CI
passes. The [packaging run](https://github.com/Aeluin-Technologies/GOL/actions/runs/51456603023)
also checks that the wheel contains the PEP 561 marker.
