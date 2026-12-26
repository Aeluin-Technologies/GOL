//! Portable proofs for complete, authenticated finite snapshots.
//!
//! The low-level codec assumes authorized inputs. Use [`Guard`] to account
//! for information flow, including the full history of incremental updates.
//! Authenticate snapshot commitments and signed custody records separately.
//! A valid logical proof grants no read, write or execution authority.

mod canonical;
mod guard;

pub use guard::{Certified, Guard, Request};
use sha2::{Digest, Sha256};

use crate::deduction::{self, Certificate, Error, Model, RuleId, Snapshot};

const VERSION: &[u8] = b"GOLD\x01";
const MAX_STEPS: usize = 4096;

/// Maximum encoded byte count for GOLD v1, including the version and binding.
pub const MAX_BYTES: usize = VERSION.len() + 32 + 2 * MAX_STEPS;

/// Extra bindings supplied by the independent snapshot authority.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pin {
    collection: [u8; 32],
    archive: [u8; 32],
    inputs: [u8; 32],
}

impl Pin {
    /// Binds the collection identity, immutable GOLC digest and exact raw
    /// evidence commitment, including source versions, cuts and provenance.
    ///
    /// # Errors
    ///
    /// Rejects missing (all-zero) commitments.
    pub fn new(
        collection: [u8; 32],
        archive: [u8; 32],
        inputs: [u8; 32],
    ) -> Result<Self, Error> {
        if [collection, archive, inputs].contains(&[0; 32]) {
            return Err(Error::Scope);
        }
        Ok(Self {
            collection,
            archive,
            inputs,
        })
    }

    /// Commitment to one named collection in a tenant.
    pub fn collection(&self) -> &[u8; 32] {
        &self.collection
    }

    /// Authenticated archive digest, including all versions.
    pub fn archive(&self) -> &[u8; 32] {
        &self.archive
    }

    /// Commitment to the authenticated source observations.
    pub fn inputs(&self) -> &[u8; 32] {
        &self.inputs
    }

    /// SHA-256 over all bindings, facts and rules in canonical order.
    /// The scope program must commit to the entire typed dictionary.
    #[must_use]
    pub fn commitment(self, snapshot: &Snapshot) -> [u8; 32] {
        let scope = snapshot.scope();
        let mut digest = Sha256::new();
        digest.update(b"GOL/deduction/snapshot/v1\0");
        digest.update(scope.tenant());
        digest.update(scope.program());
        digest.update(self.collection);
        digest.update(self.archive);
        digest.update(self.inputs);
        digest.update(scope.revision().to_be_bytes());

        for fact in snapshot.facts() {
            digest.update([1]);
            digest.update(fact.0.to_be_bytes());
        }
        digest.update([0]);
        for rule in snapshot.rules().values() {
            digest.update([1]);
            digest.update(rule.id().0.to_be_bytes());
            digest.update(rule.head().0.to_be_bytes());
            for premise in rule.body() {
                digest.update([1]);
                digest.update(premise.0.to_be_bytes());
            }
            digest.update([0]);
        }
        digest.update([0]);
        digest.finalize().into()
    }
}

/// Encodes a verified closure deterministically, independent of engine
/// scheduling, alternative witnesses and revision history.
///
/// # Errors
///
/// Rejects a model whose supports fail to ground the complete closure.
pub fn encode(pin: Pin, model: &Model) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(VERSION);
    bytes.extend_from_slice(&pin.commitment(model.snapshot()));
    for id in canonical::witnesses(model)? {
        bytes.extend_from_slice(&id.0.to_be_bytes());
    }
    Ok(bytes)
}

/// Replays at most 4,096 steps against a separately authenticated input.
/// Uses no solver, incremental cache or encoder to establish canonicity.
///
/// # Errors
///
/// Rejects a malformed envelope, changed binding, incomplete or unsound
/// trace, or any alternative spelling of the canonical witness order.
pub fn verify(
    pin: Pin,
    snapshot: &Snapshot,
    bytes: &[u8],
) -> Result<Model, Error> {
    let payload = bytes.strip_prefix(VERSION).ok_or(Error::Proof)?;
    let (digest, steps) = payload.split_at_checked(32).ok_or(Error::Proof)?;
    if steps.len() > MAX_STEPS * 2 || !steps.len().is_multiple_of(2) {
        return Err(Error::Limit);
    }
    if digest != pin.commitment(snapshot) {
        return Err(Error::Scope);
    }
    let ids: Vec<_> = steps
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| RuleId(u16::from_be_bytes(pair)))
        .collect();
    let trace = Certificate::new(snapshot.scope(), &ids)?;
    let model = deduction::verify(snapshot, &trace)?;
    canonical::check(&model)?;
    Ok(model)
}
