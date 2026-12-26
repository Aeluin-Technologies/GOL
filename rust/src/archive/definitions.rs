//! Reuse deterministic decoding only after range and record validation.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::{ArchiveError, ArchiveExpectation};
use crate::authorization::{Descriptor, archive as auth};

/// Bounded, process-local decoding cache for one trusted archive namespace.
///
/// Create one per tenant and project. Clones share a single expectation.
/// Changing either the pin or the required profile evicts previous entries.
/// Every use requires exact authenticated bytes, including on hits. No
/// relationships, contexts, labels computed at runtime, authorization results
/// or reader lifetimes are cached.
#[derive(Clone, Default)]
pub struct DefinitionCache(Arc<Mutex<Option<Generation>>>);

struct Generation {
    expected: ArchiveExpectation,
    decoders: Arc<Decoders>,
}

impl DefinitionCache {
    pub(super) fn select(
        &self,
        expected: ArchiveExpectation,
    ) -> Result<Arc<Decoders>, ArchiveError> {
        let mut slot = self.0.lock().map_err(|_| ArchiveError::Invalid)?;
        if let Some(current) = slot.as_ref() &&
            current.expected == expected
        {
            return Ok(Arc::clone(&current.decoders));
        }
        let decoders = Arc::new(Decoders::default());
        *slot = Some(Generation {
            expected,
            decoders: Arc::clone(&decoders),
        });
        Ok(decoders)
    }
}

struct Authority {
    bytes: Box<[u8]>,
    value: Arc<auth::ArchivedAuthority>,
}

#[derive(Default)]
pub(super) struct Decoders {
    authority: Mutex<Option<Authority>>,
    routes: Mutex<BTreeMap<Box<[u8]>, Descriptor>>,
}

impl Decoders {
    pub(super) fn authority(
        &self,
        bytes: &[u8],
    ) -> Result<Arc<auth::ArchivedAuthority>, ArchiveError> {
        if let Some(entry) = self
            .authority
            .lock()
            .map_err(|_| ArchiveError::Invalid)?
            .as_ref() &&
            entry.bytes.as_ref() == bytes
        {
            return Ok(Arc::clone(&entry.value));
        }
        let value = Arc::new(auth::ArchivedAuthority::decode(bytes)?);
        if bytes.len() <= 256 * 1024 {
            *self.authority.lock().map_err(|_| ArchiveError::Invalid)? =
                Some(Authority {
                    bytes: bytes.into(),
                    value: Arc::clone(&value),
                });
        }
        Ok(value)
    }

    pub(super) fn route(
        &self,
        bytes: &[u8],
    ) -> Result<Descriptor, ArchiveError> {
        if bytes.len() > 4096 {
            return auth::decode_route(bytes);
        }
        if let Some(hit) = self
            .routes
            .lock()
            .map_err(|_| ArchiveError::Invalid)?
            .get(bytes)
        {
            return Ok(hit.clone());
        }
        let value = auth::decode_route(bytes)?;
        let mut routes =
            self.routes.lock().map_err(|_| ArchiveError::Invalid)?;
        if routes.len() < 128 {
            routes.insert(bytes.into(), value.clone());
        }
        Ok(value)
    }
}
