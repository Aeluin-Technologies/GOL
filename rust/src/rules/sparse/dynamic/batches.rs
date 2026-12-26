//! Paired batch diagnostics for the private projected repair kernel.

use super::super::tests::Test;

#[test]
fn projected_batch_contract() -> Test {
    for kind in ["insert", "remove", "swap"] {
        let graph = Graph::new("complete", 8)?;
        let (old, next) = graph.edit(kind, 25)?;
        let deleted = old.iter().filter(|row| !next.contains(row)).count();
        let added = next.iter().filter(|row| !old.contains(row)).count();
        assert_eq!(deleted, if kind == "insert" { 0 } else { 16 });
        assert_eq!(added, if kind == "remove" { 0 } else { 16 });
        graph.pair(&old, &next, true)?;
    }
    Ok(())
}

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use super::super::tests::PATHS;
use super::super::{
    Candidate, Error, Meter, SparseProgram, Tuple, checker, join,
};
use super::{LOGICAL_BYTES, WORK, repair};
use crate::rules::Polarity::Support;

struct Graph {
    program: SparseProgram,
    edges: Vec<Tuple>,
}

impl Graph {
    fn new(shape: &str, size: usize) -> Result<Self, Error> {
        let names = (0..size).map(|id| format!("D{id}")).collect::<Vec<_>>();
        let source = PATHS.replace("A|B|C", &names.join("|"));
        let program = SparseProgram::compile(&source)?;
        let mut edges = Vec::new();
        for (i, from) in names.iter().enumerate() {
            for (j, to) in names.iter().enumerate() {
                let present = match shape {
                    "complete" => true,
                    "chain" => i + 1 == j,
                    "ring" => (i + 1) % size == j,
                    "star" => i == 0 && j != 0,
                    "blocks" => i / 5 == j / 5 || i + 1 == j,
                    _ => return Err(Error::Input),
                };
                if present {
                    edges.push(program.input("Edge", &[from, to], Support)?);
                }
            }
        }
        Ok(Self { program, edges })
    }

    fn edit(
        &self,
        kind: &str,
        percent: usize,
    ) -> Result<(Vec<Tuple>, Vec<Tuple>), Error> {
        let size = self.edges.len();
        let k = (size * percent / 100).max(1);
        let mut old = Vec::new();
        let mut next = Vec::new();
        for (i, edge) in self.edges.iter().enumerate() {
            // 7919 is prime and exceeds the largest graph in both cohorts.
            let position = i * 7919 % size;
            let (before, after) = match kind {
                "same" => (true, true),
                "insert" => (position >= k, true),
                "remove" => (true, position >= k),
                "swap" if 2 * k <= size => {
                    (position >= k, position < k || position >= 2 * k)
                },
                _ => return Err(Error::Input),
            };
            if before {
                old.push(edge.clone());
            }
            if after {
                next.push(edge.clone());
            }
        }
        old.sort();
        next.sort();
        Ok((old, next))
    }

    fn pair(
        &self,
        old: &[Tuple],
        next: &[Tuple],
        warm_first: bool,
    ) -> Result<String, Error> {
        let trial = |retain| self.measure(old, next, retain);
        let (warm, cold) = if warm_first {
            (trial(true)?, trial(false)?)
        } else {
            let cold = trial(false)?;
            (trial(true)?, cold)
        };
        assert_eq!(warm.prefix, cold.prefix);
        let prefix = &warm.prefix;
        if let (Some(a), Some(b)) = (&warm.model, &cold.model) {
            assert_eq!(a.rows, b.rows);
            assert_eq!(a.supports, b.supports);
        }
        let expected = closure(next)?;
        for model in [&warm.model, &cold.model].into_iter().flatten() {
            assert_eq!(
                model.rows.len(),
                next.len() + expected.reachable.len()
            );
            assert_eq!(model.supports.len(), expected.origins);
            for row in
                model.rows.keys().filter(|row| row.predicate() == "Reach")
            {
                assert!(expected.reachable.contains(&ends(row)?));
            }
        }
        Ok(format!(
            "{prefix},{},{},{},{}",
            expected.reachable.len(),
            expected.origins,
            warm.report,
            cold.report
        ))
    }

    fn measure(
        &self,
        old: &[Tuple],
        next: &[Tuple],
        retain: bool,
    ) -> Result<Trial, Error> {
        let mut budget = Meter {
            remaining: WORK,
            bytes: LOGICAL_BYTES,
            cancelled: &|| false,
        };
        let prior = join::derive(&self.program.schema, old, &mut budget)
            .and_then(|model| {
                checker::verify(
                    &self.program.schema,
                    old,
                    &model,
                    &mut budget,
                )?;
                Ok(model)
            });
        let prior = match prior {
            Ok(model) => model,
            Err(Error::Limit) => {
                return Ok(Trial {
                    prefix: format!(
                        "0,0,{},{}",
                        budget.remaining, budget.bytes
                    ),
                    report: "predecessor_limit,0,0,0,0,0,0".into(),
                    model: None,
                });
            },
            Err(error) => return Err(error),
        };
        let prefix = format!(
            "{},{},{},{}",
            prior.rows.len(),
            prior.supports.len(),
            budget.remaining,
            budget.bytes
        );
        let mut meter = Meter {
            remaining: budget.remaining,
            bytes: budget.bytes,
            cancelled: &|| false,
        };
        let start = Instant::now();
        let candidate = if retain {
            repair::update(&self.program.schema, prior, old, next, &mut meter)
        } else {
            drop(prior);
            join::derive(&self.program.schema, next, &mut meter)
        };
        let generation = start.elapsed().as_nanos();
        let work = budget.remaining - meter.remaining;
        let bytes = budget.bytes - meter.bytes;
        let stage = if candidate.is_ok() {
            "replay_limit"
        } else {
            "generation_limit"
        };
        let checked = candidate.and_then(|model| {
            checker::verify(&self.program.schema, next, &model, &mut meter)?;
            Ok(model)
        });
        let elapsed = start.elapsed().as_nanos();
        let (status, model) = match checked {
            Ok(model) => ("ok", Some(model)),
            Err(Error::Limit) => (stage, None),
            Err(error) => return Err(error),
        };
        let report = format!(
            "{status},{generation},{elapsed},{work},{},{bytes},{}",
            budget.remaining - meter.remaining,
            budget.bytes - meter.bytes
        );
        Ok(Trial {
            prefix,
            model,
            report,
        })
    }
}

