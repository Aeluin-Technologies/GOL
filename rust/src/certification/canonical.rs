//! Construct breadth strata from enabled edges. Check minimality locally.

use std::collections::{BTreeMap, BTreeSet};

use crate::deduction::{Atom, Error, Model, Rule, RuleId};

/// One counter per support, one reverse edge per premise. Each atom enters
/// exactly one stratum, hence even a recursive support is visited finitely.
#[derive(Default)]
struct Agenda<'a> {
    consumers: BTreeMap<Atom, Vec<&'a Rule>>,
    missing: BTreeMap<RuleId, usize>,
}

impl<'a> Agenda<'a> {
    fn new(model: &'a Model) -> Result<Self, Error> {
        let mut agenda = Self::default();
        for id in model.supports() {
            let rule = model.snapshot().rules().get(id).ok_or(Error::Proof)?;
            agenda.missing.insert(*id, rule.body().len());
            for premise in rule.body() {
                agenda.consumers.entry(*premise).or_default().push(rule);
            }
        }
        Ok(agenda)
    }

    fn advance(
        &mut self,
        frontier: BTreeSet<Atom>,
        seen: &BTreeSet<Atom>,
    ) -> Result<BTreeMap<Atom, RuleId>, Error> {
        let mut next = BTreeMap::<Atom, RuleId>::new();
        for atom in frontier {
            for rule in self.consumers.remove(&atom).into_iter().flatten() {
                let missing =
                    self.missing.get_mut(&rule.id()).ok_or(Error::Proof)?;
                *missing = missing.checked_sub(1).ok_or(Error::Proof)?;
                if *missing == 0 && !seen.contains(&rule.head()) {
                    next.entry(rule.head())
                        .and_modify(|id| *id = (*id).min(rule.id()))
                        .or_insert(rule.id());
                }
            }
        }
        Ok(next)
    }
}

pub(super) fn witnesses(model: &Model) -> Result<Vec<RuleId>, Error> {
    let mut agenda = Agenda::new(model)?;
    let mut seen = model.snapshot().facts().clone();
    let mut frontier = seen.clone();
    let mut steps = Vec::new();

    while !frontier.is_empty() {
        let next = agenda.advance(frontier, &seen)?;
        steps.extend(next.values().copied());
        frontier = next.into_keys().collect();
        seen.extend(frontier.iter().copied());
    }
    if &seen != model.atoms() {
        return Err(Error::Proof);
    }
    Ok(steps)
}

type Rank = (usize, RuleId);

fn candidate(
    rule: &Rule,
    ranks: &BTreeMap<Atom, Rank>,
) -> Result<Rank, Error> {
    let mut maximum = 0;
    for premise in rule.body() {
        maximum = maximum.max(ranks.get(premise).ok_or(Error::Proof)?.0);
    }
    Ok((maximum.checked_add(1).ok_or(Error::Limit)?, rule.id()))
}

/// A grounded trace gives each non-fact a finite rank. No applicable edge
/// may offer that head a lower depth, or a smaller rule at equal depth.
pub(super) fn check(model: &Model) -> Result<(), Error> {
    let snapshot = model.snapshot();
    let mut ranks: BTreeMap<_, _> = snapshot
        .facts()
        .iter()
        .map(|&atom| (atom, (0, RuleId(0))))
        .collect();
    let mut previous = None;
    for id in model.certificate().steps() {
        let rule = snapshot.rules().get(id).ok_or(Error::Proof)?;
        let rank = candidate(rule, &ranks)?;
        let key = (rank.0, rule.head());
        if previous.is_some_and(|prior| prior >= key) {
            return Err(Error::Proof);
        }
        previous = Some(key);
        ranks.insert(rule.head(), rank);
    }
    for id in model.supports() {
        let rule = snapshot.rules().get(id).ok_or(Error::Proof)?;
        let actual = ranks.get(&rule.head()).ok_or(Error::Proof)?;
        if *actual > candidate(rule, &ranks)? {
            return Err(Error::Proof);
        }
    }
    Ok(())
}
