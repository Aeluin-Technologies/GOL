#!/usr/bin/env bash
# Fail closed on dependency, proof-input and lint-policy drift.
set -euo pipefail
cargo metadata --locked --format-version 1 --no-deps | python3 -c '
import json, sys
packages = json.load(sys.stdin)["packages"]
assert {p["name"] for p in packages} == {"galadril-ontology", "golc-wire"}
for package in packages:
    for dep in package["dependencies"]:
        if dep["source"] is None:
            assert package["name"] == "galadril-ontology" and dep["name"] == "golc-wire"
        else:
            assert dep["source"] == "registry+https://github.com/rust-lang/crates.io-index"
'
for manifest in rust/Cargo.toml rust/wire/Cargo.toml; do
    grep -A1 '^\[lints\]$' "$manifest" | grep -qx 'workspace = true'
done
if grep -En '\b(assume|admit|external_body|axiom)\b' rust/proofs/ifc.rs rust/src/authorization/kernel.rs; then
    exit 1
fi
mkdir -p target
cargo tree --locked -p galadril-ontology --no-default-features --features remote,export -e normal > target/runtime.txt
if grep -Eq ' (pest|pest_derive) v' target/runtime.txt; then
    exit 1
fi
