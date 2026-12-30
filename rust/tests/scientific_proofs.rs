//! Exhaustive three-action differential oracle for the proof boundary.
#![cfg(feature = "archive")]

use std::collections::BTreeSet;

use galadril_ontology::QualifiedName;
use galadril_ontology::composition::Error;
use galadril_ontology::scientific::{Compilation, Review, RevisionWindow};
use serde_json::{Value, json};

const NODES: [&str; 3] = ["alpha", "beta", "gamma"];
type Graph = BTreeSet<(&'static str, &'static str)>;
type TestResult = Result<(), Box<dyn std::error::Error>>;

fn graph(bits: u16) -> Graph {
    NODES
        .into_iter()
        .flat_map(|u| NODES.map(|v| (u, v)))
        .enumerate()
        .filter_map(|(i, edge)| (bits & (1 << i) != 0).then_some(edge))
        .collect()
}

// Warshall's algorithm, without a reflexive seed. A diagonal entry
// witnesses a nonempty return path, including a self edge.
fn closure(edges: &Graph) -> Graph {
    let mut reach = edges.clone();
    for middle in NODES {
        for from in NODES {
            for to in NODES {
                if reach.contains(&(from, middle)) &&
                    reach.contains(&(middle, to))
                {
                    reach.insert((from, to));
                }
            }
        }
    }
    reach
}

fn recipe(edges: &Graph, pipelines: bool) -> Value {
    let actions = NODES.map(|node| {
        let mut expression = vec![json!({"value":1.0})];
        let mut after = Vec::new();
        for &(from,to) in edges {
            if to != node { continue; }
            if pipelines {
                after.push(format!("{from}.run"));
            } else {
                expression.push(json!({"ref":format!("{from}.x")}));
                expression.push(json!({"op":"add"}));
            }
        }
        json!({"id":format!("{node}.run"),"kind":"structure","after":after,
            "equations":[{"output":format!("{node}.x"),"expression":expression}]})
    });
    let plugins = NODES
        .map(|id| json!({"id":id,"version":"1.0.0","sha256":"a".repeat(64)}));
    let symbols = NODES.map(|id| {
        json!({"id":format!("{id}.x"),"role":"endogenous",
        "unit":"scalar","frequency":"annual"})
    });
    json!({"format":"gol.science.v1","plugins":plugins,"symbols":symbols,"actions":actions})
}

fn audit(
    compilation: &Compilation,
    edges: &Graph,
    reach: &Graph,
) -> TestResult {
    let plan = compilation.plan();
    assert_eq!(plan.order().len(), NODES.len());
    for parent in NODES {
        let from: QualifiedName = format!("{parent}.run").parse()?;
        let impact = compilation.dependents(parent).ok_or("missing impact")?;
        let position = |name: &QualifiedName| {
            plan.order()
                .iter()
                .position(|id| id == name)
                .ok_or("missing rank")
        };
        let start = position(&from)?;
        for child in NODES {
            let to: QualifiedName = format!("{child}.run").parse()?;
            let step = plan.actions().get(&to).ok_or("missing action")?;
            let downstream = reach.contains(&(parent, child));
            assert_eq!(
                step.predecessors.contains(&from),
                edges.contains(&(parent, child))
            );
            assert_eq!(step.ancestors.contains(&from), downstream);
            assert_eq!(impact.contains(&to), parent == child || downstream);
            assert_eq!(
                step.obligations.contains(&from),
                parent == child || downstream
            );
            if downstream {
                assert!(start < position(&to)?);
            }
        }
    }
    Ok(())
}

#[test]
fn all_three_action_graphs() -> TestResult {
    for pipelines in [false, true] {
        let mut accepted = 0;
        for bits in 0..512 {
            let edges = graph(bits);
            let reach = closure(&edges);
            let input = serde_json::to_vec(&recipe(&edges, pipelines))?;
            let result = Compilation::compile(&input);
            if NODES.into_iter().any(|id| reach.contains(&(id, id))) {
                assert_eq!(
                    result.err(),
                    Some(Error::Cycle),
                    "edges={edges:?}, pipelines={pipelines}"
                );
            } else {
                audit(&result?, &edges, &reach)?;
                accepted += 1;
            }
        }
        assert_eq!(accepted, 25);
    }
    Ok(())
}

