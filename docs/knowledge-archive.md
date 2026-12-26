# Publishing protected knowledge in GOLC v2

The same project analyzer and archive compiler handle ordinary and knowledge
declarations. The [standard modules](knowledge-standard.md) define reusable
models. A nested profile supplies rules, reusable type contracts or a
complete operational plan. The executable boundary is Rust. No engine or
host identity is embedded in the language.

```gol
ontology network version "1.0.0" {
    entity Graph { field observations: String; }
    rules Paths on Graph {
        domain Node = A | B | C;
        input Edge(Node, Node);
        output Reach(Node, Node);
        rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
        rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);
        rule negative: !Reach(?x, ?y) :- !Edge(?x, ?y);
    }
    types Shapes on Graph {
        module network version "1.0.0";
        refine Percent = i64[0..100] @label(Public);
        record Sample { value: Percent; }
    }
    composition Links on Graph {
        plugin capture version "1.0.0";
        plugin review version "2.0.0";
        port sensor.raw: Percent version "1.0.0" label Public requires sensor.read;
        action capture.acquire uses camera at lab for quality label Public requires camera.use;
        write capture.acquire to sensor.raw as Percent version "1.0.0";
        action review.inspect uses report at lab for quality label Public requires report.use;
        read review.inspect from sensor.raw as Percent version "1.0.0";
    }
}
```

This example defines the language boundary. A deployment must also supply
the entity access declarations, mandatory read route, policy resources and
approved sinks before publishing. See the executable publication and denial
case in [archive.rs](../rust/tests/archive.rs). A profile name is unique
within the module, cannot shadow an ordinary declaration and occupies at
most 255 bytes. Its anchor must be a local entity or relation. Each project
admits at most 64 blocks and 8 MiB of profile payloads, subject to the
smaller profile and source budgets. A project has one optional type
universe and one optional global plan, sharing an anchor when both exist.
The type universe repeats the exact enclosing module and version. The
compiler requires the anchor's read label to dominate all declared and
realized type floors, port labels and effective action flows.

## Compiler and runtime contract

1. Parse sources with `syntax::parse_source` and check the whole set with
   `semantic::analyze_project`. A parser-only build rejects knowledge
   semantics. The complete compiler requires parser and archive features.
   Shape names are local to the type universe. Generic instantiations and
   discriminated unions apply to the value and port profile. They do not
   silently extend the existing instance encoding or the legacy TypeRef
   grammar. Rule variables range over declared finite domains. They never
   enumerate a store or an inaccessible relation.
2. Check the real plugin installation, approved capabilities and effect
   mapping against `Project::composition` and `Project::shapes`. Use
   `Plan::link` to validate all active plans as a unit. Authorize every
   actual operation separately. A type guard or effect name in a plan is
   an obligation for the host, never a permission grant.
3. Call `archive::compile_archive` with that same project and approved
   security environment. Authenticate and publish the resulting header pin,
   generation, source revision and compiler profile together. A hash read
   from the supplied artifact cannot authenticate it.
4. Open against the trusted pin. Local and remote readers expose
   `program`, `shapes` and `composition` with live read admission for the
   exact owner. Missing programs, stale windows, denied requests and failed
   integrity checks return no object. This outcome prevents answering.
   Never convert it to an empty model. The remote API additionally fixes
   tenant and reader lifetime.
5. For each authorized complete input use `Program::atom` and
   `Program::snapshot`. Bind the tenant and the program digest to a positive
   revision in `deduction::Scope`. Bind the immutable collection, archive,
   profile name, owner and exact input evidence separately using the
   [custody contract](certification.md). Execute through `Guard`. Check
   both polarities for the requested tuple only after successful release
   admission. A correction can use `Guard::revise` when all earlier
   dependencies are still authorized. Recompile a changed program and
   recompute from the new authorized inputs. An inaccessible earlier input
   never becomes an inferred deletion.

## Compatibility and migration

The 64-byte header retains little-endian numeric fields and a SHA-256 pin.
Existing definitions use version 1 and content 0. Instance revisions and
snapshots keep version 1 with content 1 or 2. A project with any knowledge
block uses version 2 and content 3. Other pairs are invalid, even with a
freshly computed header checksum. Older readers reject version 2. The
directory and verified range format stays unchanged. A new definition key
`k/<target-key>/<name>` includes the ontology, exact version, owner and
empty member slot. The payload is one of the following.

| Declaration | Authenticated representation | Admission check |
|---|---|---|
| rules | [GOLD v1](rules.md) | Recompile canonical source and audit all assignments and clauses |
| types | [GOLT v1](shapes.md) | Rebuild declarations, guards and subtyping in the exact module |
| composition | Canonical JSON schema name or null, zero byte, [GOLM v1](composition.md) | Load the same-anchor schema and verify its pin, linked graph and schedule |

[GOLE v1](certification.md) travels with the authenticated snapshot and
custody journal. It does not modify a published definition. The separate
GOLP page format transports host evidence. Neither format changes the
meaning of an existing archive.

Deploy capable readers first. Recompile from trusted sources under a new
compiler profile. Republish as a new immutable generation, check the exact
module and authorization pins, and explicitly rebind consumers. Verify the
new generation before retiring the old one. Keep the prior reader, pins,
sources and page journal for rollback. Never relabel a v1 payload as v2,
reuse a prior permission, or restore a cached closure from another scope.
See [proof boundaries](knowledge-proofs.md) for what verification covers.
