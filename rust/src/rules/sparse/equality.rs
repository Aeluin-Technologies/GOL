//! Single-domain authoritative equality over one complete raw transcript.
//! Rebuild every prefix. Never rewrite schema symbols or policy inputs.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Error, LOGICAL_BYTES, Meter, Polarity, ROWS, SparseProgram, Tuple, WORK,
};
use crate::authorization::Computation;
use crate::connection::Stage;
use crate::knowledge::{Dependency, Gate, Partition, Reviewed, Unavailable};
use crate::rules::{Schema, Term};

mod forest;
mod rewrite;
#[cfg(test)]
mod tests;

/// One raw source operation. IDs are unique for the entire authenticated
/// history, across both kinds of assertions, including withdrawn evidence.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum EqualityEdit<'a> {
    /// An original signed extensional tuple before substitution.
    Fact {
        /// Complete evidence key scoped to this history.
        id: u64,
        /// Original tuple. Distinct occurrences may assert the same tuple.
        tuple: &'a Tuple,
    },
    /// An explicitly authorized identity claim. Similarity is inadmissible.
    Edge {
        /// Complete evidence key scoped to this history.
        id: u64,
        /// First raw identity in the designated domain.
        left: &'a str,
        /// Second raw identity in the same domain.
        right: &'a str,
        /// Support permits substitution. Refutation never joins components.
        polarity: Polarity,
    },
    /// Retire an active assertion. Its evidence remains a dependency.
    Withdraw(u64),
}

/// The host authenticates every field including order, absence, raw keys and
/// position permissions. The static program pin alone covers no equality.
pub struct EqualityPlan<'a> {
    /// Expected digest of the original static program.
    pub program: [u8; 32],
    /// The only nominal domain eligible for substitution.
    pub domain: &'a str,
    /// Local member names paired with independently authenticated scoped
    /// canonical keys, sorted strictly by both columns. The host supplies
    /// order-preserving key bytes, never digests or traversal IDs.
    pub members: &'a [(&'a str, &'a [u8])],
    /// Local IDs paired with complete occurrence keys in both orders.
    /// Include every original assertion, even if subsequently withdrawn.
    pub occurrences: &'a [(u64, &'a [u8])],
    /// Explicit (relation, zero-based argument) permissions for both signs.
    /// Keep operational keys, role identities and policy inputs exact.
    pub positions: &'a [(&'a str, usize)],
    /// Complete atomic batches from the empty cut, in authenticated order.
    pub batches: &'a [&'a [EqualityEdit<'a>]],
}

impl SparseProgram {
    /// Verifies every prefix using fresh connectivity and cold inference.
    /// The caller authenticates the whole raw transcript, including endpoints,
    /// withdrawn sources, all aliases, empty inputs and historical controls,
    /// under one immutable partition. The two dependency bundles must cover
    /// that history, selection, operation and all source flows. Protect timing
    /// and errors accordingly. No rows, paths or permissions are released.
    ///
    /// # Errors
    ///
    /// Poison and return an opaque failure on denial, stale schema, mixed
    /// variable modes, invalid evidence, replay disagreement or exhaustion.
    pub fn audit_equality(
        &self,
        context: &mut Computation,
        gate: &Gate<'_>,
        history: &Dependency,
        plan: &EqualityPlan<'_>,
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Reviewed<()>, Unavailable> {
        gate.review(context, [history], authorize, || {
            let mut meter = Meter {
                remaining: WORK,
                bytes: LOGICAL_BYTES,
                cancelled,
            };
            self.check_history(plan, &mut meter)
                .map_err(|_| Unavailable)
        })
    }

    fn check_history(
        &self,
        plan: &EqualityPlan<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        meter.charge()?;
        if plan.batches.is_empty() ||
            plan.batches.len() > ROWS ||
            plan.positions.len() > ROWS
        {
            return Err(Error::Limit);
        }
        if self.digest()? != plan.program {
            return Err(Error::Scope);
        }
        let policy = Policy::check(&self.schema, plan, meter)?;
        plan.check_order(&policy, meter)?;
        let mut ledger = Ledger::default();
        for (index, batch) in plan.batches.iter().enumerate() {
            meter.charge()?;
            ledger.apply(self, &policy, batch, meter)?;
            ledger.verify_history(
                plan.batches.get(..=index).ok_or(Error::Fidelity)?,
                meter,
            )?;
            rewrite::derive(self, &policy, &ledger, meter)?;
        }
        meter.charge()
    }
}

struct Policy<'a> {
    members: &'a BTreeSet<String>,
    positions: BTreeSet<(&'a str, usize)>,
}

impl<'a> Policy<'a> {
    fn check(
        schema: &'a Schema,
        plan: &EqualityPlan<'a>,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        let members = schema.domains.get(plan.domain).ok_or(Error::Unknown)?;
        meter.reserve(0, plan.positions.len(), 128)?;
        let mut positions = BTreeSet::new();
        for &(name, slot) in plan.positions {
            meter.charge()?;
            let domain = schema
                .predicates
                .get(name)
                .and_then(|sig| sig.domains.get(slot))
                .ok_or(Error::Unknown)?;
            if domain != plan.domain {
                return Err(Error::Type);
            }
            if !positions.insert((name, slot)) {
                return Err(Error::Duplicate);
            }
        }
        let policy = Self { members, positions };
        policy.check_modes(schema, meter)?;
        Ok(policy)
    }

