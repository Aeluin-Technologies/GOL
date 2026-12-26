//! Authorization and exact static-oracle checks for the ephemeral carrier.
use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::super::SparseProgram;
use super::super::tests::{PATHS, Test, compare};
use crate::authorization::{Clearance, Computation, Flow};
use crate::connection::Connection;
use crate::knowledge::{
    Dependency, DomainInput, DomainManifest, Gate, ListPosition, ListView,
    Partition,
};
use crate::rules::Polarity::Support;
use crate::rules::{ProjectedCut, ProjectedFact, ProjectionPlan};
use crate::{Classification, Ontology, TypeRef};
fn context() -> Result<Computation, Box<dyn std::error::Error>> {
    Ok(Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )?)
}
fn fixture(run: impl FnOnce(ProjectedCut<'_>) -> Test) -> Test {
    let schema = crate::shapes::Schema::compile(
        "module demo version \"1.0.0\"; refine Key = i64[0..1000] @label(Confidential);",
    )?;
    let module = Ontology::new(schema.module().clone());
    let ty = TypeRef::List {
        element: Box::new(TypeRef::Named(
            schema.module().reference("Key".parse()?),
        )),
        max_length: NonZeroU32::new(512).ok_or("bound")?,
    };
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let aliases = BTreeSet::new();
    let keys = view.observe(
        &mut context()?,
        &aliases,
        view.requirements(),
        &[b"3", b"1", b"2"],
    )?;
    let partition = Partition::new([1; 32], [2; 32])?;
    let dep = |id| {
        Dependency::new(partition, [id; 32], view.requirements().flow.clone())
    };
    let control = dep(1)?;
    let dictionary = dep(2)?;
    let collection = dep(3)?;
    let gate = Gate {
        control: &control,
        sink: &view.requirements().flow,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    let manifest = DomainManifest {
        view: &view,
        dictionary: &dictionary,
        inverse: &[b"1", b"2", b"3"],
    };
    let input = DomainInput {
        collection: &collection,
        keys: &keys,
        ordinals: &[2, 0, 1],
    };
    let facts = [
        ProjectedFact {
            predicate: "Edge",
            keys: &[b"1", b"2"],
            polarity: Support,
        },
        ProjectedFact {
            predicate: "Edge",
            keys: &[b"2", b"3"],
            polarity: Support,
        },
    ];
    let actual = ProjectedCut {
        gate: &gate,
        manifest: &manifest,
        input: &input,
        facts: &facts,
        predecessor: None,
    };
    run(actual)
}

#[test]
fn projected_cut_rejects_relabelled_collection_under_same_manifest() -> Test {
    fixture(|actual| {
        let partition = actual.gate.control.partition();
        let changed =
            Dependency::new(partition, [4; 32], actual.gate.sink.clone())?;
        let other = DomainInput {
            collection: &changed,
            ..*actual.input
        };
        let stale = ProjectedCut {
            input: &other,
            ..actual
        };
        let program = SparseProgram::compile(PATHS)?;
        let plan = ProjectionPlan {
            program: program.digest()?,
            view: actual.manifest.view,
            constants: &[],
            cuts: &[actual],
        };
        let mut failed = context()?;
        assert!(
            program
                .audit_projected(
                    &mut failed,
                    &plan,
                    &[stale],
                    |_, _, _| Some(partition),
                    &|| false
                )
                .is_err()
        );
        assert!(failed.current_label().is_err());
        program.audit_projected(
            &mut context()?,
            &plan,
            &[actual],
            |_, _, obligations| {
                assert_eq!(obligations, &[[1; 32], [2; 32], [3; 32]].into());
                Some(partition)
            },
            &|| false,
        )?;
        let renewed = ProjectionPlan {
            cuts: &[stale],
            ..plan
        };
        program.audit_projected(
            &mut context()?,
            &renewed,
            &[stale],
            |_, _, obligations| {
                assert_eq!(obligations, &[[1; 32], [2; 32], [4; 32]].into());
                Some(partition)
            },
            &|| false,
        )?;
        Ok(())
    })
}

fn plan<'a>(
    program: &SparseProgram,
    cuts: &'a [ProjectedCut<'a>],
) -> Result<ProjectionPlan<'a>, crate::rules::Error> {
    Ok(ProjectionPlan {
        program: program.digest()?,
        view: cuts
            .first()
            .ok_or(crate::rules::Error::Input)?
            .manifest
            .view,
        constants: &[],
        cuts,
    })
}

