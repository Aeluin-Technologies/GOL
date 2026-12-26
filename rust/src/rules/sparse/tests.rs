//! Compare the complete support relation with an exhaustive finite oracle.

use std::collections::BTreeSet;

use super::{Error, SparseProgram, Tuple};
use crate::deduction::{Engine, Reference, Scope, verify};
use crate::rules::Polarity::{Refute, Support};
use crate::rules::Program;

pub(super) type Test = Result<(), Box<dyn std::error::Error>>;

pub(super) const PATHS: &str = "
    domain Node = A|B|C;
    input Edge(Node, Node);
    output Reach(Node, Node);
    rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
    rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);
";

pub(super) fn compare(
    sparse: &SparseProgram,
    eager: &Program,
    facts: &[Tuple],
) -> Test {
    let scope = Scope::new([1; 32], eager.digest()?, 1)?;
    let inputs = facts
        .iter()
        .map(|t| {
            let terms =
                t.values().iter().map(String::as_str).collect::<Vec<_>>();
            eager.atom(t.predicate(), &terms, t.polarity())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let snapshot = eager.snapshot(scope, &inputs)?;
    let model = verify(&snapshot, &Reference.derive(&snapshot)?)?;
    let expected = eager
        .tuples()
        .filter_map(|(id, t)| model.contains(id).then_some(t))
        .collect::<BTreeSet<_>>();
    let origins = model
        .supports()
        .iter()
        .map(|&id| eager.origin(id).ok_or(Error::Fidelity))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let checked = sparse.solve(facts, &|| false)?;
    assert_eq!(expected, checked.rows.keys().collect());
    assert_eq!(origins, checked.supports.iter().collect());
    Ok(())
}

#[test]
fn every_graph_and_single_edge_change_preserves_all_origins() -> Test {
    let sparse = SparseProgram::compile(PATHS)?;
    let eager = Program::compile(PATHS)?;
    let nodes = ["A", "B", "C"];
    let mut edges = Vec::new();
    for x in nodes {
        for y in nodes {
            edges.push(sparse.input("Edge", &[x, y], Support)?);
        }
    }
    for mask in 0..512_u16 {
        let select = |bits: u16| {
            edges
                .iter()
                .enumerate()
                .filter(|(i, _)| bits & (1 << i) != 0)
                .map(|(_, e)| e.clone())
                .collect::<Vec<_>>()
        };
        let facts = select(mask);
        compare(&sparse, &eager, &facts)?;
        for i in 0..edges.len() {
            let mut changed = select(mask ^ (1 << i));
            changed.reverse();
            compare(&sparse, &eager, &changed)?;
        }
    }
    Ok(())
}

#[test]
fn signed_repeated_constants_and_coincident_premises() -> Test {
    let source = format!(
        "{PATHS}
        rule same: !Reach(?x,?x) :- !Edge(?x,?x), Edge(?x,A);
        rule pair: Reach(?x,?y) :- Edge(?x,?y), Edge(?y,?x);
        rule alt: Reach(?a,?b) :- Edge(?a,?b);
        rule loop: Reach(?x,?y) :- Reach(?x,?y);
    "
    );
    let sparse = SparseProgram::compile(&source)?;
    let eager = Program::compile(&source)?;
    let mut facts = Vec::new();
    for (x, y, sign) in [
        ("A", "A", Support),
        ("A", "A", Refute),
        ("A", "B", Support),
        ("B", "A", Support),
        ("B", "A", Refute),
    ] {
        facts.push(sparse.input("Edge", &[x, y], sign)?);
        compare(&sparse, &eager, &facts)?;
    }
    Ok(())
}

#[test]
fn sparse_chain_and_cycle_cross_the_grounding_limit() -> Test {
    let nodes = "A|B|C|D|E|F|G|H|I|J|K|L|M|N|O|P";
    let source = PATHS.replace("A|B|C", nodes);
    assert!(matches!(Program::compile(&source), Err(Error::Limit)));
    let sparse = SparseProgram::compile(&source)?;
    let mut facts = Vec::new();
    for (x, y) in nodes.split('|').zip(nodes.split('|').skip(1)) {
        facts.push(sparse.input("Edge", &[x, y], Support)?);
        if facts.len() == 14 {
            let smaller = source.replace("|P", "");
            compare(
                &SparseProgram::compile(&smaller)?,
                &Program::compile(&smaller)?,
                &facts,
            )?;
        }
    }
    let chain = sparse.solve(&facts, &|| false)?;
    assert_eq!((chain.rows.len(), chain.supports.len()), (15 + 120, 120));
    facts.push(sparse.input("Edge", &["P", "A"], Support)?);
    let cycle = sparse.solve(&facts, &|| false)?;
    assert_eq!((cycle.rows.len(), cycle.supports.len()), (16 + 256, 272));
    Ok(())
}

#[test]
fn rejects_missing_support_wrong_depth_tie_and_unfounded_cycle() -> Test {
    use super::{Candidate, Meter, Origin, Step, WORK, checker};
    let text = format!(
        "{PATHS}
        rule other: Reach(?x,?y) :- Edge(?x,?y);
        rule loop: Reach(?x,?y) :- Reach(?x,?y);
    "
    );
    let program = SparseProgram::compile(&text)?;
    let facts = [program.input("Edge", &["A", "B"], Support)?];
    let reject = |proposal: &Candidate| {
        let mut meter = Meter {
            remaining: WORK,
            bytes: super::LOGICAL_BYTES,
            cancelled: &|| false,
        };
        assert_eq!(
            checker::verify(&program.schema, &facts, proposal, &mut meter),
            Err(Error::Fidelity)
        );
    };
    let mut proposal = program.solve(&facts, &|| false)?;
    let key = Tuple {
        predicate: "Reach".into(),
        values: vec!["A".into(), "B".into()],
        polarity: Support,
    };
    let first = proposal.rows.remove(&key).ok_or(Error::Fidelity)?;
    reject(&proposal);
    assert_eq!(first.depth, 1);
    assert_eq!(first.witness.as_ref().map(Origin::rule), Some("other"));
    proposal.rows.insert(
        key.clone(),
        Step {
            depth: 0,
            witness: None,
        },
    );
    reject(&proposal);
    let alternative = proposal
        .supports
        .iter()
        .find(|o| o.rule() == "seed")
        .ok_or(Error::Fidelity)?
        .clone();
    proposal.rows.insert(
        key.clone(),
        Step {
            depth: 1,
            witness: Some(alternative.clone()),
        },
    );
    reject(&proposal);
    proposal.rows.insert(key, first);
    proposal.supports.remove(&alternative);
    reject(&proposal);
    proposal.supports.insert(alternative);
    let fake = Origin {
        rule: "loop".into(),
        bindings: [("x".into(), "C".into()), ("y".into(), "C".into())].into(),
    };
    proposal.supports.insert(fake.clone());
    reject(&proposal);
    proposal.rows.insert(
        Tuple {
            predicate: "Reach".into(),
            values: vec!["C".into(), "C".into()],
            polarity: Support,
        },
        Step {
            depth: 2,
            witness: Some(fake),
        },
    );
    reject(&proposal);
    Ok(())
}

#[test]
fn cancellation_and_exhaustion_abort_without_partial_output() -> Test {
    use std::cell::Cell;
    let program = SparseProgram::compile(PATHS)?;
    let edge = program.input("Edge", &["A", "B"], Support)?;
    let facts = [edge.clone(), program.input("Edge", &["B", "C"], Support)?];
    let calls = Cell::new(0);
    program.audit(&facts, &|| {
        calls.set(calls.get() + 1);
        false
    })?;
    for stop in 1..=calls.get() {
        let remaining = Cell::new(stop);
        assert_eq!(
            program.audit(&facts, &|| {
                remaining.set(remaining.get() - 1);
                remaining.get() == 0
            }),
            Err(Error::Limit)
        );
    }
    assert_eq!(
        program.audit(&[edge.clone(), edge], &|| false),
        Err(Error::Duplicate)
    );
    assert_eq!(
        program.input("Reach", &["A", "A"], Support),
        Err(Error::Input)
    );
    assert_eq!(program.input("Edge", &["A"], Support), Err(Error::Type));
    let other = SparseProgram::compile(&PATHS.replace("C;", "D;"))?;
    assert_eq!(other.audit(&facts, &|| false), Err(Error::Unknown));
    let mut budget = super::Meter {
        remaining: 2,
        bytes: super::LOGICAL_BYTES,
        cancelled: &|| false,
    };
    assert!(matches!(
        super::join::derive(&program.schema, &facts, &mut budget),
        Err(Error::Limit)
    ));
    Ok(())
}

#[test]
fn replay_indexes_nonleading_bound_columns() -> Test {
    let xs = (0..256).map(|i| format!("N{i}")).collect::<Vec<_>>();
    let ys = (0..8).map(|i| format!("M{i}")).collect::<Vec<_>>();
    let source = format!(
        "domain X = {}; domain Y = {};
        input A(X,Y); input B(Y,X); output R(X,Y);
        rule pair: R(?x,?y) :- A(?x,?y), B(?z,?x);",
        xs.join("|"),
        ys.join("|")
    );
    let program = SparseProgram::compile(&source)?;
    let mut facts = Vec::new();
    for x in &xs {
        for y in &ys {
            facts.push(program.input("A", &[x, y], Support)?);
            facts.push(program.input("B", &[y, x], Support)?);
        }
    }
    let model = program.solve(&facts, &|| false)?;
    assert_eq!((model.rows.len(), model.supports.len()), (6144, 16384));
    Ok(())
}

#[test]
fn memory_reservations_cover_indexes_and_wide_substitutions() -> Test {
    use super::{Meter, WORK, join};
    let program = SparseProgram::compile(PATHS)?;
    let fact = program.input("Edge", &["A", "A"], Support)?;
    let mut meter = Meter {
        remaining: WORK,
        bytes: 1,
        cancelled: &|| false,
    };
    assert!(matches!(
        join::derive(&program.schema, std::slice::from_ref(&fact), &mut meter),
        Err(Error::Limit)
    ));
    meter.bytes = 2048 + 2 * 640;
    assert!(matches!(
        join::derive(&program.schema, &[fact], &mut meter),
        Err(Error::Limit)
    ));
    meter.bytes = super::LOGICAL_BYTES;
    for _ in 0..super::SUPPORTS {
        if meter.support(16) == Err(Error::Limit) {
            return Ok(());
        }
    }
    Err(Error::Fidelity.into())
}

#[test]
fn maintained_prefix_repairs_rank_against_surviving_deep_rows() -> Test {
    let program = SparseProgram::compile(&PATHS.replace("A|B|C", "A|B|C|D"))?;
    let edge = |x, y| program.input("Edge", &[x, y], Support);
    let initial = program.empty_revision();
    let mut meter = super::Meter {
        remaining: super::WORK,
        bytes: super::LOGICAL_BYTES,
        cancelled: &|| false,
    };
    let path = initial.apply(
        &[(1, Some(edge("A", "B")?)), (2, Some(edge("B", "C")?))],
        &mut meter,
    )?;
    let longer = path.apply(&[(3, Some(edge("C", "D")?))], &mut meter)?;
    let shorter = longer.apply(&[(4, Some(edge("A", "C")?))], &mut meter)?;
    let repaired = shorter.apply(&[(4, None)], &mut meter)?;
    let reach = |y: &str| Tuple {
        predicate: "Reach".into(),
        values: vec!["A".into(), y.into()],
        polarity: Support,
    };
    for (state, c, d) in [(&longer, 2, 3), (&shorter, 1, 2), (&repaired, 2, 3)]
    {
        assert_eq!(
            state.view.model.rows.get(&reach("C")).map(|s| s.depth),
            Some(c)
        );
        assert_eq!(
            state.view.model.rows.get(&reach("D")).map(|s| s.depth),
            Some(d)
        );
        let cold = program.solve(&state.facts, &|| false)?;
        assert_eq!(state.view.model.rows, cold.rows);
        assert_eq!(state.view.model.supports, cold.supports);
    }
    Ok(())
}

fn revision_meter() -> super::Meter<'static> {
    super::Meter {
        remaining: super::WORK,
        bytes: super::LOGICAL_BYTES,
        cancelled: &|| false,
    }
}

#[test]
fn maintained_prefix_preserves_occurrences_and_reseeds_alternatives() -> Test {
    let source = "
    domain Node = A|B;
    input X(Node); input Y(Node);
    output P(Node); output Q(Node);
    rule first: P(?x) :- X(?x);
    rule second: P(?x) :- Y(?x);
    rule cycle: P(?x) :- Q(?x);
    rule next: Q(?x) :- P(?x);";
    let program = SparseProgram::compile(source)?;
    let x = program.input("X", &["A"], Support)?;
    let y = program.input("Y", &["A"], Support)?;
    let mut meter = revision_meter();
    let both = program.empty_revision().apply(
        &[(1, Some(x)), (2, Some(y.clone())), (3, Some(y.clone()))],
        &mut meter,
    )?;
    let only_y = both.apply(&[(1, None)], &mut meter)?;
    let single = only_y.apply(&[(2, None)], &mut meter)?;
    let replaced =
        single.apply(&[(3, None), (4, Some(y.clone()))], &mut meter)?;
    let empty = replaced.apply(&[(4, None)], &mut meter)?;
    let root = Tuple {
        predicate: "P".into(),
        values: vec!["A".into()],
        polarity: Support,
    };
    for (revision, witness) in [
        (&both, "first"),
        (&only_y, "second"),
        (&single, "second"),
        (&replaced, "second"),
    ] {
        assert_eq!(
            revision
                .view
                .model
                .rows
                .get(&root)
                .and_then(|s| s.witness.as_ref())
                .map(super::Origin::rule),
            Some(witness)
        );
        let cold = program.solve(&revision.facts, &|| false)?;
        assert_eq!(revision.view.model.rows, cold.rows);
        assert_eq!(revision.view.model.supports, cold.supports);
    }
    assert!(only_y.generator_work > 0);
    assert_eq!(single.generator_work, 0);
    assert_eq!(replaced.generator_work, 0);
    // Occurrence replacement must still replay, but it does not change
    // the founded support graph, proof depths or witness tie order.
    assert!(replaced.replay_work > 0);
    assert_eq!(replaced.rank_work, 0);
    assert!(empty.view.model.rows.is_empty());
    assert!(empty.view.model.supports.is_empty());
    assert!(matches!(
        empty.apply(&[(3, Some(y))], &mut meter),
        Err(Error::Duplicate)
    ));
    assert!(matches!(
        single.apply(&[(4, None)], &mut meter),
        Err(Error::Input)
    ));
    Ok(())
}

#[test]
fn maintained_prefix_every_three_node_graph_in_gray_order() -> Test {
    let text = format!(
        "{PATHS}
        rule same: !Reach(?x,?x) :- !Edge(?x,?x), Edge(?x,A);
        rule pair: Reach(?x,?y) :- Edge(?x,?y), Edge(?y,?x);
        rule alt: Reach(?a,?b) :- Edge(?a,?b);
        rule loop: Reach(?x,?y) :- Reach(?x,?y);"
    );
    let program = SparseProgram::compile(&text)?;
    let eager = Program::compile(&text)?;
    let mut edges = Vec::new();
    for x in ["A", "B", "C"] {
        for y in ["A", "B", "C"] {
            edges.push(program.input("Edge", &[x, y], Support)?);
        }
    }
    let negative = program.input("Edge", &["A", "A"], Refute)?;
    let mut state = program
        .empty_revision()
        .apply(&[(0, Some(negative.clone()))], &mut revision_meter())?;
    // Give each private transition a fresh meter to exercise the entire
    // graph space. The public audit below uses a single cumulative meter.
    let mut history = vec![vec![(0, Some(negative.clone()))]];
    let mut enabled = std::collections::BTreeMap::new();
    for turn in 1..=512u64 {
        let gray = if turn == 512 { 0 } else { turn ^ (turn >> 1) };
        let mut batch = Vec::new();
        let mut expected = vec![negative.clone()];
        for (i, row) in edges.iter().enumerate() {
            if gray & (1 << i) != 0 {
                expected.push(row.clone());
                if let std::collections::btree_map::Entry::Vacant(slot) =
                    enabled.entry(i)
                {
                    slot.insert(turn);
                    batch.push((turn, Some(row.clone())));
                }
            } else if let Some(id) = enabled.remove(&i) {
                batch.push((id, None));
            }
        }
        state = state.apply(&batch, &mut revision_meter())?;
        history.push(batch);
        expected.sort();
        assert_eq!(state.facts, expected);
        compare(&program, &eager, &expected)?;
        let cold = program.solve(&expected, &|| false)?;
        assert_eq!(state.view.model.rows, cold.rows);
        assert_eq!(state.view.model.supports, cold.supports);
    }
    let final_state = state.apply(&[(0, None)], &mut revision_meter())?;
    assert!(final_state.view.model.rows.is_empty());
    let public = history.iter().map(Vec::as_slice).collect::<Vec<_>>();
    assert_eq!(program.audit_history(&public, &|| false), Err(Error::Limit));
    Ok(())
}

#[test]
fn maintained_prefix_atomic_cancellation_and_sibling_isolation() -> Test {
    use std::cell::Cell;
    let program = SparseProgram::compile(PATHS)?;
    let a = program.input("Edge", &["A", "B"], Support)?;
    let b = program.input("Edge", &["B", "C"], Support)?;
    let mut meter = revision_meter();
    let root = program.empty_revision();
    let left = root.apply(&[(1, Some(a.clone()))], &mut meter)?;
    let right = root.apply(&[(2, Some(b.clone()))], &mut meter)?;
    let batch = [(1, None), (3, Some(b))];
    assert!(matches!(right.apply(&batch, &mut meter), Err(Error::Input)));
    let mut complete = revision_meter();
    let expected = left.apply(&batch, &mut complete)?;
    for stop in 1..=super::WORK - complete.remaining {
        let calls = Cell::new(0);
        let cancelled = || {
            calls.set(calls.get() + 1);
            calls.get() == stop
        };
        let mut interrupted = super::Meter {
            cancelled: &cancelled,
            ..revision_meter()
        };
        assert!(matches!(
            left.apply(&batch, &mut interrupted),
            Err(Error::Limit)
        ));
    }
    let retry = left.apply(&batch, &mut meter)?;
    assert_eq!(retry.view.model.rows, expected.view.model.rows);
    assert_eq!(retry.view.model.supports, right.view.model.supports);
    let insert = [(1, Some(a.clone()))];
    program.audit_history(&[&insert, &batch], &|| false)?;
    assert_eq!(
        program.audit_history(&[&insert, &batch, &insert], &|| false),
        Err(Error::Duplicate)
    );
    assert_eq!(
        program.audit_history(&[&[(1, Some(a)), (1, None)]], &|| false),
        Err(Error::Duplicate)
    );
    assert_eq!(
        program.audit_history(&[&batch], &|| false),
        Err(Error::Input)
    );
    assert_eq!(
        program.audit_history(&[&insert], &|| true),
        Err(Error::Limit)
    );
    let huge = vec![(0, None); super::ROWS];
    assert_eq!(
        program.audit_history(&[&huge, &insert], &|| false),
        Err(Error::Limit)
    );
    let mut limited = super::Meter {
        bytes: super::LOGICAL_BYTES - complete.bytes - 1,
        ..revision_meter()
    };
    assert!(matches!(
        left.apply(&batch, &mut limited),
        Err(Error::Limit)
    ));
    Ok(())
}

#[test]
fn maintained_prefix_dispatch_avoids_disconnected_joins() -> Test {
    let source = format!(
        "{PATHS}
        input Other(Node); output Seen(Node);
        rule isolated: Seen(?x) :- Other(?x);"
    );
    let program = SparseProgram::compile(&source)?;
    let mut meter = revision_meter();
    let mut batch = Vec::new();
    for x in ["A", "B", "C"] {
        for y in ["A", "B", "C"] {
            let id = u64::try_from(batch.len())?;
            batch.push((id, Some(program.input("Edge", &[x, y], Support)?)));
        }
    }
    let initial = program.empty_revision().apply(&batch, &mut meter)?;
    let edit = [(9, Some(program.input("Other", &["C"], Support)?))];
    let before_work = meter.remaining;
    let before_bytes = meter.bytes;
    let updated = initial.apply(&edit, &mut meter)?;
    let mut cold_meter = revision_meter();
    let cold =
        super::join::derive(&program.schema, &updated.facts, &mut cold_meter)?;
    let cold_work = super::WORK - cold_meter.remaining;
    assert_eq!(cold.rows, updated.view.model.rows);
    assert_eq!(cold.supports, updated.view.model.supports);
    assert!(updated.generator_work > 0 && updated.generator_work < cold_work);
    let total = before_work - meter.remaining;
    let bytes = before_bytes - meter.bytes;
    // The old implementation rebuilt its predecessor's full transpose
    // on every edit (827 units). Require at least 20% fewer visits here.
    assert!(total <= 661, "retained insertion used {total} units");
    assert!(updated.rank_work > 0 && updated.replay_work > 0);
    assert!(
        total >
            updated.generator_work + updated.rank_work + updated.replay_work
    );
    eprintln!(
        "Retained insertion: total {total}, rank and postings {}, replay {}, logical bytes {bytes}",
        updated.rank_work, updated.replay_work
    );
    let isolated = program.empty_revision().apply(&edit, &mut meter)?;
    assert_eq!(updated.generator_work, isolated.generator_work);
    eprintln!(
        "Generator work units, disconnected insertion: warm {}, cold {cold_work}",
        updated.generator_work
    );
    Ok(())
}

#[test]
fn maintained_prefix_public_audit_limits_cumulative_copies() -> Test {
    let program = SparseProgram::compile(PATHS)?;
    let edge = program.input("Edge", &["A", "B"], Support)?;
    let batch = (0..8192)
        .map(|id| (id, Some(edge.clone())))
        .collect::<Vec<_>>();
    // Four histories fit. The fifth copy alone takes cumulative occurrence
    // charges past 128 MiB despite the one distinct base tuple.
    let prefix: &[&[(u64, Option<Tuple>)]] = &[&batch, &[], &[], &[]];
    program.audit_history(prefix, &|| false)?;
    let mut exhausted = prefix.to_vec();
    exhausted.push(&[]);
    assert_eq!(
        program.audit_history(&exhausted, &|| false),
        Err(Error::Limit)
    );
    Ok(())
}

#[test]
fn equality_audit_checks_raw_history_before_rewrite_and_after_replay() -> Test
{
    use crate::Classification;
    use crate::authorization::{Clearance, Computation, Flow};
    use crate::connection::{Connection, Stage};
    use crate::knowledge::{Dependency, Gate, Partition};
    use crate::rules::{EqualityEdit, EqualityPlan};
    let program = SparseProgram::compile(
        "domain N=A|B|C; input P(N); output Q(N); rule r: Q(A) :- P(B);",
    )?;
    let fact = program.input("P", &["A"], Support)?;
    let edge = |id| EqualityEdit::Edge {
        id,
        left: "A",
        right: "B",
        polarity: Support,
    };
    let plan = EqualityPlan {
        program: program.digest()?,
        domain: "N",
        members: &[("A", b"A"), ("B", b"B"), ("C", b"C")],
        occurrences: &[(1, b"A"), (2, b"B"), (3, b"C"), (4, b"D")],
        positions: &[("P", 0), ("Q", 0)],
        batches: &[
            &[EqualityEdit::Fact {
                id: 1,
                tuple: &fact,
            }],
            &[edge(2), edge(3)],
            &[EqualityEdit::Withdraw(2)],
            &[EqualityEdit::Edge {
                id: 4,
                left: "A",
                right: "B",
                polarity: Refute,
            }],
            &[EqualityEdit::Withdraw(3)],
        ],
    };
    let partition = Partition::new([1; 32], [2; 32])?;
    let flow = Flow::new(Classification::Confidential);
    let control = Dependency::new(partition, [3; 32], flow.clone())?;
    let source = Dependency::new(partition, [4; 32], flow.clone())?;
    let gate = Gate {
        control: &control,
        sink: &flow,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    for denied in [Some(Stage::Read), Some(Stage::Release), None] {
        let mut context = Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )?;
        let mut calls = Vec::new();
        let visited = std::cell::Cell::new(false);
        let result = program.audit_equality(
            &mut context,
            &gate,
            &source,
            &plan,
            |stage, obligations| {
                assert_eq!(obligations, &[[3; 32], [4; 32]].into());
                calls.push(stage);
                (Some(stage) != denied).then_some(partition)
            },
            &|| {
                visited.set(true);
                false
            },
        );
        assert_eq!(visited.get(), denied != Some(Stage::Read));
        if denied.is_some() {
            assert!(result.is_err());
            assert!(context.current_label().is_err());
        } else {
            assert_eq!(calls, [Stage::Read, Stage::Release]);
            assert_eq!(result?.label(), &flow);
        }
    }
    Ok(())
}
