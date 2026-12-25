//! Translate authorized assertion histories to positive ground atoms.

use std::collections::{BTreeMap, BTreeSet};

use crate::deduction::{Atom, Scope, Snapshot};
use crate::knowledge::{
    Snapshot as HistorySnapshot, Statement, Status, Unavailable, ValidAt,
};

/// A fixed interpretation of support and refutation within an authenticated
/// tenant and program. The program commitment covers the entire mapping.
pub struct Dictionary {
    tenant: [u8; 32],
    program: [u8; 32],
    pairs: BTreeMap<Statement, (Atom, Atom)>,
    keys: BTreeSet<Atom>,
}

impl Dictionary {
    /// Each row assigns distinct positive and negative atoms to a statement.
    /// The caller checks the mapping against the authenticated program pin.
    ///
    /// # Errors
    ///
    /// Rejects duplicate statements, aliased atoms and excessive cardinality.
    pub fn new(
        scope: Scope,
        rows: &[(Statement, Atom, Atom)],
    ) -> Result<Self, Unavailable> {
        if rows.len() > 32768 {
            return Err(Unavailable);
        }
        let mut pairs = BTreeMap::new();
        let mut keys = BTreeSet::new();
        for (claim, positive, negative) in rows {
            if !keys.insert(*positive) ||
                !keys.insert(*negative) ||
                pairs
                    .insert(claim.clone(), (*positive, *negative))
                    .is_some()
            {
                return Err(Unavailable);
            }
        }
        Ok(Self {
            tenant: *scope.tenant(),
            program: *scope.program(),
            pairs,
            keys,
        })
    }

    /// Projects one authorized prefix at a point in valid time. The host
    /// binds source partition, revision, cut and instant to its evidence.
    ///
    /// # Errors
    ///
    /// Rejects an unknown statement or a different model version.
    pub fn facts(
        &self,
        history: &HistorySnapshot<'_>,
        instant: ValidAt,
    ) -> Result<Vec<Atom>, Unavailable> {
        let &(positive, negative) =
            self.pairs.get(history.statement()).ok_or(Unavailable)?;
        Ok(match history.status(instant) {
            Status::Supported => vec![positive],
            Status::Refuted => vec![negative],
            Status::Conflicting => vec![positive, negative],
            Status::Unknown => Vec::new(),
        })
    }

    /// Validates all referenced keys before a guarded evaluation. Revisions
    /// may advance under the same tenant and immutable program.
    #[must_use]
    pub fn covers(&self, snapshot: &Snapshot, target: Atom) -> bool {
        let scope = snapshot.scope();
        scope.tenant() == &self.tenant &&
            scope.program() == &self.program &&
            self.keys.contains(&target) &&
            snapshot.facts().is_subset(&self.keys) &&
            snapshot.rules().values().all(|rule| {
                self.keys.contains(&rule.head()) &&
                    rule.body().is_subset(&self.keys)
            })
    }
}