    fn check_modes(
        &self,
        schema: &Schema,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        for rule in schema.clauses.values() {
            let mut modes = BTreeMap::new();
            for atom in rule.body.iter().chain([&rule.head]) {
                meter.charge()?;
                for (slot, term) in atom.arguments.iter().enumerate() {
                    if let Term::Variable(name) = term {
                        let enabled = self
                            .positions
                            .contains(&(atom.predicate.as_str(), slot));
                        if modes
                            .insert(name, enabled)
                            .is_some_and(|prior| prior != enabled)
                        {
                            return Err(Error::Type);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Ledger<'a> {
    originals: BTreeMap<u64, EqualityEdit<'a>>,
    retired: BTreeSet<u64>,
}

impl<'a> Ledger<'a> {
    fn apply(
        &mut self,
        program: &SparseProgram,
        policy: &Policy<'_>,
        batch: &[EqualityEdit<'a>],
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        meter.reserve(0, batch.len(), 512)?;
        let mut seen = BTreeSet::new();
        for &edit in batch {
            meter.charge()?;
            let id = match edit {
                EqualityEdit::Fact { id, tuple } => {
                    program.check_input(
                        tuple.predicate(),
                        tuple.values().iter().map(String::as_str),
                    )?;
                    id
                },
                EqualityEdit::Edge {
                    id, left, right, ..
                } => {
                    if !policy.members.contains(left) ||
                        !policy.members.contains(right)
                    {
                        return Err(Error::Unknown);
                    }
                    id
                },
                EqualityEdit::Withdraw(id) => id,
            };
            if !seen.insert(id) {
                return Err(Error::Duplicate);
            }
            if matches!(edit, EqualityEdit::Withdraw(_)) {
                if !self.originals.contains_key(&id) ||
                    !self.retired.insert(id)
                {
                    return Err(Error::Input);
                }
            } else {
                if self.originals.contains_key(&id) {
                    return Err(Error::Duplicate);
                }
                self.originals.insert(id, edit);
            }
        }
        Ok(())
    }

    /// Check all assertions and retirements, including redundant bridges.
    fn verify_history(
        &self,
        prefix: &[&[EqualityEdit<'_>]],
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        let mut asserted = BTreeSet::new();
        let mut withdrawn = BTreeSet::new();
        for batch in prefix {
            meter.charge()?;
            for edit in *batch {
                meter.charge()?;
                meter.reserve(128, 0, 0)?;
                match edit {
                    EqualityEdit::Fact { id, .. } |
                    EqualityEdit::Edge { id, .. } => {
                        if !asserted.insert(*id) ||
                            self.originals.get(id) != Some(edit)
                        {
                            return Err(Error::Fidelity);
                        }
                    },
                    EqualityEdit::Withdraw(id) => {
                        if !asserted.contains(id) || !withdrawn.insert(*id) {
                            return Err(Error::Fidelity);
                        }
                    },
                }
            }
        }
        if asserted.len() != self.originals.len() || withdrawn != self.retired
        {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    fn active(&self, id: u64) -> bool {
        !self.retired.contains(&id)
    }
}

impl EqualityPlan<'_> {
    fn check_order(
        &self,
        policy: &Policy<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        check_mapping(
            policy.members.iter().map(String::as_str),
            self.members,
            meter,
        )?;
        let mut ids = BTreeSet::new();
        let mut available = ROWS;
        for batch in self.batches {
            meter.charge()?;
            available =
                available.checked_sub(batch.len()).ok_or(Error::Limit)?;
            meter.reserve(0, batch.len(), 128)?;
            for edit in *batch {
                meter.charge()?;
                if let EqualityEdit::Fact { id, .. } |
                EqualityEdit::Edge { id, .. } = edit
                {
                    ids.insert(*id);
                }
            }
        }
        check_mapping(ids.into_iter(), self.occurrences, meter)
    }
}

/// The local column is compared to the exact sorted set. A strictly
/// increasing canonical column therefore preserves every local comparison.
fn check_mapping<T: Eq>(
    local: impl ExactSizeIterator<Item = T>,
    pairs: &[(T, &[u8])],
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    if local.len() != pairs.len() {
        return Err(Error::Scope);
    }
    let mut previous: &[u8] = &[];
    for (expected, (id, key)) in local.zip(pairs) {
        meter.charge()?;
        meter.reserve(0, key.len(), 1)?;
        if *id != expected || *key <= previous {
            return Err(Error::Scope);
        }
        previous = key;
    }
    Ok(())
}
