//! Operations for the GOL foundation, measurement and evidence modules.
//!
//! The caller resolves the pinned catalog and authenticates the complete
//! partition. These mathematical operations make no network or policy calls.

#[cfg(feature = "archive")]
mod domain;
mod foundation;
mod history;
mod measurement;
#[cfg(feature = "archive")]
mod metric;
#[cfg(feature = "archive")]
mod nominal;
#[cfg(feature = "authorization")]
mod protected;
#[cfg(feature = "archive")]
mod records;
#[cfg(feature = "archive")]
mod roles;
#[cfg(feature = "archive")]
mod science;
#[cfg(feature = "archive")]
pub use domain::{DomainCode, DomainInput, DomainManifest, FiniteDomain};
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
pub use metric::{
    MetricEvidence, MetricQuery, MetricRow, MetricSource, TickDirection,
    TickExtent, TickPosition, TickQuantifier, TickWindow,
};
#[cfg(feature = "archive")]
pub use nominal::{
    Endpoint, FamilyObservation, ListPosition, ListProfile, ListView,
    ObservedList, ReadFamily, Restriction,
};
#[cfg(feature = "authorization")]
pub use protected::{Dependency, Gate, Partition, Reviewed, SecuredHistory};
#[cfg(feature = "archive")]
pub use records::{ObservationRecord, Revision, UnitDefinition};
#[cfg(feature = "archive")]
pub use roles::{RoleManifest, RoleOccurrence, RolePin};
#[cfg(feature = "archive")]
pub use science::{
    ResultKind, ScientificContract, ScientificInput, ScientificRead,
    ScientificRoot, ScientificTransfer,
};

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

#[cfg(all(test, feature = "archive"))]
mod nominal_read_view;

#[cfg(all(test, feature = "archive"))]
mod finite_domain;

#[cfg(all(test, feature = "archive"))]
mod tick_oracle;

#[cfg(all(test, feature = "archive"))]
mod scientific_contract;

#[cfg(all(test, feature = "archive"))]
mod role_projection;

#[cfg(all(test, feature = "archive"))]
mod read_family;
