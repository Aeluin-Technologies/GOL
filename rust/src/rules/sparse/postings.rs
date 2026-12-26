//! Rebuild positional transposes from exact supports. References cannot
//! outlive their model or be carried into a sibling revision.

use std::collections::{BTreeMap, BTreeSet};

use super::{Candidate, Error, Meter, Origin, Schema, Step, Tuple};
use crate::rules::{Literal, Term};

#[derive(Default)]
pub(super) struct Postings<'a> {
    reverse: BTreeMap<&'a Tuple, BTreeSet<(&'a Origin, usize)>>,
    incoming: BTreeMap<&'a Tuple, BTreeSet<&'a Origin>>,
    targets: BTreeMap<&'a Origin, (&'a Tuple, usize)>,
}

pub(super) struct Damage<'a> {
    pub(super) dirty: BTreeSet<&'a Tuple>,
    pub(super) marked: BTreeSet<&'a Origin>,
    pub(super) reseed: BTreeSet<&'a Tuple>,
}

impl<'a> Postings<'a> {
    pub(super) fn build(
        schema: &Schema,
        model: &'a Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        let mut index = Self::default();
        for origin in &model.supports {
            meter.charge()?;
            let rule =
                schema.clauses.get(origin.rule()).ok_or(Error::Fidelity)?;
            meter.reserve(768, rule.body.len(), 512)?;
            let target = ground(&rule.head, origin, model)?;
            index.targets.insert(origin, (target, rule.body.len()));
            index.incoming.entry(target).or_default().insert(origin);
            for (position, literal) in rule.body.iter().enumerate() {
                meter.charge()?;
                let premise = ground(literal, origin, model)?;
                index
                    .reverse
                    .entry(premise)
                    .or_default()
                    .insert((origin, position));
            }
        }
        Ok(index)
    }