struct Trial {
    prefix: String,
    model: Option<Candidate>,
    report: String,
}

struct Closure<'a> {
    reachable: BTreeSet<(&'a str, &'a str)>,
    origins: usize,
}

fn ends(row: &Tuple) -> Result<(&str, &str), Error> {
    let [from, to] = row.values.as_slice() else {
        return Err(Error::Type);
    };
    Ok((from, to))
}

/// Independent reachability by traversal from each source. Count one seed
/// per edge and one recursive substitution per reachable pair and outgoing
/// edge.
fn closure(edges: &[Tuple]) -> Result<Closure<'_>, Error> {
    let mut adjacency = BTreeMap::<_, Vec<_>>::new();
    for row in edges {
        let (from, to) = ends(row)?;
        adjacency.entry(from).or_default().push(to);
    }
    let mut reachable = BTreeSet::new();
    let mut origins = edges.len();
    for (&from, immediate) in &adjacency {
        let mut pending = immediate.clone();
        while let Some(to) = pending.pop() {
            if reachable.insert((from, to)) &&
                let Some(more) = adjacency.get(to)
            {
                origins += more.len();
                pending.extend(more);
            }
        }
    }
    Ok(Closure { reachable, origins })
}

/// Full comparison of sorted inputs before any choice. Charge one poll
/// per distinct signed tuple across the two cuts. No auxiliary allocation.
fn count_edits(
    old: &[Tuple],
    next: &[Tuple],
    meter: &mut Meter<'_>,
) -> Result<(usize, usize), Error> {
    use std::cmp::Ordering;
    let mut before = old.iter().peekable();
    let mut after = next.iter().peekable();
    let (mut removed, mut added) = (0, 0);
    while before.peek().is_some() || after.peek().is_some() {
        meter.charge()?;
        let order = match (before.peek(), after.peek()) {
            (Some(a), Some(b)) => a.cmp(b),
            (Some(_), None) => Ordering::Less,
            _ => Ordering::Greater,
        };
        match order {
            Ordering::Less => {
                before.next();
                removed += 1;
            },
            Ordering::Greater => {
                after.next();
                added += 1;
            },
            Ordering::Equal => {
                before.next();
                after.next();
            },
        }
    }
    Ok((removed, added))
}

#[test]
fn projected_batch_matrix() -> Test {
    let cohort =
        std::env::var("GOL_REPAIR_MATRIX").unwrap_or_else(|_| "smoke".into());
    let shapes: &[(&str, &[usize])] = match cohort.as_str() {
        "smoke" => &[("chain", &[8]), ("blocks", &[10])],
        "dev" => &[
            ("complete", &[8, 15, 22, 25]),
            ("chain", &[20, 45]),
            ("ring", &[16, 35]),
            ("star", &[22, 54]),
        ],
        "validation" => &[
            ("complete", &[11, 17, 21, 24]),
            ("chain", &[28, 55]),
            ("ring", &[26, 41]),
            ("star", &[27, 60]),
            ("blocks", &[19, 30]),
        ],
        _ => return Err("unknown repair cohort".into()),
    };
    for &(shape, sizes) in shapes {
        for &size in sizes {
            let graph = Graph::new(shape, size)?;
            for (kind, levels) in [
                ("same", &[0usize][..]),
                ("insert", &[0, 10, 25, 50, 100]),
                ("remove", &[0, 10, 25, 50, 100]),
                ("swap", &[0, 10, 25, 50]),
            ] {
                for &level in levels {
                    let (old, next) = graph.edit(kind, level)?;
                    let deleted = old
                        .iter()
                        .filter(|row| next.binary_search(row).is_err())
                        .count();
                    let added = next
                        .iter()
                        .filter(|row| old.binary_search(row).is_err())
                        .count();
                    for trial in 0..2 {
                        let mut selector = Meter {
                            remaining: WORK,
                            bytes: LOGICAL_BYTES,
                            cancelled: &|| false,
                        };
                        let start = Instant::now();
                        let edits = count_edits(&old, &next, &mut selector)?;
                        let ns = start.elapsed().as_nanos();
                        let polls = WORK - selector.remaining;
                        assert_eq!(edits, (deleted, added));
                        assert_eq!(polls, old.len() + added);
                        let pair = graph.pair(&old, &next, trial == 0)?;
                        println!(
                            "batch,{cohort},{shape},{size},{kind},{level},{trial},{},{},{},{deleted},{added},{ns},{polls},{pair}",
                            graph.edges.len(),
                            old.len(),
                            next.len()
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