#[test]
fn projected_cut_checks_all_signed_origins_against_static_three_node_oracle()
-> Test {
    fixture(|actual| {
        let template = SparseProgram::compile(PATHS)?;
        let text = PATHS.replace("A|B|C", "D0|D1|D2");
        let sparse = SparseProgram::compile(&text)?;
        let eager = crate::rules::Program::compile(&text)?;
        let nodes = [(b"1".as_slice(), "D0"), (b"2", "D1"), (b"3", "D2")];
        let mut edges = Vec::new();
        for (x, a) in nodes {
            for (y, b) in nodes {
                edges.push(([x, y], sparse.input("Edge", &[a, b], Support)?));
            }
        }
        let partition = actual.gate.control.partition();
        let mut previous = None;
        for mask in 0..512u16 {
            let mut rows = Vec::new();
            let mut expected = Vec::new();
            for (i, (keys, tuple)) in edges.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    rows.push(ProjectedFact {
                        predicate: "Edge",
                        keys,
                        polarity: Support,
                    });
                    expected.push(tuple.clone());
                }
            }
            rows.push(ProjectedFact {
                predicate: "Edge",
                keys: &[b"3", b"1"],
                polarity: crate::rules::Polarity::Refute,
            });
            expected.push(sparse.input(
                "Edge",
                &["D2", "D0"],
                crate::rules::Polarity::Refute,
            )?);
            let cut = ProjectedCut {
                facts: &rows,
                ..actual
            };
            let mut meter = super::Meter {
                remaining: super::WORK,
                bytes: super::LOGICAL_BYTES,
                cancelled: &|| false,
            };
            let mut admission = super::Admission::default();
            let checked = admission.admit(
                &mut context()?,
                &cut,
                &mut meter,
                |_, _| Some(partition),
            )?;
            let result =
                template.specialize(&[], &cut, &checked, &mut meter)?;
            compare(&sparse, &eager, &expected)?;
            let cold = sparse.solve(&expected, &|| false)?;
            assert_eq!(cold.rows, result.rows);
            assert_eq!(cold.supports, result.supports);
            // Exercise every insertion and simultaneous binary carry
            // withdrawal. The public chain has a separate cumulative cap.
            let maintained =
                template.advance(&[], &cut, &checked, previous, &mut meter)?;
            assert_eq!(maintained.model.rows, cold.rows);
            assert_eq!(maintained.model.supports, cold.supports);
            assert_eq!(maintained.reused, mask != 0);
            previous = Some(maintained);
        }
        Ok(())
    })
}

