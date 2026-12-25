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

/// All consumers matter during deletion, including currently disabled rules.
struct Index<'a> {
    snapshot: &'a Snapshot,
    consumers: BTreeMap<Atom, Vec<&'a super::Rule>>,
}

impl<'a> Index<'a> {
    fn new(snapshot: &'a Snapshot) -> Self {
        let mut index = Self {
            snapshot,
            consumers: BTreeMap::new(),
        };
        for rule in snapshot.rules().values() {
            for &atom in rule.body() {
                index.consumers.entry(atom).or_default().push(rule);
            }
        }
        index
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
        for rule in index.snapshot.rules().values() {
            if affected.contains(&rule.head()) {
                self.pending.insert(rule.id());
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
        let index = Index::new(next);
        let mut work = Work::new(next);
        work.resume(self, &index)?;
        verify(next, &work.finish(&index)?)
    }
}
