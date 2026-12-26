//! Finite key projections require an independent inverse and complete
//! coverage.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::{
    Dependency, DomainInput, DomainManifest, Gate, ListPosition, ListView,
    Partition,
};
use crate::authorization::{Clearance, Computation, Flow};
use crate::connection::{Connection, Stage};
use crate::shapes::Schema;
use crate::{Classification, Ontology, TypeRef};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn context() -> Result<Computation, Box<dyn std::error::Error>> {
    Ok(Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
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
        max_length: NonZeroU32::new(8).ok_or("invalid bound")?,
    })
}

const TYPES: &str = r#"
    module sensors version "1.0.0";
    refine Key = i64[0..100] @requires(sensor.read) @label(Confidential);
    refine Other = i64[0..100];
"#;

#[test]
fn rejects_stale_inverse_and_binds_valid_substitutions() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "Key")?;
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let aliases = BTreeSet::new();
    let keys = view.observe(
        &mut context()?,
        &aliases,
        view.requirements(),
        &[b"3", b"1"],
    )?;
    let partition = Partition::new([1; 32], [2; 32])?;
    let dependency = |id| {
        Dependency::new(partition, [id; 32], view.requirements().flow.clone())
    };
    let control = dependency(1)?;
    let collection = dependency(2)?;
    let dictionary = dependency(3)?;
    let manifest = DomainManifest {
        view: &view,
        dictionary: &dictionary,
        inverse: &[b"1", b"3"],
    };
    let gate = Gate {
        control: &control,
        sink: &view.requirements().flow,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    let mut stale = context()?;
    assert!(
        gate.project_domain(
            &mut stale,
            &manifest,
            &DomainInput {
                collection: &collection,
                keys: &keys,
                ordinals: &[0, 1]
            },
            |_, _| Some(partition)
        )
        .is_err()
    );
    assert!(stale.current_label().is_err());
    let mut stages = Vec::new();
    let projection = gate.project_domain(
        &mut context()?,
        &manifest,
        &DomainInput {
            collection: &collection,
            keys: &keys,
            ordinals: &[1, 0],
        },
        |stage, obligations| {
            assert_eq!(obligations, &[[1; 32], [2; 32], [3; 32]].into());
            stages.push(stage);
            Some(partition)
        },
    )?;
    assert_eq!(stages, [Stage::Read, Stage::Release]);
    let domain = projection.value();
    let code = domain.encode(&manifest, b"3")?;
    assert_eq!(code.ordinal(), 1);
    assert_eq!(domain.decode(code)?, b"3");
    assert!(domain.encode(&manifest, b"2").is_err());
    assert_eq!(domain.keys().requirements(), view.requirements());
    let other_dictionary = dependency(4)?;
    let other = DomainManifest {
        dictionary: &other_dictionary,
        inverse: &[b"3", b"1"],
        ..manifest
    };
    let other_projection = gate.project_domain(
        &mut context()?,
        &other,
        &DomainInput {
            collection: &collection,
            keys: &keys,
            ordinals: &[0, 1],
        },
        |_, _| Some(partition),
    )?;
    assert!(domain.encode(&other, b"3").is_err());
    assert!(other_projection.value().decode(code).is_err());
    let duplicates = view.observe(
        &mut context()?,
        &aliases,
        view.requirements(),
        &[b"3", b"3"],
    )?;
    for (rows, ordinals) in [
        (&duplicates, [1, 1].as_slice()),
        (&keys, &[1]),
        (&keys, &[u32::MAX, 0]),
    ] {
        let mut failed = context()?;
        assert!(
            gate.project_domain(
                &mut failed,
                &manifest,
                &DomainInput {
                    collection: &collection,
                    keys: rows,
                    ordinals
                },
                |_, _| Some(partition),
            )
            .is_err()
        );
        assert!(failed.current_label().is_err());
    }
    Ok(())
}

