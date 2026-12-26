//! Private static-chain audit. Occurrence identifiers have meaning only
//! within one complete admitted history. No state crosses the caller boundary.

use std::collections::{BTreeMap, BTreeSet};

use super::index::Index;
use super::postings::Postings;
use super::{
    Candidate, Error, LOGICAL_BYTES, Meter, ROWS, SparseProgram, Step, Tuple,
    WORK, checker, join,
};

struct Occurrence {
    tuple: Tuple,
    inserted: usize,
    removed: Option<usize>,
}

pub(super) struct Revision<'a> {
    program: &'a SparseProgram,
    number: usize,
    history: BTreeMap<u64, Occurrence>,
    pub(super) facts: Vec<Tuple>,
    pub(super) model: Candidate,
    #[cfg(test)]
    pub(super) generator_work: usize,
    #[cfg(test)]
    pub(super) rank_work: usize,
    #[cfg(test)]
    pub(super) replay_work: usize,
}

impl SparseProgram {
    /// Audits an ordered history from empty relations under one fixed schema.
    /// Each batch inserts fresh occurrence IDs with `Some(tuple)` or withdraws
    /// active IDs with `None`. Distinct IDs may assert the same signed tuple.
    /// At most 16,384 batches and 16,384 total operations share one work
    /// and logical allocation budget, including copies and full replays.
    ///
    /// The caller must admit the complete history and protect all
    /// observations, including errors and timing, under all historical
    /// dependencies. Restart from empty with fresh admission on changes of
    /// scope or authority. No state, derived data, authorization or
    /// receipt is released.
    ///
    /// # Errors
    ///
    /// Refuses duplicate or reused IDs, missing withdrawals, invalid inputs,
    /// cancellation, cumulative budget exhaustion and any replay disagreement.
    pub fn audit_history(
        &self,
        batches: &[&[(u64, Option<Tuple>)]],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        if batches.len() > ROWS {
            return Err(Error::Limit);
        }
        let mut meter = Meter {
            remaining: WORK,
            bytes: LOGICAL_BYTES,
            cancelled,
        };
        meter.charge()?;
        let mut available = ROWS;
        for batch in batches {
            meter.charge()?;
            available =
                available.checked_sub(batch.len()).ok_or(Error::Limit)?;
        }
        let mut revision = self.empty_revision();
        for batch in batches {
            revision = revision.apply(batch, &mut meter)?;
        }
        meter.charge()
    }

    pub(super) fn empty_revision(&self) -> Revision<'_> {
        Revision {
            program: self,
            number: 0,
            history: BTreeMap::new(),
            facts: Vec::new(),
            model: Candidate::default(),
            #[cfg(test)]
            generator_work: 0,
            #[cfg(test)]
            rank_work: 0,
            #[cfg(test)]
            replay_work: 0,
        }
    }
}

