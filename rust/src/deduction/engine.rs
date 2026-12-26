//! Deterministic worklist generator and conservative forward overdeletion.

use std::collections::{BTreeMap, BTreeSet};

use super::{Atom, Certificate, Error, Model, RuleId, Snapshot, verify};

/// A replaceable generator of untrusted ground witnesses. Hosts must bound
/// external engine resources, restrict inputs and independently replay output.
pub trait Engine {
    /// Proposes a complete trace for the supplied ground snapshot.
    ///
    /// # Errors
    ///
    /// Returns an error if no bounded trace can be produced.
    fn derive(&self, snapshot: &Snapshot) -> Result<Certificate, Error>;
}

/// A finite reference engine with deterministic rule scheduling.
pub struct Reference;

impl Engine for Reference {
    fn derive(&self, snapshot: &Snapshot) -> Result<Certificate, Error> {
        let index = Index::new(snapshot);
        let mut work = Work::new(snapshot);
        work.pending.extend(snapshot.rules().keys().copied());
        work.finish(&index)
    }
}

/// Only pure retractions may use the former model as an upper bound.
struct Index<'a> {
    snapshot: &'a Snapshot,
    consumers: BTreeMap<Atom, Vec<&'a super::Rule>>,
    active: Option<&'a BTreeSet<RuleId>>,
}

impl<'a> Index<'a> {
    fn new(snapshot: &'a Snapshot) -> Self {
        let mut index = Self {
            snapshot,
            consumers: BTreeMap::new(),
            active: None,
        };
        for rule in snapshot.rules().values() {
            index.add(rule);
        }
        index
    }

    fn add(&mut self, rule: &'a super::Rule) {
        for &atom in rule.body() {
            self.consumers.entry(atom).or_default().push(rule);
        }
    }

    fn for_edit(
        snapshot: &'a Snapshot,
        previous: &'a Model,
    ) -> Result<Self, Error> {
        if !snapshot.facts().is_subset(previous.snapshot().facts()) {
            return Ok(Self::new(snapshot));
        }
        // Positive Horn closure is monotone. No rule outside the complete
        // old support set can become enabled by removing facts alone.
        let mut index = Self {
            snapshot,
            consumers: BTreeMap::new(),
            active: Some(previous.supports()),
        };
        for &id in previous.supports() {
            index.add(snapshot.rule(id)?);
        }
        Ok(index)
    }

    fn affected(&self, previous: &Snapshot) -> BTreeSet<Atom> {
        let mut pending: Vec<_> = previous
            .facts()
            .difference(self.snapshot.facts())
            .copied()
            .collect();
        let mut affected: BTreeSet<_> = pending.iter().copied().collect();
        while let Some(atom) = pending.pop() {
            if let Some(rules) = self.consumers.get(&atom) {
                for rule in rules {
                    if affected.insert(rule.head()) {
                        pending.push(rule.head());
                    }
                }
            }
        }
        affected
    }

    fn schedule(&self, atom: Atom, pending: &mut BTreeSet<RuleId>) {
        if let Some(rules) = self.consumers.get(&atom) {
            pending.extend(rules.iter().map(|rule| rule.id()));
        }
    }
}

struct Work {
    known: BTreeSet<Atom>,
    steps: Vec<RuleId>,
    pending: BTreeSet<RuleId>,
}

impl Work {
    fn new(snapshot: &Snapshot) -> Self {
        Self {
            known: snapshot.facts().clone(),
            steps: Vec::new(),
            pending: BTreeSet::new(),
        }
    }

    fn resume(
        &mut self,
        previous: &Model,
        index: &Index<'_>,
    ) -> Result<(), Error> {
        let affected = index.affected(previous.snapshot());
        for &id in previous.certificate().steps() {
            let rule = index.snapshot.rule(id)?;
            if !affected.contains(&rule.head()) &&
                self.known.insert(rule.head())
            {
                self.steps.push(id);
            }
        }

        // Every deleted head may have another proof using unchanged inputs.
        if !affected.is_empty() {
            if let Some(active) = index.active {
                for &id in active {
                    if affected.contains(&index.snapshot.rule(id)?.head()) {
                        self.pending.insert(id);
                    }
                }
            } else {
                for rule in index.snapshot.rules().values() {
                    if affected.contains(&rule.head()) {
                        self.pending.insert(rule.id());
                    }
                }
            }
        }
        for &new in index
            .snapshot
            .facts()
            .difference(previous.snapshot().facts())
        {
            index.schedule(new, &mut self.pending);
        }
        Ok(())
    }

    fn finish(mut self, index: &Index<'_>) -> Result<Certificate, Error> {
        while let Some(id) = self.pending.pop_first() {
            let rule = index.snapshot.rule(id)?;
            if rule.body().iter().all(|atom| self.known.contains(atom)) &&
                self.known.insert(rule.head())
            {
                self.steps.push(id);
                index.schedule(rule.head(), &mut self.pending);
            }
        }
        Certificate::new(index.snapshot.scope(), &self.steps)
    }
}

impl Model {
    /// Replaces facts in one atomic, independently replayed edit. The old
    /// model remains usable only under its original authority and revision.
    ///
    /// # Errors
    ///
    /// Rejects different tenants, dictionary pins or rules, a revision other
    /// than the immediate successor, overflow and any replay failure.
    pub fn revise(&self, next: &Snapshot) -> Result<Self, Error> {
        let previous = self.scope();
        let current = next.scope();
        if previous.tenant() != current.tenant() ||
            previous.program() != current.program() ||
            previous.revision().checked_add(1) != Some(current.revision()) ||
            self.snapshot().rules() != next.rules()
        {
            return Err(Error::Scope);
        }
        let index = Index::for_edit(next, self)?;
        let mut work = Work::new(next);
        work.resume(self, &index)?;
        verify(next, &work.finish(&index)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deduction::{Rule, Scope};

    #[test]
    fn pure_retractions_never_schedule_previously_disabled_rules()
    -> Result<(), Error> {
        let facts = [Atom(1), Atom(2)];
        let rules = [
            Rule::new(RuleId(1), &facts, Atom(3))?,
            Rule::new(RuleId(2), &[Atom(3), Atom(4)], Atom(5))?,
        ];
        let before =
            Snapshot::new(Scope::new([1; 32], [2; 32], 1)?, &facts, &rules)?;
        let prior = verify(&before, &Reference.derive(&before)?)?;
        let edit = |facts: &[Atom]| {
            Snapshot::new(Scope::new([1; 32], [2; 32], 2)?, facts, &rules)
        };
        let deletion = edit(&[Atom(1)])?;
        let restricted = Index::for_edit(&deletion, &prior)?;
        assert_eq!(
            restricted.affected(&before),
            BTreeSet::from([Atom(2), Atom(3)])
        );
        assert!(!prior.revise(&deletion)?.contains(Atom(3)));
        let replacement = edit(&[Atom(1), Atom(3), Atom(4)])?;
        let complete = Index::for_edit(&replacement, &prior)?;
        assert!(complete.affected(&before).contains(&Atom(5)));
        assert!(prior.revise(&replacement)?.contains(Atom(5)));
        Ok(())
    }
}
