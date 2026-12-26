//! Independent final-relation replay. Rebuilding the minimum depth of every
//! atom gives a strictly decreasing witness path to a trusted input. Checking
//! all enabled substitutions also proves saturation and exact alternatives.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Candidate, Error, Meter, Origin, ROWS, SUPPORTS, Schema, Step, Tuple,
};
use crate::rules::{Literal, Polarity, Term, Variables};

type Fact<'a> = (&'a Tuple, usize);
type Relations<'a> = BTreeMap<(&'a str, Polarity, usize), Vec<Fact<'a>>>;

pub(super) fn verify(
    schema: &Schema,
    facts: &[Tuple],
    candidate: &Candidate,
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    verify_inner(schema, facts, candidate, meter, false)
}

pub(super) fn verify_detached(
    schema: &Schema,
    facts: &[Tuple],
    candidate: &Candidate,
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    verify_inner(schema, facts, candidate, meter, true)
}

fn verify_inner(
    schema: &Schema,
    facts: &[Tuple],
    candidate: &Candidate,
    meter: &mut Meter<'_>,
    detached: bool,
) -> Result<(), Error> {
    if candidate.rows.len() > ROWS || candidate.supports.len() > SUPPORTS {
        return Err(Error::Limit);
    }
    let mut relations = Relations::new();
    let mut minimum = BTreeMap::new();
    for input in facts {
        meter.charge()?;
        if detached {
            meter.row(input)?;
        }
        if minimum
            .insert(
                input.clone(),
                Step {
                    depth: 0,
                    witness: None,
                },
            )
            .is_some()
        {
            return Err(Error::Duplicate);
        }
    }
    let bound = candidate
        .rows
        .len()
        .checked_sub(facts.len())
        .ok_or(Error::Fidelity)?;
    // Rebuild sorted columns directly from the final table. No generator
    // postings, pivot selection or join order are trusted here.
    for (tuple, step) in &candidate.rows {
        meter.charge()?;
        if step.depth > bound {
            return Err(Error::Fidelity);
        }
        for column in 0..tuple.values.len() {
            if detached {
                meter.charge()?;
                meter.reserve(64, 0, 0)?;
            }
            relations
                .entry((tuple.predicate(), tuple.polarity(), column))
                .or_default()
                .push((tuple, step.depth));
        }
    }
    for ((_, _, column), rows) in &mut relations {
        meter.charge()?;
        if detached {
            // Charge two logical 64-bit words per entry on every host.
            meter.reserve(0, rows.len(), 16)?;
            let mut scratch = Vec::with_capacity(rows.len());
            for &row in rows.iter() {
                meter.charge()?;
                scratch.push(row);
            }
            sort_columns(rows, &mut scratch, *column, meter)?;
        } else {
            rows.sort_unstable_by_key(|(row, _)| row.values.get(*column));
        }
    }
    let mut seen = BTreeSet::new();
    for (name, rule) in &schema.clauses {
        let literals = rule.body.iter().collect::<Vec<_>>();
        let mut replay = Replay {
            detached,
            relations: &relations,
            candidate,
            meter,
            minimum: &mut minimum,
            seen: &mut seen,
            name,
            head: &rule.head,
        };
        replay.visit(&literals, Variables::new(), 0)?;
    }
    // Every visited key was checked for membership and uniqueness.
    if seen.len() != candidate.supports.len() ||
        minimum.len() != candidate.rows.len()
    {
        return Err(Error::Fidelity);
    }
    for (actual, proposed) in minimum.iter().zip(&candidate.rows) {
        if detached {
            meter.charge()?;
            meter.charge()?;
        }
        if actual != proposed {
            return Err(Error::Fidelity);
        }
    }
    Ok(())
}

