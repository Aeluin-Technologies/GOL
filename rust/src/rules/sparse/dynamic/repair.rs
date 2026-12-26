//! A checked predecessor has a strictly descending canonical witness DAG.
//! Remove only rows whose chosen proof broke. A retained alternative with
//! a missing head seeds the frontier independently of the old witness.
//! Positive range restriction and fixed constants ensure every occurrence
//! of a retired member traces back to at least one withdrawn input.

use std::collections::BTreeSet;

use super::super::index::Index;
use super::super::maintenance::seed;
use super::super::postings::{Postings, ground};
use super::super::{Candidate, Error, Meter, Origin, Schema, Tuple, join};
use crate::knowledge_kernel::retained_premise;

pub(super) fn update(
    schema: &Schema,
    mut model: Candidate,
    old: &[Tuple],
    facts: &[Tuple],
    meter: &mut Meter<'_>,
) -> Result<Candidate, Error> {
    // Even in-place retention pays for full independent replay.
    for row in model.rows.keys() {
        meter.charge()?;
        meter.row(row)?;
    }
    for key in &model.supports {
        meter.charge()?;
        meter.support(key.bindings.len())?;
    }
    let mut withdrawn = false;
    for fact in old {
        meter.charge()?;
        withdrawn |= facts.binary_search(fact).is_err();
    }
    let mut fresh = if withdrawn {
        restrict(schema, &mut model, facts, meter)?
    } else {
        Vec::new()
    };
    for fact in facts {
        meter.charge()?;
        if old.binary_search(fact).is_err() {
            meter.row(fact)?;
            fresh.push(fact.clone());
        }
    }
    // With no new proof root, retained minima cannot be improved by
    // deleting alternatives. Otherwise even remote depths can change.
    if !fresh.is_empty() {
        let mut index = Index::default();
        for row in model.rows.keys() {
            meter.charge()?;
            meter.row(row)?;
            index.insert(row.clone(), 0);
        }
        for row in &fresh {
            meter.charge()?;
            seed(&mut model, row, meter)?;
        }
        join::resume(schema, &mut model, index, fresh, meter)?;
        let graph = Postings::build(schema, &model, meter)?;
        graph.verify(schema, &model, meter)?;
        graph.rank(&mut model, facts, meter)?;
    }
    Ok(model)
}

struct Survivors<'a> {
    rows: Vec<&'a Tuple>,
    depths: Vec<usize>,
    keep: Vec<bool>,
}

impl Survivors<'_> {
    fn enabled(
        &self,
        schema: &Schema,
        origin: &Origin,
        witness_depth: Option<usize>,
        meter: &mut Meter<'_>,
    ) -> Result<bool, Error> {
        let clause =
            schema.clauses.get(origin.rule()).ok_or(Error::Fidelity)?;
        for literal in &clause.body {
            meter.charge()?;
            let at = ground(literal, origin, &self.rows)?;
            let retained = *self.keep.get(at).ok_or(Error::Fidelity)?;
            let depth = *self.depths.get(at).ok_or(Error::Fidelity)?;
            if !retained_premise(retained, depth, witness_depth) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn restrict(
    schema: &Schema,
    model: &mut Candidate,
    facts: &[Tuple],
    meter: &mut Meter<'_>,
) -> Result<Vec<Tuple>, Error> {
    meter.reserve(0, model.rows.len(), 256)?;
    meter.reserve(0, model.supports.len(), 1)?;
    let mut survivors = Survivors {
        rows: model.rows.keys().collect(),
        depths: model.rows.values().map(|step| step.depth).collect(),
        keep: vec![false; model.rows.len()],
    };
    let mut order = model.rows.iter().enumerate().collect::<Vec<_>>();
    order.sort_unstable_by_key(|(_, (_, step))| step.depth);
    for (id, (row, step)) in order {
        meter.charge()?;
        let keep = match &step.witness {
            None => facts.binary_search(row).is_ok(),
            Some(origin) => {
                survivors.enabled(schema, origin, Some(step.depth), meter)?
            },
        };
        *survivors.keep.get_mut(id).ok_or(Error::Fidelity)? = keep;
    }
    let mut fresh = BTreeSet::new();
    let mut enabled = Vec::with_capacity(model.supports.len());
    for origin in &model.supports {
        meter.charge()?;
        let keep = survivors.enabled(schema, origin, None, meter)?;
        enabled.push(keep);
        if keep {
            let rule =
                schema.clauses.get(origin.rule()).ok_or(Error::Fidelity)?;
            let head = ground(&rule.head, origin, &survivors.rows)?;
            if !*survivors.keep.get(head).ok_or(Error::Fidelity)? {
                fresh.insert(head);
            }
        }
    }
    let mut frontier = Vec::new();
    for head in fresh {
        meter.charge()?;
        let row = *survivors.rows.get(head).ok_or(Error::Fidelity)?;
        meter.row(row)?;
        frontier.push(row.clone());
    }
    // Both ordered collections retain in the same canonical order used
    // above. Check the consumed cardinalities before joining fresh rows.
    let mut keep = survivors.keep.into_iter();
    let mut origins = enabled.into_iter();
    model.rows.retain(|_, _| keep.next() == Some(true));
    model.supports.retain(|_| origins.next() == Some(true));
    if keep.next().is_some() || origins.next().is_some() {
        return Err(Error::Fidelity);
    }
    Ok(frontier)
}
