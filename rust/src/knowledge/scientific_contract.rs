//! Scientific result kinds remain distinct even with identical payloads.

use super::{ListPosition, ListView, ScientificContract, ScientificRead};
use crate::instance::InstanceBody;
use crate::shapes::Schema;
use crate::{ModuleVersion, Ontology, TypeRef, Version};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const KINDS: [&str; 16] = [
    "Observation",
    "Assertion",
    "Deduction",
    "Association",
    "Probability",
    "IdentityHypothesis",
    "RelationHypothesis",
    "Decision",
    "Prediction",
    "Mechanism",
    "Intervention",
    "Identification",
    "Bound",
    "Estimate",
    "Simulation",
    "Abstention",
];

fn body(kind: &str, payload: &str) -> Result<InstanceBody, serde_json::Error> {
    serde_json::from_value(serde_json::json!({"fields":{
        "contractModule":"study.port","contractVersion":"1.0.0","contractName":kind,
        "subjectModule":"study.subject","subjectVersion":"1.0.0","subjectName":"Effect",
        "payloadModule":"study.data","payloadVersion":"1.0.0","payloadName":payload,
        "kind":kind
    }}))
}

fn contract(
    kind: &str,
    payload: &str,
) -> Result<ScientificContract, Box<dyn std::error::Error>> {
    let owner =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 0));
    Ok(ScientificContract::decode(
        &owner.reference("ResultContract".parse()?),
        &body(kind, payload)?,
    )?)
}

fn list(
    schema: &Schema,
    name: &str,
) -> Result<TypeRef, Box<dyn std::error::Error>> {
    Ok(TypeRef::List {
        element: Box::new(TypeRef::Named(
            schema.module().reference(name.parse()?),
        )),
        max_length: std::num::NonZeroU32::MIN,
    })
}

const TYPES: &str = r#"
    module study.data version "1.0.0";
    refine Score = i64[0..100] @requires(score.read);
    refine High = Score[80..100] @requires(high.read);
"#;

#[test]
fn same_payload_never_promotes_the_epistemic_kind() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "Score")?;
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    for producer in KINDS {
        let source = contract(producer, "Score")?;
        for consumer in KINDS {
            let target = contract(consumer, "Score")?;
            assert_eq!(
                ScientificRead::check(&source, &target, &view).is_ok(),
                producer == consumer,
                "{producer} to {consumer}"
            );
        }
    }
    Ok(())
}

#[cfg(feature = "parser")]
#[test]
fn standard_declaration_compiles_and_enumerates_exactly_the_checked_kinds()
-> TestResult {
    use sha2::{Digest, Sha256};

    use crate::semantic::{Environment, analyze_project};
    use crate::syntax::parse_sources;
    let [profile] = super::scientific_sources();
    assert_eq!(
        format!("{:x}", Sha256::digest(profile.text.as_bytes())),
        "24ed2dc9e6ffd7bc1610af80a908603c2c6660db33e0561084c4a07a53f1507f"
    );
    let sources = super::standard_sources()
        .into_iter()
        .chain(super::scientific_sources());
    let mut modules = parse_sources(sources).collect::<Result<Vec<_>, _>>()?;
    modules.push(crate::syntax::parse_source(
        "study.gol",
        r#"
        ontology study.results version "1.0.0" {
            import gol.science version "1.0.0" as science;
            entity Receipt {
                key number: u64;
                field output: Ref<science.ResultContract>;
            }
        }
    "#,
    )?);
    let registry = crate::ExternalTypeRegistry::default();
    let project = analyze_project(&modules, &Environment::new(&registry))?;
    let science = project
        .modules()
        .get(&"gol.science".parse::<crate::OntologyId>()?)
        .ok_or("missing science")?;
    let Some(crate::Declaration::Enum(kind)) =
        science.declarations().get("ResultKind")
    else {
        return Err("missing result kinds".into());
    };
    assert_eq!(
        kind.variants
            .iter()
            .map(crate::Name::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        KINDS.into()
    );
    assert!(science.declarations().get("ResultContract").is_some());
    Ok(())
}

#[test]
fn rejects_stale_declarations_subjects_and_shape_substitution() -> TestResult {
    let owner =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 0));
    let declaration = owner.reference("ResultContract".parse()?);
    let stale =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 1));
    let original = body("Association", "Score")?;
    for wrong in [
        stale.reference("ResultContract".parse()?),
        owner.reference("ResultKind".parse()?),
    ] {
        assert!(ScientificContract::decode(&wrong, &original).is_err());
    }
    for (field, invalid) in [
        ("kind", "Truth"),
        ("payloadVersion", "latest"),
        ("subjectName", "not a name"),
        ("extra", "ignored"),
    ] {
        let mut hostile = original.clone();
        hostile
            .fields
            .insert(field.to_owned(), serde_json::json!(invalid));
        assert!(ScientificContract::decode(&declaration, &hostile).is_err());
    }
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "Score")?;
    let read =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let write =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Write)?;
    let source = contract("Association", "Score")?;
    assert!(ScientificRead::check(&source, &source, &write).is_err());
    for (field, invalid) in [
        ("subjectVersion", "1.0.1"),
        ("payloadModule", "other.data"),
        ("payloadName", "High"),
    ] {
        let mut changed = original.clone();
        changed.fields.insert(
            "contractName".to_owned(),
            serde_json::json!("Destination"),
        );
        changed
            .fields
            .insert(field.to_owned(), serde_json::json!(invalid));
        let target = ScientificContract::decode(&declaration, &changed)?;
        assert!(ScientificRead::check(&source, &target, &read).is_err());
    }
    Ok(())
}