// The detached checker must stop on the exact comparison that exhausts
// its common budget. The maximum recursion depth is log2(ROWS).
fn sort_columns<'a>(
    rows: &mut [Fact<'a>],
    scratch: &mut [Fact<'a>],
    column: usize,
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    if rows.len() < 2 {
        return Ok(());
    }
    let middle = rows.len() / 2;
    let (left, right) =
        rows.split_at_mut_checked(middle).ok_or(Error::Fidelity)?;
    let (a, b) = scratch
        .split_at_mut_checked(middle)
        .ok_or(Error::Fidelity)?;
    sort_columns(left, a, column, meter)?;
    sort_columns(right, b, column, meter)?;
    let mut l = left.iter().peekable();
    let mut r = right.iter().peekable();
    for target in scratch.iter_mut() {
        meter.charge()?;
        let take_left = match (l.peek(), r.peek()) {
            (Some((x, _)), Some((y, _))) => {
                meter.charge()?;
                x.values.get(column) <= y.values.get(column)
            },
            (Some(_), None) => true,
            _ => false,
        };
        *target = *(if take_left { l.next() } else { r.next() })
            .ok_or(Error::Fidelity)?;
    }
    for (row, &value) in rows.iter_mut().zip(scratch.iter()) {
        meter.charge()?;
        *row = value;
    }
    Ok(())
}

// A detached lookup pays for each inspected posting. Other in-memory
// paths retain their original partition-point operation and budget.
fn boundary(
    rows: &[Fact<'_>],
    before: impl Fn(&Fact<'_>) -> bool,
    detached: bool,
    meter: &mut Meter<'_>,
) -> Result<usize, Error> {
    if !detached {
        return Ok(rows.partition_point(before));
    }
    let (mut lo, mut hi) = (0, rows.len());
    while lo < hi {
        meter.charge()?;
        let mid = lo + (hi - lo) / 2;
        if before(rows.get(mid).ok_or(Error::Fidelity)?) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}

struct Replay<'a, 'b, 'c> {
    detached: bool,
    relations: &'a Relations<'a>,
    candidate: &'c Candidate,
    meter: &'a mut Meter<'b>,
    minimum: &'a mut BTreeMap<Tuple, Step>,
    seen: &'a mut BTreeSet<&'c Origin>,
    name: &'a str,
    head: &'a Literal,
}

impl Replay<'_, '_, '_> {
    fn visit(
        &mut self,
        body: &[&Literal],
        assignment: Variables,
        latest: usize,
    ) -> Result<(), Error> {
        self.meter.charge()?;
        let Some((&literal, rest)) = body.split_first() else {
            if self.detached {
                // A reconstructed head and its witness enter the independent
                // minimum table without sharing the submitted allocations.
                self.meter.reserve(2048, self.head.arguments.len(), 640)?;
                self.meter.support(assignment.len())?;
                for _ in &self.head.arguments {
                    self.meter.charge()?;
                }
            }
            return self.record(assignment, latest);
        };
        let mut best: Option<&[Fact<'_>]> = None;
        for (column, term) in literal.arguments.iter().enumerate() {
            if self.detached {
                self.meter.charge()?;
            }
            let key = (literal.predicate.as_str(), literal.polarity, column);
            let Some(rows) = self.relations.get(&key) else {
                return Ok(());
            };
            let mut range = rows.as_slice();
            if let Some(value) = resolve(term, &assignment) {
                let from = boundary(
                    range,
                    |(row, _)| row.values.get(column) < Some(value),
                    self.detached,
                    self.meter,
                )?;
                let to = boundary(
                    range,
                    |(row, _)| row.values.get(column) <= Some(value),
                    self.detached,
                    self.meter,
                )?;
                range = range.get(from..to).ok_or(Error::Fidelity)?;
            }
            if best.is_none_or(|old| range.len() < old.len()) {
                best = Some(range);
            }
        }
        let range = best.ok_or(Error::Fidelity)?;
        'row: for &(tuple, depth) in range {
            self.meter.charge()?;
            if tuple.values.len() != literal.arguments.len() {
                return Err(Error::Fidelity);
            }
            let mut env = assignment.clone();
            for (expr, value) in literal.arguments.iter().zip(&tuple.values) {
                if self.detached {
                    self.meter.charge()?;
                }
                if let Some(bound) = resolve(expr, &env) {
                    if bound != value {
                        continue 'row;
                    }
                } else if let Term::Variable(name) = expr {
                    env.insert(name.clone(), value.clone());
                }
            }
            self.visit(rest, env, latest.max(depth))?;
        }
        Ok(())
    }

    fn record(
        &mut self,
        bindings: Variables,
        latest: usize,
    ) -> Result<(), Error> {
        let target = reconstruct(self.head, &bindings)?;
        let key = Origin {
            rule: self.name.to_owned(),
            bindings,
        };
        let original =
            self.candidate.supports.get(&key).ok_or(Error::Fidelity)?;
        if !self.candidate.rows.contains_key(&target) ||
            !self.seen.insert(original)
        {
            return Err(Error::Fidelity);
        }
        let witness = Step {
            depth: latest.checked_add(1).ok_or(Error::Fidelity)?,
            witness: Some(key),
        };
        use std::collections::btree_map::Entry;
        match self.minimum.entry(target) {
            Entry::Vacant(slot) => {
                slot.insert(witness);
            },
            Entry::Occupied(mut slot) => {
                if witness < *slot.get() {
                    slot.insert(witness);
                }
            },
        }
        Ok(())
    }
}

fn resolve<'a>(expr: &'a Term, bindings: &'a Variables) -> Option<&'a String> {
    match expr {
        Term::Variable(name) => bindings.get(name),
        Term::Constant(value) => Some(value),
    }
}

/// Reconstruct both heads and indexed premises independently of generator
/// instantiation. Membership checks compare complete signed tuples.
pub(super) fn reconstruct(
    literal: &Literal,
    bindings: &Variables,
) -> Result<Tuple, Error> {
    let mut values = Vec::with_capacity(literal.arguments.len());
    for term in &literal.arguments {
        values.push(resolve(term, bindings).ok_or(Error::Fidelity)?.clone());
    }
    Ok(Tuple {
        predicate: literal.predicate.clone(),
        polarity: literal.polarity,
        values,
    })
}
