# Architecture and interfaces

The Rust crate retains its public name `galadril-ontology` for source
compatibility. It has no dependency on a Galadril service.

| Boundary | Public entry points | Responsibility |
| --- | --- | --- |
| Domain | `Ontology`, `ModuleVersion`, `ExternalTypeRegistry`, `instance` | Typed names, declarations, revision identity and lifecycle |
| Front end | `syntax::parse_source`, `semantic::analyze_project` | Source spans, name resolution and a checked project |
| Authorization | `authorization::compile`, `authorize`, `Computation` | Validate policy bindings, combine live evidence and enforce IFC |
| Host ports | `PermissionProvider`, `TrustedRuntime`, `RangeReader` | Supply relationship decisions, evidence and bounded reads |
| Archive | `compile_archive`, `ArchiveReader::open`, `ArchivePin` | Encode and verify immutable GOLC data |
| Adapters | `LocalFile`, `archive::remote`, `export` | File and S3 access, authorized JSON projection |

The host supplies authoritative revisions, scope, live decisions, storage
and effect enforcement. A projection or prior receipt cannot authorize a new
effect. The verified scalar kernel is shared verbatim with the Verus harness.
The trusted base includes the verifier, its libraries and solver, compiler
and execution platform. Input mapping, host evidence, policy engines and
archive validation require separate tests. See [proof scope](gol_ifc.md#verus-boundary).

The default features enable parser, authorization and archive. Use
`--no-default-features --features remote,export` for a reader without a
source parser. The wire crate exposes verified FlatBuffers accessors.
`tools/check.sh` checks the dependency direction and runtime feature boundary.

## Bindings

The Python package `gol-projections` exposes validated symbol selectors,
kinds and authorized projections. The split preserves the generic portions
of Galadril's `platform/ontology/src/galadril_ontology/{contracts,identity}.py`
at ab7fc0fb2. Gateway leases, effects, transport clients, object keys and
service policy stay with the host. Test with
`cd python && uv run --locked --python 3.13 python -m unittest discover tests`.

The JVM integration uses the [process probe](../rust/examples/gol_probe.rs)
from Kotlin. Intake's JVM tests and native request admission belong to the
consumer. No JNI or Python implementation of the compiler is required.