    /// Check coverage by source position and exact cardinality. A duplicate
    /// normalized premise still needs a distinct activation for each slot.
    pub(super) fn verify(
        &self,
        schema: &Schema,
        model: &Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        let mut remaining = 0usize;
        for entries in self.reverse.values() {
            meter.charge()?;
            remaining =
                remaining.checked_add(entries.len()).ok_or(Error::Limit)?;
        }
        let mut producers = 0usize;
        for entries in self.incoming.values() {
            meter.charge()?;
            producers =
                producers.checked_add(entries.len()).ok_or(Error::Limit)?;
        }
        if producers != model.supports.len() || self.targets.len() != producers
        {
            return Err(Error::Fidelity);
        }
        for key in &model.supports {
            meter.charge()?;
            let rule =
                schema.clauses.get(key.rule()).ok_or(Error::Fidelity)?;
            let target =
                &super::checker::reconstruct(&rule.head, key.bindings())?;
            if self.targets.get(key) != Some(&(target, rule.body.len())) ||
                !self
                    .incoming
                    .get(target)
                    .is_some_and(|set| set.contains(key))
            {
                return Err(Error::Fidelity);
            }
            for (slot, literal) in rule.body.iter().enumerate() {
                meter.charge()?;
                let premise =
                    &super::checker::reconstruct(literal, key.bindings())?;
                if !self
                    .reverse
                    .get(premise)
                    .is_some_and(|set| set.contains(&(key, slot)))
                {
                    return Err(Error::Fidelity);
                }
                remaining = remaining.checked_sub(1).ok_or(Error::Fidelity)?;
            }
        }
        if remaining != 0 {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    pub(super) fn damage(
        &self,
        removed: impl Iterator<Item = &'a Tuple>,
        meter: &mut Meter<'_>,
    ) -> Result<Damage<'a>, Error> {
        let mut dirty = BTreeSet::new();
        let mut pending = Vec::new();
        for row in removed {
            meter.charge()?;
            dirty.insert(row);
            pending.push(row);
        }
        let mut marked = BTreeSet::new();
        while let Some(row) = pending.pop() {
            meter.charge()?;
            for &(origin, _) in self.reverse.get(row).into_iter().flatten() {
                meter.charge()?;
                if marked.insert(origin) {
                    let &(head, _) =
                        self.targets.get(origin).ok_or(Error::Fidelity)?;
                    if dirty.insert(head) {
                        pending.push(head);
                    }
                }
            }
        }
        let mut reseed = BTreeSet::new();
        for &row in &dirty {
            meter.charge()?;
            for producer in self.incoming.get(row).into_iter().flatten() {
                meter.charge()?;
                if !marked.contains(producer) {
                    reseed.insert(row);
                    break;
                }
            }
        }
        Ok(Damage {
            dirty,
            marked,
            reseed,
        })
    }

    /// The last activation occurs at the maximum premise rank. Buffer
    /// proposals for an entire level before advancing to resolve equal ties.
    pub(super) fn rank(
        mut self,
        facts: &[Tuple],
        meter: &mut Meter<'_>,
    ) -> Result<BTreeMap<Tuple, Step>, Error> {
        let mut rows = BTreeMap::new();
        let mut frontier = Vec::new();
        for fact in facts {
            meter.charge()?;
            rows.insert(
                fact.clone(),
                Step {
                    depth: 0,
                    witness: None,
                },
            );
            frontier.push(fact);
        }
        let mut depth = 0usize;
        while !frontier.is_empty() {
            depth = depth.checked_add(1).ok_or(Error::Limit)?;
            let mut next = BTreeMap::<&Tuple, &Origin>::new();
            for premise in frontier.drain(..) {
                meter.charge()?;
                for &(origin, _) in
                    self.reverse.get(premise).into_iter().flatten()
                {
                    meter.charge()?;
                    let (target, count) =
                        self.targets.get_mut(origin).ok_or(Error::Fidelity)?;
                    *count = count.checked_sub(1).ok_or(Error::Fidelity)?;
                    if *count == 0 && !rows.contains_key(*target) {
                        let best = next.entry(*target).or_insert(origin);
                        *best = (*best).min(origin);
                    }
                }
            }
            for (row, witness) in next {
                meter.charge()?;
                rows.insert(
                    row.clone(),
                    Step {
                        depth,
                        witness: Some(witness.clone()),
                    },
                );
                frontier.push(row);
            }
        }
        Ok(rows)
    }
}

fn ground<'a>(
    literal: &Literal,
    key: &Origin,
    model: &'a Candidate,
) -> Result<&'a Tuple, Error> {
    let tuple = Tuple {
        predicate: literal.predicate.clone(),
        polarity: literal.polarity,
        values: literal
            .arguments
            .iter()
            .map(|term| match term {
                Term::Constant(c) => Ok(c.clone()),
                Term::Variable(v) => {
                    key.bindings.get(v).cloned().ok_or(Error::Fidelity)
                },
            })
            .collect::<Result<_, _>>()?,
    };
    model
        .rows
        .get_key_value(&tuple)
        .map(|(row, _)| row)
        .ok_or(Error::Fidelity)
}

#[test]
fn maintained_prefix_rejects_lost_coincident_posting() -> Result<(), Error> {
    use super::{LOGICAL_BYTES, Polarity, SparseProgram, WORK};
    let program = SparseProgram::compile(
        "domain N = A; input E(N,N); output R(N,N); rule pair: R(?x,?y) :- E(?x,?y), E(?y,?x);",
    )?;
    let fact = program.input("E", &["A", "A"], Polarity::Support)?;
    let model = program.solve(std::slice::from_ref(&fact), &|| false)?;
    let mut meter = Meter {
        remaining: WORK,
        bytes: LOGICAL_BYTES,
        cancelled: &|| false,
    };
    let mut graph = Postings::build(&program.schema, &model, &mut meter)?;
    graph.verify(&program.schema, &model, &mut meter)?;
    let positions = graph.reverse.get_mut(&fact).ok_or(Error::Fidelity)?;
    assert_eq!(positions.len(), 2);
    let (key, slot) = positions.pop_last().ok_or(Error::Fidelity)?;
    assert_eq!(slot, 1);
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    graph.reverse.entry(&fact).or_default().insert((key, 2));
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    Ok(())
}
