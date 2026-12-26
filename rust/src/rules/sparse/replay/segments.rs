//! Detached static evidence, private to the admitted host. No archive
//! registration, durable receipt, export or live authorization is implied.

use super::super::{Candidate, Origin, ROWS, SUPPORTS, Step, Tuple};
use super::{
    Error, LOGICAL_BYTES, Meter, SparseProgram, StaticProof, StaticProofPin,
    WORK, checker, wire,
};

mod catalogue;
mod claims;
mod records;
#[cfg(test)]
mod tests;

type Digest = [u8; 32];

/// Independent, current host evidence for one fresh static calculation.
///
/// Supply the 399-byte approved prefix, pinned GOLD v2 program, complete
/// authorized record streams (without segment headers) and independently
/// approved catalogue commitment. The issuer authenticates all slots, seals,
/// unique occurrence identities, revisions and obligations under the same cut.
/// Never derive these inputs from the proposed proof.
pub struct StaticAdmission<'a> {
    /// Exact profile and twelve independent commitments in canonical order.
    pub prefix: &'a [u8],
    /// Checked against the program commitment before replay.
    pub gold: &'a [u8],
    /// Complete positive and negative seal records, including empty inputs.
    pub seals: &'a [u8],
    /// Every active occurrence, including distinct sources of equal tuples.
    pub occurrences: &'a [u8],
    /// Host-approved detached catalogue digest.
    pub catalogue: [u8; 32],
}

/// One GOLP v1 manifest and the exact concatenation of its ordered pages.
/// Both slices are empty for a zero-count relation.
#[derive(Clone, Copy)]
pub struct StaticSegment<'a> {
    /// Untrusted manifest, including scope and page hashes.
    pub manifest: &'a [u8],
    /// Untrusted logical segment, including its typed header.
    pub bytes: &'a [u8],
}

/// Untrusted private evidence in the reviewed detached static profile.
pub struct StaticEvidence<'a> {
    /// Exact canonical catalogue with five descriptors and two roots.
    pub catalogue: &'a [u8],
    /// Seals, occurrences, closure, witnesses and alternatives in order.
    pub segments: [StaticSegment<'a>; 5],
}

impl Meter<'_> {
    fn spend(&mut self, units: usize) -> Result<(), Error> {
        self.remaining =
            self.remaining.checked_sub(units).ok_or(Error::Limit)?;
        if (self.cancelled)() {
            return Err(Error::Limit);
        }
        Ok(())
    }
}

impl StaticProof {
    /// Audits one detached catalogue and independently replays the claim.
    ///
    /// The host admits all bytes beforehand, limits their acquisition and
    /// keeps all outcomes private. The callback must recheck current authority
    /// and cancellation, including at the final handoff. A failed operation
    /// is terminal. Do not retry under a replenished budget. No model or
    /// reusable authorization escapes. This profile supports fresh inputs
    /// only.
    ///
    /// # Errors
    ///
    /// Returns a private refusal on an invalid binding, incomplete transport,
    /// malformed or unsupported record, failed replay, exhausted quota or
    /// revoked admission. Never forward diagnostics to an untrusted caller.
    pub fn audit_detached(
        approved: &StaticAdmission<'_>,
        evidence: &StaticEvidence<'_>,
        still_admitted: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        let mut meter = Meter {
            remaining: WORK,
            bytes: LOGICAL_BYTES,
            cancelled: &|| !still_admitted(),
        };
        Self::audit_with_meter(approved, evidence, &mut meter)
    }

    fn audit_with_meter(
        approved: &StaticAdmission<'_>,
        evidence: &StaticEvidence<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        meter.charge()?;
        let (pin, tables) =
            catalogue::authenticate(approved, evidence, meter)?;
        if approved.gold.len() > 262_144 {
            return Err(Error::Limit);
        }
        // Reserve bounded parsing and ordinal tables before invoking the
        // existing source parser, which separately caps source at 64 KiB.
        meter.reserve(0, approved.gold.len(), 256)?;
        meter.spend(approved.gold.len())?;
        let program = SparseProgram::from_bytes(approved.gold, pin.program)?;
        let (facts, candidate) = claims::decode(&program, tables, meter)?;
        checker::verify_detached(&program.schema, &facts, &candidate, meter)?;
        meter.charge()
    }
}
