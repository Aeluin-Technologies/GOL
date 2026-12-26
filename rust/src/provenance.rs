//! Bounded detached transport of opaque security evidence.
//!
//! The host authenticates the **entire** encoded manifest before parsing,
//! supplies the expected scope independently and checks live permissions
//! after reconstruction. Hashes detect substitutions but grant no access.
//! Storage, encryption, durability and retention belong to the host.

use std::fmt;

use sha2::{Digest, Sha256};

const MAGIC: &[u8] = b"GOLP\x01";
const PAGE: usize = 32 * 1024;
const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Scope digest with length-delimited tenant, revision and usage domain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope([u8; 32]);

/// Fail closed without revealing a missing page or foreign scope.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Unavailable;

impl fmt::Display for Unavailable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("provenance unavailable")
    }
}

impl std::error::Error for Unavailable {}

impl Scope {
    /// Binds opaque canonical identifiers supplied by the authority.
    ///
    /// # Errors
    ///
    /// Rejects empty identifiers and components above 65535 bytes.
    pub fn new(
        tenant: &[u8],
        revision: &[u8],
        domain: &[u8],
    ) -> Result<Self, Unavailable> {
        let mut digest = Sha256::new();
        digest.update(b"GOLP.scope.v1");
        for part in [tenant, revision, domain] {
            if part.is_empty() {
                return Err(Unavailable);
            }
            digest.update(
                u16::try_from(part.len())
                    .map_err(|_| Unavailable)?
                    .to_be_bytes(),
            );
            digest.update(part);
        }
        Ok(Self(digest.finalize().into()))
    }

    fn page(self, bytes: &[u8]) -> [u8; 32] {
        let mut digest = Sha256::new();
        digest.update(b"GOLP.page.v1");
        digest.update(self.0);
        digest.update(bytes);
        digest.finalize().into()
    }
}

/// Ordered content references. Repeated pages share one storage address.
#[derive(Debug, Eq, PartialEq)]
pub struct Manifest {
    scope: Scope,
    length: u32,
    ids: Vec<[u8; 32]>,
}

impl Manifest {
    /// Splits canonical evidence into 32 KiB pages.
    ///
    /// # Errors
    ///
    /// Rejects empty histories and payloads above 8 MiB.
    pub fn build(scope: Scope, bytes: &[u8]) -> Result<Self, Unavailable> {
        if !(1..=MAX_BYTES).contains(&bytes.len()) {
            return Err(Unavailable);
        }
        Ok(Self {
            scope,
            length: u32::try_from(bytes.len()).map_err(|_| Unavailable)?,
            ids: bytes.chunks(PAGE).map(|p| scope.page(p)).collect(),
        })
    }

    /// Returns exactly the pages to store before signing the root.
    ///
    /// # Errors
    ///
    /// Rejects substitution of another payload after construction.
    pub fn pages<'a>(
        &'a self,
        bytes: &'a [u8],
    ) -> Result<impl Iterator<Item = ([u8; 32], &'a [u8])> + 'a, Unavailable>
    {
        if &Self::build(self.scope, bytes)? != self {
            return Err(Unavailable);
        }
        Ok(self.ids.iter().copied().zip(bytes.chunks(PAGE)))
    }

    /// Canonical GOLP v1 bytes to authenticate, at most 8233 bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(self.scope.0);
        bytes.extend(self.length.to_be_bytes());
        for id in &self.ids {
            bytes.extend(id);
        }
        bytes
    }

    /// Parses an already authenticated manifest against an independent scope.
    ///
    /// # Errors
    ///
    /// Rejects foreign scopes, unknown versions and inconsistent lengths.
    pub fn parse(scope: Scope, bytes: &[u8]) -> Result<Self, Unavailable> {
        let body = bytes
            .strip_prefix(MAGIC)
            .and_then(|b| b.strip_prefix(scope.0.as_slice()))
            .ok_or(Unavailable)?;
        let (size, ids) = body.split_first_chunk::<4>().ok_or(Unavailable)?;
        let length = u32::from_be_bytes(*size);
        let count = usize::try_from(length).map_err(|_| Unavailable)?;
        if !(1..=MAX_BYTES).contains(&count) ||
            ids.len() != count.div_ceil(PAGE) * 32
        {
            return Err(Unavailable);
        }
        Ok(Self {
            scope,
            length,
            ids: ids.as_chunks::<32>().0.to_vec(),
        })
    }

    /// Authenticates borrowed segments without buffering or releasing a
    /// prefix. Invoke the fallible budget and authority gate immediately
    /// before hashing each page, stopping on its first refusal.
    pub(crate) fn matches_payload<E>(
        &self,
        bytes: &[u8],
        mut before_page: impl FnMut() -> Result<(), E>,
    ) -> Result<bool, E> {
        if usize::try_from(self.length) != Ok(bytes.len()) {
            return Ok(false);
        }
        for (page, id) in bytes.chunks(PAGE).zip(&self.ids) {
            before_page()?;
            if self.scope.page(page) != *id {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Starts a private reconstruction. No prefix is exposed.
    #[must_use]
    pub fn reader(&self) -> Reader<'_> {
        Reader {
            manifest: self,
            buffer: Vec::new(),
            failed: false,
        }
    }
}

/// Ordered reconstruction with sticky rejection of corrupt pages.
pub struct Reader<'a> {
    manifest: &'a Manifest,
    buffer: Vec<u8>,
    failed: bool,
}

impl Reader<'_> {
    /// Address of the next required page, if any.
    #[must_use]
    pub fn next_id(&self) -> Option<[u8; 32]> {
        if self.failed {
            return None;
        }
        self.manifest
            .ids
            .get(self.buffer.len().div_ceil(PAGE))
            .copied()
    }

    /// Validates a page before retaining it.
    ///
    /// # Errors
    ///
    /// Invalid size, order, digest or prior failure invalidate this reader.
    pub fn push(&mut self, page: &[u8]) -> Result<(), Unavailable> {
        let id = self.next_id();
        self.failed = true;
        let remaining = usize::try_from(self.manifest.length)
            .map_err(|_| Unavailable)?
            .checked_sub(self.buffer.len())
            .ok_or(Unavailable)?;
        if page.len() != remaining.min(PAGE) ||
            id != Some(self.manifest.scope.page(page))
        {
            return Err(Unavailable);
        }
        self.buffer
            .try_reserve(page.len())
            .map_err(|_| Unavailable)?;
        self.buffer.extend_from_slice(page);
        self.failed = false;
        Ok(())
    }

    /// Returns the complete original bytes for decoding and reauthorization.
    ///
    /// # Errors
    ///
    /// Rejects incomplete and failed traversals.
    pub fn finish(self) -> Result<Vec<u8>, Unavailable> {
        if self.failed ||
            usize::try_from(self.manifest.length) != Ok(self.buffer.len())
        {
            return Err(Unavailable);
        }
        Ok(self.buffer)
    }
}
