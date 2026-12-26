//! Scope-bound static replay. No new wire format or publication authority.

use super::{
    Candidate, Error, LOGICAL_BYTES, Meter, ROWS, SUPPORTS, SparseProgram,
    Tuple, WORK, checker, wire,
};

mod mapping;
mod segments;
pub use segments::{StaticAdmission, StaticEvidence, StaticSegment};
#[cfg(test)]
mod static_replay;

/// Independently approved bindings for one GOLD v2 static proof.
///
/// The host authenticates the complete scope, including owner, archive,
/// dependencies, source occurrence and empty relation manifests, cuts,
/// policy, custody and resource profile. It also authenticates the exact
/// producer and verifier builds. Equality checks here do not attest a
/// binary or reauthorize an expired scope.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StaticProofPin {
    scope: [u8; 32],
    compiler: [u8; 32],
    checker: [u8; 32],
    program: [u8; 32],
}

impl StaticProofPin {
    /// Negotiates the exact static profile before generation or replay.
    ///
    /// Supply the independently approved GOLD prefix, version and big-endian
    /// capability mask as one nine-byte requirement, never a slice selected
    /// by the submitted program. The only supported profile is GOLD v2 with
    /// signed relations, static carriers and complete support replay (7).
    /// The program digest covers the entire canonical image.
    ///
    /// # Errors
    ///
    /// Rejects legacy profiles, unknown or missing requirements, and absent
    /// (all-zero) commitments.
    pub fn new(
        required_gold: &[u8],
        scope: [u8; 32],
        compiler: [u8; 32],
        checker: [u8; 32],
        program: [u8; 32],
    ) -> Result<Self, Error> {
        if required_gold != wire::HEADER {
            return Err(Error::Fidelity);
        }
        if [scope, compiler, checker, program].contains(&[0; 32]) {
            return Err(Error::Scope);
        }
        Ok(Self {
            scope,
            compiler,
            checker,
            program,
        })
    }
}

/// A private in-memory certificate of a signed static tuple closure.
///
/// Contains all admitted tuples, minimum depths, canonical witnesses and
/// every alternative substitution. Keep it, diagnostics and timing under
/// the full input obligations. This type has no wire representation, release
/// operation, authorization decision or support for historical recovery.
pub struct StaticProof {
    pin: StaticProofPin,
    candidate: Candidate,
}

impl SparseProgram {
    /// Produces a proof for an already admitted static input set.
    ///
    /// # Errors
    ///
    /// Rejects a program pin mismatch or any failure of [Self::audit].
    pub fn prove_static(
        &self,
        expected: StaticProofPin,
        facts: &[Tuple],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<StaticProof, Error> {
        if cancelled() {
            return Err(Error::Limit);
        }
        if self.digest()? != expected.program {
            return Err(Error::Scope);
        }
        Ok(StaticProof {
            pin: expected,
            candidate: self.solve(facts, cancelled)?,
        })
    }
}

impl StaticProof {
    /// Rechecks the complete claim under a fresh independent expectation.
    ///
    /// Reconstructs the typed program from the pinned image and rebuilds
    /// checker columns from the claimed rows. The caller supplies the
    /// complete admitted tuple set again. No generator indexes, prior work
    /// allowance or live permissions are reused.
    ///
    /// # Errors
    ///
    /// Rejects changed bindings, unsupported or malformed programs, invalid
    /// inputs, cancellation, quota exhaustion and any replay disagreement.
    pub fn verify(
        &self,
        expected: StaticProofPin,
        gold: &[u8],
        facts: &[Tuple],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        if expected != self.pin {
            return Err(Error::Scope);
        }
        let mut meter = Meter {
            remaining: WORK,
            bytes: LOGICAL_BYTES,
            cancelled,
        };
        meter.charge()?;
        let program = SparseProgram::from_bytes(gold, expected.program)?;
        self.preflight(&program, facts, &mut meter)?;
        checker::verify(&program.schema, facts, &self.candidate, &mut meter)?;
        meter.charge()
    }

    fn preflight(
        &self,
        program: &SparseProgram,
        facts: &[Tuple],
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        let candidate = &self.candidate;
        if facts.len() > ROWS ||
            candidate.rows.len() > ROWS ||
            candidate.supports.len() > SUPPORTS
        {
            return Err(Error::Limit);
        }
        for fact in facts {
            meter.charge()?;
            program.check_input(
                fact.predicate(),
                fact.values().iter().map(String::as_str),
            )?;
            if !candidate.rows.contains_key(fact) {
                return Err(Error::Fidelity);
            }
        }
        for (row, step) in &candidate.rows {
            meter.charge()?;
            meter.row(row)?;
            let signature = program
                .schema
                .predicates
                .get(row.predicate())
                .ok_or(Error::Unknown)?;
            if signature.input != (step.depth == 0) ||
                signature.input != step.witness.is_none()
            {
                return Err(Error::Fidelity);
            }
            program.check_values(
                signature,
                row.values().iter().map(String::as_str),
            )?;
        }
        for origin in &candidate.supports {
            meter.charge()?;
            meter.support(origin.bindings().len())?;
        }
        Ok(())
    }
}