#[test]
fn projected_cut_empty_successor_still_requires_historical_authority() -> Test
{
    fixture(|first| {
        use crate::connection::Stage;
        let program = SparseProgram::compile(PATHS)?;
        let previous = first.gate.control.partition();
        let current = Partition::new([1; 32], [3; 32])?;
        let view = first.manifest.view;
        let authority =
            Dependency::new(current, [4; 32], first.gate.sink.clone())?;
        let gate = Gate {
            control: &authority,
            ..*first.gate
        };
        let aliases = BTreeSet::new();
        let empty =
            view.observe(&mut context()?, &aliases, view.requirements(), &[])?;
        let input = DomainInput {
            collection: &authority,
            keys: &empty,
            ordinals: &[],
        };
        let manifest = DomainManifest {
            view,
            dictionary: &authority,
            inverse: &[],
        };
        let second = ProjectedCut {
            gate: &gate,
            manifest: &manifest,
            input: &input,
            facts: &[],
            predecessor: Some(previous),
        };
        let chain = [first, second];
        let expected = plan(&program, &chain)?;
        let mut ctx = context()?;
        let mut stages = Vec::new();
        program.audit_projected(
            &mut ctx,
            &expected,
            &chain,
            |i, stage, obligations| {
                if i == 0 {
                    return Some(previous);
                }
                stages.push(stage);
                assert_eq!(
                    obligations,
                    &[[1; 32], [2; 32], [3; 32], [4; 32]].into()
                );
                Some(current)
            },
            &|| false,
        )?;
        assert_eq!(
            stages,
            [Stage::Read, Stage::Release, Stage::Read, Stage::Release]
        );
        assert_eq!(
            ctx.current_label()?.classification,
            Classification::Confidential
        );
        for stop in 1..=4 {
            let mut failed = context()?;
            let mut calls = 0;
            assert!(
                program
                    .audit_projected(
                        &mut failed,
                        &expected,
                        &chain,
                        |i, _, _| {
                            if i == 0 {
                                return Some(previous);
                            }
                            calls += 1;
                            (calls != stop).then_some(current)
                        },
                        &|| false
                    )
                    .is_err()
            );
            assert!(failed.current_label().is_err());
            assert_eq!(calls, stop);
        }
        for invalid in [
            ProjectedCut {
                predecessor: None,
                ..second
            },
            ProjectedCut {
                predecessor: Some(current),
                ..second
            },
            ProjectedCut {
                predecessor: Some(previous),
                ..first
            },
            ProjectedCut {
                facts: first.facts,
                ..second
            },
        ] {
            let malformed = [first, invalid];
            assert!(
                program
                    .audit_projected(
                        &mut context()?,
                        &plan(&program, &malformed)?,
                        &malformed,
                        |index, _, _| Some(if index == 0 {
                            previous
                        } else {
                            invalid.gate.control.partition()
                        }),
                        &|| false
                    )
                    .is_err()
            );
        }
        Ok(())
    })
}

#[test]
fn projected_cut_checks_constant_membership_and_cancellation() -> Test {
    fixture(|cut| {
        let text = format!("{PATHS} rule extra: Reach(?x,A) :- Edge(?x,A);");
        let program = SparseProgram::compile(&text)?;
        let partition = cut.gate.control.partition();
        let cuts = [cut];
        let mut expected = plan(&program, &cuts)?;
        let missing = [("A", b"7".as_slice())];
        for invalid in [
            [].as_slice(),
            &missing,
            &[("X", b"1")],
            &[("A", b"1"), ("B", b"1")],
            &[("A", b"1"), ("A", b"3")],
        ] {
            expected.constants = invalid;
            assert!(
                program
                    .audit_projected(
                        &mut context()?,
                        &expected,
                        &cuts,
                        |_, _, _| Some(partition),
                        &|| false
                    )
                    .is_err()
            );
        }
        expected.constants = &[("A", b"1")];
        let polls = std::cell::Cell::new(0);
        program.audit_projected(
            &mut context()?,
            &expected,
            &cuts,
            |_, _, _| Some(partition),
            &|| {
                polls.set(polls.get() + 1);
                false
            },
        )?;
        for stop in 1..=polls.get() {
            let mut failed = context()?;
            let count = std::cell::Cell::new(0);
            assert!(
                program
                    .audit_projected(
                        &mut failed,
                        &expected,
                        &cuts,
                        |_, _, _| Some(partition),
                        &|| {
                            count.set(count.get() + 1);
                            count.get() == stop
                        }
                    )
                    .is_err()
            );
            assert!(failed.current_label().is_err());
        }
        expected.program = [99; 32];
        assert!(
            program
                .audit_projected(
                    &mut context()?,
                    &expected,
                    &cuts,
                    |_, _, _| Some(partition),
                    &|| false
                )
                .is_err()
        );
        Ok(())
    })
}

