//! Compare the complete support relation with an exhaustive finite oracle.

use std::collections::BTreeSet;

use super::{Error, SparseProgram, Tuple};
use crate::deduction::{Engine, Reference, Scope, verify};
use crate::rules::Polarity::{Refute, Support};
use crate::rules::Program;

type Test = Result<(), Box<dyn std::error::Error>>;

const PATHS: &str = "
    domain Node = A|B|C;
    input Edge(Node, Node);
    output Reach(Node, Node);
    rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
    rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);
";

fn compare(sparse: &SparseProgram, eager: &Program, facts: &[Tuple]) -> Test {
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
