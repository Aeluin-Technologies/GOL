//! Static GOLD v2. Authenticate before parsing and reconstruct every access
//! descriptor rather than trusting lengths or masks from the physical plan.

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use super::{Error, SparseProgram};
use crate::rules::{Clause, MAX_SOURCE, Term};

pub(super) const HEADER: &[u8] = b"GOLD\x02\0\0\0\x07";
const MAX_IMAGE: usize = 262_144;

fn byte(size: usize) -> Result<u8, Error> {
    u8::try_from(size).map_err(|_| Error::Limit)
}

fn describe(clause: &Clause, out: &mut Vec<u8>) -> Result<(), Error> {
    out.push(byte(clause.body.len())?);
    let mut bound = BTreeSet::new();
    for literal in &clause.body {
        let mut constants = 0u8;
        let mut prior = 0u8;
        for (index, term) in literal.arguments.iter().enumerate() {
            let bit = 1u8
                .checked_shl(u32::from(byte(index)?))
                .ok_or(Error::Limit)?;
            match term {
                Term::Constant(_) => constants |= bit,
                Term::Variable(v) if bound.contains(v) => prior |= bit,
                Term::Variable(_) => {},
            }
        }
        out.extend_from_slice(&[
            byte(literal.arguments.len())?,
            constants,
            prior,
        ]);
        for term in &literal.arguments {
            if let Term::Variable(v) = term {
                bound.insert(v);
            }
        }
    }
    Ok(())
}

impl SparseProgram {
    /// Returns the canonical static template and access descriptors. The
    /// enclosing owner, policy and release scope require separate admission.
    ///
    /// # Errors
    ///
    /// Refuses unrepresentable counts and excessive source or image size.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, Error> {
        let text = self.schema.source();
        if text.len() > MAX_SOURCE {
            return Err(Error::Limit);
        }
        let size = u32::try_from(text.len()).map_err(|_| Error::Limit)?;
        let count = u16::try_from(self.schema.clauses.len())
            .map_err(|_| Error::Limit)?;
        let mut out = HEADER.to_vec();
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(text.as_bytes());
        out.extend_from_slice(&count.to_be_bytes());
        for clause in self.schema.clauses.values() {
            describe(clause, &mut out)?;
            if out.len() > MAX_IMAGE {
                return Err(Error::Limit);
            }
        }
        Ok(out)
    }

    /// Commits to the complete typed image, including version and features.
    ///
    /// # Errors
    ///
    /// Propagates canonical encoding limits.
    pub fn digest(&self) -> Result<[u8; 32], Error> {
        Ok(Sha256::digest(self.canonical_bytes()?).into())
    }

    /// Reconstructs an in-memory program under an independently trusted
    /// digest. This grants no permission to publish, evaluate or export it.
    ///
    /// # Errors
    ///
    /// Rejects wrong pins, unknown profiles, malformed or excessive sources,
    /// unsafe clauses, noncanonical spelling and inconsistent descriptors.
    pub fn from_bytes(
        bytes: &[u8],
        expected: [u8; 32],
    ) -> Result<Self, Error> {
        if bytes.len() > MAX_IMAGE {
            return Err(Error::Limit);
        }
        let payload = bytes.strip_prefix(HEADER).ok_or(Error::Fidelity)?;
        if <[u8; 32]>::from(Sha256::digest(bytes)) != expected {
            return Err(Error::Scope);
        }
        let (size, rest) =
            payload.split_first_chunk::<4>().ok_or(Error::Fidelity)?;
        let n = usize::try_from(u32::from_be_bytes(*size))
            .map_err(|_| Error::Limit)?;
        if n > MAX_SOURCE {
            return Err(Error::Limit);
        }
        let source = rest.get(..n).ok_or(Error::Fidelity)?;
        let program = Self::compile(
            std::str::from_utf8(source).map_err(|_| Error::Fidelity)?,
        )?;
        if program.canonical_bytes()? != bytes {
            return Err(Error::Fidelity);
        }
        Ok(program)
    }
}
