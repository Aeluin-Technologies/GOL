//! Shared GOLC identity, disclosure and serialization contracts.

use std::{fmt, io};

use serde::{Deserialize, Serialize};

use crate::{Primitive, Reference, SymbolKind};

/// A SHA-256 pin for the immutable GOLC manifest header.
///
/// Obtain it through the trusted publication channel. Pins derived from
/// untrusted archive bytes provide no provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchivePin(pub [u8; 32]);

/// Capabilities required independently of the archive and its transport.
///
/// These profiles are not ordered by version. For example, a knowledge
/// archive cannot substitute for an ordinary definitions archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MinimumProfile {
    /// Original pin-only contract, restricted to legacy kinds of this reader.
    Legacy,
    /// Ordinary definitions (GOLC 1/0).
    Definitions,
    /// A single instance revision (GOLC 1/1).
    Revision,
    /// A consistent instance snapshot (GOLC 1/2).
    Snapshot,
    /// Legacy knowledge definitions (GOLC 2/3).
    Knowledge,
    /// Requires catalogue replay or a P2-bound instance. Always refused
    /// until the corresponding reader and checks are available.
    P2,
}

/// A trusted host's independently authenticated admission requirements.
///
/// Bind both fields to the intended issuer, owner and use site outside
/// the reader. Never infer the profile from the supplied bytes. A bare
/// [ArchivePin] preserves the legacy contract only. Hosts requiring a
/// specific content kind or P2 must supply the complete expectation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveExpectation {
    /// Approved immutable header digest.
    pub pin: ArchivePin,
    /// Required capabilities for this operation.
    pub minimum_profile: MinimumProfile,
}

impl From<ArchivePin> for ArchiveExpectation {
    fn from(pin: ArchivePin) -> Self {
        Self {
            pin,
            minimum_profile: MinimumProfile::Legacy,
        }
    }
}

/// Reasons a trusted host cannot open or publish an archive.
///
/// Query methods intentionally use a single unavailable result.
#[derive(Debug)]
#[non_exhaustive]
pub enum ArchiveError {
    /// A byte range could not be read.
    Io(io::Error),
    /// The header, block format or required profile is unsupported.
    Version,
    /// Integrity, bounds, structure, or index validation failed.
    Invalid,
    /// The compiler could not encode a checked project within format bounds.
    Encoding,
    /// Mandatory security compilation did not produce a publishable contract.
    #[cfg(feature = "parser")]
    Security(Vec<crate::authorization::Issue>),
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Io(_) => "GOLC I/O failure",
            Self::Version => "unsupported GOLC version",
            Self::Invalid => "invalid GOLC archive",
            Self::Encoding => "GOLC encoding failed",
            #[cfg(feature = "parser")]
            Self::Security(_) => "GOLC security compilation failed",
        })
    }
}

impl std::error::Error for ArchiveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ArchiveError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Private failure of an invariant lookup by a trusted runtime.
#[derive(Debug)]
pub enum InvariantContractError<E> {
    /// The security decision withheld the contract.
    Denied(crate::authorization::Denial),
    /// The reader could not verify or load the contract.
    Archive(E),
}

impl From<ArchiveError> for InvariantContractError<ArchiveError> {
    fn from(error: ArchiveError) -> Self {
        Self::Archive(error)
    }
}

/// A disclosure of the exact symbol or member authorized by the reader.
///
/// Properties are separate records so checking a symbol never exposes its
/// field names, policy bindings, or raw definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// The exact identity, including the pinned ontology version.
    pub target: Reference,
    /// Category of the owning declaration.
    pub kind: SymbolKind,
    /// Type of a scalar field when its representation names no other symbol.
    pub primitive: Option<Primitive>,
}

/// The orientation of a business or declaration dependency lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Select a target referenced by the anchor.
    Direct,
    /// Select a source that references the anchor.
    Inverse,
    /// Inspect any direct local dependency on the other endpoint.
    Dependency,
}

pub(crate) fn encode(value: &impl Serialize) -> Result<Vec<u8>, ArchiveError> {
    serde_json::to_vec(value).map_err(|_| ArchiveError::Encoding)
}

pub(crate) fn decode<T: for<'de> Deserialize<'de>>(
    bytes: &[u8],
) -> Result<T, ArchiveError> {
    serde_json::from_slice(bytes).map_err(|_| ArchiveError::Invalid)
}