#[test]
fn forward_inverse_agree_with_exhaustive_three_key_oracle() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "Key")?;
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let aliases = BTreeSet::new();
    let members = [b"1".as_slice(), b"2", b"3"];
    let keys = view.observe(
        &mut context()?,
        &aliases,
        view.requirements(),
        &members,
    )?;
    let partition = Partition::new([1; 32], [2; 32])?;
    let authority =
        Dependency::new(partition, [3; 32], view.requirements().flow.clone())?;
    let gate = Gate {
        control: &authority,
        sink: &view.requirements().flow,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    let mut accepted = 0;
    for table in 0..64 {
        let inverse = [1, 4, 16].map(|stride| match (table / stride) % 4 {
            0 => b"1".as_slice(),
            1 => b"2",
            2 => b"3",
            _ => b"4",
        });
        let manifest = DomainManifest {
            view: &view,
            dictionary: &authority,
            inverse: &inverse,
        };
        for candidate in 0..64 {
            let ordinals = [1, 4, 16].map(|stride| (candidate / stride) % 4);
            let input = DomainInput {
                collection: &authority,
                keys: &keys,
                ordinals: &ordinals,
            };
            let expected =
                members.iter().zip(ordinals).all(|(key, ordinal)| {
                    inverse
                        .iter()
                        .position(|row| row == key)
                        .and_then(|i| u32::try_from(i).ok()) ==
                        Some(ordinal)
                });
            let projection = gate.project_domain(
                &mut context()?,
                &manifest,
                &input,
                |_, _| Some(partition),
            );
            assert_eq!(projection.is_ok(), expected);
            if let Ok(checked) = projection {
                accepted += 1;
                for key in members {
                    let domain = checked.value();
                    assert_eq!(
                        domain.decode(domain.encode(&manifest, key)?)?,
                        key
                    );
                }
            }
        }
    }
    assert_eq!(accepted, 6);
    Ok(())
}

#[test]
fn empty_membership_still_requires_authority_flow_and_exact_type() -> TestResult
{
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "Key")?;
    let other = list(&schema, "Other")?;
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let foreign =
        ListView::check(&schema, &module, &other, &other, ListPosition::Read)?;
    let aliases = BTreeSet::new();
    let keys =
        view.observe(&mut context()?, &aliases, view.requirements(), &[])?;
    let partition = Partition::new([1; 32], [2; 32])?;
    let authority =
        Dependency::new(partition, [3; 32], view.requirements().flow.clone())?;
    let gate = Gate {
        control: &authority,
        sink: &view.requirements().flow,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    let input = DomainInput {
        collection: &authority,
        keys: &keys,
        ordinals: &[],
    };
    let manifest = DomainManifest {
        view: &view,
        dictionary: &authority,
        inverse: &[],
    };
    let checked =
        gate.project_domain(&mut context()?, &manifest, &input, |_, _| {
            Some(partition)
        })?;
    assert_eq!(checked.label().classification, Classification::Confidential);
    assert!(checked.value().encode(&manifest, b"1").is_err());
    let weak = Dependency::new(
        partition,
        [4; 32],
        Flow::new(Classification::Public),
    )?;
    let other_tenant = Dependency::new(
        Partition::new([5; 32], [2; 32])?,
        [6; 32],
        view.requirements().flow.clone(),
    )?;
    let other_cut = Dependency::new(
        Partition::new([1; 32], [5; 32])?,
        [6; 32],
        view.requirements().flow.clone(),
    )?;
    for collection in [&weak, &other_tenant, &other_cut] {
        let mut failed = context()?;
        assert!(
            gate.project_domain(
                &mut failed,
                &manifest,
                &DomainInput {
                    collection,
                    ..input
                },
                |_, _| Some(partition)
            )
            .is_err()
        );
        assert!(failed.current_label().is_err());
    }
    for invalid in [
        DomainManifest {
            view: &foreign,
            ..manifest
        },
        DomainManifest {
            inverse: &[b"1"],
            ..manifest
        },
    ] {
        let mut failed = context()?;
        assert!(
            gate.project_domain(&mut failed, &invalid, &input, |_, _| Some(
                partition
            ))
            .is_err()
        );
        assert!(failed.current_label().is_err());
    }
    for denied in [Stage::Read, Stage::Release] {
        let mut failed = context()?;
        let mut calls = Vec::new();
        assert!(
            gate.project_domain(&mut failed, &manifest, &input, |stage, _| {
                calls.push(stage);
                (stage != denied).then_some(partition)
            })
            .is_err()
        );
        assert_eq!(calls.last(), Some(&denied));
        assert!(failed.current_label().is_err());
    }
    Ok(())
}
