# GOL 0.1 specification

A compilation unit is a UTF-8 module. The [grammar](gol_grammar.md) and
[executable parser grammar](../rust/src/syntax/gol.pest) define accepted
source forms. Parsing preserves source spans. Resolution and type checking
operate on the [canonical model](gol.md) according to the
[semantic rules](gol_semantics.md). A syntactically valid reference can
still fail resolution, kind checking or numeric range checking.

For example, the signed byte derivation in the README is valid at −128.
Changing the literal to −129 must produce a type mismatch. The process
probe returns 0 for the former, 21 for the latter and 20 for syntax errors.
The probe accepts at most 1024 input bytes and exposes no diagnostics.

The [invariant evaluator](gol-validation.md) checks concrete bindings.
[Security compilation](gol_security.md) requires verified external authorities.
A declaration alone cannot grant access. [Information flow](gol_ifc.md)
tracks observed inputs and constrains subsequent effects.

[GOLC v1](gol_archive.md) defines the header, authenticated blocks, instance
revisions and snapshots. The [FlatBuffers schema](../rust/wire/block.fbs)
defines the wire tags. Retrieve the pin through a trusted channel independent
of untrusted bytes. [Remote publication](gol_remote.md) describes range
verification and generation identity. [JSON export](gol_export.md) specifies
the authorized projection.

## Compatibility

The Cargo workspace and Python package start at 0.1.0.
Use signed version tags and pin the full revision in consumers. During 0.x
reserve minor releases for breaking changes and patch releases for compatible
fixes. The language version, a user's module version and the container
revision are independent. Changing a wire tag, security interpretation or
accepted grammar requires compatibility fixtures and a migration note.
Incompatible binary changes require a new format revision. Reject unknown
versions and retain original source and generation pins when reading history.

## 0.2 additions

The [product flow model](proof-model.md) adds a policy comparison meet.
Only join may combine data and control observations. The new
[copy declarations](gol_security.md#static-field-copies) are optional
compilation inputs and require a new deployment revision when used.
The [GOLP manifest](provenance-pages.md) is a separate authenticated-host
transport. Consumers must deploy readers and durable storage before
issuing detached evidence. GOLC v1, its trusted pin and existing grammar
are unchanged. No deduction engine is part of this milestone.

The [knowledge profiles](knowledge.md) develop the P1 semantics, plugin boundaries and acceptance sequence.