impl Revision<'_> {
    /// Bind the whole transition to a single immutable receiver. There is
    /// no detachable edit plan or ordinal-only predecessor token to replay.
    pub(super) fn apply(
        &self,
        batch: &[(u64, Option<Tuple>)],
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        meter.charge()?;
        let number = self.number.checked_add(1).ok_or(Error::Limit)?;
        let history = self.update(batch, number, meter)?;
        self.verify_transition(batch, number, &history, meter)?;
        let mut base = BTreeSet::new();
        for event in history.values() {
            meter.charge()?;
            if event.removed.is_none() {
                base.insert(&event.tuple);
            }
        }
        let mut facts = Vec::with_capacity(base.len());
        for tuple in base {
            meter.charge()?;
            facts.push(tuple.clone());
        }
        let mut model = Candidate::default();
        let (index, frontier) = self.partition(&facts, &mut model, meter)?;
        #[cfg(test)]
        let before = meter.remaining;
        join::resume(
            &self.program.schema,
            &mut model,
            index,
            frontier,
            meter,
        )?;
        #[cfg(test)]
        let generator_work =
            before.checked_sub(meter.remaining).ok_or(Error::Limit)?;

        #[cfg(test)]
        let rank_start = meter.remaining;
        let graph = Postings::build(&self.program.schema, &model, meter)?;
        graph.verify(&self.program.schema, &model, meter)?;
        let ranked = graph.rank(&facts, meter)?;
        if ranked.len() != model.rows.len() {
            return Err(Error::Fidelity);
        }
        model.rows = ranked;
        #[cfg(test)]
        let replay_start = meter.remaining;
        verify_cut(number, &history, &facts, meter)?;
        checker::verify(&self.program.schema, &facts, &model, meter)?;
        meter.charge()?;
        Ok(Self {
            program: self.program,
            number,
            history,
            facts,
            model,
            #[cfg(test)]
            generator_work,
            #[cfg(test)]
            rank_work: rank_start
                .checked_sub(replay_start)
                .ok_or(Error::Limit)?,
            #[cfg(test)]
            replay_work: replay_start
                .checked_sub(meter.remaining)
                .ok_or(Error::Limit)?,
        })
    }

    fn update(
        &self,
        batch: &[(u64, Option<Tuple>)],
        number: usize,
        meter: &mut Meter<'_>,
    ) -> Result<BTreeMap<u64, Occurrence>, Error> {
        meter.reserve(0, batch.len(), 256)?;
        let mut history = BTreeMap::new();
        for (&id, old) in &self.history {
            meter.charge()?;
            meter.row(&old.tuple)?;
            history.insert(
                id,
                Occurrence {
                    tuple: old.tuple.clone(),
                    inserted: old.inserted,
                    removed: old.removed,
                },
            );
        }
        let mut seen = BTreeSet::new();
        for (id, event) in batch {
            meter.charge()?;
            if !seen.insert(*id) {
                return Err(Error::Duplicate);
            }
            if let Some(tuple) = event {
                if history.contains_key(id) {
                    return Err(Error::Duplicate);
                }
                self.program.check_input(
                    tuple.predicate(),
                    tuple.values.iter().map(String::as_str),
                )?;
                meter.row(tuple)?;
                history.insert(
                    *id,
                    Occurrence {
                        tuple: tuple.clone(),
                        inserted: number,
                        removed: None,
                    },
                );
            } else {
                let active = history
                    .get_mut(id)
                    .filter(|old| old.removed.is_none())
                    .ok_or(Error::Input)?;
                active.removed = Some(number);
            }
        }
        Ok(history)
    }

    /// Replay the admitted edit against immutable predecessor intervals.
    /// Each old key must survive with the exact requested end, each new key
    /// must match its source, and cardinality excludes unrelated additions.
    /// This comparison precedes thresholding to signed tuple membership.
    fn verify_transition(
        &self,
        batch: &[(u64, Option<Tuple>)],
        number: usize,
        proposed: &BTreeMap<u64, Occurrence>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        if self.number.checked_add(1) != Some(number) {
            return Err(Error::Fidelity);
        }
        meter.reserve(0, batch.len(), 128)?;
        let mut edits = BTreeMap::new();
        for (id, event) in batch {
            meter.charge()?;
            if edits.insert(*id, event.as_ref()).is_some() {
                return Err(Error::Fidelity);
            }
        }
        for (id, old) in &self.history {
            meter.charge()?;
            let next = proposed.get(id).ok_or(Error::Fidelity)?;
            let end = match edits.remove(id) {
                None => old.removed,
                Some(None) if old.removed.is_none() => Some(number),
                Some(_) => return Err(Error::Fidelity),
            };
            if next.tuple != old.tuple ||
                next.inserted != old.inserted ||
                next.removed != end
            {
                return Err(Error::Fidelity);
            }
        }

        if self.history.len().checked_add(edits.len()) != Some(proposed.len())
        {
            return Err(Error::Fidelity);
        }
        for (id, start) in edits {
            meter.charge()?;
            let tuple = start.ok_or(Error::Fidelity)?;
            let next = proposed.get(&id).ok_or(Error::Fidelity)?;
            if &next.tuple != tuple ||
                next.inserted != number ||
                next.removed.is_some()
            {
                return Err(Error::Fidelity);
            }
            self.program.check_input(
                tuple.predicate(),
                tuple.values.iter().map(String::as_str),
            )?;
        }
        Ok(())
    }

    fn partition(
        &self,
        facts: &[Tuple],
        model: &mut Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<(Index, Vec<Tuple>), Error> {
        let graph = Postings::build(&self.program.schema, &self.model, meter)?;
        graph.verify(&self.program.schema, &self.model, meter)?;
        meter.reserve(0, self.model.rows.len(), 256)?;
        let mut removed = Vec::new();
        for row in &self.facts {
            meter.charge()?;
            if facts.binary_search(row).is_err() {
                removed.push(row);
            }
        }
        let damage = graph.damage(removed.into_iter(), meter)?;
        let mut index = Index::default();
        for row in self.model.rows.keys() {
            meter.charge()?;
            if !damage.dirty.contains(row) {
                meter.row(row)?;
                model.rows.insert(
                    row.clone(),
                    Step {
                        depth: 0,
                        witness: None,
                    },
                );
                index.insert(row.clone(), 0);
            }
        }
        for origin in &self.model.supports {
            meter.charge()?;
            if !damage.marked.contains(origin) {
                meter.support(origin.bindings.len())?;
                model.supports.insert(origin.clone());
            }
        }
        let mut frontier = Vec::new();
        for seed in facts.iter().chain(damage.reseed) {
            meter.charge()?;
            if !model.rows.contains_key(seed) {
                if model.rows.len() >= ROWS {
                    return Err(Error::Limit);
                }
                meter.row(seed)?;
                model.rows.insert(
                    seed.clone(),
                    Step {
                        depth: 0,
                        witness: None,
                    },
                );
                frontier.push(seed.clone());
            }
        }
        Ok((index, frontier))
    }
}

