//! Replay from independent inputs without a solver or incremental state.

use std::collections::BTreeSet;

use super::{Atom, Certificate, Error, RuleId, Scope, Snapshot};

/// A saturated least model with every applicable ground rule and one
/// well-founded witness per derived atom. No access decisions are retained.
#[derive(Debug)]
pub struct Model {
    input: Snapshot,
    trace: Certificate,
    atoms: BTreeSet<Atom>,
    supports: BTreeSet<RuleId>,
}

impl Model {
    /// Database that anchors this proof.
    pub fn snapshot(&self) -> &Snapshot {
        &self.input
    }

    /// Scope of this certified closure.
    pub fn scope(&self) -> Scope {
        self.input.scope()
    }

    /// All base and derived atoms.
    pub fn atoms(&self) -> &BTreeSet<Atom> {
        &self.atoms
    }

    /// Tests positive entailment in the supplied database.
    pub fn contains(&self, atom: Atom) -> bool {
        self.atoms.contains(&atom)
    }

    /// All applicable rule keys, including alternatives and cyclic edges.
    pub fn supports(&self) -> &BTreeSet<RuleId> {
        &self.supports
    }

    /// Verified first witnesses for replay at this scope.
    pub fn certificate(&self) -> &Certificate {
        &self.trace
    }
}

/// Checks well-foundedness and saturation against an independent snapshot.
///
/// Each accepted step follows from the preceding prefix. The final scan
/// proves that every enabled rule has its conclusion in the resulting set.
///
/// # Errors
///
/// Rejects a different scope, unknown rule, unsatisfied premise, repeated
/// conclusion or omission of an enabled conclusion.
pub fn verify(
    snapshot: &Snapshot,
    certificate: &Certificate,
) -> Result<Model, Error> {
    if snapshot.scope() != certificate.scope() {
        return Err(Error::Scope);
    }
    let mut atoms = snapshot.facts().clone();
    for &step in certificate.steps() {
        let rule = snapshot.rule(step)?;
        if !crate::knowledge_kernel::follows(
            rule.body().is_subset(&atoms),
            atoms.contains(&rule.head()),
        ) {
            return Err(Error::Proof);
        }
        atoms.insert(rule.head());
    }

    let mut supports = BTreeSet::new();
    for rule in snapshot.rules().values() {
        if rule.body().is_subset(&atoms) {
            if !atoms.contains(&rule.head()) {
                return Err(Error::Proof);
            }
            supports.insert(rule.id());
        }
    }
    Ok(Model {
        input: snapshot.clone(),
        trace: certificate.clone(),
        atoms,
        supports,
    })
}
