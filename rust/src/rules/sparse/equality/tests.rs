//! Reversible substitution against independent pair and eager oracles.
use std::collections::BTreeSet;

use super::super::tests::{Test, compare};
use super::forest::Forest;
use super::{
    EqualityEdit, EqualityPlan, Error, LOGICAL_BYTES, Ledger, Meter, Policy,
    SparseProgram, WORK, rewrite,
};
use crate::knowledge::Status;
use crate::rules::Polarity::{Refute, Support};
use crate::rules::Program;

fn meter() -> Meter<'static> {
    Meter {
        remaining: WORK,
        bytes: LOGICAL_BYTES,
        cancelled: &|| false,
    }
}

const SOURCE: &str = "domain N=A|B|C; input P(N); output Q(N); rule r: Q(A) :- P(B); rule both: Q(A) :- P(A), P(B);";

fn plan(program: &SparseProgram) -> Result<EqualityPlan<'static>, Error> {
    Ok(EqualityPlan {
        program: program.digest()?,
        domain: "N",
        members: &[("A", b"A"), ("B", b"B"), ("C", b"C")],
        occurrences: &[],
        positions: &[("P", 0), ("Q", 0)],
        batches: &[&[]],
    })
}

fn edge(id: u64) -> EqualityEdit<'static> {
    EqualityEdit::Edge {
        id,
        left: "B",
        right: "A",
        polarity: Support,
    }
}

#[test]
fn equality_audit_replays_identical_body_positions_and_parallel_splits() -> Test
{
    let program = SparseProgram::compile(SOURCE)?;
    let fact = program.input("P", &["A"], Support)?;
    let mut budget = meter();
    let policy =
        Policy::check(&program.schema, &plan(&program)?, &mut budget)?;
    let mut ledger = Ledger::default();
    let edits = [
        EqualityEdit::Fact {
            id: 1,
            tuple: &fact,
        },
        edge(9),
        edge(2),
        EqualityEdit::Edge {
            id: 4,
            left: "A",
            right: "B",
            polarity: Refute,
        },
        EqualityEdit::Withdraw(2),
        EqualityEdit::Withdraw(9),
        EqualityEdit::Withdraw(4),
    ];
    let merged = "domain N=A|B|C; input P(N); output Q(N); rule r: Q(A) :- P(A); rule both: Q(A) :- P(A);";
    for (index, edit) in edits.iter().enumerate() {
        ledger.apply(
            &program,
            &policy,
            std::slice::from_ref(edit),
            &mut budget,
        )?;
        let model = rewrite::derive(&program, &policy, &ledger, &mut budget)?;
        let forest = Forest::build(policy.members, &ledger, &mut budget)?;
        let connected = (1..=4).contains(&index);
        let conflict = (3..=4).contains(&index);
        assert_eq!(
            forest.status("A", "A")?,
            Status::from_bits(true, conflict)
        );
        assert_eq!(
            forest.status("B", "A")?,
            Status::from_bits(connected, (3..=5).contains(&index))
        );
        assert_eq!(forest.status("A", "C")?, Status::Unknown);
        let expected = match index {
            1 | 4 => Some(("A", 9)),
            2 | 3 => Some(("A", 2)),
            _ => None,
        };
        assert_eq!(
            forest.paths.get("B").ok_or(Error::Fidelity)?.parent,
            expected
        );
        let source = if connected { merged } else { SOURCE };
        let sparse = SparseProgram::compile(source)?;
        let facts = std::slice::from_ref(&fact);
        compare(&sparse, &Program::compile(source)?, facts)?;
        let cold = sparse.solve(facts, &|| false)?;
        assert_eq!(model.rows, cold.rows);
        assert_eq!(model.supports, cold.supports);
        assert_eq!(model.supports.len(), usize::from(connected) * 2);
    }
    assert_eq!(ledger.originals.len(), 4);
    assert_eq!(ledger.retired.len(), 3);
    let mut cost = meter();
    let batches = edits.iter().map(std::slice::from_ref).collect::<Vec<_>>();
    program.check_history(
        &EqualityPlan {
            batches: &batches,
            occurrences: &[(1, b"A"), (2, b"B"), (4, b"C"), (9, b"D")],
            ..plan(&program)?
        },
        &mut cost,
    )?;
    eprintln!(
        "Equality prefixes: work {}, logical bytes {}",
        WORK - cost.remaining,
        LOGICAL_BYTES - cost.bytes
    );
    Ok(())
}

