//! GOLD profile 1. Readers recompile a bounded canonical source and compare
//! every byte before any archived instruction is exposed.

use sha2::{Digest, Sha256};

use super::typing::Plan;
use super::{Error, MAX_SOURCE, Program};

const MAGIC: &[u8] = b"GOLD\x01";
const MAX_WIRE: usize = 512 * 1024;

fn source(bytes: &[u8]) -> Result<&str, Error> {
    if bytes.len() > MAX_WIRE {
        return Err(Error::Limit);
    }
    let body = bytes.strip_prefix(MAGIC).ok_or(Error::Fidelity)?;
    let (length, rest) =
        body.split_first_chunk::<4>().ok_or(Error::Fidelity)?;
    let size = usize::try_from(u32::from_be_bytes(*length))
        .map_err(|_| Error::Limit)?;
    if size > MAX_SOURCE {
        return Err(Error::Limit);
    }
    std::str::from_utf8(rest.get(..size).ok_or(Error::Fidelity)?)
        .map_err(|_| Error::Fidelity)
}

fn short(out: &mut Vec<u8>, n: usize) -> Result<(), Error> {
    out.extend_from_slice(
        &u16::try_from(n).map_err(|_| Error::Limit)?.to_be_bytes(),
    );
    Ok(())
}

fn byte(out: &mut Vec<u8>, n: usize) -> Result<(), Error> {
    out.push(u8::try_from(n).map_err(|_| Error::Limit)?);
    Ok(())
}

impl Program {
    fn encode_origins(
        &self,
        plan: &Plan,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        short(out, plan.clauses.len())?;
        let mut origins = self.origins.iter();
        for (variables, count) in plan.clauses.values() {
            short(out, *count)?;
            byte(out, variables.len())?;
            for _ in 0..*count {
                let origin = origins.next().ok_or(Error::Fidelity)?;
                for (var, domain) in variables {
                    let value =
                        origin.bindings.get(var).ok_or(Error::Fidelity)?;
                    let members =
                        self.domain(domain).ok_or(Error::Fidelity)?;
                    let index = members
                        .iter()
                        .position(|v| v == value)
                        .ok_or(Error::Fidelity)?;
                    byte(out, index)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn encode(&self, plan: &Plan) -> Result<Vec<u8>, Error> {
        let source = self.source();
        let size = u32::try_from(source.len()).map_err(|_| Error::Limit)?;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(source.as_bytes());
        short(&mut out, self.dictionary.len())?;
        self.encode_origins(plan, &mut out)?;
        short(&mut out, self.rules.len())?;
        for rule in &self.rules {
            out.extend_from_slice(&rule.head().0.to_be_bytes());
            byte(&mut out, rule.body().len())?;
            for atom in rule.body() {
                out.extend_from_slice(&atom.0.to_be_bytes());
            }
        }
        if out.len() > MAX_WIRE {
            return Err(Error::Limit);
        }
        Ok(out)
    }

    /// Returns the canonical profile, typed source, substitutions and
    /// integer clauses, including rules with no supporting facts.
    ///
    /// # Errors
    ///
    /// Refuses an unsealed program.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(self.sealed()?.to_vec())
    }

    fn sealed(&self) -> Result<&[u8], Error> {
        if self.encoding.is_empty() {
            return Err(Error::Fidelity);
        }
        Ok(&self.encoding)
    }

    /// Program commitment. The host also authenticates the enclosing
    /// module, schema version, snapshot authority and revision.
    ///
    /// # Errors
    ///
    /// Rejects an unsealed program.
    pub fn digest(&self) -> Result<[u8; 32], Error> {
        Ok(Sha256::digest(self.sealed()?).into())
    }

    /// Compare a wire image with an independently compiled source program.
    ///
    /// # Errors
    ///
    /// Rejects any difference, including unused declarations and origins.
    pub fn verify_bytes(&self, bytes: &[u8]) -> Result<(), Error> {
        if self.sealed()? != bytes {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    /// Checks canonical encoding and grounding before returning a program.
    /// The caller authenticates the image against its external pin.
    ///
    /// # Errors
    ///
    /// Rejects invalid versions, noncanonical data, forged clauses,
    /// mismatched substitutions and any source compilation error.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let program = Self::compile(source(bytes)?)?;
        program.verify_bytes(bytes)?;
        Ok(program)
    }
}
