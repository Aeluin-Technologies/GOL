# GOL

GOL describes versioned business types, relations, invariants and access
requirements. The Rust compiler checks a set of modules and produces an
immutable GOLC archive. A reader verifies the archive against a trusted pin
and requests current authority before disclosing protected data.

```gol
ontology graph version "1.0.0" {
    entity Item { field mark: i8; }
    derive Minimum on Item.mark: i8 = -128;
}
```

```sh
cargo test --locked --workspace --all-features
bash rust/tests/verify_ifc.sh
```

The last command requires Verus 0.2026.10.04.426d8b0. Docker integration
tests run separately with `cargo test --locked --workspace --all-features -- --ignored`.

- [Language specification](docs/specification.md)
- [Experimental knowledge profiles and plugin contracts](docs/knowledge.md)
- [Standard modules, units and temporal evidence](docs/knowledge-standard.md)
- [Ground deduction, certificate replay and update semantics](docs/deduction.md)
- [Architecture and public interfaces](docs/architecture.md)
- [IFC guarantees and proof boundary](docs/gol_ifc.md#verus-boundary)
- [Migration and commit map](migration/attestation.md)
- [BSD 3-Clause license](LICENSE)

The [proof-oriented design](docs/proof-model.md) records the proposed gates and [research review](docs/research.md).


## Native knowledge profiles

Start with the [source example, runtime and migration](docs/knowledge-archive.md).
The [standard library](docs/knowledge-standard.md), [type contracts](docs/shapes.md),
[positive rules](docs/rules.md), [certificates](docs/certification.md) and
[action composition](docs/composition.md) share the same Rust authority.
Review the [formal assumptions](docs/knowledge-proofs.md) before integrating a host.