#[test]
fn projected_cut_selective_at_256_members_refuses_257() -> Test {
    fixture(|first| {
        let view = first.manifest.view;
        let partition = first.gate.control.partition();
        let program = SparseProgram::compile(PATHS)?;
        let symbols = (0..257).map(|id| id.to_string()).collect::<Vec<_>>();
        let aliases = BTreeSet::new();
        let static_members =
            (0..256).map(|id| format!("D{id}")).collect::<Vec<_>>();
        let source = PATHS.replace("A|B|C", &static_members.join("|"));
        assert!(matches!(
            crate::rules::Program::compile(&source),
            Err(crate::rules::Error::Limit)
        ));
        let oracle = SparseProgram::compile(&source)?;
        let facts = [
            oracle.input("Edge", &["D1", "D2"], Support)?,
            oracle.input("Edge", &["D2", "D3"], Support)?,
        ];
        let cold = oracle.solve(&facts, &|| false)?;
        assert_eq!((cold.rows.len(), cold.supports.len()), (5, 3));
        for count in [256, 257] {
            let inverse = symbols
                .iter()
                .map(String::as_bytes)
                .take(count)
                .collect::<Vec<_>>();
            let ordinals = (0..u32::try_from(count)?).collect::<Vec<_>>();
            let keys = view.observe(
                &mut context()?,
                &aliases,
                view.requirements(),
                &inverse,
            )?;
            let input = DomainInput {
                keys: &keys,
                ordinals: &ordinals,
                ..*first.input
            };
            let manifest = DomainManifest {
                inverse: &inverse,
                ..*first.manifest
            };
            let cut = ProjectedCut {
                manifest: &manifest,
                input: &input,
                ..first
            };
            let cuts = [cut];
            let mut ctx = context()?;
            let result = program.audit_projected(
                &mut ctx,
                &plan(&program, &cuts)?,
                &cuts,
                |_, _, _| Some(partition),
                &|| false,
            );
            if count == 257 {
                assert!(result.is_err());
                assert!(ctx.current_label().is_err());
                continue;
            }
            result?;
            let mut meter = super::Meter {
                remaining: super::WORK,
                bytes: super::LOGICAL_BYTES,
                cancelled: &|| false,
            };
            let mut admission = super::Admission::default();
            let review = admission.admit(
                &mut context()?,
                &cut,
                &mut meter,
                |_, _| Some(partition),
            )?;
            let model = program.specialize(&[], &cut, &review, &mut meter)?;
            assert_eq!(cold.rows, model.rows);
            assert_eq!(cold.supports, model.supports);
        }
        Ok(())
    })
}

#[test]
fn projected_cut_reordered_inverse_keeps_constant_and_drops_stale_inputs()
-> Test {
    fixture(|first| {
        let view = first.manifest.view;
        let previous = first.gate.control.partition();
        let current = Partition::new([1; 32], [5; 32])?;
        let authority =
            Dependency::new(current, [7; 32], first.gate.sink.clone())?;
        let gate = Gate {
            control: &authority,
            ..*first.gate
        };
        let aliases = BTreeSet::new();
        let keys = view.observe(
            &mut context()?,
            &aliases,
            view.requirements(),
            &[b"3", b"1", b"4"],
        )?;
        let input = DomainInput {
            keys: &keys,
            collection: &authority,
            ordinals: &[2, 1, 0],
        };
        let manifest = DomainManifest {
            view,
            dictionary: &authority,
            inverse: &[b"4", b"1", b"3"],
        };
        let facts = [ProjectedFact {
            predicate: "Edge",
            keys: &[b"1", b"4"],
            polarity: Support,
        }];
        let second = ProjectedCut {
            gate: &gate,
            input: &input,
            manifest: &manifest,
            predecessor: Some(previous),
            facts: &facts,
        };
        let chain = [first, second];
        let text = format!("{PATHS} rule special: Reach(?x,A) :- Edge(A,?x);");
        let program = SparseProgram::compile(&text)?;
        let mut expected = plan(&program, &chain)?;
        expected.constants = &[("A", b"1")];
        let decide = |index: usize,
                      _stage: crate::connection::Stage,
                      _obligations: &BTreeSet<[u8; 32]>| {
            Some(if index == 0 { previous } else { current })
        };
        program.audit_projected(
            &mut context()?,
            &expected,
            &chain,
            decide,
            &|| false,
        )?;
        let stale = [
            first,
            ProjectedCut {
                facts: first.facts,
                ..second
            },
        ];
        let mut stale_plan = plan(&program, &stale)?;
        stale_plan.constants = expected.constants;
        assert!(
            program
                .audit_projected(
                    &mut context()?,
                    &stale_plan,
                    &stale,
                    decide,
                    &|| false
                )
                .is_err()
        );
        expected.constants = &[("A", b"2")];
        assert!(
            program
                .audit_projected(
                    &mut context()?,
                    &expected,
                    &chain,
                    decide,
                    &|| false
                )
                .is_err()
        );
        Ok(())
    })
}

