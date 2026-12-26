//! Operations for the GOL foundation, measurement and evidence modules.
//!
//! The caller resolves the pinned catalog and authenticates the complete
//! partition. These mathematical operations make no network or policy calls.

mod foundation;
mod history;
mod measurement;
#[cfg(feature = "archive")]
mod nominal;
#[cfg(feature = "authorization")]
mod protected;
#[cfg(feature = "archive")]
mod records;
#[cfg(feature = "archive")]
mod science;
#[cfg(feature = "archive")]
mod scientific_read;
pub use foundation::{
    Event, Identity, Individual, Participation, Quality, Situation,
};
pub use history::{
    Assertion, Assessment, Attitude, Basis, Cut, History, HistoryError,
    Interval, ProducedAt, RecordedAt, Snapshot, Statement, Status,
    Unavailable, ValidAt,
};
pub use measurement::{
    Catalog, Dimension, Magnitude, MeasurementError, Quantity, Rational, Unit,
};
#[cfg(feature = "archive")]
pub use nominal::{ListPosition, ListView, ObservedList};
#[cfg(feature = "authorization")]
pub use protected::{Dependency, Gate, Partition, Reviewed, SecuredHistory};
#[cfg(feature = "archive")]
pub use records::{ObservationRecord, Revision, UnitDefinition};
#[cfg(feature = "archive")]
pub use science::{ResultKind, ScientificContract};
#[cfg(feature = "archive")]
pub use scientific_read::{
    ScientificInput, ScientificRead, ScientificRoot, ScientificTransfer,
};

/// Returns the canonical source modules shipped with this compiler.
///
/// The caller chooses whether to add these to the project. Supplying another
/// module with the same identity fails ordinary duplicate-module analysis.
/// Include these sources in the authenticated publication inputs.
#[cfg(feature = "parser")]
#[must_use]
pub fn standard_sources() -> [crate::syntax::Source<'static>; 4] {
    use crate::syntax::Source;
    [
        Source {
            name: "std/foundation.gol",
            text: include_str!("knowledge/standard/foundation.gol"),
        },
        Source {
            name: "std/measurement.gol",
            text: include_str!("knowledge/standard/measurement.gol"),
        },
        Source {
            name: "std/evidence.gol",
            text: include_str!("knowledge/standard/evidence.gol"),
        },
        Source {
            name: "std/operations.gol",
            text: include_str!("knowledge/standard/operations.gol"),
        },
    ]
}

/// Opt-in scientific contract declarations, separate from the four v1
/// modules. Authenticate these exact bytes with the admitted definition.
/// Importing the vocabulary enables no archive or inference capability.
#[cfg(feature = "parser")]
#[must_use]
pub fn scientific_sources() -> [crate::syntax::Source<'static>; 1] {
    [crate::syntax::Source {
        name: "std/science.gol",
        text: include_str!("knowledge/standard/science.gol"),
    }]
}

#[cfg(all(test, feature = "archive"))]
mod nominal_read_view;
#[cfg(all(test, feature = "archive"))]
mod scientific_contract;
#[cfg(all(test, feature = "archive"))]
mod scientific_read_test;