#[test]
fn equality_audit_all_signed_three_member_graphs_match_pair_enumeration()
-> Test {
    let program = SparseProgram::compile(SOURCE)?;
    let policy =
        Policy::check(&program.schema, &plan(&program)?, &mut meter())?;
    for mask in 0..64u64 {
        let mut ledger = Ledger::default();
        let mut positive =
            BTreeSet::from([("A", "A"), ("B", "B"), ("C", "C")]);
        let mut negative = BTreeSet::new();
        for (pair, (left, right)) in
            [("A", "B"), ("A", "C"), ("B", "C")].into_iter().enumerate()
        {
            for (shift, polarity) in [(0, Support), (3, Refute)] {
                let id = 1u64 << (pair + shift);
                if mask & id != 0 {
                    ledger.apply(
                        &program,
                        &policy,
                        &[EqualityEdit::Edge {
                            id,
                            left,
                            right,
                            polarity,
                        }],
                        &mut meter(),
                    )?;
                    let set = if polarity == Support {
                        &mut positive
                    } else {
                        &mut negative
                    };
                    set.extend([(left, right), (right, left)]);
                }
            }
        }
        let forest = Forest::build(policy.members, &ledger, &mut meter())?;
        forest.verify(policy.members, &ledger, &mut meter())?;
        let nodes = ["A", "B", "C"];
        for via in nodes {
            for a in nodes {
                for b in nodes {
                    if positive.contains(&(a, via)) &&
                        positive.contains(&(via, b))
                    {
                        positive.insert((a, b));
                    }
                }
            }
        }
        for a in nodes {
            for b in nodes {
                let refute = negative.iter().any(|&(x, y)| {
                    positive.contains(&(a, x)) && positive.contains(&(b, y))
                });
                assert_eq!(
                    forest.status(a, b)?,
                    Status::from_bits(positive.contains(&(a, b)), refute)
                );
            }
        }
    }
    Ok(())
}

#[test]
fn equality_audit_refuses_forged_evidence_and_mixed_modes() -> Test {
    let program = SparseProgram::compile(SOURCE)?;
    let policy =
        Policy::check(&program.schema, &plan(&program)?, &mut meter())?;
    let mut ledger = Ledger::default();
    ledger.apply(&program, &policy, &[edge(2), edge(3)], &mut meter())?;
    let mut forest = Forest::build(policy.members, &ledger, &mut meter())?;
    forest.paths.get_mut("B").ok_or(Error::Fidelity)?.parent = Some(("A", 3));
    assert_eq!(
        forest.verify(policy.members, &ledger, &mut meter()),
        Err(Error::Fidelity)
    );
    ledger.apply(
        &program,
        &policy,
        &[EqualityEdit::Withdraw(2)],
        &mut meter(),
    )?;
    assert_eq!(
        ledger.apply(&program, &policy, &[edge(2)], &mut meter()),
        Err(Error::Duplicate)
    );
    let mixed = SparseProgram::compile(
        "domain N=A|B; input P(N); output Q(N); rule forward: Q(?x) :- P(?x);",
    )?;
    let invalid = EqualityPlan {
        positions: &[("P", 0)],
        ..plan(&mixed)?
    };
    assert_eq!(
        mixed.check_history(&invalid, &mut meter()),
        Err(Error::Type)
    );
    let unknown = EqualityEdit::Edge {
        id: 5,
        left: "A",
        right: "Z",
        polarity: Support,
    };
    assert_eq!(
        ledger.apply(&program, &policy, &[unknown], &mut meter()),
        Err(Error::Unknown)
    );
    Ok(())
}

