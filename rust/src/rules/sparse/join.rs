//! Synchronous semi-naive fixed point. Each substitution belongs to the first
//! canonical occurrence at maximum premise depth, independent of join order.

use std::collections::btree_map::Entry;

use super::index::{Binding, Index};
use super::{
    Candidate, Error, Meter, Origin, ROWS, SUPPORTS, Schema, Step, Tuple,
};
use crate::knowledge_kernel::delta_member;
use crate::rules::{Literal, Term};

pub(super) fn derive(
    schema: &Schema,
    facts: &[Tuple],
    meter: &mut Meter<'_>,
) -> Result<Candidate, Error> {
    derive_ordered(
        &schema
            .clauses
            .iter()
            .map(|(name, rule)| (name.as_str(), &rule.head, rule.body.iter())),
        facts,
        meter,
    )
}

/// Equality can make two originally distinct premises coincide. Preserve
/// their source pivot order and multiplicity through instantiation.
pub(super) fn derive_ordered<'a, Body>(
    rules: &(impl Iterator<Item = (&'a str, &'a Literal, Body)> + Clone),
    facts: &[Tuple],
    meter: &mut Meter<'_>,
) -> Result<Candidate, Error>
where
    Body: ExactSizeIterator<Item = &'a Literal> + Clone,
{
    let mut result = Candidate::default();
    let mut index = Index::default();
    for fact in facts {
        meter.charge()?;
        meter.row(fact)?;
        if result
            .rows
            .insert(
                fact.clone(),
                Step {
                    depth: 0,
                    witness: None,
                },
            )
            .is_some()
        {
            return Err(Error::Duplicate);
        }
        index.insert(fact.clone(), 0);
    }
    let mut round = 0usize;
    while !result.rows.is_empty() {
        let mut next = Vec::new();
        for (name, head, body) in rules.clone() {
            for pivot in 0..body.len() {
                meter.charge()?;
                let mut order: Vec<_> = body.clone().enumerate().collect();
                order.sort_by_key(|(i, _)| *i != pivot);
                let mut search = Search {
                    index: &index,
                    round,
                    pivot,
                    name,
                    head,
                    next: &mut next,
                    result: &mut result,
                    meter,
                };
                search.visit(&order, &Binding::new())?;
            }
        }
        if next.is_empty() {
            break;
        }
        round = round.checked_add(1).ok_or(Error::Limit)?;
        for tuple in next {
            meter.charge()?;
            index.insert(tuple, round);
        }
    }
    Ok(result)
}

struct Search<'a, 'b> {
    index: &'a Index,
    round: usize,
    pivot: usize,
    name: &'a str,
    head: &'a Literal,
    next: &'a mut Vec<Tuple>,
    result: &'a mut Candidate,
    meter: &'a mut Meter<'b>,
}

impl Search<'_, '_> {
    fn visit(
        &mut self,
        order: &[(usize, &Literal)],
        binding: &Binding<'_>,
    ) -> Result<(), Error> {
        self.meter.charge()?;
        let Some((&(position, literal), tail)) = order.split_first() else {
            return self.emit(binding);
        };
        let delta = (position == self.pivot).then_some(self.round);
        for row in self.index.probe(literal, binding, delta) {
            self.meter.charge()?;
            if !delta_member(position, self.pivot, row.depth, self.round) {
                continue;
            }
            if let Some(extended) = extend(literal, &row.tuple, binding) {
                self.visit(tail, &extended)?;
            }
        }
        Ok(())
    }

    fn emit(&mut self, binding: &Binding<'_>) -> Result<(), Error> {
        if self.result.supports.len() >= SUPPORTS {
            return Err(Error::Limit);
        }
        self.meter.support(binding.len())?;
        let origin = Origin {
            rule: self.name.to_owned(),
            bindings: binding
                .iter()
                .map(|(&key, &value)| (key.to_owned(), value.to_owned()))
                .collect(),
        };
        if !self.result.supports.insert(origin.clone()) {
            return Err(Error::Fidelity);
        }
        let tuple = Tuple {
            predicate: self.head.predicate.clone(),
            polarity: self.head.polarity,
            values: self
                .head
                .arguments
                .iter()
                .map(|term| match term {
                    Term::Variable(v) => binding
                        .get(v.as_str())
                        .map(|s| (*s).to_owned())
                        .ok_or(Error::Fidelity),
                    Term::Constant(c) => Ok(c.clone()),
                })
                .collect::<Result<_, _>>()?,
        };
        let step = Step {
            depth: self.round.checked_add(1).ok_or(Error::Limit)?,
            witness: Some(origin),
        };
        let full = self.result.rows.len() >= ROWS;
        match self.result.rows.entry(tuple) {
            Entry::Occupied(mut found) => {
                if &step < found.get() {
                    found.insert(step);
                }
            },
            Entry::Vacant(slot) => {
                if full {
                    return Err(Error::Limit);
                }
                self.meter.row(slot.key())?;
                self.next.push(slot.key().clone());
                slot.insert(step);
            },
        }
        Ok(())
    }
}

fn extend<'a>(
    literal: &'a Literal,
    row: &'a Tuple,
    binding: &Binding<'a>,
) -> Option<Binding<'a>> {
    if literal.predicate != row.predicate ||
        literal.polarity != row.polarity ||
        literal.arguments.len() != row.values.len()
    {
        return None;
    }
    let mut extended = binding.clone();
    for (term, value) in literal.arguments.iter().zip(&row.values) {
        match term {
            Term::Constant(c) if c != value => return None,
            Term::Variable(v) => {
                if extended
                    .insert(v, value)
                    .is_some_and(|known| known != value)
                {
                    return None;
                }
            },
            Term::Constant(_) => {},
        }
    }
    Some(extended)
}

/// Survivors arrive at zero. Fresh seeds arrive at one, independent of
/// their eventual witness depths. Dispatch only pivots with fresh rows.
pub(super) fn resume(
    schema: &Schema,
    result: &mut Candidate,
    mut index: Index,
    mut frontier: Vec<Tuple>,
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    if frontier.is_empty() {
        return Ok(());
    }
    let mut dispatch = std::collections::BTreeMap::new();
    for (name, clause) in &schema.clauses {
        for (pivot, literal) in clause.body.iter().enumerate() {
            meter.charge()?;
            meter.reserve(256, clause.body.len(), 32)?;
            dispatch
                .entry((literal.predicate.as_str(), literal.polarity))
                .or_insert_with(Vec::new)
                .push((name, clause, pivot));
        }
    }

    let mut round = 0usize;
    while !frontier.is_empty() {
        round = round.checked_add(1).ok_or(Error::Limit)?;
        let mut active = std::collections::BTreeSet::new();
        for row in frontier.drain(..) {
            meter.charge()?;
            active.insert((row.predicate.clone(), row.polarity));
            index.insert(row, round);
        }
        for (name, sign) in active {
            let Some(pivots) = dispatch.get(&(name.as_str(), sign)) else {
                continue;
            };
            for &(name, clause, pivot) in pivots {
                meter.charge()?;
                let mut order: Vec<_> =
                    clause.body.iter().enumerate().collect();
                order.sort_by_key(|(i, _)| *i != pivot);
                Search {
                    index: &index,
                    round,
                    pivot,
                    name,
                    head: &clause.head,
                    next: &mut frontier,
                    result,
                    meter,
                }
                .visit(&order, &Binding::new())?;
            }
        }
    }
    Ok(())
}
