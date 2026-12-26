//! Versioned, immutable composition recipe and execution schedule.
//! The enclosing authenticated archive commits to the complete byte string.

use sha2::{Digest, Sha256};

use super::{Error, Plan, source};
use crate::shapes::Schema;

const MAGIC: &[u8] = b"GOLM\x01";
const MAX_ENCODING: usize = 100_000;

pub(super) fn pin(schema: Option<&Schema>) -> Result<Option<[u8; 32]>, Error> {
    schema
        .map(|schema| {
            let bytes =
                schema.canonical_bytes().map_err(|_| Error::Encoding)?;
            Ok(Sha256::digest(bytes).into())
        })
        .transpose()
}

impl Plan {
    /// SHA-256 of the entire canonical schema, absent for primitive-only
    /// plans.
    pub fn schema_digest(&self) -> Option<[u8; 32]> {
        self.schema
    }

    /// Emits the version, optional type pin, normalized declarations and
    /// independently checkable topological ordering.
    ///
    /// # Errors
    ///
    /// Rejects any length outside the versioned profile.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, Error> {
        let mut bytes = MAGIC.to_vec();
        let size =
            u32::try_from(self.source.len()).map_err(|_| Error::Limit)?;
        bytes.extend_from_slice(&size.to_be_bytes());
        bytes.extend_from_slice(self.source.as_bytes());
        bytes.push(u8::from(self.schema.is_some()));
        if let Some(schema) = self.schema {
            bytes.extend_from_slice(&schema);
        }
        for name in &self.order {
            bytes.extend_from_slice(name.as_str().as_bytes());
            bytes.push(0);
        }
        if bytes.len() > MAX_ENCODING {
            return Err(Error::Limit);
        }
        Ok(bytes)
    }

    /// Recompiles the normalized recipe and requires byte-exact agreement
    /// with the embedded profile, schema pin and execution schedule. External
    /// authentication remains necessary to prevent whole-plan substitution.
    ///
    /// # Errors
    ///
    /// Rejects noncanonical, truncated or oversized bytes, incompatible types,
    /// stale revisions and invalid, incomplete or reordered schedules.
    pub fn from_bytes(
        bytes: &[u8],
        schema: Option<&Schema>,
    ) -> Result<Self, Error> {
        if bytes.len() > MAX_ENCODING {
            return Err(Error::Limit);
        }
        let payload = bytes.strip_prefix(MAGIC).ok_or(Error::Encoding)?;
        let (size, rest) =
            payload.split_at_checked(4).ok_or(Error::Encoding)?;
        let size =
            u32::from_be_bytes(size.try_into().map_err(|_| Error::Encoding)?);
        let len = usize::try_from(size).map_err(|_| Error::Limit)?;
        if len > source::MAX_BYTES {
            return Err(Error::Limit);
        }
        let text =
            std::str::from_utf8(rest.get(..len).ok_or(Error::Encoding)?)
                .map_err(|_| Error::Encoding)?;
        let plan = Self::compile(text, schema)?;
        if plan.canonical_bytes()? != bytes {
            return Err(Error::Encoding);
        }
        Ok(plan)
    }
}