#[test]
fn equality_audit_all_cancellation_points_refuse() -> Test {
    use std::cell::Cell;
    let program = SparseProgram::compile(SOURCE)?;
    let fact = program.input("P", &["A"], Support)?;
    let history = EqualityPlan {
        occurrences: &[(1, b"A"), (2, b"B")],
        batches: &[
            &[
                EqualityEdit::Fact {
                    id: 1,
                    tuple: &fact,
                },
                edge(2),
            ],
            &[EqualityEdit::Withdraw(2)],
        ],
        ..plan(&program)?
    };
    let mut complete = meter();
    program.check_history(&history, &mut complete)?;
    for stop in 1..=WORK - complete.remaining {
        let calls = Cell::new(0);
        let cancel = || {
            calls.set(calls.get() + 1);
            calls.get() == stop
        };
        let mut limited = Meter {
            cancelled: &cancel,
            ..meter()
        };
        assert_eq!(
            program.check_history(&history, &mut limited),
            Err(Error::Limit)
        );
    }
    let mut short = Meter {
        bytes: LOGICAL_BYTES - complete.bytes - 1,
        ..meter()
    };
    assert_eq!(
        program.check_history(&history, &mut short),
        Err(Error::Limit)
    );
    Ok(())
}

#[test]
fn equality_audit_binds_all_raw_occurrences_despite_identical_models() -> Test
{
    let program = SparseProgram::compile(SOURCE)?;
    let policy =
        Policy::check(&program.schema, &plan(&program)?, &mut meter())?;
    let mut ledger = Ledger::default();
    let edges = [edge(2), edge(8)];
    let retired = [EqualityEdit::Withdraw(8)];
    ledger.apply(&program, &policy, &edges, &mut meter())?;
    ledger.apply(&program, &policy, &retired, &mut meter())?;
    let prefix: &[&[EqualityEdit<'_>]] = &[&edges, &retired];
    ledger.verify_history(prefix, &mut meter())?;
    ledger.retired.clear();
    assert_eq!(
        ledger.verify_history(prefix, &mut meter()),
        Err(Error::Fidelity)
    );
    ledger.originals.remove(&8).ok_or(Error::Fidelity)?;
    assert_eq!(
        ledger.verify_history(prefix, &mut meter()),
        Err(Error::Fidelity)
    );
    Ok(())
}

#[test]
fn equality_audit_both_materialized_fact_vectors_consume_budget() -> Test {
    let names = (0..110).map(|id| format!("K{id}")).collect::<Vec<_>>();
    let source = format!(
        "domain N={}; input E(N,N); input Empty(N); output R(N); rule r: R(?x) :- Empty(?x);",
        names.join("|")
    );
    let program = SparseProgram::compile(&source)?;
    let policy = Policy::check(
        &program.schema,
        &EqualityPlan {
            positions: &[],
            ..plan(&program)?
        },
        &mut meter(),
    )?;
    let mut tuples = Vec::new();
    for x in &names {
        for y in &names {
            tuples.push(program.input("E", &[x, y], Support)?);
        }
    }
    let mut ledger = Ledger::default();
    for (index, tuple) in tuples.iter().take(12000).enumerate() {
        let id = u64::try_from(index)?;
        ledger
            .originals
            .insert(id, EqualityEdit::Fact { id, tuple });
    }
    assert!(matches!(
        rewrite::derive(&program, &policy, &ledger, &mut meter()),
        Err(Error::Limit)
    ));
    Ok(())
}

#[test]
fn equality_audit_refuses_independent_key_permutations() -> Test {
    let program = SparseProgram::compile(SOURCE)?;
    let edits = [edge(9), edge(1)];
    for swap_members in [true, false] {
        for swap_ids in [true, false] {
            let (a, b) = if swap_members {
                (b"B", b"A")
            } else {
                (b"A", b"B")
            };
            let (first, last) =
                if swap_ids { (b"Z", b"A") } else { (b"A", b"Z") };
            let input = EqualityPlan {
                members: &[("A", a), ("B", b), ("C", b"C")],
                occurrences: &[(1, first), (9, last)],
                batches: &[&edits],
                ..plan(&program)?
            };
            assert_eq!(
                program.check_history(&input, &mut meter()).is_ok(),
                !swap_members && !swap_ids
            );
        }
    }
    Ok(())
}