#[test]
fn nominal_widening_carries_roots_and_blocks_denied_release() -> TestResult {
    use super::{
        Dependency, Gate, Identity, Partition, ScientificInput, ScientificRoot,
    };
    use crate::Classification;
    use crate::authorization::{Clearance, Computation, Flow};
    use crate::connection::{Connection, Stage};
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let high = list(&schema, "High")?;
    let score = list(&schema, "Score")?;
    let view =
        ListView::check(&schema, &module, &high, &score, ListPosition::Read)?;
    let source = contract("Association", "High")?;
    let mut destination = body("Association", "Score")?;
    let owner =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 0));
    let declaration = owner.reference("ResultContract".parse()?);
    let conflict = ScientificContract::decode(&declaration, &destination)?;
    assert!(ScientificRead::check(&source, &conflict, &view).is_err());
    destination
        .fields
        .insert("contractName".to_owned(), serde_json::json!("Wider"));
    let target = ScientificContract::decode(&declaration, &destination)?;
    let read = ScientificRead::check(&source, &target, &view)?;
    let fresh = || {
        Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )
    };
    let aliases = std::collections::BTreeSet::new();
    let payload =
        view.observe(&mut fresh()?, &aliases, view.requirements(), &[b"97"])?;
    let partition = Partition::new([1; 32], [2; 32])?;
    let sink = Flow::new(Classification::Restricted);
    let control = Dependency::new(
        partition,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    let seal = Dependency::new(
        partition,
        [4; 32],
        Flow::new(Classification::Public),
    )?;
    let prior = Dependency::new(partition, [5; 32], sink.clone())?;
    let gate = Gate {
        control: &control,
        sink: &sink,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    let roots = [ScientificRoot {
        occurrence: [9; 32],
        dependency: &prior,
    }];
    let run =
        Identity::new("research".parse()?, source.key().clone(), "run_1")?;
    let input = ScientificInput {
        producer: &source,
        payload: &payload,
        run: &run,
        seal: &seal,
        expected_roots: 1,
        roots: &roots,
    };
    let checked = read.observe(
        &gate,
        &mut fresh()?,
        &input,
        &input,
        |_, obligations| {
            assert_eq!(obligations, &[[3; 32], [4; 32], [5; 32]].into());
            Some(partition)
        },
    )?;
    assert_eq!(checked.label(), &sink);
    let transfer = checked.value();
    assert_eq!(transfer.input().payload.values(), &[b"97"]);
    assert_eq!(transfer.input().payload.requirements().obligations.len(), 2);
    assert_eq!(
        transfer
            .input()
            .roots
            .first()
            .ok_or("lost root")?
            .occurrence,
        [9; 32]
    );
    assert_eq!(
        transfer.read().endpoints().0.kind(),
        super::ResultKind::Association
    );
    let duplicates = [
        ScientificRoot {
            occurrence: [9; 32],
            dependency: &prior,
        },
        ScientificRoot {
            occurrence: [9; 32],
            dependency: &prior,
        },
    ];
    let empty =
        view.observe(&mut fresh()?, &aliases, view.requirements(), &[])?;
    let alternate =
        ListView::check(&schema, &module, &high, &score, ListPosition::Read)?;
    let substituted = alternate.observe(
        &mut fresh()?,
        &aliases,
        alternate.requirements(),
        &[b"97"],
    )?;
    let mut restricted = view.requirements().clone();
    restricted.flow = sink.clone();
    let stronger =
        view.observe(&mut fresh()?, &aliases, &restricted, &[b"97"])?;
    let unset = [ScientificRoot {
        occurrence: [0; 32],
        dependency: &prior,
    }];
    for invalid in [
        ScientificInput {
            payload: &empty,
            ..input
        },
        ScientificInput {
            payload: &substituted,
            ..input
        },
        ScientificInput {
            payload: &stronger,
            ..input
        },
        ScientificInput {
            roots: &unset,
            ..input
        },
        ScientificInput {
            roots: &[],
            expected_roots: 0,
            ..input
        },
        ScientificInput {
            expected_roots: 2,
            ..input
        },
        ScientificInput {
            roots: &duplicates,
            expected_roots: 2,
            ..input
        },
        ScientificInput {
            producer: &target,
            ..input
        },
    ] {
        let mut failed = fresh()?;
        assert!(
            read.observe(&gate, &mut failed, &invalid, &invalid, |_, _| Some(
                partition
            ))
            .is_err()
        );
        assert!(failed.current_label().is_err());
    }
    let other_run =
        Identity::new("research".parse()?, source.key().clone(), "run_2")?;
    let altered_payload =
        view.observe(&mut fresh()?, &aliases, view.requirements(), &[b"96"])?;
    let changed = [ScientificRoot {
        occurrence: [10; 32],
        dependency: &prior,
    }];
    let rebound = [ScientificRoot {
        occurrence: [9; 32],
        dependency: &control,
    }];
    for candidate in [
        ScientificInput {
            run: &other_run,
            ..input
        },
        ScientificInput {
            payload: &altered_payload,
            ..input
        },
        ScientificInput {
            roots: &changed,
            ..input
        },
        ScientificInput {
            roots: &rebound,
            ..input
        },
        ScientificInput {
            seal: &control,
            ..input
        },
    ] {
        let mut failed = fresh()?;
        let mut stages = Vec::new();
        assert!(
            read.observe(
                &gate,
                &mut failed,
                &input,
                &candidate,
                |stage, _| {
                    stages.push(stage);
                    Some(partition)
                }
            )
            .is_err()
        );
        assert_eq!(stages, [Stage::Read]);
        assert!(failed.current_label().is_err());
    }
    let pair = |left, right, first, second| {
        [
            ScientificRoot {
                occurrence: [left; 32],
                dependency: first,
            },
            ScientificRoot {
                occurrence: [right; 32],
                dependency: second,
            },
        ]
    };
    let ordered = pair(9, 10, &prior, &control);
    let expected = ScientificInput {
        expected_roots: 2,
        roots: &ordered,
        ..input
    };
    for wrong in [pair(10, 9, &control, &prior), pair(9, 10, &control, &prior)]
    {
        let candidate = ScientificInput {
            roots: &wrong,
            ..expected
        };
        let mut failed = fresh()?;
        let mut visited = Vec::new();
        assert!(
            read.observe(
                &gate,
                &mut failed,
                &expected,
                &candidate,
                |stage, _| {
                    visited.push(stage);
                    Some(partition)
                }
            )
            .is_err()
        );
        assert_eq!(visited, [Stage::Read]);
        assert!(failed.current_label().is_err());
    }
    let mut revoked = fresh()?;
    assert!(
        read.observe(&gate, &mut revoked, &input, &input, |stage, _| {
            (stage == Stage::Read).then_some(partition)
        })
        .is_err()
    );
    assert!(revoked.current_label().is_err());
    Ok(())
}