#[test]
fn projected_cut_rejects_duplicate_facts_and_unsupported_templates() -> Test {
    fixture(|first| {
        let program = SparseProgram::compile(PATHS)?;
        let partition = first.gate.control.partition();
        let duplicates = [
            ProjectedFact {
                predicate: "Edge",
                keys: &[b"1", b"2"],
                polarity: Support,
            },
            ProjectedFact {
                predicate: "Edge",
                keys: &[b"1", b"2"],
                polarity: Support,
            },
        ];
        let unknown = [ProjectedFact {
            predicate: "Reach",
            keys: &[b"1", b"2"],
            polarity: Support,
        }];
        let arity = [ProjectedFact {
            predicate: "Edge",
            keys: &[b"3"],
            polarity: Support,
        }];
        for facts in [duplicates.as_slice(), &unknown, &arity] {
            let cuts = [ProjectedCut { facts, ..first }];
            let mut failed = context()?;
            assert!(
                program
                    .audit_projected(
                        &mut failed,
                        &plan(&program, &cuts)?,
                        &cuts,
                        |_, _, _| Some(partition),
                        &|| false
                    )
                    .is_err()
            );
            assert!(failed.current_label().is_err());
        }
        let other =
            SparseProgram::compile(&format!("{PATHS} domain Other = A;"))?;
        assert!(
            other
                .audit_projected(
                    &mut context()?,
                    &plan(&other, &[first])?,
                    &[first],
                    |_, _, _| Some(partition),
                    &|| false
                )
                .is_err()
        );
        let too_many = vec![first; 257].into_boxed_slice();
        assert!(
            program
                .audit_projected(
                    &mut context()?,
                    &plan(&program, &too_many)?,
                    &too_many,
                    |_, _, _| Some(partition),
                    &|| false
                )
                .is_err()
        );
        Ok(())
    })
}

fn budget() -> super::Meter<'static> {
    super::Meter {
        remaining: super::WORK,
        bytes: super::LOGICAL_BYTES,
        cancelled: &|| false,
    }
}