#[test]
fn withdrawal_follows_grant_and_history_owners() -> TestResult {
    let plugins = ["host", "guest", "sensor", "grant", "history"]
        .map(|id| json!({"id":id,"version":"1.0.0","sha256":"a".repeat(64)}));
    let input = json!({
        "format":"gol.science.v1", "plugins":plugins, "history":"b".repeat(64),
        "symbols":[
            {"id":"host.x","role":"endogenous","unit":"scalar","frequency":"annual"},
            {"id":"sensor.x","role":"observed","unit":"scalar","frequency":"annual","external":true}
        ],
        "points":[{"id":"host.link","target":"host.x","mode":"coupled","allowed":["guest"]}],
        "actions":[
            {"id":"host.run","kind":"structure","solver":"host.linear",
             "equations":[{"output":"host.x","expression":[{"value":1.0}]}]},
            {"id":"guest.patch","kind":"structure","point":"host.link",
             "equations":[{"output":"host.x","expression":[{"ref":"sensor.x","shift":-1}]}]}
        ]
    });
    let plan = Compilation::compile(&serde_json::to_vec(&input)?)?;
    let both = BTreeSet::from(["host.run".parse()?, "guest.patch".parse()?]);
    assert_eq!(plan.dependents("host"), Some(&both));
    assert_eq!(plan.dependents("guest"), Some(&both));
    let solver = BTreeSet::from(["host.run".parse()?]);
    assert_eq!(plan.dependents("sensor"), Some(&solver));
    assert_eq!(plan.dependents("grant"), Some(&BTreeSet::new()));
    assert_eq!(plan.dependents("history"), Some(&BTreeSet::new()));
    Ok(())
}

fn candidate(bits: u16) -> Result<Compilation, Box<dyn std::error::Error>> {
    let source = recipe(&graph(bits), false);
    Ok(Compilation::compile(&serde_json::to_vec(&source)?)?)
}

#[test]
fn fenced_generation_and_absorbing_refusal() -> TestResult {
    let initial = candidate(0)?;
    let first = candidate(2)?;
    let second = candidate(4)?;
    let third = candidate(6)?;
    let evidence =
        [None, Some(initial.fingerprint()), Some(first.fingerprint())];
    for current in [0, 1, u64::MAX - 1, u64::MAX] {
        for base in [0, 1, u64::MAX - 1, u64::MAX] {
            for qualified in evidence {
                for approved in evidence {
                    let review = Review {
                        base,
                        qualified,
                        approved,
                    };
                    let expected = match (qualified, approved) {
                        (Some(q), Some(a))
                            if q == first.fingerprint() &&
                                a == first.fingerprint() &&
                                base == current =>
                        {
                            current.checked_add(1)
                        },
                        _ => None,
                    };
                    assert_eq!(
                        review.next_generation(current, &first),
                        expected
                    );
                }
            }
        }
    }

    for (fuel, depth, width, converged) in [
        (0, 1, 1, false),
        (2, 2, 1, false),
        (2, 1, 2, false),
        (2, 1, 1, true),
    ] {
        let mut window = RevisionWindow::new(&initial, fuel, 1, 1);
        assert!(!window.propose(&first, depth, width, converged));
        assert!(!window.propose(&second, 1, 1, false));
    }
    let mut budget = RevisionWindow::new(&initial, 2, 1, 1);
    assert!(budget.propose(&first, 1, 1, false));
    assert!(budget.propose(&second, 1, 1, false));
    assert!(!budget.propose(&third, 1, 1, false));
    let mut oscillation = RevisionWindow::new(&initial, 4, 1, 1);
    assert!(oscillation.propose(&first, 1, 1, false));
    assert!(oscillation.propose(&second, 1, 1, false));
    assert!(!oscillation.propose(&first, 1, 1, false));
    assert!(!oscillation.propose(&third, 1, 1, false));
    Ok(())
}
