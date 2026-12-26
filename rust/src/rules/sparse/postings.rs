//! Dense positional transposes. Handles are local to the immutable model
//! that owns the index. Row and origin order are the model's canonical map
//! and set orders. Replacing a step never changes either order.

use std::collections::BTreeSet;

use super::{Candidate, Error, Meter, Origin, Schema, Tuple};
use crate::rules::{Literal, Term};

mod rank;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Postings {
    reverse: Vec<Vec<(usize, usize)>>,
    incoming: Vec<Vec<usize>>,
    targets: Vec<Target>,
}

struct Target {
    head: usize,
    width: usize,
}

#[derive(Default)]
pub(super) struct Damage {
    pub(super) dirty: BTreeSet<usize>,
    pub(super) marked: BTreeSet<usize>,
    pub(super) reseed: BTreeSet<usize>,
}

impl Postings {
    pub(super) fn build(
        schema: &Schema,
        model: &Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        meter.reserve(0, model.rows.len(), 256)?;
        let rows = model.rows.keys().collect::<Vec<_>>();
        let mut index = Self {
            incoming: vec![Vec::new(); rows.len()],
            reverse: vec![Vec::new(); rows.len()],
            targets: Vec::new(),
        };
        for (id, origin) in model.supports.iter().enumerate() {
            meter.charge()?;
            let rule =
                schema.clauses.get(origin.rule()).ok_or(Error::Fidelity)?;
            meter.reserve(768, rule.body.len(), 512)?;
            let head = ground(&rule.head, origin, &rows)?;
            index.targets.push(Target {
                head,
                width: rule.body.len(),
            });
            index
                .incoming
                .get_mut(head)
                .ok_or(Error::Fidelity)?
                .push(id);
            for (position, literal) in rule.body.iter().enumerate() {
                meter.charge()?;
                let row = ground(literal, origin, &rows)?;
                index
                    .reverse
                    .get_mut(row)
                    .ok_or(Error::Fidelity)?
                    .push((id, position));
            }
        }
        Ok(index)
    }

    /// Check every handle against a separately reconstructed signed tuple.
    /// Strict ordering excludes repeated positions. Equal total cardinality
    /// then proves coverage even for coincident ground premises.
    pub(super) fn verify(
        &self,
        schema: &Schema,
        model: &Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        if self.reverse.len() != model.rows.len() ||
            self.incoming.len() != model.rows.len() ||
            self.targets.len() != model.supports.len()
        {
            return Err(Error::Fidelity);
        }
        let keys = model.supports.iter().collect::<Vec<_>>();
        let remaining = self.verify_heads(schema, model, &keys, meter)?;
        self.verify_premises(schema, model, &keys, remaining, meter)
    }

    fn verify_heads(
        &self,
        schema: &Schema,
        model: &Candidate,
        keys: &[&Origin],
        meter: &mut Meter<'_>,
    ) -> Result<usize, Error> {
        let mut remaining = 0usize;
        let mut producers = 0usize;
        for (row, tuple) in model.rows.keys().enumerate() {
            meter.charge()?;
            let incoming = self.incoming.get(row).ok_or(Error::Fidelity)?;
            for id in ordered(incoming) {
                meter.charge()?;
                let width = self.check_head(schema, keys, *id?, row, tuple)?;
                remaining =
                    remaining.checked_add(width).ok_or(Error::Limit)?;
                producers = producers.checked_add(1).ok_or(Error::Limit)?;
            }
        }
        if producers != keys.len() {
            return Err(Error::Fidelity);
        }
        Ok(remaining)
    }

    fn verify_premises(
        &self,
        schema: &Schema,
        model: &Candidate,
        keys: &[&Origin],
        mut remaining: usize,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        for (tuple, entries) in model.rows.keys().zip(&self.reverse) {
            meter.charge()?;
            for entry in ordered(entries) {
                meter.charge()?;
                let &(id, slot) = entry?;
                let key = keys.get(id).ok_or(Error::Fidelity)?;
                check_position(schema, key, slot, tuple)?;
                remaining = remaining.checked_sub(1).ok_or(Error::Fidelity)?;
            }
        }
        if remaining != 0 {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    fn check_head(
        &self,
        schema: &Schema,
        keys: &[&Origin],
        id: usize,
        row: usize,
        tuple: &Tuple,
    ) -> Result<usize, Error> {
        let target = self.targets.get(id).ok_or(Error::Fidelity)?;
        let key = keys.get(id).ok_or(Error::Fidelity)?;
        let rule = schema.clauses.get(key.rule()).ok_or(Error::Fidelity)?;
        if target.head != row ||
            target.width != rule.body.len() ||
            &super::checker::reconstruct(&rule.head, key.bindings())? !=
                tuple
        {
            return Err(Error::Fidelity);
        }
        Ok(target.width)
    }

    pub(super) fn damage(
        &self,
        mut pending: Vec<usize>,
        meter: &mut Meter<'_>,
    ) -> Result<Damage, Error> {
        let mut damage = Damage::default();
        damage.dirty.extend(pending.iter().copied());
        while let Some(row) = pending.pop() {
            meter.charge()?;
            for &(origin, _) in self.reverse.get(row).ok_or(Error::Fidelity)? {
                meter.charge()?;
                if damage.marked.insert(origin) {
                    let head =
                        self.targets.get(origin).ok_or(Error::Fidelity)?.head;
                    if damage.dirty.insert(head) {
                        pending.push(head);
                    }
                }
            }
        }
        for &row in &damage.dirty {
            meter.charge()?;
            for producer in self.incoming.get(row).ok_or(Error::Fidelity)? {
                meter.charge()?;
                if !damage.marked.contains(producer) {
                    damage.reseed.insert(row);
                    break;
                }
            }
        }
        Ok(damage)
    }
}

fn ordered<T: Ord>(entries: &[T]) -> impl Iterator<Item = Result<&T, Error>> {
    let mut previous = None;
    entries.iter().map(move |entry| {
        if previous.replace(entry).is_some_and(|last| last >= entry) {
            Err(Error::Fidelity)
        } else {
            Ok(entry)
        }
    })
}

fn check_position(
    schema: &Schema,
    key: &Origin,
    slot: usize,
    tuple: &Tuple,
) -> Result<(), Error> {
    let rule = schema.clauses.get(key.rule()).ok_or(Error::Fidelity)?;
    let literal = rule.body.iter().nth(slot).ok_or(Error::Fidelity)?;
    if &super::checker::reconstruct(literal, key.bindings())? != tuple {
        return Err(Error::Fidelity);
    }
    Ok(())
}

pub(super) fn ground(
    literal: &Literal,
    key: &Origin,
    rows: &[&Tuple],
) -> Result<usize, Error> {
    // Resolve once into the parser-bounded arity buffer. Compare by
    // Tuple's derived order, including polarity after all arguments.
    let mut values = [""; crate::rules::MAX_ARITY];
    let arguments = values
        .get_mut(..literal.arguments.len())
        .ok_or(Error::Fidelity)?;
    for (slot, term) in arguments.iter_mut().zip(&literal.arguments) {
        *slot = match term {
            Term::Constant(c) => c,
            Term::Variable(v) => key.bindings.get(v).ok_or(Error::Fidelity)?,
        };
    }
    rows.binary_search_by(|row| {
        row.predicate
            .cmp(&literal.predicate)
            .then_with(|| {
                row.values
                    .iter()
                    .map(String::as_str)
                    .cmp(arguments.iter().copied())
            })
            .then_with(|| row.polarity.cmp(&literal.polarity))
    })
    .map_err(|_| Error::Fidelity)
}