/// Pair the maintenance kernel with a fresh solve over the same already
/// lowered relation. Projection, authorization and input decoding are outside
/// both timers. Independent replay is inside both. No timing threshold.
#[test]
fn projected_cut_repair_pairs() -> Test {
    for (size, dense) in [(7, true), (24, false)] {
        let names = (0..size).map(|id| format!("D{id}")).collect::<Vec<_>>();
        let program =
            SparseProgram::compile(&PATHS.replace("A|B|C", &names.join("|")))?;
        let mut base = Vec::new();
        for (i, from) in names.iter().enumerate() {
            for (j, to) in names.iter().enumerate() {
                if dense || i + 1 == j {
                    base.push(program.input("Edge", &[from, to], Support)?);
                }
            }
        }
        base.sort();
        let reduced = base.get(1..).ok_or("no edges")?;
        for (edit, old, current) in [
            ("same", base.as_slice(), base.as_slice()),
            ("insert", reduced, base.as_slice()),
            ("remove", base.as_slice(), reduced),
        ] {
            for trial in 0..if cfg!(debug_assertions) { 1 } else { 11 } {
                let prior = program.solve(old, &|| false)?;
                let measure = |prior| -> Result<_, crate::rules::Error> {
                    use super::super::{checker, join};
                    let mut meter = budget();
                    let start = std::time::Instant::now();
                    let model = match prior {
                        Some(previous) => super::repair::update(
                            &program.schema,
                            previous,
                            old,
                            current,
                            &mut meter,
                        )?,
                        None => {
                            join::derive(&program.schema, current, &mut meter)?
                        },
                    };
                    checker::verify(
                        &program.schema,
                        current,
                        &model,
                        &mut meter,
                    )?;
                    Ok((
                        model,
                        start.elapsed().as_nanos(),
                        super::WORK - meter.remaining,
                        super::LOGICAL_BYTES - meter.bytes,
                    ))
                };
                let (warm, cold) = if trial % 2 == 0 {
                    (measure(Some(prior))?, measure(None)?)
                } else {
                    let cold = measure(None)?;
                    (measure(Some(prior))?, cold)
                };
                assert_eq!(cold.0.rows, warm.0.rows);
                assert_eq!(cold.0.supports, warm.0.supports);
                println!(
                    "dynamic,{size},{edit},{trial},{},{},{},{},{},{}",
                    warm.1, cold.1, warm.2, cold.2, warm.3, cold.3
                );
            }
        }
    }
    Ok(())
}

#[test]
fn projected_cut_reuses_only_bidirectionally_stable_names() -> Test {
    fixture(|first| {
        let program = SparseProgram::compile(PATHS)?;
        let view = first.manifest.view;
        let current = Partition::new([1; 32], [8; 32])?;
        let authority =
            Dependency::new(current, [9; 32], first.gate.sink.clone())?;
        let gate = Gate {
            control: &authority,
            ..*first.gate
        };
        let one = first.facts.get(..1).ok_or("missing first fact")?;
        let aliases = BTreeSet::new();
        let unchanged: &[&[u8]] = &[b"1", b"2", b"3"];
        for (inverse, rows, reuse) in [
            (unchanged, first.facts, true),
            (&[b"1", b"2", b"3", b"4"], first.facts, true),
            (&[b"1", b"2"], one, true),
            (&[b"1", b"2", b"4"], one, false),
            (&[b"2", b"1", b"3"], first.facts, false),
        ] {
            let keys = view.observe(
                &mut context()?,
                &aliases,
                view.requirements(),
                inverse,
            )?;
            let ordinals =
                (0..u32::try_from(inverse.len())?).collect::<Vec<_>>();
            let input = DomainInput {
                collection: &authority,
                keys: &keys,
                ordinals: &ordinals,
            };
            let manifest = DomainManifest {
                view,
                dictionary: &authority,
                inverse,
            };
            let second = ProjectedCut {
                gate: &gate,
                input: &input,
                manifest: &manifest,
                facts: rows,
                predecessor: Some(first.gate.control.partition()),
            };
            let chain = [first, second];
            program.audit_projected(
                &mut context()?,
                &plan(&program, &chain)?,
                &chain,
                |index, _, _| {
                    chain.get(index).map(|cut| cut.gate.control.partition())
                },
                &|| false,
            )?;
            let mut admission = super::Admission::default();
            let mut ctx = context()?;
            let mut meter = budget();
            let mut previous = None;
            for cut in chain {
                let review =
                    admission.admit(&mut ctx, &cut, &mut meter, |_, _| {
                        Some(cut.gate.control.partition())
                    })?;
                let checked = program.advance(
                    &[],
                    &cut,
                    &review,
                    previous,
                    &mut meter,
                )?;
                let cold =
                    program.specialize(&[], &cut, &review, &mut budget())?;
                assert_eq!(checked.reused, reuse && cut.predecessor.is_some());
                assert_eq!(checked.model.rows, cold.rows);
                assert_eq!(checked.model.supports, cold.supports);
                previous = Some(checked);
                admission.reviews.push(review);
            }
        }
        Ok(())
    })
}

