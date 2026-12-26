//! Authenticated local GOLC archives and permission-checked sparse lookup.

mod builder;
mod container;
mod contract;
mod definitions;
#[cfg(test)]
#[path = "../../tests/support/instance_archives.rs"]
mod instance_tests;
pub mod instances;
mod mapping;
#[cfg(test)]
mod minimum_profile;
mod reader;
#[cfg(feature = "remote")]
pub mod remote;
#[cfg(feature = "parser")]
mod writer;

pub use contract::{
    ArchiveError, ArchiveExpectation, ArchivePin, Direction,
    InvariantContractError, Symbol,
};
pub(crate) use contract::{decode, encode};
pub use definitions::DefinitionCache;
pub use mapping::{MappingEvidence, StaticMapping};
pub use reader::{ArchiveReader, LocalFile, RangeReader, RangeRequest};
#[cfg(feature = "parser")]
pub use writer::{CompiledArchive, compile_archive};

pub use crate::knowledge_kernel::MinimumProfile;