/// Reconcile the thresholded input with historical intervals without
/// reusing the generator's deduplication set. The model checker rejects
/// duplicate facts, including duplicates at distinct source positions.
fn verify_cut(
    number: usize,
    history: &BTreeMap<u64, Occurrence>,
    facts: &[Tuple],
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    meter.reserve(0, facts.len(), 1)?;
    let mut covered = vec![false; facts.len()];
    for event in history.values() {
        meter.charge()?;
        if event.inserted == 0 || event.inserted > number {
            return Err(Error::Fidelity);
        }
        if let Some(end) = event.removed {
            if end <= event.inserted || end > number {
                return Err(Error::Fidelity);
            }
        } else {
            let slot = facts
                .binary_search(&event.tuple)
                .map_err(|_| Error::Fidelity)?;
            *covered.get_mut(slot).ok_or(Error::Fidelity)? = true;
        }
    }
    if covered.contains(&false) {
        return Err(Error::Fidelity);
    }
    Ok(())
}

#[test]
fn maintained_prefix_rejects_lost_history_and_forged_interval()
-> Result<(), Error> {
    use super::Polarity::Support;
    let program = SparseProgram::compile(
        "domain N = A; input X(N); input Y(N); output P(N); rule pair: P(?x) :- X(?x), Y(?x);",
    )?;
    let x = program.input("X", &["A"], Support)?;
    let y = program.input("Y", &["A"], Support)?;
    let mut meter = Meter {
        remaining: WORK,
        bytes: LOGICAL_BYTES,
        cancelled: &|| false,
    };
    let both = program
        .empty_revision()
        .apply(&[(1, Some(x.clone())), (2, Some(y))], &mut meter)?;
    assert_eq!(both.model.rows.len(), 3);
    assert_eq!(both.model.supports.len(), 1);
    assert_eq!(
        verify_cut(1, &both.history, &[x], &mut meter),
        Err(Error::Fidelity)
    );
    let mut left = both.apply(&[(2, None)], &mut meter)?;
    assert_eq!(left.model.rows.len(), 1);
    assert_eq!(
        verify_cut(2, &left.history, &both.facts, &mut meter),
        Err(Error::Fidelity)
    );
    left.history.get_mut(&2).ok_or(Error::Fidelity)?.removed = Some(1);
    assert_eq!(
        verify_cut(2, &left.history, &left.facts, &mut meter),
        Err(Error::Fidelity)
    );
    Ok(())
}

#[test]
fn maintained_prefix_detects_a_missing_equal_occurrence() -> Result<(), Error>
{
    let program = SparseProgram::compile(
        "domain N = A; input X(N); output P(N); rule seed: P(?x) :- X(?x);",
    )?;
    let x = program.input("X", &["A"], super::Polarity::Support)?;
    let mut meter = Meter {
        remaining: WORK,
        bytes: LOGICAL_BYTES,
        cancelled: &|| false,
    };
    let root = program.empty_revision();
    let batch = [(1, Some(x.clone())), (2, Some(x))];
    let mut both = root.apply(&batch, &mut meter)?;
    let removed = [(1, None)];
    let mut withdrawn = both.apply(&removed, &mut meter)?;
    // The wrong withdrawal leaves the same tuple and cardinality active.
    withdrawn
        .history
        .get_mut(&1)
        .ok_or(Error::Fidelity)?
        .removed = None;
    withdrawn
        .history
        .get_mut(&2)
        .ok_or(Error::Fidelity)?
        .removed = Some(2);
    verify_cut(2, &withdrawn.history, &withdrawn.facts, &mut meter)?;
    assert_eq!(
        both.verify_transition(&removed, 2, &withdrawn.history, &mut meter),
        Err(Error::Fidelity)
    );
    assert_eq!(
        both.verify_transition(&[], 2, &withdrawn.history, &mut meter),
        Err(Error::Fidelity)
    );

    let event = both.history.remove(&2).ok_or(Error::Fidelity)?;
    verify_cut(1, &both.history, &both.facts, &mut meter)?;
    assert_eq!(
        root.verify_transition(&batch, 1, &both.history, &mut meter),
        Err(Error::Fidelity)
    );
    both.history.insert(3, event);
    assert_eq!(
        root.verify_transition(&batch, 1, &both.history, &mut meter),
        Err(Error::Fidelity)
    );
    Ok(())
}