#[test]
fn projected_cut_cycle_loses_alternative_then_canonical_then_last_anchor()
-> Test {
    use super::super::checker;
    let program = SparseProgram::compile(
        "
        domain N = A;
        input Fast(N); input Slow(N);
        output P(N); output Q(N); output R(N);
        rule fast: P(?x) :- Fast(?x);
        rule slow: R(?x) :- Slow(?x);
        rule backup: P(?x) :- R(?x);
        rule forward: Q(?x) :- P(?x);
        rule reverse: P(?x) :- Q(?x);
    ",
    )?;
    let fast = program.input("Fast", &["A"], Support)?;
    let slow = program.input("Slow", &["A"], Support)?;
    let both = [fast.clone(), slow.clone()];
    let mut old = both.as_slice();
    let mut model = program.solve(old, &|| false)?;
    let mut meter = budget();
    for (facts, depth) in [
        (std::slice::from_ref(&fast), Some(2)),
        (both.as_slice(), Some(2)),
        (std::slice::from_ref(&slow), Some(3)),
        (&[], None),
    ] {
        model = super::repair::update(
            &program.schema,
            model,
            old,
            facts,
            &mut meter,
        )?;
        checker::verify(&program.schema, facts, &model, &mut meter)?;
        let cold = program.solve(facts, &|| false)?;
        assert_eq!(model.rows, cold.rows);
        assert_eq!(model.supports, cold.supports);
        assert_eq!(
            model
                .rows
                .iter()
                .find(|(row, _)| row.predicate() == "Q")
                .map(|(_, step)| step.depth),
            depth
        );
        old = facts;
    }
    assert!(model.rows.is_empty() && model.supports.is_empty());
    Ok(())
}

#[test]
fn projected_cut_no_quota_fallback_or_late_cancellation() -> Test {
    use super::super::{Error, checker};
    let program = SparseProgram::compile(PATHS)?;
    let mut old = vec![
        program.input("Edge", &["A", "B"], Support)?,
        program.input("Edge", &["B", "C"], Support)?,
        program.input("Edge", &["A", "C"], Support)?,
    ];
    old.sort();
    let mut current = old.clone();
    current.retain(|row| row.values != ["A", "C"]);
    let run = |meter: &mut super::Meter<'_>| {
        let prior = program.solve(&old, &|| false)?;
        let repaired = super::repair::update(
            &program.schema,
            prior,
            &old,
            &current,
            meter,
        )?;
        checker::verify(&program.schema, &current, &repaired, meter)
    };
    let mut measured = budget();
    run(&mut measured)?;
    let work = super::WORK - measured.remaining;
    let bytes = super::LOGICAL_BYTES - measured.bytes;
    let exact = || super::Meter {
        remaining: work,
        bytes,
        cancelled: &|| false,
    };
    run(&mut exact())?;
    for mut insufficient in [
        super::Meter {
            remaining: work - 1,
            ..exact()
        },
        super::Meter {
            bytes: bytes - 1,
            ..exact()
        },
    ] {
        assert_eq!(run(&mut insufficient), Err(Error::Limit));
    }
    for stop in 1..=work {
        let calls = std::cell::Cell::new(0);
        let cancel = || {
            calls.set(calls.get() + 1);
            calls.get() == stop
        };
        let mut meter = super::Meter {
            cancelled: &cancel,
            ..exact()
        };
        assert_eq!(run(&mut meter), Err(Error::Limit));
        assert_eq!(calls.get(), stop);
    }
    Ok(())
}
