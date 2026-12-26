//! Check cross-kind reads, source substitutions and revocation at release.

use super::scientific_contract::{KINDS, body};
use super::{ListPosition, ListView, ScientificContract, ScientificRead};
use crate::shapes::Schema;
use crate::{ModuleVersion, Ontology, TypeRef, Version};

type TestResult = Result<(), Box<dyn std::error::Error>>;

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
    for (producer, _) in KINDS {
        let source = contract(producer, "Score")?;
        for (consumer, _) in KINDS {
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

#[test]
fn rejects_mutation_and_subject_or_shape_substitution() -> TestResult {
    let owner =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 0));
    let declaration = owner.reference("ResultContract".parse()?);
    let original = body("Association", "Score")?;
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

fn check_manifest_limits(
    read: &ScientificRead<'_>,
    gate: &super::Gate<'_>,
    input: &super::ScientificInput<'_>,
    partition: super::Partition,
) -> TestResult {
    use std::io::Write;

    use super::{Dependency, Gate, ScientificInput, ScientificRoot};
    use crate::Classification;
    use crate::authorization::{Clearance, Computation, Flow};
    use crate::connection::Stage;

    // Distinct occurrences may share one obligation. Count repeated flow
    // names before joining the dependencies or deduplicating obligations.
    for (count, restrict_purpose, allowed) in [
        (4096_u32, false, true),
        (4097, false, false),
        (512, true, true),
        (513, true, false),
    ] {
        let mut sink = gate.sink.clone();
        if restrict_purpose {
            sink.purposes = Some([gate.route.purpose.clone()].into());
        }
        let routed = Gate {
            sink: &sink,
            ..*gate
        };
        let prior = Dependency::new(partition, [5; 32], sink.clone())?;
        let mut roots = Vec::new();
        for ordinal in 1..=count {
            let mut occurrence = [0; 32];
            occurrence
                .as_mut_slice()
                .write_all(&ordinal.to_be_bytes())?;
            roots.push(ScientificRoot {
                occurrence,
                dependency: &prior,
            });
        }
        let manifest = ScientificInput {
            roots: &roots,
            expected_roots: count,
            ..*input
        };
        let mut context = Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )?;
        let mut stages = Vec::new();
        let result = read.observe(
            &routed,
            &mut context,
            &manifest,
            &manifest,
            |stage, _| {
                stages.push(stage);
                Some(partition)
            },
        );
        if allowed {
            assert_eq!(result?.value().input().roots.len(), roots.len());
            assert_eq!(stages, [Stage::Read, Stage::Release]);
        } else {
            assert!(result.is_err());
            assert!(context.current_label().is_err());
            assert!(stages.is_empty());
        }
    }
    Ok(())
}

fn reject_partition_drift(
    read: &ScientificRead<'_>,
    gate: &super::Gate<'_>,
    input: &super::ScientificInput<'_>,
    original: super::Partition,
) -> TestResult {
    use super::{Dependency, Partition, ScientificInput, ScientificRoot};
    use crate::Classification;
    use crate::authorization::{Clearance, Computation, Flow};
    use crate::connection::Stage;

    let fresh = || {
        Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )
    };
    for changed in [
        Partition::new([6; 32], [2; 32])?,
        Partition::new([1; 32], [6; 32])?,
    ] {
        let prior = Dependency::new(changed, [5; 32], gate.sink.clone())?;
        let roots = [ScientificRoot {
            occurrence: [9; 32],
            dependency: &prior,
        }];
        let mixed = ScientificInput {
            roots: &roots,
            ..*input
        };
        let mut context = fresh()?;
        let mut stages = Vec::new();
        let result =
            read.observe(gate, &mut context, &mixed, &mixed, |stage, _| {
                stages.push(stage);
                Some(original)
            });
        assert!(result.is_err());
        assert!(stages.is_empty());
        assert!(context.current_label().is_err());

        let mut context = fresh()?;
        let result =
            read.observe(gate, &mut context, input, input, |stage, _| {
                stages.push(stage);
                Some(if stage == Stage::Read {
                    original
                } else {
                    changed
                })
            });
        assert!(result.is_err());
        assert_eq!(stages, [Stage::Read, Stage::Release]);
        assert!(context.current_label().is_err());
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
    reject_partition_drift(&read, &gate, &input, partition)?;
    check_manifest_limits(&read, &gate, &input, partition)?;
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
